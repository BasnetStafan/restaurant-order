//! Register cash and day-closing service (register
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
//! creation; online payments by `updated_at`, because that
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
use crate::print_text;
use crate::repositories::{audit_repository, register_repository, report_repository};
use crate::validation::FieldError;

/// The yen denominations the closing screen counts, in
/// display order.
pub const DENOMINATIONS: [i64; 10] = [10000, 5000, 2000, 1000, 500, 100, 50, 10, 5, 1];

/// One tax-rate row of a day: the post-discount base and
/// its tax, with the day's refunds netted per rate
/// (sections 2.4, 5.3): the refund side's base and tax are
/// computed on the refund amounts grouped by rate, then
/// subtracted.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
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
    /// Captured online payments of the date.
    pub komoju_sales_yen: i64,
    /// Square Terminal sales (phase 5), reported only.
    pub square_sales_yen: i64,
    /// Cash movements in.
    pub cash_in_yen: i64,
    /// Cash movements out.
    pub cash_out_yen: i64,
    /// Refunds of the date against cash payments.
    pub cash_refunds_yen: i64,
    /// Orders-based gross: post-discount order totals,
    /// cancelled and voided orders excluded.
    pub gross_sales_yen: i64,
    /// Returns of the date, all methods (DV-22: voids are
    /// not here; their orders already left gross).
    pub refunds_yen: i64,
    /// Void refunds of the date, all methods, for
    /// information only (never subtracted from net).
    pub voids_yen: i64,
    /// Void refund rows of the date.
    pub void_count: i64,
    /// Gross minus returns.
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

/// The closed-day guard every business-day money write
/// shares (sections 4.2, 5.5; WQ-3; app review H3).
///
/// Run inside the write's own transaction: it takes the
/// branch row `FOR SHARE`, the per-branch register lock
/// that the Z-close takes `FOR NO KEY UPDATE`. A write
/// therefore either commits before a close starts (and is
/// in its figures) or waits for the close and then sees it.
/// Returns the current business date, or `None` when that
/// date is already Z-closed. Callers word the refusal.
pub async fn open_business_day_in_tx(
    conn: &mut sqlx::PgConnection,
    branch_id: i64,
) -> Result<Option<NaiveDate>, AppError> {
    sqlx::query("SELECT 1 FROM branches WHERE id = $1 FOR SHARE")
        .bind(branch_id)
        .execute(&mut *conn)
        .await?;
    let cutoff = register_repository::business_day_start(&mut *conn, branch_id).await?;
    let date = business_date_of(chrono::Utc::now(), cutoff);
    if register_repository::exists_close(&mut *conn, branch_id, date).await? {
        return Ok(None);
    }
    Ok(Some(date))
}

/// [`open_business_day_in_tx`] with the register's own
/// closed-day refusal.
async fn require_open_day_in_tx(
    conn: &mut sqlx::PgConnection,
    branch_id: i64,
) -> Result<NaiveDate, AppError> {
    open_business_day_in_tx(conn, branch_id)
        .await?
        .ok_or_else(|| {
            AppError::Conflict(
                crate::staff_text::current()
                    .msg_that_business_day_is_already_2
                    .to_string(),
            )
        })
}

/// Records one register audit row inside the action's
/// transaction (app review M3): a money action and its
/// audit row commit together or not at all.
async fn audit_in_tx(
    conn: &mut sqlx::PgConnection,
    staff_id: i64,
    action: &str,
    target_id: Option<i64>,
    detail: &str,
) -> Result<(), AppError> {
    audit_repository::record(
        conn,
        Some(staff_id),
        action,
        Some("register"),
        target_id,
        Some(detail),
    )
    .await
}

/// Records one non-money register audit row after the
/// fact; a failure is logged, never fatal.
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

/// LEGACY (pre-DV-1 closings only). Apportions one order's
/// bill discount across its rate groups, largest remainder
/// first (section 3.4's rule for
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

/// Combines per-rate sales (Σ base, Σ tax) with the date's
/// refunds per rate into the closing's tax rows.
fn rate_rows(
    sales: &BTreeMap<i32, (i64, i64)>,
    refunds: &BTreeMap<i32, i64>,
    rounding: TaxRounding,
) -> Vec<RateSales> {
    let mut rates: Vec<i32> = sales.keys().chain(refunds.keys()).copied().collect();
    rates.sort_unstable();
    rates.dedup();
    rates
        .into_iter()
        .map(|rate| {
            let (base, tax) = sales.get(&rate).copied().unwrap_or((0, 0));
            let refund_base = refunds.get(&rate).copied().unwrap_or(0);
            let refund_tax = tax_from_inclusive(refund_base, rate, rounding);
            RateSales {
                rate_percent: rate,
                base_yen: base - refund_base,
                tax_yen: tax - refund_tax,
                refund_base_yen: refund_base,
                refund_tax_yen: refund_tax,
            }
        })
        .collect()
}

/// LEGACY: the per-rate tax rows exactly as closings
/// recorded before DV-1 computed them (each order's own
/// bill discount apportioned across its rate groups, tax
/// extracted once per day and rate). Used only to reprint
/// such a closing, whose row carries no stored tax rows, so
/// a Z-closed date prints as it was closed (WQ-3, SA-1-10).
async fn legacy_tax_rows(
    pool: &PgPool,
    branch_id: i64,
    date: NaiveDate,
) -> Result<Vec<RateSales>, AppError> {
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
    // Pre-DV-1, tax was extracted once from each rate's day
    // base; the pair map below reproduces that.
    let sales: BTreeMap<i32, (i64, i64)> = bases
        .into_iter()
        .map(|(rate, base)| (rate, (base, tax_from_inclusive(base, rate, rounding))))
        .collect();
    let refunds: BTreeMap<i32, i64> =
        register_repository::refund_rate_groups(pool, branch_id, date)
            .await?
            .into_iter()
            .collect();
    Ok(rate_rows(&sales, &refunds, rounding))
}

/// The tax rows a closing certified: its stored rows, or,
/// for a closing recorded before they were stored, the
/// calculation it was closed under.
pub async fn closing_tax_rows(
    pool: &PgPool,
    closing: &register_repository::RegisterClosing,
) -> Result<Vec<RateSales>, AppError> {
    if let Some(rows) = &closing.tax_rows
        && let Ok(rows) = serde_json::from_value::<Vec<RateSales>>(rows.clone())
    {
        return Ok(rows);
    }
    legacy_tax_rows(pool, closing.branch_id, closing.business_date).await
}

/// Computes every figure of one business date. The single
/// implementation of the section 5.3 formula.
pub async fn daily_summary(
    pool: &PgPool,
    branch_id: i64,
    date: NaiveDate,
) -> Result<DailySummary, AppError> {
    let mut conn = pool.acquire().await?;
    daily_summary_on(&mut conn, branch_id, date).await
}

/// [`daily_summary`] on one connection, so the Z-close can
/// compute the figures it certifies inside its own
/// transaction (app review H3, M1).
pub async fn daily_summary_on(
    conn: &mut sqlx::PgConnection,
    branch_id: i64,
    date: NaiveDate,
) -> Result<DailySummary, AppError> {
    let float = register_repository::latest_float(&mut *conn, branch_id, date).await?;
    let cash_sales =
        register_repository::captured_sales(&mut *conn, branch_id, date, "cash").await?;
    let card_sales =
        register_repository::captured_sales(&mut *conn, branch_id, date, "card_external").await?;
    let komoju_sales =
        register_repository::captured_sales(&mut *conn, branch_id, date, "komoju").await?;
    let square_sales =
        register_repository::captured_sales(&mut *conn, branch_id, date, "square").await?;
    let cash_in = register_repository::sum_movements(&mut *conn, branch_id, date, "in").await?;
    let cash_out = register_repository::sum_movements(&mut *conn, branch_id, date, "out").await?;
    let cash_refunds =
        register_repository::refunds_total(&mut *conn, branch_id, date, Some("cash"), None).await?;
    // DV-22 (owner decision 2026-12-06): a void is a
    // cancellation. Its orders already leave gross, so only
    // returns come off net sales; the drawer term above still
    // counts every cash refund, void or return.
    let refunds =
        register_repository::refunds_total(&mut *conn, branch_id, date, None, Some("return"))
            .await?;
    let void_totals = report_repository::day_refund_totals(&mut *conn, branch_id, date).await?;
    let (_, order_count, dine_in_count, takeout_count, counter_count) =
        register_repository::order_figures(&mut *conn, branch_id, date).await?;

    // DV-1 (workbook §6.3): the day's bills per rate, each
    // base net of its saved discount shares, each bill's tax
    // extracted on its own and summed (the receipts' tax).
    // Refunds net per rate (section 2.4): their tax rows are
    // computed on the refund amounts grouped by rate.
    let rounding = TaxRounding::configured();
    let bills = report_repository::bill_rate_bases(&mut *conn, branch_id, date).await?;
    let gross: i64 = bills.iter().map(|(_, _, base)| base).sum();
    let sales_by_rate = report_repository::sum_bill_taxes(&bills, rounding);
    let refund_groups = report_repository::refund_rate_amounts(&mut *conn, branch_id, date).await?;
    let tax_rows = rate_rows(&sales_by_rate, &refund_groups, rounding);
    let float_yen = float.unwrap_or(0);
    Ok(DailySummary {
        business_date: date,
        float_yen,
        float_set: float.is_some(),
        cash_sales_yen: cash_sales,
        card_sales_yen: card_sales,
        komoju_sales_yen: komoju_sales,
        square_sales_yen: square_sales,
        cash_in_yen: cash_in,
        cash_out_yen: cash_out,
        cash_refunds_yen: cash_refunds,
        gross_sales_yen: gross,
        refunds_yen: refunds,
        voids_yen: void_totals.voids_yen,
        void_count: void_totals.void_count,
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
            crate::staff_text::current().msg_a_reason_is_required_for,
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
            crate::staff_text::current().msg_the_float_cannot_be_negative,
        )]));
    }
    let mut tx = pool.begin().await?;
    let date = require_open_day_in_tx(&mut tx, branch_id).await?;
    let id = register_repository::insert_movement(
        &mut *tx, branch_id, date, "float", amount_yen, None, staff_id,
    )
    .await?;
    audit_in_tx(
        &mut tx,
        staff_id,
        "register.float_set",
        Some(id),
        &format!("float {} for {date}", display_price(amount_yen)),
    )
    .await?;
    tx.commit().await?;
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
            crate::staff_text::current().msg_the_amount_must_be_more,
        )]));
    }
    let reason = required_reason(reason)?;
    let mut tx = pool.begin().await?;
    let date = require_open_day_in_tx(&mut tx, branch_id).await?;
    let id = register_repository::insert_movement(
        &mut *tx,
        branch_id,
        date,
        kind,
        amount_yen,
        Some(&reason),
        staff_id,
    )
    .await?;
    audit_in_tx(
        &mut tx,
        staff_id,
        action,
        Some(id),
        &format!("{} — {reason}", display_price(amount_yen)),
    )
    .await?;
    tx.commit().await?;
    Ok(id)
}

/// Refuses a counter print request when the branch has no
/// counter printer set up (print cluster D): the request
/// says so instead of queueing a job no printer will take.
async fn counter_printer_ready(pool: &PgPool, branch_id: i64) -> Result<(), AppError> {
    let mut conn = pool.acquire().await?;
    if crate::services::print_service::station_configured_in(&mut conn, branch_id, "counter").await
    {
        Ok(())
    } else {
        Err(AppError::Conflict(
            crate::staff_text::current()
                .msg_counter_printer_not_set_up
                .to_string(),
        ))
    }
}

/// Queues a bare drawer kick at the counter (a 'drawer'
/// print job: no order, session, refund or closing refs).
pub async fn open_drawer(pool: &PgPool, branch_id: i64, staff_id: i64) -> Result<i64, AppError> {
    counter_printer_ready(pool, branch_id).await?;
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
/// summary and the counted amount, with its audit row, on
/// the caller's transaction (app review H3, M3): the figures
/// certified are the ones that transaction sees.
#[allow(clippy::too_many_arguments)]
async fn record_closing_in_tx(
    conn: &mut sqlx::PgConnection,
    branch_id: i64,
    staff_id: i64,
    date: NaiveDate,
    kind: &str,
    counted_yen: i64,
    denominations: Option<serde_json::Value>,
    note: Option<String>,
) -> Result<i64, AppError> {
    let summary = daily_summary_on(&mut *conn, branch_id, date).await?;
    let open_sessions = register_repository::count_open_sessions(&mut *conn, branch_id).await?;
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
        square_sales_yen: summary.square_sales_yen,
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
        tax_rows: serde_json::to_value(&summary.tax_rows).unwrap_or(serde_json::Value::Null),
    };
    let id = register_repository::insert_closing(&mut *conn, &values).await?;
    audit_in_tx(
        conn,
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
    .await?;
    Ok(id)
}

/// Refuses any date but the current business date (past
/// dates are read-only history).
fn require_current(date: NaiveDate, current: NaiveDate) -> Result<(), AppError> {
    if date != current {
        return Err(AppError::Conflict(
            crate::staff_text::current()
                .msg_only_the_current_business_day
                .to_string(),
        ));
    }
    Ok(())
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
    let mut tx = pool.begin().await?;
    let current = require_open_day_in_tx(&mut tx, branch_id).await?;
    require_current(date, current)?;
    let id = record_closing_in_tx(
        &mut tx,
        branch_id,
        staff_id,
        date,
        "check",
        counted_yen,
        denominations,
        note,
    )
    .await?;
    tx.commit().await?;
    register_repository::find_closing(pool, id)
        .await?
        .ok_or(AppError::NotFound)
}

/// One open bill on the closing page (DV-6).
#[derive(Debug, Clone)]
pub struct OpenBill {
    /// The table session.
    pub session_id: i64,
    /// The table's label.
    pub table_label: String,
    /// When the session opened.
    pub opened_at: chrono::DateTime<chrono::Utc>,
    /// The bill total (post-discount).
    pub total_yen: i64,
    /// What is still owed.
    pub remaining_yen: i64,
}

/// The branch's open bills with their totals and balances
/// (DV-6): live sessions that hold at least one live order.
pub async fn open_bills(pool: &PgPool, branch_id: i64) -> Result<Vec<OpenBill>, AppError> {
    let mut bills = Vec::new();
    for row in register_repository::list_open_bills(pool, branch_id).await? {
        let bill = crate::services::billing_service::compute_bill(pool, row.session_id).await?;
        bills.push(OpenBill {
            session_id: row.session_id,
            table_label: row.table_label,
            opened_at: row.opened_at,
            total_yen: bill.total,
            remaining_yen: bill.remaining,
        });
    }
    Ok(bills)
}

/// What a Z-close request came to (DV-6).
#[derive(Debug)]
pub enum CloseOutcome {
    /// The day is closed.
    Closed(Box<register_repository::RegisterClosing>),
    /// Refused: open bills exist and the confirmation box
    /// was not ticked. Nothing was stored.
    NeedsConfirmation,
}

/// The Z-close （精算）: stores the day's single 'close'
/// row. Closing is allowed with open sessions, but while
/// any open bill exists the staff member must tick "I have
/// checked the open bills" (DV-6); the live session count
/// is recorded on the row (section 5.5). With
/// `carry_forward`, the counted amount becomes the next
/// business date's float: the one future-dated movement
/// the movement-date guard permits, created only here. A
/// close without a count has no amount to carry, so the two
/// together are refused (W4-46); a drawer counted at ¥0
/// carries its ¥0.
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
    open_bills_confirmed: bool,
    uncounted_reason: Option<&str>,
) -> Result<CloseOutcome, AppError> {
    let already_closed = || {
        AppError::Conflict(crate::staff_text::current().fill1(
            crate::staff_text::current().msg_business_day_is_already_closed,
            date,
        ))
    };
    if carry_forward && uncounted_reason.is_some() {
        return Err(AppError::Conflict(
            crate::staff_text::current()
                .closing_carry_needs_count
                .to_string(),
        ));
    }
    // App review H3: the close is one transaction under the
    // per-branch register lock. Every business-day money
    // write takes the same row FOR SHARE, so none can commit
    // between the figures below and the closing row, and the
    // carry-forward float lands with the close or not at all.
    let mut tx = pool.begin().await?;
    sqlx::query("SELECT 1 FROM branches WHERE id = $1 FOR NO KEY UPDATE")
        .bind(branch_id)
        .execute(&mut *tx)
        .await?;
    let cutoff = register_repository::business_day_start(&mut *tx, branch_id).await?;
    require_current(date, business_date_of(chrono::Utc::now(), cutoff))?;
    if register_repository::exists_close(&mut *tx, branch_id, date).await? {
        return Err(already_closed());
    }
    // Phase 5 (CR-6, MONEY-7): Square money still moving
    // keeps the day open: a pending checkout could capture
    // into the certified day, and a SENDING refund could
    // still be refused.
    let pending =
        crate::repositories::payment_repository::pending_square_ids_in_branch(&mut tx, branch_id)
            .await?;
    if let Some(first) = pending.first() {
        return Err(AppError::Conflict(crate::staff_text::current().fill1(
            crate::staff_text::current().msg_close_square_pending,
            first,
        )));
    }
    if crate::repositories::refund_repository::has_sending_square_refund(&mut tx, branch_id).await?
    {
        return Err(AppError::Conflict(
            crate::staff_text::current()
                .msg_close_square_refund_sending
                .to_string(),
        ));
    }
    // MONEY-5 (OD-3): a part-paid bill keeps the day open, so
    // every closed day's sales and payments reconcile.
    if let Some(table) = register_repository::first_part_paid_table(&mut tx, branch_id).await? {
        return Err(AppError::Conflict(
            crate::staff_text::current()
                .fill1(crate::staff_text::current().msg_close_part_paid, &table),
        ));
    }
    if !open_bills_confirmed
        && !register_repository::list_open_bills(&mut *tx, branch_id)
            .await?
            .is_empty()
    {
        return Ok(CloseOutcome::NeedsConfirmation);
    }
    let id = match record_closing_in_tx(
        &mut tx,
        branch_id,
        staff_id,
        date,
        "close",
        counted_yen,
        denominations,
        note,
    )
    .await
    {
        // The unique close index is the last word on a race
        // the lock did not see (another instance's close).
        Err(AppError::Db(sqlx::Error::Database(e)))
            if e.constraint() == Some("uq_register_closings_close") =>
        {
            return Err(already_closed());
        }
        other => other?,
    };
    if carry_forward {
        // Stored without text: the cash page words a
        // carry-forward from the catalogue (app review M7).
        let next = date + chrono::TimeDelta::days(1);
        register_repository::insert_movement(
            &mut *tx,
            branch_id,
            next,
            "float",
            counted_yen,
            None,
            staff_id,
        )
        .await?;
    }
    if let Some(reason) = uncounted_reason {
        // UQ4-3: a Z without a count records why, with the
        // close (app review M3).
        audit_repository::record(
            &mut *tx,
            Some(staff_id),
            "register.close_uncounted",
            Some("register_closing"),
            Some(id),
            Some(&format!(
                "closing {id} on {date} closed without a count: {reason}"
            )),
        )
        .await?;
    }
    // The closing report is queued with the close (spec
    // section 4, day close). Only the paper is left to the
    // printer: with no counter printer set up nothing is
    // queued, and the day is closed either way.
    if let Some(job_id) = crate::services::print_service::queue_in_tx(
        &mut tx, branch_id, None, None, "counter", "report",
    )
    .await?
    {
        sqlx::query("UPDATE print_jobs SET closing_id = $2 WHERE id = $1")
            .bind(job_id)
            .bind(id)
            .execute(&mut *tx)
            .await?;
    }
    tx.commit().await?;
    let closing = register_repository::find_closing(pool, id)
        .await?
        .ok_or(AppError::NotFound)?;
    Ok(CloseOutcome::Closed(Box::new(closing)))
}

/// Queues the printed report （精算レシート） for one stored
/// closing: a 'report' print job at the counter carrying
/// the closing reference. A closing whose report was queued
/// before gets a copy, marked as a reprint like every other
/// paper's.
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
    counter_printer_ready(pool, branch_id).await?;
    let first: Option<i64> = sqlx::query_scalar(
        "SELECT id FROM print_jobs WHERE closing_id = $1 AND kind = 'report' ORDER BY id LIMIT 1",
    )
    .bind(closing_id)
    .fetch_optional(pool)
    .await?;
    let id = match first {
        Some(job_id) => crate::services::print_service::queue_reprint(pool, job_id).await?,
        None => {
            register_repository::queue_print_job(pool, branch_id, "report", Some(closing_id))
                .await?
        }
    };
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
    tax_rows: &[RateSales],
    voids_yen: Option<i64>,
    staff_name: &str,
    time_text: &str,
    reprint: bool,
) -> Vec<u8> {
    let mut ticket = T::new();
    ticket.align(1).line(shop_name);
    ticket.bold(true).line(if closing.kind == "close" {
        print_text::REPORT_CLOSE_TITLE
    } else {
        print_text::REPORT_CHECK_TITLE
    });
    if reprint {
        ticket.line(crate::escpos::REPRINT_STAMP);
    }
    ticket.bold(false).align(0);
    ticket.rule();
    ticket.line(&print_text::fill(
        print_text::REPORT_BUSINESS_DATE,
        closing.business_date.format("%Y/%m/%d"),
    ));
    ticket.line(&print_text::fill(print_text::REPORT_RECORDED_AT, time_text));
    ticket.line(&print_text::fill(print_text::REPORT_STAFF, staff_name));
    ticket.rule();
    ticket.line(&report_row(print_text::REPORT_FLOAT, closing.float_yen));
    ticket.line(&report_row(
        print_text::REPORT_CASH_SALES,
        closing.cash_sales_yen,
    ));
    ticket.line(&report_row(print_text::REPORT_CASH_IN, closing.cash_in_yen));
    ticket.line(&report_row(
        print_text::REPORT_CASH_OUT,
        -closing.cash_out_yen,
    ));
    ticket.line(&report_row(
        print_text::REPORT_CASH_REFUNDS,
        -closing.cash_refunds_yen,
    ));
    ticket
        .bold(true)
        .line(&report_row(
            print_text::REPORT_EXPECTED,
            closing.expected_yen,
        ))
        .bold(false);
    ticket.line(&report_row(print_text::REPORT_COUNTED, closing.counted_yen));
    ticket
        .bold(true)
        .line(&report_row(
            print_text::REPORT_DIFFERENCE,
            closing.difference_yen,
        ))
        .bold(false);
    ticket.rule();
    ticket.line(&report_row(
        print_text::REPORT_GROSS,
        closing.gross_sales_yen,
    ));
    ticket.line(&report_row(
        print_text::REPORT_REFUNDS,
        -closing.refunds_yen,
    ));
    ticket
        .bold(true)
        .line(&report_row(print_text::REPORT_NET, closing.net_sales_yen))
        .bold(false);
    // DV-22: voids print for reference; net sales do not
    // subtract them (their orders already left sales).
    if let Some(voids) = voids_yen {
        ticket.line(&report_row(print_text::REPORT_VOIDS, voids));
    }
    ticket.line(&report_row(
        print_text::REPORT_CARD_SALES,
        closing.card_sales_yen,
    ));
    if closing.komoju_sales_yen != 0 {
        ticket.line(&report_row(
            print_text::REPORT_ONLINE_SALES,
            closing.komoju_sales_yen,
        ));
    }
    if closing.square_sales_yen != 0 {
        ticket.line(&report_row(
            print_text::REPORT_SQUARE_SALES,
            closing.square_sales_yen,
        ));
    }
    ticket.rule();
    for row in tax_rows {
        ticket.line(&report_row(
            &print_text::fill(print_text::REPORT_RATE_BASE, row.rate_percent),
            row.base_yen,
        ));
        ticket.line(&print_text::fill(
            print_text::REPORT_RATE_TAX,
            display_price(row.tax_yen),
        ));
    }
    let denominations = denominations_of(closing);
    if !denominations.is_empty() {
        ticket.rule();
        ticket.line(print_text::REPORT_DENOMINATIONS);
        for (denom, count) in &denominations {
            ticket.line(&format!("  {} × {}", display_price(*denom), count));
        }
    }
    if closing.open_sessions > 0 {
        ticket.rule();
        ticket.line(&print_text::fill(
            print_text::REPORT_OPEN_SESSIONS,
            closing.open_sessions,
        ));
    }
    if let Some(note) = &closing.note
        && !note.trim().is_empty()
    {
        ticket.rule();
        ticket.line(&print_text::fill(print_text::REPORT_NOTE, note));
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
    let tax_rows = closing_tax_rows(pool, &closing).await?;
    // DV-22: the void line prints when the date has voids and
    // the closing was recorded under the returns-only rule (a
    // closing from before it froze refunds with voids inside).
    let refund_totals =
        report_repository::day_refund_totals(pool, closing.branch_id, closing.business_date)
            .await?;
    let voids_yen = (refund_totals.voids_yen > 0
        && closing.refunds_yen == refund_totals.refunds_yen)
        .then_some(refund_totals.voids_yen);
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
            &tax_rows,
            voids_yen,
            &staff_name,
            &time,
            job.reprint_of.is_some(),
        )),
        crate::config::PrinterFormat::EscPos => Ok(render_report::<crate::escpos::Ticket>(
            &shop_name,
            &closing,
            &tax_rows,
            voids_yen,
            &staff_name,
            &time,
            job.reprint_of.is_some(),
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn closing() -> register_repository::RegisterClosing {
        register_repository::RegisterClosing {
            id: 1,
            business_date: NaiveDate::from_ymd_opt(2026, 12, 6).unwrap(),
            branch_id: 1,
            kind: "close".to_string(),
            float_yen: 20_000,
            cash_sales_yen: 4_090,
            cash_in_yen: 1_000,
            cash_out_yen: 300,
            cash_refunds_yen: 1_090,
            card_sales_yen: 2_021,
            komoju_sales_yen: 0,
            square_sales_yen: 0,
            gross_sales_yen: 5_421,
            refunds_yen: 400,
            net_sales_yen: 5_021,
            expected_yen: 23_700,
            counted_yen: 23_700,
            difference_yen: 0,
            denominations: None,
            open_sessions: 0,
            note: None,
            staff_id: 1,
            tax_rows: None,
            staff_name: None,
            created_at: chrono::Utc::now(),
        }
    }

    fn contains(haystack: &[u8], needle: &[u8]) -> bool {
        haystack.windows(needle.len()).any(|w| w == needle)
    }

    /// DV-22: the void line prints for reference when given,
    /// and is absent otherwise; net sales print as frozen.
    #[test]
    fn closing_slip_void_line() {
        let label = crate::escpos::encode_ticket_text(print_text::REPORT_VOIDS);
        let with = render_report::<crate::escpos::Ticket>(
            "Shop",
            &closing(),
            &[],
            Some(690),
            "Staff",
            "2026/12/06 22:00",
            false,
        );
        let without = render_report::<crate::escpos::Ticket>(
            "Shop",
            &closing(),
            &[],
            None,
            "Staff",
            "2026/12/06 22:00",
            false,
        );
        assert!(contains(&with, &label));
        assert!(!contains(&without, &label));
        assert!(contains(
            &with,
            &crate::escpos::encode_ticket_text(&display_price(690))
        ));
    }

    /// SQS-14 (phase 5): Square sales print as their own
    /// row on the closing slip when the day has them.
    #[test]
    fn closing_slip_square_row() {
        let label = crate::escpos::encode_ticket_text(print_text::REPORT_SQUARE_SALES);
        let mut with_square = closing();
        with_square.square_sales_yen = 800;
        let printed = |c: &register_repository::RegisterClosing| {
            render_report::<crate::escpos::Ticket>(
                "Shop",
                c,
                &[],
                None,
                "Staff",
                "2026/12/06 22:00",
                false,
            )
        };
        assert!(contains(&printed(&with_square), &label));
        assert!(!contains(&printed(&closing()), &label));
        assert_eq!(print_text::REPORT_SQUARE_SALES, "カード(Square)売上");
    }
}
