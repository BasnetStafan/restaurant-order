//! Register cash and day-closing service (AirREGI
//! programme Phases 4-5, design sections 4, 5).
//!
//! One function computes every closing figure:
//! [`daily_summary`]. The cash page's live expected-drawer
//! figure, the X-check, the Z-close and the report pages
//! all read from it, so the formula of section 5.3 exists
//! exactly once:
//!
//! ```text
//! expected = float + cash_sales + cash_in - cash_out - cash_refunds
//! ```
//!
//! Dating rules (section 5.2): payments are bucketed by
//! their own timestamps under the shop's business-day
//! cutoff — counter payments (cash / card_external) by
//! `created_at`, because a counter payment is captured at
//! creation; KOMOJU payments by `updated_at`, because that
//! is when the status flips to captured. Refunds and cash
//! movements are bucketed by the business date stored on
//! the row at entry. Orders are bucketed by placement
//! (`created_at`).

use std::collections::BTreeMap;

use chrono::{NaiveDate, NaiveTime};
use sqlx::PgPool;

use crate::error::AppError;
use crate::models::jst::business_date_of;
use crate::models::ordering::PrintJob;
use crate::models::tax::{TaxRounding, tax_from_inclusive};
use crate::pricing::display_price;
use crate::repositories::{audit_repository, register_repository};
use crate::validation::FieldError;

/// The yen denominations the closing screen counts, in
/// display order.
pub const DENOMINATIONS: [i64; 10] = [10000, 5000, 2000, 1000, 500, 100, 50, 10, 5, 1];

/// One tax-rate row of a day: the post-discount base and
/// its tax, with the day's refunds netted per rate
/// (sections 2.4, 5.3): the refund side's base and tax are
/// computed on the refund amounts grouped by rate, then
/// subtracted.
#[derive(Debug, Clone)]
pub struct RateSales {
    /// Rate in whole percent.
    pub rate_percent: i32,
    /// Post-discount, post-refund taxable base in yen.
    pub base_yen: i64,
    /// Tax contained in the base, in yen.
    pub tax_yen: i64,
    /// The refunded base netted out of this row.
    pub refund_base_yen: i64,
    /// The refunded tax netted out of this row.
    pub refund_tax_yen: i64,
}

/// Every figure of one business date (section 5.3): the
/// drawer formula's terms, the per-method sales, the
/// per-rate tax rows and the order counts.
#[derive(Debug, Clone)]
pub struct DailySummary {
    /// The business date these figures describe.
    pub business_date: NaiveDate,
    /// Latest float of the date; 0 when none was set.
    pub float_yen: i64,
    /// Whether any float row exists for the date (a missing
    /// float is flagged on the closing screen, section 5.3).
    pub float_set: bool,
    /// Captured cash payments of the date.
    pub cash_sales_yen: i64,
    /// Captured card_external payments of the date.
    pub card_sales_yen: i64,
    /// Captured KOMOJU payments of the date.
    pub komoju_sales_yen: i64,
    /// Cash movements in.
    pub cash_in_yen: i64,
    /// Cash movements out.
    pub cash_out_yen: i64,
    /// Refunds of the date against cash payments.
    pub cash_refunds_yen: i64,
    /// Orders-based gross: post-discount order totals,
    /// cancelled and voided orders excluded.
    pub gross_sales_yen: i64,
    /// Refunds of the date, all methods.
    pub refunds_yen: i64,
    /// Gross minus refunds.
    pub net_sales_yen: i64,
    /// The section 5.3 expected drawer amount.
    pub expected_yen: i64,
    /// Per-rate post-discount bases and tax, refunds netted.
    pub tax_rows: Vec<RateSales>,
    /// Live orders of the date (cancelled/voided excluded).
    pub order_count: i64,
    /// Of those, dine-in orders.
    pub dine_in_count: i64,
    /// Of those, takeout orders.
    pub takeout_count: i64,
    /// Of those, counter-entered orders.
    pub counter_count: i64,
}

/// The shop's current business date and the cutoff that
/// produced it.
pub async fn current_business_date(
    pool: &PgPool,
    branch_id: i64,
) -> Result<(NaiveDate, NaiveTime), AppError> {
    let cutoff = register_repository::business_day_start(pool, branch_id).await?;
    Ok((business_date_of(chrono::Utc::now(), cutoff), cutoff))
}

/// Refuses a money write for a date that already has its
/// Z-close (sections 4.2, 5.5).
async fn ensure_not_closed(pool: &PgPool, branch_id: i64, date: NaiveDate) -> Result<(), AppError> {
    if register_repository::exists_close(pool, branch_id, date).await? {
        return Err(AppError::Conflict(
            "That business day is already closed.".to_string(),
        ));
    }
    Ok(())
}

/// Records one register audit row; a failure is logged,
/// never fatal (the audit repository's own contract).
async fn audit(pool: &PgPool, staff_id: i64, action: &str, target_id: Option<i64>, detail: &str) {
    if let Err(e) = audit_repository::record(
        pool,
        Some(staff_id),
        action,
        Some("register"),
        target_id,
        Some(detail),
    )
    .await
    {
        tracing::warn!("audit record failed ({action}): {e}");
    }
}

/// Apportions one order's bill discount across its rate
/// groups, largest remainder first (section 3.4's rule for
/// a fixed-yen discount off the total; a percent discount
/// was already resolved to this same yen figure at entry).
/// Returns (rate, discount share) pairs.
fn apportion_bill_discount(groups: &[(i32, i64)], discount: i64) -> Vec<(i32, i64)> {
    let total: i64 = groups.iter().map(|(_, subtotal)| *subtotal).sum();
    if discount <= 0 || total <= 0 {
        return groups.iter().map(|(rate, _)| (*rate, 0)).collect();
    }
    // (rate, floored share, fractional remainder numerator)
    let mut shares: Vec<(i32, i64, i64)> = groups
        .iter()
        .map(|(rate, subtotal)| {
            let raw = discount.saturating_mul(*subtotal);
            (*rate, raw / total, raw % total)
        })
        .collect();
    let mut residual = discount - shares.iter().map(|(_, share, _)| *share).sum::<i64>();
    // Largest fractional part first; ties to the higher rate.
    let mut order: Vec<usize> = (0..shares.len()).collect();
    order.sort_by(|a, b| {
        shares[*b]
            .2
            .cmp(&shares[*a].2)
            .then_with(|| shares[*b].0.cmp(&shares[*a].0))
    });
    for idx in order {
        if residual <= 0 {
            break;
        }
        // A share may never exceed its group's subtotal.
        let headroom = groups[idx].1 - shares[idx].1;
        let add = residual.min(headroom).clamp(0, 1);
        if add == 1 {
            shares[idx].1 += 1;
            residual -= 1;
        }
    }
    shares
        .into_iter()
        .map(|(rate, share, _)| (rate, share))
        .collect()
}

/// Computes every figure of one business date. The single
/// implementation of the section 5.3 formula.
pub async fn daily_summary(
    pool: &PgPool,
    branch_id: i64,
    date: NaiveDate,
) -> Result<DailySummary, AppError> {
    let float = register_repository::latest_float(pool, branch_id, date).await?;
    let cash_sales = register_repository::captured_sales(pool, branch_id, date, "cash").await?;
    let card_sales =
        register_repository::captured_sales(pool, branch_id, date, "card_external").await?;
    let komoju_sales = register_repository::captured_sales(pool, branch_id, date, "komoju").await?;
    let cash_in = register_repository::sum_movements(pool, branch_id, date, "in").await?;
    let cash_out = register_repository::sum_movements(pool, branch_id, date, "out").await?;
    let cash_refunds =
        register_repository::refunds_total(pool, branch_id, date, Some("cash")).await?;
    let refunds = register_repository::refunds_total(pool, branch_id, date, None).await?;
    let (gross, order_count, dine_in_count, takeout_count, counter_count) =
        register_repository::order_figures(pool, branch_id, date).await?;

    // Per-rate post-discount bases: line subtotals are
    // already net of item discounts; each order's bill
    // discount is apportioned across its own rate groups
    // (section 3.4) before the day's groups are summed.
    let rounding = TaxRounding::configured();
    let mut bases: BTreeMap<i32, i64> = BTreeMap::new();
    let mut per_order: BTreeMap<i64, (i64, Vec<(i32, i64)>)> = BTreeMap::new();
    for (order_id, rate, subtotal, bill_discount) in
        register_repository::order_rate_groups(pool, branch_id, date).await?
    {
        per_order
            .entry(order_id)
            .or_insert_with(|| (bill_discount, Vec::new()))
            .1
            .push((rate, subtotal));
    }
    for (_, (bill_discount, groups)) in per_order {
        for (rate, share) in apportion_bill_discount(&groups, bill_discount) {
            let subtotal = groups
                .iter()
                .find(|(group_rate, _)| *group_rate == rate)
                .map(|(_, subtotal)| *subtotal)
                .unwrap_or(0);
            *bases.entry(rate).or_default() += subtotal - share;
        }
    }
    // Refunds net per rate (section 2.4): the refund tax
    // rows are computed on the refund amounts grouped by
    // rate, then subtracted from the sales side.
    let refund_groups: BTreeMap<i32, i64> =
        register_repository::refund_rate_groups(pool, branch_id, date)
            .await?
            .into_iter()
            .collect();
    let mut rates: Vec<i32> = bases.keys().copied().collect();
    for rate in refund_groups.keys() {
        if !rates.contains(rate) {
            rates.push(*rate);
        }
    }
    rates.sort_unstable();
    let tax_rows = rates
        .into_iter()
        .map(|rate| {
            let base = bases.get(&rate).copied().unwrap_or(0);
            let refund_base = refund_groups.get(&rate).copied().unwrap_or(0);
            let tax = tax_from_inclusive(base, rate, rounding);
            let refund_tax = tax_from_inclusive(refund_base, rate, rounding);
            RateSales {
                rate_percent: rate,
                base_yen: base - refund_base,
                tax_yen: tax - refund_tax,
                refund_base_yen: refund_base,
                refund_tax_yen: refund_tax,
            }
        })
        .collect();

    let float_yen = float.unwrap_or(0);
    Ok(DailySummary {
        business_date: date,
        float_yen,
        float_set: float.is_some(),
        cash_sales_yen: cash_sales,
        card_sales_yen: card_sales,
        komoju_sales_yen: komoju_sales,
        cash_in_yen: cash_in,
        cash_out_yen: cash_out,
        cash_refunds_yen: cash_refunds,
        gross_sales_yen: gross,
        refunds_yen: refunds,
        net_sales_yen: gross - refunds,
        expected_yen: float_yen + cash_sales + cash_in - cash_out - cash_refunds,
        tax_rows,
        order_count,
        dine_in_count,
        takeout_count,
        counter_count,
    })
}

// --- Cash movements (section 4) ---

/// A required, trimmed reason for an in/out movement.
fn required_reason(reason: &str) -> Result<String, AppError> {
    let reason = reason.trim().to_string();
    if reason.is_empty() {
        return Err(AppError::Validation(vec![FieldError::new(
            "reason",
            "A reason is required for cash in/out.",
        )]));
    }
    Ok(reason)
}

/// Sets (or replaces) the opening float of the CURRENT
/// business date. The latest float row wins; every row is
/// kept as the correction history.
pub async fn set_float(
    pool: &PgPool,
    branch_id: i64,
    staff_id: i64,
    amount_yen: i64,
) -> Result<i64, AppError> {
    if amount_yen < 0 {
        return Err(AppError::Validation(vec![FieldError::new(
            "amount_yen",
            "The float cannot be negative.",
        )]));
    }
    let (date, _) = current_business_date(pool, branch_id).await?;
    ensure_not_closed(pool, branch_id, date).await?;
    let id = register_repository::insert_movement(
        pool, branch_id, date, "float", amount_yen, None, staff_id,
    )
    .await?;
    audit(
        pool,
        staff_id,
        "register.float_set",
        Some(id),
        &format!("float {} for {date}", display_price(amount_yen)),
    )
    .await;
    Ok(id)
}

/// Records a cash-in movement on the current business date.
pub async fn cash_in(
    pool: &PgPool,
    branch_id: i64,
    staff_id: i64,
    amount_yen: i64,
    reason: &str,
) -> Result<i64, AppError> {
    cash_movement(
        pool,
        branch_id,
        staff_id,
        "in",
        "register.cash_in",
        amount_yen,
        reason,
    )
    .await
}

/// Records a cash-out movement on the current business date.
pub async fn cash_out(
    pool: &PgPool,
    branch_id: i64,
    staff_id: i64,
    amount_yen: i64,
    reason: &str,
) -> Result<i64, AppError> {
    cash_movement(
        pool,
        branch_id,
        staff_id,
        "out",
        "register.cash_out",
        amount_yen,
        reason,
    )
    .await
}

/// The shared in/out path: positive amount, mandatory
/// reason, current business date only, never a closed date.
async fn cash_movement(
    pool: &PgPool,
    branch_id: i64,
    staff_id: i64,
    kind: &str,
    action: &str,
    amount_yen: i64,
    reason: &str,
) -> Result<i64, AppError> {
    if amount_yen <= 0 {
        return Err(AppError::Validation(vec![FieldError::new(
            "amount_yen",
            "The amount must be more than zero.",
        )]));
    }
    let reason = required_reason(reason)?;
    let (date, _) = current_business_date(pool, branch_id).await?;
    ensure_not_closed(pool, branch_id, date).await?;
    let id = register_repository::insert_movement(
        pool,
        branch_id,
        date,
        kind,
        amount_yen,
        Some(&reason),
        staff_id,
    )
    .await?;
    audit(
        pool,
        staff_id,
        action,
        Some(id),
        &format!("{} — {reason}", display_price(amount_yen)),
    )
    .await;
    Ok(id)
}

/// Queues a bare drawer kick at the counter (a 'drawer'
/// print job: no order, session, refund or closing refs).
pub async fn open_drawer(pool: &PgPool, branch_id: i64, staff_id: i64) -> Result<i64, AppError> {
    let id = register_repository::queue_print_job(pool, branch_id, "drawer", None).await?;
    audit(
        pool,
        staff_id,
        "register.drawer_open",
        Some(id),
        "drawer kick queued",
    )
    .await;
    Ok(id)
}

// --- Check and close (section 5.5) ---

/// The counted amount from denomination counts, when the
/// closing was counted by denomination.
pub fn counted_from_denominations(counts: &[(i64, i64)]) -> i64 {
    counts.iter().map(|(denom, count)| denom * count).sum()
}

/// Builds the denominations JSON the closing row stores
/// from (denomination, count) pairs with a nonzero count.
pub fn denominations_json(counts: &[(i64, i64)]) -> serde_json::Value {
    let mut map = serde_json::Map::new();
    for (denom, count) in counts {
        if *count > 0 {
            map.insert(denom.to_string(), serde_json::Value::from(*count));
        }
    }
    serde_json::Value::Object(map)
}

/// Reads the (denomination, count) pairs back out of a
/// stored closing's denominations JSON, in display order.
pub fn denominations_of(closing: &register_repository::RegisterClosing) -> Vec<(i64, i64)> {
    let Some(value) = &closing.denominations else {
        return Vec::new();
    };
    DENOMINATIONS
        .iter()
        .filter_map(|denom| {
            value
                .get(denom.to_string())
                .and_then(serde_json::Value::as_i64)
                .map(|count| (*denom, count))
        })
        .collect()
}

/// Stores one closing row (check or close) from the day's
/// summary and the counted amount.
#[allow(clippy::too_many_arguments)]
async fn record_closing(
    pool: &PgPool,
    branch_id: i64,
    staff_id: i64,
    date: NaiveDate,
    kind: &str,
    counted_yen: i64,
    denominations: Option<serde_json::Value>,
    note: Option<String>,
) -> Result<register_repository::RegisterClosing, AppError> {
    let summary = daily_summary(pool, branch_id, date).await?;
    let open_sessions = register_repository::count_open_sessions(pool, branch_id).await?;
    let values = register_repository::ClosingValues {
        branch_id,
        business_date: date,
        kind: kind.to_string(),
        float_yen: summary.float_yen,
        cash_sales_yen: summary.cash_sales_yen,
        cash_in_yen: summary.cash_in_yen,
        cash_out_yen: summary.cash_out_yen,
        cash_refunds_yen: summary.cash_refunds_yen,
        card_sales_yen: summary.card_sales_yen,
        komoju_sales_yen: summary.komoju_sales_yen,
        gross_sales_yen: summary.gross_sales_yen,
        refunds_yen: summary.refunds_yen,
        net_sales_yen: summary.net_sales_yen,
        expected_yen: summary.expected_yen,
        counted_yen,
        difference_yen: counted_yen - summary.expected_yen,
        denominations,
        open_sessions: i32::try_from(open_sessions).unwrap_or(i32::MAX),
        note,
        staff_id,
    };
    let id = register_repository::insert_closing(pool, &values).await?;
    audit(
        pool,
        staff_id,
        if kind == "close" {
            "register.close"
        } else {
            "register.check"
        },
        Some(id),
        &format!(
            "{kind} {date}: expected {}, counted {}, difference {}",
            display_price(summary.expected_yen),
            display_price(counted_yen),
            display_price(counted_yen - summary.expected_yen)
        ),
    )
    .await;
    register_repository::find_closing(pool, id)
        .await?
        .ok_or(AppError::NotFound)
}

/// The X-check （点検）: stores a 'check' row. Repeatable;
/// locks nothing. Only the current business date may be
/// checked (past dates are read-only history).
pub async fn record_check(
    pool: &PgPool,
    branch_id: i64,
    staff_id: i64,
    date: NaiveDate,
    counted_yen: i64,
    denominations: Option<serde_json::Value>,
    note: Option<String>,
) -> Result<register_repository::RegisterClosing, AppError> {
    let (current, _) = current_business_date(pool, branch_id).await?;
    if date != current {
        return Err(AppError::Conflict(
            "Only the current business day can be checked or closed.".to_string(),
        ));
    }
    ensure_not_closed(pool, branch_id, date).await?;
    record_closing(
        pool,
        branch_id,
        staff_id,
        date,
        "check",
        counted_yen,
        denominations,
        note,
    )
    .await
}

/// The Z-close （精算）: stores the day's single 'close'
/// row. Closing is ALLOWED with open sessions — the count
/// is recorded on the row as a warning (section 5.5). With
/// `carry_forward`, the counted amount becomes the next
/// business date's float: the one future-dated movement
/// the movement-date guard permits, created only here.
#[allow(clippy::too_many_arguments)]
pub async fn record_close(
    pool: &PgPool,
    branch_id: i64,
    staff_id: i64,
    date: NaiveDate,
    counted_yen: i64,
    denominations: Option<serde_json::Value>,
    note: Option<String>,
    carry_forward: bool,
) -> Result<register_repository::RegisterClosing, AppError> {
    let (current, _) = current_business_date(pool, branch_id).await?;
    if date != current {
        return Err(AppError::Conflict(
            "Only the current business day can be checked or closed.".to_string(),
        ));
    }
    if register_repository::exists_close(pool, branch_id, date).await? {
        return Err(AppError::Conflict(format!(
            "Business day {date} is already closed — a day can be closed only once."
        )));
    }
    let closing = record_closing(
        pool,
        branch_id,
        staff_id,
        date,
        "close",
        counted_yen,
        denominations,
        note,
    )
    .await?;
    if carry_forward {
        let next = date + chrono::TimeDelta::days(1);
        register_repository::insert_movement(
            pool,
            branch_id,
            next,
            "float",
            counted_yen,
            Some(&format!("Carried forward from the {date} closing")),
            staff_id,
        )
        .await?;
    }
    Ok(closing)
}

/// Queues the printed report （精算レシート） for one stored
/// closing: a 'report' print job at the counter carrying
/// the closing reference.
pub async fn queue_report(
    pool: &PgPool,
    branch_id: i64,
    staff_id: i64,
    closing_id: i64,
) -> Result<i64, AppError> {
    // A closing of another branch reads as absent:
    // its report never prints from this branch.
    match register_repository::find_closing(pool, closing_id).await? {
        Some(closing) if closing.branch_id == branch_id => {}
        _ => return Err(AppError::NotFound),
    }
    let id =
        register_repository::queue_print_job(pool, branch_id, "report", Some(closing_id)).await?;
    audit(
        pool,
        staff_id,
        "register.report_print",
        Some(id),
        &format!("closing {closing_id}"),
    )
    .await;
    Ok(id)
}

// --- The closing report ticket (section 5.5) ---

/// One report row: label left, amount right-aligned in the
/// 42-column width (the receipt layout's own rule).
fn report_row(label: &str, amount_yen: i64) -> String {
    let amount = display_price(amount_yen);
    let width = |text: &str| {
        text.chars()
            .map(|c| if c.is_ascii() { 1 } else { 2 })
            .sum::<usize>()
    };
    let pad = 42usize
        .saturating_sub(width(label))
        .saturating_sub(width(&amount));
    format!("{}{}{}", label, " ".repeat(pad.max(1)), amount)
}

/// Renders the closing report ticket (the print worker's
/// "report" dispatch arm): the 精算レシート of the closing
/// row the job references — every formula term, per-method
/// totals, per-rate tax totals, counted / expected /
/// difference, denomination counts and the staff name.
/// The per-rate figures are recomputed from the day's
/// summary (the closing row freezes the totals, not the
/// rate split); the money figures print from the row.
fn render_report<T: crate::escpos::TicketBuilder>(
    shop_name: &str,
    closing: &register_repository::RegisterClosing,
    summary: &DailySummary,
    staff_name: &str,
    time_text: &str,
) -> Vec<u8> {
    let mut ticket = T::new();
    ticket.align(1).line(shop_name);
    ticket
        .bold(true)
        .line(if closing.kind == "close" {
            "精算レシート"
        } else {
            "点検レシート"
        })
        .bold(false)
        .align(0);
    ticket.rule();
    ticket.line(&format!(
        "営業日 {}",
        closing.business_date.format("%Y/%m/%d")
    ));
    ticket.line(&format!("記録日時 {time_text}"));
    ticket.line(&format!("担当 {staff_name}"));
    ticket.rule();
    ticket.line(&report_row("つり銭準備金", closing.float_yen));
    ticket.line(&report_row("現金売上", closing.cash_sales_yen));
    ticket.line(&report_row("入金", closing.cash_in_yen));
    ticket.line(&report_row("出金", -closing.cash_out_yen));
    ticket.line(&report_row("現金返金", -closing.cash_refunds_yen));
    ticket
        .bold(true)
        .line(&report_row("想定レジ内金額", closing.expected_yen))
        .bold(false);
    ticket.line(&report_row("実査金額", closing.counted_yen));
    ticket
        .bold(true)
        .line(&report_row("差額", closing.difference_yen))
        .bold(false);
    ticket.rule();
    ticket.line(&report_row("総売上", closing.gross_sales_yen));
    ticket.line(&report_row("返金", -closing.refunds_yen));
    ticket
        .bold(true)
        .line(&report_row("純売上", closing.net_sales_yen))
        .bold(false);
    ticket.line(&report_row("カード売上", closing.card_sales_yen));
    if closing.komoju_sales_yen != 0 {
        ticket.line(&report_row("オンライン決済売上", closing.komoju_sales_yen));
    }
    ticket.rule();
    for row in &summary.tax_rows {
        ticket.line(&report_row(
            &format!("{}%対象", row.rate_percent),
            row.base_yen,
        ));
        ticket.line(&format!("  (内消費税 {})", display_price(row.tax_yen)));
    }
    let denominations = denominations_of(closing);
    if !denominations.is_empty() {
        ticket.rule();
        ticket.line("金種内訳");
        for (denom, count) in &denominations {
            ticket.line(&format!("  {} × {}", display_price(*denom), count));
        }
    }
    if closing.open_sessions > 0 {
        ticket.rule();
        ticket.line(&format!(
            "注意: 未精算セッション {}件",
            closing.open_sessions
        ));
    }
    if let Some(note) = &closing.note
        && !note.trim().is_empty()
    {
        ticket.rule();
        ticket.line(&format!("備考: {note}"));
    }
    ticket.rule();
    ticket.cut()
}

/// Renders a closing-report print job. Dispatched by the
/// print service for kind 'report', beside
/// `billing_service::render_receipt_job`.
pub async fn render_report_job(
    pool: &PgPool,
    printers: &crate::services::printer_settings::EffectivePrinters,
    job: &PrintJob,
) -> Result<Vec<u8>, AppError> {
    // The PrintJob model predates the closing_id column;
    // the reference is read from the job's own row.
    let closing_id = register_repository::print_job_closing_id(pool, job.id)
        .await?
        .ok_or_else(|| AppError::Conflict("report job without a closing".to_string()))?;
    let closing = register_repository::find_closing(pool, closing_id)
        .await?
        .ok_or(AppError::NotFound)?;
    let summary = daily_summary(pool, closing.branch_id, closing.business_date).await?;
    let staff_name = register_repository::staff_display_name(pool, closing.staff_id)
        .await?
        .unwrap_or_default();
    let shop_name =
        crate::repositories::cms_repository::display_shop_name(pool, closing.branch_id).await;
    // The ticket's clock is the closing's record time, not
    // the render time (the receipts' CR-06 rule).
    let time = crate::views::jst_text(closing.created_at);
    match printers.station(&job.target).format {
        crate::config::PrinterFormat::StarPrnt => Ok(render_report::<crate::starprnt::StarTicket>(
            &shop_name,
            &closing,
            &summary,
            &staff_name,
            &time,
        )),
        crate::config::PrinterFormat::EscPos => Ok(render_report::<crate::escpos::Ticket>(
            &shop_name,
            &closing,
            &summary,
            &staff_name,
            &time,
        )),
    }
}
