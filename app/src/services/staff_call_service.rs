//! Guest staff calls: the call, and its slip on the counter
//! printer (docs/workbooks/WORKBOOK_CALL_SLIP.md).
//!
//! A new call prints one slip, and so does each new reason on
//! an open call; a reason already sent prints nothing. With
//! four fixed reasons an open call prints at most four slips.

use chrono::{DateTime, Utc};
use sqlx::PgPool;

use crate::error::AppError;
use crate::escpos::{REPRINT_STAMP, TicketBuilder, text_width, wrap_words};
use crate::models::ordering::PrintJob;
use crate::repositories::staff_call_repository;
use crate::staff_text::{Locale, texts};

/// Places a guest's call and queues its slip in the same
/// transaction, so a saved call always has its paper when the
/// counter has a printer.
pub async fn place_call(
    pool: &PgPool,
    branch_id: i64,
    table_session_id: i64,
    reason: &str,
) -> Result<(), AppError> {
    let mut tx = pool.begin().await?;
    if let Some(change) =
        staff_call_repository::open_call_in_tx(&mut tx, table_session_id, reason).await?
        && let Some(job_id) = crate::services::print_service::queue_in_tx(
            &mut tx,
            branch_id,
            None,
            Some(table_session_id),
            "counter",
            "staff_call",
        )
        .await?
    {
        sqlx::query(
            "UPDATE print_jobs SET staff_call_id = $2, call_reasons = $3, called_at = now() \
             WHERE id = $1",
        )
        .bind(job_id)
        .bind(change.call_id)
        .bind(&change.reasons)
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;
    Ok(())
}

/// What one call slip says.
struct CallSlip<'a> {
    table_label: &'a str,
    /// The reasons as (Japanese, English), oldest first; the
    /// last is the one this slip announces.
    reasons: &'a [(&'a str, &'a str)],
    called_at: &'a str,
    first_called_at: &'a str,
    reprint: bool,
}

/// Renders a call slip: the table at 3x, the announced reason
/// at 2x, its time, and on a follow-up the earlier reasons.
/// `columns` is the station's paper width in text columns.
fn render_call_slip<T: TicketBuilder>(slip: &CallSlip, columns: usize) -> Vec<u8> {
    let rule = "-".repeat(columns);
    let (announced, earlier) = match slip.reasons.split_last() {
        Some((last, rest)) => (*last, rest),
        None => (("呼び出し", "Call"), &[][..]),
    };
    let follow_up = !earlier.is_empty();
    let mut ticket = T::new();
    if slip.reprint {
        ticket.line(&format!("{REPRINT_STAMP} REPRINT"));
    }
    ticket
        .bold(true)
        .line(if follow_up {
            "追加の用件 / CALL UPDATE"
        } else {
            "スタッフ呼び出し / STAFF CALL"
        })
        .triple(true);
    for text in wrap_words(slip.table_label, T::triple_columns(columns)) {
        ticket.line(&text);
    }
    ticket.triple(false).bold(false).line(&rule);

    // Measured two columns inside the paper, as the 3x lines
    // are: a StarPRNT line can run that much wider.
    let double_columns = columns.saturating_sub(2) / 2;
    let mark = if follow_up { "+ " } else { "" };
    let whole = format!("{mark}{} / {}", announced.0, announced.1);
    ticket.bold(true).double(true);
    if text_width(&whole) <= double_columns {
        ticket.line(&whole);
    } else {
        ticket.line(&format!("{mark}{}", announced.0));
        ticket.line(announced.1);
    }
    ticket.double(false).bold(false);
    ticket.line(&format!(
        "{} {}",
        if follow_up { "追加" } else { "呼出" },
        slip.called_at
    ));
    if follow_up {
        ticket.line(&rule).line("先の用件 / Earlier");
        for (ja, en) in earlier {
            ticket.line(&format!("  {ja} / {en}"));
        }
        ticket.line(&format!("最初の呼出 {}", slip.first_called_at));
    }
    ticket.line(&rule);
    ticket.cut()
}

/// A call job's stored paper: the table's label, the reason
/// codes, the time of the tap and the time of the first call.
type StoredCall = (String, Vec<String>, DateTime<Utc>, DateTime<Utc>);

/// Renders a `staff_call` job from what the job itself stored.
pub async fn render_job(
    pool: &PgPool,
    printers: &crate::services::printer_settings::EffectivePrinters,
    job: &PrintJob,
) -> Result<Vec<u8>, String> {
    let row: Option<StoredCall> = sqlx::query_as(
        "SELECT dt.label, j.call_reasons, j.called_at, COALESCE(c.created_at, j.called_at) \
         FROM print_jobs j \
         JOIN table_sessions ts ON ts.id = j.table_session_id \
         JOIN dining_tables dt ON dt.id = ts.table_id \
         LEFT JOIN staff_calls c ON c.id = j.staff_call_id \
         WHERE j.id = $1 AND j.call_reasons IS NOT NULL AND j.called_at IS NOT NULL",
    )
    .bind(job.id)
    .fetch_optional(pool)
    .await
    .map_err(|e| e.to_string())?;
    let (table_label, codes, called_at, first_called_at) =
        row.ok_or("staff call job without its call")?;
    let (ja, en) = (texts(Locale::Ja), texts(Locale::En));
    let reasons: Vec<(&str, &str)> = codes
        .iter()
        .map(|code| (ja.call_reason_label(code), en.call_reason_label(code)))
        .collect();
    let slip = CallSlip {
        table_label: &table_label,
        reasons: &reasons,
        called_at: &crate::views::jst_text(called_at),
        first_called_at: &crate::views::jst_text(first_called_at),
        reprint: job.reprint_of.is_some(),
    };
    let station = printers.station(&job.target);
    Ok(match station.format {
        crate::config::PrinterFormat::StarPrnt => render_call_slip::<crate::starprnt::StarTicket>(
            &slip,
            crate::escpos::starprnt_columns(station.paper_mm),
        ),
        crate::config::PrinterFormat::EscPos => render_call_slip::<crate::escpos::Ticket>(
            &slip,
            crate::escpos::paper_columns(station.paper_mm),
        ),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::escpos::Ticket;
    use crate::starprnt::StarTicket;

    const ALL: [(&str, &str); 4] = [
        ("お水", "Water"),
        ("カトラリー", "Cutlery"),
        ("質問", "Question"),
        ("その他", "Other"),
    ];

    fn sjis(text: &str) -> Vec<u8> {
        encoding_rs::SHIFT_JIS.encode(text).0.into_owned()
    }

    fn slip<'a>(label: &'a str, reasons: &'a [(&'a str, &'a str)], reprint: bool) -> CallSlip<'a> {
        CallSlip {
            table_label: label,
            reasons,
            called_at: "2026-12-28 19:07",
            first_called_at: "2026-12-28 19:05",
            reprint,
        }
    }

    /// CS-01: the first slip, byte for byte (no drawer kick).
    #[test]
    fn first_slip_bytes_are_pinned() {
        let bytes = render_call_slip::<Ticket>(&slip("Table-7", &ALL[..1], false), 48);
        let rule = format!("{}\n", "-".repeat(48)).into_bytes();
        let mut want = vec![0x1B, 0x40, 0x1C, 0x26];
        want.extend([0x1B, 0x45, 0x01]);
        want.extend(sjis("スタッフ呼び出し / STAFF CALL\n"));
        want.extend([0x1D, 0x21, 0x22]);
        want.extend(b"Table-7\n");
        want.extend([0x1D, 0x21, 0x00, 0x1B, 0x45, 0x00]);
        want.extend(&rule);
        want.extend([0x1B, 0x45, 0x01, 0x1D, 0x21, 0x11]);
        want.extend(sjis("お水 / Water\n"));
        want.extend([0x1D, 0x21, 0x00, 0x1B, 0x45, 0x00]);
        want.extend(sjis("呼出 2026-12-28 19:07\n"));
        want.extend(&rule);
        want.extend([0x0A, 0x0A, 0x0A, 0x1D, 0x56, 0x42, 0x00]);
        assert_eq!(bytes, want);
    }

    /// The text lines of a slip as (scale, text).
    fn lines(bytes: &[u8]) -> Vec<(usize, String)> {
        let (mut out, mut scale, mut text, mut i) = (Vec::new(), 1, Vec::new(), 0);
        while i < bytes.len() {
            let skip = match bytes[i..] {
                [0x1D, 0x21, n, ..] => {
                    scale = usize::from(n & 0x0F) + 1;
                    3
                }
                [0x1B, 0x69, n, _, ..] => {
                    scale = usize::from(n) + 1;
                    4
                }
                // The cut ends the slip.
                [0x1D, 0x56, ..] | [0x1B, 0x64, ..] => break,
                [0x1B, 0x46, ..] | [0x1B, 0x40, ..] | [0x1C, 0x26, ..] => 2,
                [0x1B, 0x45, 0x00 | 0x01, ..] | [0x1B, 0x24, 0x01, ..] | [0x1B, 0x20, 0x00, ..] => {
                    3
                }
                [0x1B, 0x73, 0x00, 0x00, ..] => 4,
                [0x1B, 0x45, ..] => 2,
                [0x0A, ..] => {
                    let line = encoding_rs::SHIFT_JIS.decode(&text).0.into_owned();
                    out.push((scale, line));
                    text.clear();
                    1
                }
                _ => {
                    text.push(bytes[i]);
                    1
                }
            };
            i += skip;
        }
        out
    }

    /// CS-03, CS-11: on both papers and both command sets the
    /// table is the only 3x text, only the announced reason is
    /// 2x, nothing is wider than the paper and nothing is lost.
    #[test]
    fn every_slip_fits_its_paper() {
        use crate::escpos::{paper_columns, starprnt_columns};
        for label in [
            "5",
            "Table-12",
            "Terrace garden seat 14",
            "テラス席ガーデン十二番",
        ] {
            for count in 1..=4 {
                for paper in [80, 58] {
                    let slip = slip(label, &ALL[..count], false);
                    for bytes in [
                        render_call_slip::<Ticket>(&slip, paper_columns(paper)),
                        render_call_slip::<StarTicket>(&slip, starprnt_columns(paper)),
                    ] {
                        let lines = lines(&bytes);
                        for (scale, text) in &lines {
                            assert!(
                                scale * text_width(text) <= paper_columns(paper),
                                "{paper} mm, {scale}x: {text}"
                            );
                        }
                        let at = |wanted: usize| -> String {
                            lines
                                .iter()
                                .filter(|(scale, _)| *scale == wanted)
                                .map(|(_, text)| text.replace(' ', ""))
                                .collect()
                        };
                        assert_eq!(at(3), label.replace(' ', ""));
                        let (ja, en) = ALL[count - 1];
                        assert_eq!(at(2).starts_with('+'), count > 1);
                        assert_eq!(at(2).replace(['+', '/'], ""), format!("{ja}{en}"));
                        for (ja, en) in &ALL[..count - 1] {
                            assert!(at(1).contains(&format!("{ja}/{en}")));
                        }
                        assert_eq!(at(1).contains("最初の呼出2026-12-2819:05"), count > 1);
                    }
                }
            }
        }
    }

    /// CS-07: only a copy is stamped.
    #[test]
    fn a_reprint_is_stamped() {
        for reprint in [false, true] {
            let bytes = render_call_slip::<StarTicket>(&slip("5", &ALL[..1], reprint), 46);
            let stamped = bytes
                .windows(sjis("【再印刷】 REPRINT").len())
                .any(|w| w == sjis("【再印刷】 REPRINT"));
            assert_eq!(stamped, reprint);
        }
    }

    /// Writes sample slips for the workbook's rendered picture
    /// when CALL_SLIP_SAMPLE_DIR is set.
    #[test]
    fn samples_on_request() {
        let Ok(dir) = std::env::var("CALL_SLIP_SAMPLE_DIR") else {
            return;
        };
        for (name, count) in [("first", 1), ("follow_up", 3)] {
            let bytes = render_call_slip::<Ticket>(&slip("Table-7", &ALL[..count], false), 48);
            std::fs::write(format!("{dir}/{name}.bin"), bytes).unwrap();
        }
    }
}
