//! Register cash movements and closings persistence
//! (register programme Phases 4-5, design sections 4.2,
//! 5.2, 5.3, 5.5). The only layer that writes register SQL.
//!
//! Business-date agreement: every query that filters a
//! timestamp by business date builds its predicate from
//! `models::jst::business_day_sql` (an index-friendly
//! instant range under the branch's `business_day_start`),
//! the SQL twin of the Rust `business_date_of` helper.
//! Refunds and cash movements carry their business date as
//! a stored column (set at entry), so they filter on the
//! column directly.

use chrono::{DateTime, NaiveDate, NaiveTime, Utc};
use sqlx::{FromRow, PgPool};

use crate::error::AppError;

/// One cash movement row (float / in / out), with the
/// acting staff member's name joined in for the lists.
#[derive(Debug, Clone, FromRow)]
pub struct CashMovement {
    /// Surrogate ID.
    pub id: i64,
    /// The business date the movement belongs to.
    pub business_date: NaiveDate,
    /// 'float', 'in' or 'out'.
    /// The branch this row belongs to (W1).
    pub branch_id: i64,
    pub kind: String,
    /// Amount in yen (for float: the amount the drawer is
    /// set to; for in/out: the amount moved).
    pub amount_yen: i64,
    /// The stated reason (mandatory for in/out, enforced
    /// in the service).
    pub reason: Option<String>,
    /// The acting staff member.
    pub staff_id: i64,
    /// The acting staff member's display name.
    pub staff_name: Option<String>,
    /// When the movement was recorded.
    pub created_at: DateTime<Utc>,
}

/// One register closing row: a check (X) or a close (Z)
/// with every formula term frozen on it (section 5.5).
#[derive(Debug, Clone, FromRow)]
pub struct RegisterClosing {
    /// Surrogate ID.
    pub id: i64,
    /// The business date certified.
    pub business_date: NaiveDate,
    /// The branch this row belongs to (W1).
    pub branch_id: i64,
    /// 'check' or 'close'.
    pub kind: String,
    /// Opening float term.
    pub float_yen: i64,
    /// Cash sales term.
    pub cash_sales_yen: i64,
    /// Cash-in term.
    pub cash_in_yen: i64,
    /// Cash-out term.
    pub cash_out_yen: i64,
    /// Cash refunds term.
    pub cash_refunds_yen: i64,
    /// Card (external terminal) sales, reported only.
    pub card_sales_yen: i64,
    /// Online payment sales, reported only.
    pub komoju_sales_yen: i64,
    /// Square Terminal sales, reported only (phase 5).
    pub square_sales_yen: i64,
    /// Gross sales, all methods, post-discount, pre-refund.
    pub gross_sales_yen: i64,
    /// Refunds, all methods. Returns only on closings
    /// recorded after DV-22 (voids are not subtracted from
    /// net); voids included on closings recorded before.
    pub refunds_yen: i64,
    /// Gross minus refunds (as frozen above).
    pub net_sales_yen: i64,
    /// The expected drawer amount (the section 5.3 formula).
    pub expected_yen: i64,
    /// What staff actually counted.
    pub counted_yen: i64,
    /// Counted minus expected.
    pub difference_yen: i64,
    /// Denomination counts as counted, when counted by
    /// denomination: `{ "10000": 3, ... }`.
    pub denominations: Option<serde_json::Value>,
    /// Table sessions still open at closing time.
    pub open_sessions: i32,
    /// Optional staff note.
    pub note: Option<String>,
    /// The staff member who recorded it.
    pub staff_id: i64,
    /// The per-rate tax rows certified (DV-1). None on
    /// closings recorded before they were stored.
    pub tax_rows: Option<serde_json::Value>,
    /// The staff member's display name.
    pub staff_name: Option<String>,
    /// When it was recorded.
    pub created_at: DateTime<Utc>,
}

const MOVEMENT_COLUMNS: &str = "m.id, m.branch_id, m.business_date, m.kind, m.amount_yen, m.reason, \
    m.staff_id, s.display_name AS staff_name, m.created_at";
const CLOSING_COLUMNS: &str = "c.id, c.branch_id, c.business_date, c.kind, c.float_yen, \
    c.cash_sales_yen, c.cash_in_yen, c.cash_out_yen, c.cash_refunds_yen, \
    c.card_sales_yen, c.komoju_sales_yen, c.square_sales_yen, c.gross_sales_yen, c.refunds_yen, \
    c.net_sales_yen, c.expected_yen, c.counted_yen, c.difference_yen, \
    c.denominations, c.open_sessions, c.note, c.staff_id, c.tax_rows, \
    s.display_name AS staff_name, c.created_at";

// --- Shop profile cutoff (section 5.2) ---

/// The shop's business-day cutoff; midnight when the
/// profile row is absent (the migration's default).
pub async fn business_day_start(
    db: impl sqlx::PgExecutor<'_>,
    branch_id: i64,
) -> Result<NaiveTime, AppError> {
    let cutoff: Option<NaiveTime> =
        sqlx::query_scalar("SELECT business_day_start FROM shop_profile WHERE branch_id = $1")
            .bind(branch_id)
            .fetch_optional(db)
            .await?;
    Ok(cutoff.unwrap_or_default())
}

/// Saves the shop's business-day cutoff (the shop settings
/// page's save path for this one column; the rest of the
/// profile keeps its own repository).
pub async fn set_business_day_start(
    pool: &PgPool,
    branch_id: i64,
    cutoff: NaiveTime,
) -> Result<(), AppError> {
    sqlx::query("UPDATE shop_profile SET business_day_start = $1 WHERE branch_id = $2")
        .bind(cutoff)
        .bind(branch_id)
        .execute(pool)
        .await?;
    Ok(())
}

// --- Cash movements (section 4.2) ---

/// Appends one cash movement; returns its new ID.
pub async fn insert_movement(
    db: impl sqlx::PgExecutor<'_>,
    branch_id: i64,
    business_date: NaiveDate,
    kind: &str,
    amount_yen: i64,
    reason: Option<&str>,
    staff_id: i64,
) -> Result<i64, AppError> {
    let id: i64 = sqlx::query_scalar(
        "INSERT INTO cash_movements (branch_id, business_date, kind, amount_yen, reason, \
         staff_id) VALUES ($6, $1, $2, $3, $4, $5) RETURNING id",
    )
    .bind(business_date)
    .bind(kind)
    .bind(amount_yen)
    .bind(reason)
    .bind(staff_id)
    .bind(branch_id)
    .fetch_one(db)
    .await?;
    Ok(id)
}

/// The effective float of a date: its LATEST float row
/// (a new float replaces the figure; every row is kept).
pub async fn latest_float(
    db: impl sqlx::PgExecutor<'_>,
    branch_id: i64,
    date: NaiveDate,
) -> Result<Option<i64>, AppError> {
    let amount: Option<i64> = sqlx::query_scalar(
        "SELECT amount_yen FROM cash_movements \
         WHERE branch_id = $2 AND business_date = $1 AND kind = 'float' \
         ORDER BY id DESC LIMIT 1",
    )
    .bind(date)
    .bind(branch_id)
    .fetch_optional(db)
    .await?;
    Ok(amount)
}

/// The summed amount of one movement kind on one date.
pub async fn sum_movements(
    db: impl sqlx::PgExecutor<'_>,
    branch_id: i64,
    date: NaiveDate,
    kind: &str,
) -> Result<i64, AppError> {
    let total: i64 = sqlx::query_scalar(
        "SELECT COALESCE(SUM(amount_yen), 0)::bigint FROM cash_movements \
         WHERE branch_id = $3 AND business_date = $1 AND kind = $2",
    )
    .bind(date)
    .bind(kind)
    .bind(branch_id)
    .fetch_one(db)
    .await?;
    Ok(total)
}

/// Every movement of one date, oldest first (the day's
/// story, in the order it happened).
pub async fn list_movements(
    pool: &PgPool,
    branch_id: i64,
    date: NaiveDate,
) -> Result<Vec<CashMovement>, AppError> {
    let rows = sqlx::query_as::<_, CashMovement>(&format!(
        "SELECT {MOVEMENT_COLUMNS} FROM cash_movements m \
         LEFT JOIN staff s ON s.id = m.staff_id \
         WHERE m.branch_id = $2 AND m.business_date = $1 ORDER BY m.id"
    ))
    .bind(date)
    .bind(branch_id)
    .fetch_all(pool)
    .await?;
    Ok(rows)
}

// --- Daily-summary aggregates (section 5.3) ---

/// Captured sales of one method on one business date.
///
/// The dating column differs by method (section 5.2):
/// counter payments (cash / card_external) are captured at
/// creation, so they are dated by `created_at`; an online payment
/// payment is captured when its status flips, so it is
/// dated by `updated_at`.
pub async fn captured_sales(
    db: impl sqlx::PgExecutor<'_>,
    branch_id: i64,
    date: NaiveDate,
    method: &str,
) -> Result<i64, AppError> {
    // Square is captured when its checkout completes, like an
    // online payment (phase 5, MONEY-7): dated by updated_at.
    let stamp = if method == "komoju" || method == "square" {
        "p.updated_at"
    } else {
        "p.created_at"
    };
    let day = crate::models::jst::business_day_sql(stamp, branch_id, "$1");
    let total: i64 = sqlx::query_scalar(&format!(
        "SELECT COALESCE(SUM(p.amount_yen), 0)::bigint FROM payments p \
         WHERE p.branch_id = $3 AND p.status = 'captured' AND p.method = $2 AND {day}"
    ))
    .bind(date)
    .bind(method)
    .bind(branch_id)
    .fetch_one(db)
    .await?;
    Ok(total)
}

/// Refunds of one business date (the refunds' stored
/// business_date), optionally only those against one
/// payment method (the drawer term counts cash only) and
/// only those of one kind ('return' or 'void'; DV-22: net
/// sales subtract returns only).
pub async fn refunds_total(
    db: impl sqlx::PgExecutor<'_>,
    branch_id: i64,
    date: NaiveDate,
    method: Option<&str>,
    kind: Option<&str>,
) -> Result<i64, AppError> {
    // Net sales subtract returns of live bills only (FN-3);
    // the drawer term (no kind) counts every refund, since
    // all of it left the till.
    let live = crate::repositories::report_repository::REFUND_ON_LIVE_BILL;
    let total: i64 = sqlx::query_scalar(&format!(
        "SELECT COALESCE(SUM(r.amount_yen), 0)::bigint FROM refunds r \
         JOIN payments p ON p.id = r.payment_id \
         WHERE r.branch_id = $3 AND r.business_date = $1 \
           AND ($2::TEXT IS NULL OR p.method = $2) \
           AND ($4::TEXT IS NULL OR (r.kind = $4 AND ($4 <> 'return' OR ({live}))))"
    ))
    .bind(date)
    .bind(method)
    .bind(branch_id)
    .bind(kind)
    .fetch_one(db)
    .await?;
    Ok(total)
}

/// Orders-based figures of one business date (orders are
/// dated by their bill's settlement, `sales_at`, MONEY-5):
/// gross sales
/// (post-discount `total_yen`, cancelled and voided orders
/// excluded) and the order counts — total, by kind, and
/// counter-entered.
pub async fn order_figures(
    db: impl sqlx::PgExecutor<'_>,
    branch_id: i64,
    date: NaiveDate,
) -> Result<(i64, i64, i64, i64, i64), AppError> {
    let day = crate::models::jst::business_day_sql(
        crate::repositories::report_repository::SALES_AT,
        branch_id,
        "$1",
    );
    let row: (i64, i64, i64, i64, i64) = sqlx::query_as(&format!(
        "SELECT COALESCE(SUM(o.total_yen), 0)::bigint, COUNT(*), \
         COALESCE(SUM(CASE WHEN o.kind = 'dine_in' THEN 1 ELSE 0 END), 0), \
         COALESCE(SUM(CASE WHEN o.kind = 'takeout' THEN 1 ELSE 0 END), 0), \
         COALESCE(SUM(CASE WHEN o.entered_by_staff_id IS NOT NULL THEN 1 ELSE 0 END), 0) \
         FROM orders o \
         WHERE o.branch_id = $2 AND o.status NOT IN ('cancelled', 'voided') AND {day}"
    ))
    .bind(date)
    .bind(branch_id)
    .fetch_one(db)
    .await?;
    Ok(row)
}

/// LEGACY (pre-DV-1 closings only): per-order, per-rate
/// post-item-discount line subtotals of one business date,
/// with the order's bill discount: (order ID, rate percent,
/// line subtotal, bill discount). Read only to reprint a
/// closing recorded before tax rows were stored, so its
/// figures print exactly as they were closed (WQ-3).
pub async fn order_rate_groups(
    pool: &PgPool,
    branch_id: i64,
    date: NaiveDate,
) -> Result<Vec<(i64, i32, i64, i64)>, AppError> {
    let day = crate::models::jst::business_day_sql("o.created_at", branch_id, "$1");
    let rows: Vec<(i64, i32, i64, i64)> = sqlx::query_as(&format!(
        "SELECT o.id, oi.tax_rate, SUM(oi.line_total_yen)::bigint, o.bill_discount_yen \
         FROM orders o JOIN order_items oi ON oi.order_id = o.id \
         WHERE o.branch_id = $2 AND o.status NOT IN ('cancelled', 'voided') AND {day} \
         GROUP BY o.id, oi.tax_rate, o.bill_discount_yen ORDER BY o.id, oi.tax_rate"
    ))
    .bind(date)
    .bind(branch_id)
    .fetch_all(pool)
    .await?;
    Ok(rows)
}

/// Per-rate refunded amounts of one business date, grouped
/// by the returned lines' tax rate (section 2.4's grouping:
/// the refund's tax rows are computed from these amounts).
pub async fn refund_rate_groups(
    pool: &PgPool,
    branch_id: i64,
    date: NaiveDate,
) -> Result<Vec<(i32, i64)>, AppError> {
    let live = crate::repositories::report_repository::REFUND_ON_LIVE_BILL;
    let rows: Vec<(i32, i64)> = sqlx::query_as(&format!(
        "SELECT oi.tax_rate, SUM(ri.amount_yen)::bigint \
         FROM refunds r \
         JOIN refund_items ri ON ri.refund_id = r.id \
         JOIN order_items oi ON oi.id = ri.order_item_id \
         WHERE r.branch_id = $2 AND r.business_date = $1 AND {live} \
         GROUP BY oi.tax_rate ORDER BY oi.tax_rate"
    ))
    .bind(date)
    .bind(branch_id)
    .fetch_all(pool)
    .await?;
    Ok(rows)
}

// --- Closings (section 5.5) ---

/// The values one closing row freezes.
pub struct ClosingValues {
    /// The branch this closing certifies (W1).
    pub branch_id: i64,
    /// Business date certified.
    pub business_date: NaiveDate,
    /// 'check' or 'close'.
    pub kind: String,
    /// Opening float term.
    pub float_yen: i64,
    /// Cash sales term.
    pub cash_sales_yen: i64,
    /// Cash-in term.
    pub cash_in_yen: i64,
    /// Cash-out term.
    pub cash_out_yen: i64,
    /// Cash refunds term.
    pub cash_refunds_yen: i64,
    /// Card sales (reported only).
    pub card_sales_yen: i64,
    /// Online payment sales (reported only).
    pub komoju_sales_yen: i64,
    /// Square Terminal sales (reported only, phase 5).
    pub square_sales_yen: i64,
    /// Gross sales.
    pub gross_sales_yen: i64,
    /// Refunds, all methods. Returns only on closings
    /// recorded after DV-22 (voids are not subtracted from
    /// net); voids included on closings recorded before.
    pub refunds_yen: i64,
    /// Gross minus refunds (as frozen above).
    pub net_sales_yen: i64,
    /// Expected drawer amount.
    pub expected_yen: i64,
    /// Counted amount.
    pub counted_yen: i64,
    /// Counted minus expected.
    pub difference_yen: i64,
    /// Denomination counts JSON, when counted by denomination.
    pub denominations: Option<serde_json::Value>,
    /// Open table sessions at closing time.
    pub open_sessions: i32,
    /// Optional staff note.
    pub note: Option<String>,
    /// The recording staff member.
    pub staff_id: i64,
    /// The per-rate tax rows certified (DV-1).
    pub tax_rows: serde_json::Value,
}

/// Inserts one closing row; returns its new ID. A second
/// 'close' for the same date fails on the unique partial
/// index — the service checks first and phrases the refusal.
pub async fn insert_closing(
    db: impl sqlx::PgExecutor<'_>,
    values: &ClosingValues,
) -> Result<i64, AppError> {
    let id: i64 = sqlx::query_scalar(
        "INSERT INTO register_closings (branch_id, business_date, kind, float_yen, \
         cash_sales_yen, cash_in_yen, cash_out_yen, cash_refunds_yen, card_sales_yen, \
         komoju_sales_yen, gross_sales_yen, refunds_yen, net_sales_yen, expected_yen, \
         counted_yen, difference_yen, denominations, open_sessions, note, staff_id, tax_rows, \
         square_sales_yen) \
         VALUES ($20, $1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16, \
         $17, $18, $19, $21, $22) RETURNING id",
    )
    .bind(values.business_date)
    .bind(&values.kind)
    .bind(values.float_yen)
    .bind(values.cash_sales_yen)
    .bind(values.cash_in_yen)
    .bind(values.cash_out_yen)
    .bind(values.cash_refunds_yen)
    .bind(values.card_sales_yen)
    .bind(values.komoju_sales_yen)
    .bind(values.gross_sales_yen)
    .bind(values.refunds_yen)
    .bind(values.net_sales_yen)
    .bind(values.expected_yen)
    .bind(values.counted_yen)
    .bind(values.difference_yen)
    .bind(&values.denominations)
    .bind(values.open_sessions)
    .bind(&values.note)
    .bind(values.staff_id)
    .bind(values.branch_id)
    .bind(&values.tax_rows)
    .bind(values.square_sales_yen)
    .fetch_one(db)
    .await?;
    Ok(id)
}

/// Whether a date already has its Z-close: the gate every
/// back-dated money write checks (sections 4.2, 5.5).
pub async fn exists_close(
    db: impl sqlx::PgExecutor<'_>,
    branch_id: i64,
    date: NaiveDate,
) -> Result<bool, AppError> {
    let found: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM register_closings \
         WHERE branch_id = $2 AND business_date = $1 AND kind = 'close')",
    )
    .bind(date)
    .bind(branch_id)
    .fetch_one(db)
    .await?;
    Ok(found)
}

/// The Z-close of one date, when it exists.
pub async fn find_close(
    pool: &PgPool,
    branch_id: i64,
    date: NaiveDate,
) -> Result<Option<RegisterClosing>, AppError> {
    let row = sqlx::query_as::<_, RegisterClosing>(&format!(
        "SELECT {CLOSING_COLUMNS} FROM register_closings c \
         LEFT JOIN staff s ON s.id = c.staff_id \
         WHERE c.branch_id = $2 AND c.business_date = $1 AND c.kind = 'close' \
         ORDER BY c.id DESC LIMIT 1"
    ))
    .bind(date)
    .bind(branch_id)
    .fetch_optional(pool)
    .await?;
    Ok(row)
}

/// Every closing row (checks and the close) of one date,
/// oldest first.
pub async fn list_closings(
    pool: &PgPool,
    branch_id: i64,
    date: NaiveDate,
) -> Result<Vec<RegisterClosing>, AppError> {
    let rows = sqlx::query_as::<_, RegisterClosing>(&format!(
        "SELECT {CLOSING_COLUMNS} FROM register_closings c \
         LEFT JOIN staff s ON s.id = c.staff_id \
         WHERE c.branch_id = $2 AND c.business_date = $1 ORDER BY c.id"
    ))
    .bind(date)
    .bind(branch_id)
    .fetch_all(pool)
    .await?;
    Ok(rows)
}

/// One closing row by ID (the report print's source).
pub async fn find_closing(
    db: impl sqlx::PgExecutor<'_>,
    id: i64,
) -> Result<Option<RegisterClosing>, AppError> {
    let row = sqlx::query_as::<_, RegisterClosing>(&format!(
        "SELECT {CLOSING_COLUMNS} FROM register_closings c \
         LEFT JOIN staff s ON s.id = c.staff_id WHERE c.id = $1"
    ))
    .bind(id)
    .fetch_optional(db)
    .await?;
    Ok(row)
}

/// Table sessions still open right now (the closing
/// screen's warning count; closing is allowed with them).
pub async fn count_open_sessions(
    db: impl sqlx::PgExecutor<'_>,
    branch_id: i64,
) -> Result<i64, AppError> {
    let count: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM table_sessions \
         WHERE branch_id = $1 AND status IN ('open', 'bill_requested')",
    )
    .bind(branch_id)
    .fetch_one(db)
    .await?;
    Ok(count)
}

/// One open bill (DV-6): a live session with at least one
/// live order, for the closing page's list.
#[derive(Debug, Clone, FromRow)]
pub struct OpenBillRow {
    /// The table session.
    pub session_id: i64,
    /// The table's label.
    pub table_label: String,
    /// When the session opened.
    pub opened_at: chrono::DateTime<chrono::Utc>,
}

/// The branch's open bills right now, oldest first (DV-6).
pub async fn list_open_bills(
    db: impl sqlx::PgExecutor<'_>,
    branch_id: i64,
) -> Result<Vec<OpenBillRow>, AppError> {
    let rows = sqlx::query_as::<_, OpenBillRow>(
        "SELECT ts.id AS session_id, dt.label AS table_label, ts.opened_at \
         FROM table_sessions ts JOIN dining_tables dt ON dt.id = ts.table_id \
         WHERE ts.branch_id = $1 AND ts.status IN ('open', 'bill_requested') \
           AND EXISTS (SELECT 1 FROM orders o WHERE o.table_session_id = ts.id \
                       AND o.status NOT IN ('cancelled', 'voided')) \
         ORDER BY ts.opened_at, ts.id",
    )
    .bind(branch_id)
    .fetch_all(db)
    .await?;
    Ok(rows)
}

/// Held register drafts still open right now (the other
/// closing warning count). A draft without lines is not a held
/// receipt, as on the held-receipts list.
pub async fn count_open_drafts(pool: &PgPool, branch_id: i64) -> Result<i64, AppError> {
    let count: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM register_drafts d WHERE d.branch_id = $1 \
         AND EXISTS (SELECT 1 FROM cart_lines cl WHERE cl.draft_id = d.id)",
    )
    .bind(branch_id)
    .fetch_one(pool)
    .await?;
    Ok(count)
}

// --- Print jobs the register queues ---

/// Queues one register print job at the counter: a bare
/// drawer kick ('drawer', no refs) or a closing report
/// ('report', with its closing row). Returns the job ID.
pub async fn queue_print_job(
    pool: &PgPool,
    branch_id: i64,
    kind: &str,
    closing_id: Option<i64>,
) -> Result<i64, AppError> {
    let id: i64 = sqlx::query_scalar(
        "INSERT INTO print_jobs (branch_id, order_id, table_session_id, target, kind, \
         closing_id) VALUES ($3, NULL, NULL, 'counter', $1, $2) RETURNING id",
    )
    .bind(kind)
    .bind(closing_id)
    .bind(branch_id)
    .fetch_one(pool)
    .await?;
    Ok(id)
}

/// The closing row a print job renders (the PrintJob model
/// predates the closing_id column, so the render path
/// reads the reference from the row itself).
pub async fn print_job_closing_id(pool: &PgPool, job_id: i64) -> Result<Option<i64>, AppError> {
    let id: Option<i64> = sqlx::query_scalar("SELECT closing_id FROM print_jobs WHERE id = $1")
        .bind(job_id)
        .fetch_optional(pool)
        .await?
        .flatten();
    Ok(id)
}

/// One staff member's display name (receipt bylines).
pub async fn staff_display_name(pool: &PgPool, staff_id: i64) -> Result<Option<String>, AppError> {
    let name: Option<String> = sqlx::query_scalar("SELECT display_name FROM staff WHERE id = $1")
        .bind(staff_id)
        .fetch_optional(pool)
        .await?;
    Ok(name)
}

/// MONEY-5 guard (WORKBOOK_BILL_BUSINESS_DATE §1): whether any
/// live order of the bill (a session's orders, or one takeout
/// order) counts on a business date that is already Z-closed.
/// Such a bill is frozen into a certified closing, so a void,
/// comp or bill discount on it is refused; an item return,
/// dated today, stays the path.
pub async fn bill_sales_date_closed_in_tx(
    conn: &mut sqlx::PgConnection,
    session_id: Option<i64>,
    order_id: Option<i64>,
) -> Result<bool, AppError> {
    let sales_date = crate::models::jst::business_date_sql(
        "o.sales_at",
        "COALESCE((SELECT sp.business_day_start FROM shop_profile sp \
                    WHERE sp.branch_id = o.branch_id), '00:00'::time)",
    );
    let closed: bool = sqlx::query_scalar(&format!(
        "SELECT EXISTS (SELECT 1 FROM orders o \
           JOIN register_closings rc ON rc.branch_id = o.branch_id AND rc.kind = 'close' \
                AND rc.business_date = {sales_date} \
          WHERE o.sales_at IS NOT NULL AND o.status NOT IN ('cancelled', 'voided') \
            AND (o.table_session_id = $1 OR o.id = $2))"
    ))
    .bind(session_id)
    .bind(order_id)
    .fetch_one(&mut *conn)
    .await?;
    Ok(closed)
}

/// MONEY-5 (owner decision OD-3): the label of the first live
/// session of the branch that has captured money but is not
/// settled. A part-paid bill would leave its money on one date
/// and its sales on the next, so it keeps the Z-close refused.
pub async fn first_part_paid_table(
    conn: &mut sqlx::PgConnection,
    branch_id: i64,
) -> Result<Option<String>, AppError> {
    let label: Option<String> = sqlx::query_scalar(
        "SELECT COALESCE(dt.label, '#' || ts.id::text) FROM table_sessions ts \
           LEFT JOIN dining_tables dt ON dt.id = ts.table_id \
          WHERE ts.branch_id = $1 AND ts.status IN ('open', 'bill_requested') \
            AND EXISTS (SELECT 1 FROM payments p \
                         WHERE p.table_session_id = ts.id AND p.status = 'captured') \
          ORDER BY ts.id LIMIT 1",
    )
    .bind(branch_id)
    .fetch_optional(&mut *conn)
    .await?;
    Ok(label)
}
