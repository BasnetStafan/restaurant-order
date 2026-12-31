//! Table QR slips on the shop printer.
//!
//! Table links are hash-only in the database (the raw token
//! is shown once and never stored), so a QR print cannot be
//! rendered from a database row like every other paper. The
//! links of a create, regenerate or regenerate-all are held
//! here, in process memory only, for [`HOLD_SECONDS`]:
//!
//! - under a random print ticket, which the page carries;
//! - and, once printed, under each queued job's id, so the
//!   job renders at serve time (a CloudPRNT re-fetch serves
//!   the same bytes) and a reprint finds its original's link
//!   through `reprint_of`.
//!
//! The `print_jobs` row carries kind `table_qr`, the station
//! and the branch — never the link, the token or the label.
//! When the hold expires (or the app restarts) the link is
//! gone for good: the job fails with a "regenerate" message.

use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use sqlx::PgPool;

use crate::error::AppError;
use crate::models::ordering::PrintJob;

/// How long a link stays printable after its QR was shown.
pub const HOLD_SECONDS: u64 = 15 * 60;

/// The failure text of a job whose link is no longer held
/// (recorded as the job's last error; staff see it on the
/// failed-jobs panel).
pub const NOT_HELD: &str =
    "QR link no longer held: press Print QR on the Tables page to make a new one";

/// One table's held link.
#[derive(Clone)]
struct HeldLink {
    label: String,
    url: String,
}

/// One print ticket: a branch's links from one create,
/// regenerate or regenerate-all.
struct HeldTicket {
    at: Instant,
    branch_id: i64,
    links: Vec<HeldLink>,
}

#[derive(Default)]
struct Hold {
    tickets: HashMap<String, HeldTicket>,
    jobs: HashMap<i64, (Instant, HeldLink)>,
}

fn hold() -> &'static Mutex<Hold> {
    static HOLD: OnceLock<Mutex<Hold>> = OnceLock::new();
    HOLD.get_or_init(|| Mutex::new(Hold::default()))
}

fn ttl() -> Duration {
    Duration::from_secs(HOLD_SECONDS)
}

/// Drops every expired entry.
fn prune(hold: &mut Hold, now: Instant) {
    hold.tickets
        .retain(|_, ticket| now.duration_since(ticket.at) < ttl());
    hold.jobs
        .retain(|_, (at, _)| now.duration_since(*at) < ttl());
}

/// Holds the links of one create / regenerate run and
/// returns the print ticket the page carries. `links` are
/// (label, url) pairs.
pub fn hold_links(branch_id: i64, links: Vec<(String, String)>) -> String {
    let ticket = uuid::Uuid::new_v4().simple().to_string();
    let now = Instant::now();
    let mut hold = hold().lock().unwrap_or_else(|e| e.into_inner());
    prune(&mut hold, now);
    hold.tickets.insert(
        ticket.clone(),
        HeldTicket {
            at: now,
            branch_id,
            links: links
                .into_iter()
                .map(|(label, url)| HeldLink { label, url })
                .collect(),
        },
    );
    ticket
}

/// The live links of a ticket for one branch; None when the
/// ticket is unknown, expired or another branch's.
fn ticket_links(ticket: &str, branch_id: i64) -> Option<Vec<HeldLink>> {
    let mut hold = hold().lock().unwrap_or_else(|e| e.into_inner());
    prune(&mut hold, Instant::now());
    hold.tickets
        .get(ticket)
        .filter(|held| held.branch_id == branch_id)
        .map(|held| held.links.clone())
}

/// Why a QR print was refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QrPrintRefusal {
    /// The ticket is unknown, expired or another branch's.
    NotHeld,
    /// The chosen station has no printer set up.
    NoPrinter,
    /// The station is neither the counter nor the kitchen.
    UnknownStation,
}

/// Queues one `table_qr` job per held link of `ticket` at
/// `station` ("counter" — the receipt printer, the default —
/// or "kitchen"), all or nothing; with `only`, just the
/// ticket's link at that position (one table of an
/// all-tables sheet). Returns the job ids.
pub async fn queue_print(
    pool: &PgPool,
    branch_id: i64,
    ticket: &str,
    station: &str,
    only: Option<usize>,
) -> Result<Result<Vec<i64>, QrPrintRefusal>, AppError> {
    if station != "counter" && station != "kitchen" {
        return Ok(Err(QrPrintRefusal::UnknownStation));
    }
    let Some(mut links) = ticket_links(ticket, branch_id) else {
        return Ok(Err(QrPrintRefusal::NotHeld));
    };
    if let Some(index) = only {
        if index >= links.len() {
            return Ok(Err(QrPrintRefusal::NotHeld));
        }
        links = vec![links.swap_remove(index)];
    }
    let mut tx = pool.begin().await?;
    let mut ids = Vec::with_capacity(links.len());
    for _ in &links {
        match crate::services::print_service::queue_in_tx(
            &mut tx, branch_id, None, None, station, "table_qr",
        )
        .await?
        {
            Some(id) => ids.push(id),
            None => {
                tx.rollback().await?;
                return Ok(Err(QrPrintRefusal::NoPrinter));
            }
        }
    }
    // Held under the job ids BEFORE the commit, so the worker
    // can never claim a job whose link is not yet held. A
    // failed commit leaves only entries that expire unused.
    {
        let now = Instant::now();
        let mut hold = hold().lock().unwrap_or_else(|e| e.into_inner());
        for (id, link) in ids.iter().zip(links) {
            hold.jobs.insert(*id, (now, link));
        }
    }
    tx.commit().await?;
    Ok(Ok(ids))
}

/// The link a printed QR encodes: an app-relative link
/// (`/t/{token}`) gets the configured public base URL in
/// front; an absolute one is kept as is.
pub fn absolute_url(base: &str, link: &str) -> String {
    if link.starts_with('/') {
        format!("{}{link}", base.trim_end_matches('/'))
    } else {
        link.to_string()
    }
}

/// The base URL of the one-time table links (DV-21). A printed
/// QR outlives the request, so an `https://` `public_base_url` is
/// used as configured, whatever address staff are browsing on
/// (TQ-10): behind a tunnel the request itself arrives as plain
/// HTTP. Without one (development) the link carries the address
/// staff are browsing on. There the forwarded
/// scheme is honoured only behind a trusted proxy (the
/// session's own rule for forwarded headers), the Host
/// header is taken as addressed when it is host-shaped,
/// and anything else falls back to the configured
/// `public_base_url` — so the link is always absolute.
pub fn request_base_url(headers: &axum::http::HeaderMap) -> String {
    let config = &crate::config::CONFIG;
    base_url_from(headers, config.trust_proxy_headers, &config.public_base_url)
}

fn base_url_from(
    headers: &axum::http::HeaderMap,
    trust_proxy_headers: bool,
    public_base_url: &str,
) -> String {
    if public_base_url
        .get(..8)
        .is_some_and(|scheme| scheme.eq_ignore_ascii_case("https://"))
    {
        return public_base_url.trim_end_matches('/').to_string();
    }
    let host = headers
        .get("host")
        .and_then(|value| value.to_str().ok())
        .filter(|host| is_host_shaped(host));
    let Some(host) = host else {
        return public_base_url.trim_end_matches('/').to_string();
    };
    let scheme = if trust_proxy_headers {
        headers
            .get("x-forwarded-proto")
            .and_then(|value| value.to_str().ok())
            .filter(|proto| *proto == "http" || *proto == "https")
            .unwrap_or("http")
    } else {
        "http"
    };
    format!("{scheme}://{host}")
}

/// Whether a Host header value is shaped like a host (name
/// or address, optional port): non-empty, and nothing that
/// could break out of the URL's authority component.
fn is_host_shaped(host: &str) -> bool {
    !host.is_empty()
        && host.len() <= 255
        && host
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b':' | b'[' | b']'))
}

/// The held link of a job: its own, or (for a reprint) the
/// one its original's chain leads to.
async fn link_for_job(pool: &PgPool, job_id: i64) -> Result<Option<HeldLink>, AppError> {
    let mut id = job_id;
    // A reprint of a reprint is still a copy of the same
    // paper; the chain is short, and bounded here.
    for _ in 0..8 {
        {
            let mut hold = hold().lock().unwrap_or_else(|e| e.into_inner());
            prune(&mut hold, Instant::now());
            if let Some((_, link)) = hold.jobs.get(&id) {
                return Ok(Some(link.clone()));
            }
        }
        let original: Option<i64> =
            sqlx::query_scalar("SELECT reprint_of FROM print_jobs WHERE id = $1")
                .bind(id)
                .fetch_optional(pool)
                .await?
                .flatten();
        match original {
            Some(original) => id = original,
            None => return Ok(None),
        }
    }
    Ok(None)
}

/// Renders a `table_qr` job from its held link; an expired
/// hold fails the job with [`NOT_HELD`] — nothing else can
/// rebuild the link.
pub async fn render_job(
    pool: &PgPool,
    printers: &crate::services::printer_settings::EffectivePrinters,
    job: &PrintJob,
) -> Result<Vec<u8>, String> {
    let link = link_for_job(pool, job.id)
        .await
        .map_err(|e| e.to_string())?
        .ok_or_else(|| NOT_HELD.to_string())?;
    let shop_name =
        crate::repositories::cms_repository::display_shop_name(pool, job.branch_id).await;
    // The branch joins the slip only in a multi-branch shop,
    // as on the QR sheet (W1, workbook D12).
    let active_branches: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM branches WHERE is_active")
        .fetch_one(pool)
        .await
        .map_err(|e| e.to_string())?;
    let branch_name = if active_branches > 1 {
        crate::repositories::branch_repository::find_branch(pool, job.branch_id)
            .await
            .map_err(|e| e.to_string())?
            .map(|branch| branch.name)
            .unwrap_or_default()
    } else {
        String::new()
    };
    // DV-21: paper must carry the shop's address so a phone
    // camera can open it. Held links are made absolute on
    // the browsed address when they are held; this remains
    // as the net for any app-relative link, via the
    // configured base.
    let url = absolute_url(&crate::config::CONFIG.public_base_url, &link.url);
    let station = printers.station(&job.target);
    let (ja, en) = (
        crate::staff_text::QR_SCAN_LINE_JA,
        crate::staff_text::QR_SCAN_LINE_EN,
    );
    Ok(match station.format {
        crate::config::PrinterFormat::StarPrnt => {
            crate::escpos::render_table_qr::<crate::starprnt::StarTicket>(
                &shop_name,
                &link.label,
                &branch_name,
                &url,
                ja,
                en,
                crate::escpos::starprnt_columns(station.paper_mm),
            )
        }
        crate::config::PrinterFormat::EscPos => {
            crate::escpos::render_table_qr::<crate::escpos::Ticket>(
                &shop_name,
                &link.label,
                &branch_name,
                &url,
                ja,
                en,
                crate::escpos::paper_columns(station.paper_mm),
            )
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tickets_are_branch_bound_and_unknown_tickets_hold_nothing() {
        let ticket = hold_links(7, vec![("A1".to_string(), "https://x/t/abc".to_string())]);
        assert_eq!(ticket.len(), 32);
        assert!(ticket_links(&ticket, 7).is_some_and(|links| links.len() == 1));
        assert!(ticket_links(&ticket, 8).is_none());
        assert!(ticket_links("no-such-ticket", 7).is_none());
    }

    fn contains(haystack: &[u8], needle: &[u8]) -> bool {
        haystack.windows(needle.len()).any(|w| w == needle)
    }

    /// The slip carries the label, the scan lines and the
    /// link inside the native QR store command (ESC/POS
    /// GS ( k / StarPRNT ESC GS y), never as text, and no
    /// drawer kick on either command set.
    #[test]
    fn slip_carries_the_link_only_inside_the_qr_command() {
        let url = "https://shop.example/t/abcdef0123456789";
        let sjis = |t: &str| encoding_rs::SHIFT_JIS.encode(t).0.into_owned();
        let esc = crate::escpos::render_table_qr::<crate::escpos::Ticket>(
            "TIMuRu",
            "A1",
            "",
            url,
            "読み取る",
            "Scan me",
            48,
        );
        let len = url.len() + 3;
        let mut store = vec![
            0x1D,
            0x28,
            0x6B,
            (len % 256) as u8,
            (len / 256) as u8,
            0x31,
            0x50,
            0x30,
        ];
        store.extend_from_slice(url.as_bytes());
        assert!(contains(&esc, &store));
        assert!(contains(
            &esc,
            &[0x1D, 0x28, 0x6B, 0x03, 0x00, 0x31, 0x51, 0x30]
        ));
        assert_eq!(
            esc.windows(url.len())
                .filter(|w| *w == url.as_bytes())
                .count(),
            1
        );
        // Headed like a receipt: the emblem and the name in one
        // picture, never the name as text.
        let head = crate::logo_raster::header_raster(
            "TIMuRu",
            crate::logo_raster::LOGO_WIDTH_DOTS,
            crate::logo_raster::columns_to_dots(48),
        )
        .unwrap();
        assert!(contains(&esc, &head.data));
        assert!(!contains(&esc, b"TIMuRu"));
        assert!(contains(&esc, &sjis("テーブル A1")));
        assert!(contains(&esc, &sjis("読み取る")));
        assert!(contains(&esc, b"Scan me"));
        assert!(!contains(&esc, &[0x1B, 0x70, 0x00, 0x3C, 0x78]));

        let star = crate::escpos::render_table_qr::<crate::starprnt::StarTicket>(
            "TIMuRu",
            "A1",
            "本店",
            url,
            "読み取る",
            "Scan me",
            46,
        );
        let mut store = vec![0x1B, 0x1D, 0x79, 0x44, 0x31, 0x00, url.len() as u8, 0x00];
        store.extend_from_slice(url.as_bytes());
        assert!(contains(&star, &store));
        assert!(contains(&star, &[0x1B, 0x1D, 0x79, 0x50]));
        assert_eq!(
            star.windows(url.len())
                .filter(|w| *w == url.as_bytes())
                .count(),
            1
        );
        assert!(contains(&star, &sjis("本店")));
        assert!(!contains(&star, &[0x1B, 0x07, 0x0C, 0x18, 0x07]));
    }

    #[test]
    fn printed_links_are_absolute() {
        assert_eq!(
            absolute_url("https://shop.example/", "/t/abc"),
            "https://shop.example/t/abc"
        );
        assert_eq!(
            absolute_url("https://shop.example", "/t/abc"),
            "https://shop.example/t/abc"
        );
        assert_eq!(absolute_url("https://a", "https://b/t/x"), "https://b/t/x");
    }

    #[test]
    fn request_base_follows_the_browsed_address() {
        use axum::http::{HeaderMap, HeaderValue};
        let mut headers = HeaderMap::new();
        headers.insert("host", HeaderValue::from_static("shop.example:3200"));
        assert_eq!(
            base_url_from(&headers, false, "http://fallback.example"),
            "http://shop.example:3200"
        );
        headers.insert("x-forwarded-proto", HeaderValue::from_static("https"));
        // Untrusted: a client-written forwarded scheme is ignored.
        assert_eq!(
            base_url_from(&headers, false, "http://fallback.example"),
            "http://shop.example:3200"
        );
        // Trusted (the tunnel / ALB deployment): it is honoured.
        assert_eq!(
            base_url_from(&headers, true, "http://fallback.example"),
            "https://shop.example:3200"
        );
    }

    /// TQ-10: an https public address is what a card carries,
    /// however the request reached the app.
    #[test]
    fn https_public_address_always_wins() {
        use axum::http::{HeaderMap, HeaderValue};
        for host in ["shop.example", "192.168.1.20:3200", "127.0.0.1:3200"] {
            let mut headers = HeaderMap::new();
            headers.insert("host", HeaderValue::from_static(host));
            headers.insert("x-forwarded-proto", HeaderValue::from_static("http"));
            for trusted in [false, true] {
                for base in ["https://shop.example", "https://shop.example/"] {
                    assert_eq!(
                        base_url_from(&headers, trusted, base),
                        "https://shop.example"
                    );
                }
            }
        }
    }

    #[test]
    fn request_base_falls_back_without_a_usable_host() {
        use axum::http::{HeaderMap, HeaderValue};
        let headers = HeaderMap::new();
        assert_eq!(
            base_url_from(&headers, true, "http://fallback.example/"),
            "http://fallback.example"
        );
        let mut headers = HeaderMap::new();
        headers.insert("host", HeaderValue::from_static("not a host/x"));
        assert_eq!(
            base_url_from(&headers, true, "http://fallback.example"),
            "http://fallback.example"
        );
    }

    #[test]
    fn expired_entries_are_pruned() {
        let mut hold = Hold::default();
        let then = Instant::now();
        hold.jobs.insert(
            1,
            (
                then,
                HeldLink {
                    label: "A1".to_string(),
                    url: "https://x/t/abc".to_string(),
                },
            ),
        );
        prune(&mut hold, then + ttl() - Duration::from_secs(1));
        assert!(hold.jobs.contains_key(&1));
        prune(&mut hold, then + ttl());
        assert!(hold.jobs.is_empty());
    }
}
