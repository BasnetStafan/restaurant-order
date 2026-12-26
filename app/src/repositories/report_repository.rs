//! Sales report queries (register programme Phase 6, design
//! section 6.2). All read-only.
//!
//! Business date (design section 5.2): the business date of a
//! timestamp `t` is `((t AT TIME ZONE 'Asia/Tokyo') -
//! business_day_start)::date`, where `business_day_start` is
//! the shop profile's cutoff time. Every query below builds
//! that expression through `business_date_expr` so the rule
//! lives in exactly one place. Refunds and cash movements
//! store their business date at entry, so refund queries read
//! the stored column instead.
//!
//! Sales sources (design section 6.2): *what was sold* comes
//! from orders + order_items (post-discount net figures,
//! cancelled and voided orders excluded), dated by the bill's
//! settlement (`sales_at`, MONEY-5), so a bill counts once, on
//! the date it was paid; *how it was paid*
//! comes from captured payments. A payment belongs to the
//! business date of its capture: `created_at` for counter
//! payments (inserted captured), `updated_at` for online payment
//! payments (that is when the status flips to captured).

use std::collections::BTreeMap;

use chrono::NaiveDate;
use sqlx::PgPool;

use crate::error::AppError;

/// The one SQL fragment implementing the business-date rule
/// of design section 5.2 for a TIMESTAMPTZ expression.
pub(crate) fn business_date_expr(ts_expr: &str, branch_id: i64) -> String {
    // One formula for the whole app (app review M8).
    crate::models::jst::branch_business_date_sql(ts_expr, branch_id)
}

/// The capture instant of a payment (design section 5.2):
/// Online captures land on `updated_at`, counter payments are
/// created already captured.
const CAPTURE_EXPR: &str =
    "CASE WHEN p.method IN ('komoju', 'square') THEN p.updated_at ELSE p.created_at END";

/// The instant an order's sales count (MONEY-5,
/// WORKBOOK_BILL_BUSINESS_DATE): its bill's settlement. Every
/// sales and tax figure dates orders by this, so a bill counts
/// once, on the date it was paid, beside its payments. An
/// unsettled bill (NULL) matches no date.
pub(crate) const SALES_AT: &str = "o.sales_at";

/// Today's business date under the shop's cutoff.
pub async fn current_business_date(pool: &PgPool, branch_id: i64) -> Result<NaiveDate, AppError> {
    let expr = business_date_expr("now()", branch_id);
    let date: NaiveDate = sqlx::query_scalar(&format!("SELECT {expr}"))
        .fetch_one(pool)
        .await?;
    Ok(date)
}

/// Order-side totals for one business date (orders placed
/// that day, cancelled/voided excluded).
#[derive(Debug, Default, Clone, sqlx::FromRow)]
pub struct DayOrderTotals {
    /// Post-discount sales: Σ line totals − Σ saved bill
    /// discount shares (DV-1).
    pub orders_net_yen: i64,
    /// Item discounts resolved on the day's order lines.
    pub item_discounts_yen: i64,
    /// Bill discounts of the day's orders: Σ saved shares.
    pub bill_discounts_yen: i64,
    /// Orders placed that day.
    pub order_count: i64,
    /// Of those, dine-in orders.
    pub dine_in_count: i64,
    /// Of those, takeout orders.
    pub takeout_count: i64,
    /// Of those, entered at the counter by staff.
    pub counter_entered_count: i64,
}

pub async fn day_order_totals(
    pool: &PgPool,
    branch_id: i64,
    date: NaiveDate,
) -> Result<DayOrderTotals, AppError> {
    let order_day = crate::models::jst::business_day_sql(SALES_AT, branch_id, "$1");
    let totals: DayOrderTotals = sqlx::query_as(&format!(
        "SELECT 0::bigint AS orders_net_yen, \
                0::bigint AS bill_discounts_yen, \
                COUNT(*)::bigint AS order_count, \
                COUNT(*) FILTER (WHERE o.kind = 'dine_in')::bigint AS dine_in_count, \
                COUNT(*) FILTER (WHERE o.kind = 'takeout')::bigint AS takeout_count, \
                COUNT(*) FILTER (WHERE o.entered_by_staff_id IS NOT NULL)::bigint \
                    AS counter_entered_count, \
                0::bigint AS item_discounts_yen \
         FROM orders o \
         WHERE {order_day} AND o.branch_id = $2 \
           AND o.status NOT IN ('cancelled', 'voided')"
    ))
    .bind(date)
    .bind(branch_id)
    .fetch_one(pool)
    .await?;
    let item_discounts: i64 = sqlx::query_scalar(&format!(
        "SELECT COALESCE(SUM(oi.discount_yen), 0)::bigint \
         FROM order_items oi JOIN orders o ON o.id = oi.order_id \
         WHERE {order_day} AND o.branch_id = $2 \
           AND o.status NOT IN ('cancelled', 'voided')"
    ))
    .bind(date)
    .bind(branch_id)
    .fetch_one(pool)
    .await?;
    // DV-1: net sales are the lines less the saved bill
    // discount shares, for dine-in and takeout alike.
    let (lines_yen, shares_yen) = net_parts(pool, branch_id, date, date).await?;
    Ok(DayOrderTotals {
        item_discounts_yen: item_discounts,
        orders_net_yen: lines_yen - shares_yen,
        bill_discounts_yen: shares_yen,
        ..totals
    })
}

/// One payment-method total for a business date.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct MethodTotal {
    /// 'cash' / 'card_external' / 'komoju'.
    pub method: String,
    /// Captured amount in yen.
    pub amount_yen: i64,
    /// Captured payment rows.
    pub payment_count: i64,
}

/// Captured payments grouped by method, by capture date.
pub async fn day_payments_by_method(
    pool: &PgPool,
    branch_id: i64,
    date: NaiveDate,
) -> Result<Vec<MethodTotal>, AppError> {
    let capture_day = crate::models::jst::business_day_sql(CAPTURE_EXPR, branch_id, "$1");
    let rows: Vec<MethodTotal> = sqlx::query_as(&format!(
        "SELECT p.method, COALESCE(SUM(p.amount_yen), 0)::bigint AS amount_yen, \
                COUNT(*)::bigint AS payment_count \
         FROM payments p \
         WHERE p.branch_id = $2 AND p.status = 'captured' AND {capture_day} \
         GROUP BY p.method ORDER BY p.method"
    ))
    .bind(date)
    .bind(branch_id)
    .fetch_all(pool)
    .await?;
    Ok(rows)
}

/// Refund totals for one business date (the refund's own
/// stored business date, design section 5.2). DV-22: returns
/// and voids are kept apart. A void's orders already leave
/// sales, so only returns are subtracted from net sales; voids
/// are shown for information.
#[derive(Debug, Default, Clone, sqlx::FromRow)]
pub struct DayRefundTotals {
    /// Returns of the date (kind 'return'), every method.
    pub refunds_yen: i64,
    /// Return rows of the date.
    pub refund_count: i64,
    /// Void refunds of the date (kind 'void'), every method.
    pub voids_yen: i64,
    /// Void refund rows of the date.
    pub void_count: i64,
}

/// SQL predicate on a refund aliased `r`: its bill was not
/// voided later. A voided bill's orders leave gross sales,
/// so its earlier returns must leave the net subtraction too
/// (FN-3): they are counted with the void instead, never
/// twice.
pub const REFUND_ON_LIVE_BILL: &str = "NOT EXISTS (SELECT 1 FROM table_sessions vs \
     WHERE vs.id = r.table_session_id AND vs.voided_at IS NOT NULL) \
     AND NOT EXISTS (SELECT 1 FROM orders vo WHERE vo.id = r.order_id AND vo.voided_at IS NOT NULL)";

pub async fn day_refund_totals(
    db: impl sqlx::PgExecutor<'_>,
    branch_id: i64,
    date: NaiveDate,
) -> Result<DayRefundTotals, AppError> {
    // A return on a bill voided later is reported with the
    // void (money out once, net sales never below zero).
    let totals: DayRefundTotals = sqlx::query_as(&format!(
        "SELECT COALESCE(SUM(r.amount_yen) FILTER (WHERE r.kind = 'return' AND live), 0)::bigint \
                    AS refunds_yen, \
                COUNT(*) FILTER (WHERE r.kind = 'return' AND live)::bigint AS refund_count, \
                COALESCE(SUM(r.amount_yen) FILTER (WHERE r.kind = 'void' OR NOT live), 0)::bigint \
                    AS voids_yen, \
                COUNT(*) FILTER (WHERE r.kind = 'void' OR NOT live)::bigint AS void_count \
         FROM (SELECT r.*, ({REFUND_ON_LIVE_BILL}) AS live FROM refunds r \
               WHERE r.branch_id = $2 AND r.business_date = $1) r"
    ))
    .bind(date)
    .bind(branch_id)
    .fetch_one(db)
    .await?;
    Ok(totals)
}

/// One tax-rate group's post-discount base and the tax inside
/// it. The tax is computed in Rust (never SQL) with
/// `tax_from_inclusive`, once per group on the aggregated
/// base — the invoice-system rule of design section 6.2.
#[derive(Debug, Clone)]
pub struct TaxRateBase {
    /// Rate in whole percent (10 means 10%).
    pub rate_percent: i32,
    /// Post-discount, post-refund tax-inclusive base in yen.
    pub base_yen: i64,
    /// Tax contained in the base.
    pub tax_yen: i64,
}

/// The sales side of a date range: (Σ line totals, Σ saved
/// bill discount shares) over the live orders placed in it.
/// Net sales are the difference (workbook §6.3, DQ-3-1).
pub async fn net_parts(
    pool: &PgPool,
    branch_id: i64,
    from: NaiveDate,
    to: NaiveDate,
) -> Result<(i64, i64), AppError> {
    let order_days = crate::models::jst::business_days_range_sql(SALES_AT, branch_id, "$1", "$2");
    let row: (i64, i64) = sqlx::query_as(&format!(
        "SELECT \
            COALESCE((SELECT SUM(oi.line_total_yen) FROM order_items oi \
                      JOIN orders o ON o.id = oi.order_id \
                      WHERE {order_days} AND o.branch_id = $3 \
                        AND o.status NOT IN ('cancelled', 'voided')), 0)::bigint, \
            COALESCE((SELECT SUM(s.discount_yen) FROM order_discount_shares s \
                      JOIN orders o ON o.id = s.order_id \
                      WHERE {order_days} AND o.branch_id = $3 \
                        AND o.status NOT IN ('cancelled', 'voided')), 0)::bigint"
    ))
    .bind(from)
    .bind(to)
    .bind(branch_id)
    .fetch_one(pool)
    .await?;
    Ok(row)
}

/// One bill's base at one rate: (bill key, rate, base). The
/// bill key is the table session id for a dine-in order and
/// the negated order id for a takeout order, so the two can
/// never collide.
pub type BillRateBase = (i64, i32, i64);

/// The bills of one business date, per rate:
/// `B_r = Σ line totals − Σ saved shares` of the bill's live
/// orders placed that date. Each bill's tax is extracted
/// once per rate from its own base, exactly as its receipt
/// does, so the day's tax is the sum of the receipts' tax
/// (spec M5).
pub async fn bill_rate_bases(
    db: impl sqlx::PgExecutor<'_>,
    branch_id: i64,
    date: NaiveDate,
) -> Result<Vec<BillRateBase>, AppError> {
    let order_day = crate::models::jst::business_day_sql(SALES_AT, branch_id, "$1");
    let rows: Vec<BillRateBase> = sqlx::query_as(&format!(
        "WITH lines AS ( \
             SELECT o.id AS order_id, COALESCE(o.table_session_id, -o.id) AS bill, \
                    oi.tax_rate AS rate, SUM(oi.line_total_yen)::bigint AS subtotal \
             FROM orders o JOIN order_items oi ON oi.order_id = o.id \
             WHERE {order_day} AND o.branch_id = $2 \
               AND o.status NOT IN ('cancelled', 'voided') \
             GROUP BY o.id, oi.tax_rate \
         ) \
         SELECT l.bill, l.rate, \
                (SUM(l.subtotal) - COALESCE(SUM(s.discount_yen), 0))::bigint \
         FROM lines l \
         LEFT JOIN order_discount_shares s \
           ON s.order_id = l.order_id AND s.tax_rate = l.rate \
         GROUP BY l.bill, l.rate ORDER BY l.bill, l.rate"
    ))
    .bind(date)
    .bind(branch_id)
    .fetch_all(db)
    .await?;
    Ok(rows)
}

/// Per rate: (Σ bases, Σ per-bill tax). The tax of each
/// bill and rate is extracted on its own, then summed.
pub fn sum_bill_taxes(
    bills: &[BillRateBase],
    mode: crate::models::tax::TaxRounding,
) -> BTreeMap<i32, (i64, i64)> {
    let mut by_rate: BTreeMap<i32, (i64, i64)> = BTreeMap::new();
    for (_, rate, base) in bills {
        let entry = by_rate.entry(*rate).or_insert((0, 0));
        entry.0 += base;
        entry.1 += crate::models::tax::tax_from_inclusive(*base, *rate, mode);
    }
    by_rate
}

/// Refunded amounts of one business date per returned
/// line's rate (spec section 2.4).
pub async fn refund_rate_amounts(
    db: impl sqlx::PgExecutor<'_>,
    branch_id: i64,
    date: NaiveDate,
) -> Result<BTreeMap<i32, i64>, AppError> {
    let rows: Vec<(i32, i64)> = sqlx::query_as(&format!(
        "SELECT oi.tax_rate, COALESCE(SUM(ri.amount_yen), 0)::bigint \
         FROM refund_items ri \
         JOIN refunds r ON r.id = ri.refund_id \
         JOIN order_items oi ON oi.id = ri.order_item_id \
         WHERE r.branch_id = $2 AND r.business_date = $1 AND {REFUND_ON_LIVE_BILL} \
         GROUP BY oi.tax_rate"
    ))
    .bind(date)
    .bind(branch_id)
    .fetch_all(db)
    .await?;
    Ok(rows.into_iter().collect())
}

/// Per-rate bases and tax for one business date (DV-1,
/// spec M5): the day's bills from [`bill_rate_bases`], each
/// bill's tax extracted on its own and summed ("tax as the
/// sum of the receipts"), less the refunds of the date per
/// returned line's rate (their tax extracted per rate, as
/// on the refund slips).
pub async fn day_tax_bases(
    pool: &PgPool,
    branch_id: i64,
    date: NaiveDate,
) -> Result<Vec<TaxRateBase>, AppError> {
    let mode = crate::models::tax::TaxRounding::configured();
    let bills = bill_rate_bases(pool, branch_id, date).await?;
    let mut by_rate = sum_bill_taxes(&bills, mode);
    for (rate, amount) in refund_rate_amounts(pool, branch_id, date).await? {
        let entry = by_rate.entry(rate).or_insert((0, 0));
        entry.0 -= amount;
        entry.1 -= crate::models::tax::tax_from_inclusive(amount, rate, mode);
    }
    Ok(by_rate
        .into_iter()
        .map(|(rate_percent, (base_yen, tax_yen))| TaxRateBase {
            rate_percent,
            base_yen,
            tax_yen,
        })
        .collect())
}

/// One register_closings row for a date (check or close).
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct ClosingRow {
    /// 'check' (X) or 'close' (Z).
    pub kind: String,
    /// Headline figures frozen on the row (design 5.5).
    pub gross_sales_yen: i64,
    /// Refunds frozen on the row.
    pub refunds_yen: i64,
    /// Net sales frozen on the row.
    pub net_sales_yen: i64,
    /// Per-method sales frozen on the row.
    pub cash_sales_yen: i64,
    /// Per-method sales frozen on the row.
    pub card_sales_yen: i64,
    /// Per-method sales frozen on the row.
    pub komoju_sales_yen: i64,
    /// Square Terminal sales of the close (phase 5).
    pub square_sales_yen: i64,
    /// Expected drawer amount.
    pub expected_yen: i64,
    /// Counted drawer amount.
    pub counted_yen: i64,
    /// counted - expected.
    pub difference_yen: i64,
    /// Who recorded the row.
    pub staff_name: Option<String>,
    /// When it was recorded.
    pub created_at: chrono::DateTime<chrono::Utc>,
}

/// All closing rows of a date, newest first.
pub async fn closings_for_date(
    pool: &PgPool,
    branch_id: i64,
    date: NaiveDate,
) -> Result<Vec<ClosingRow>, AppError> {
    let rows: Vec<ClosingRow> = sqlx::query_as(
        "SELECT rc.kind, rc.gross_sales_yen, rc.refunds_yen, rc.net_sales_yen, \
                rc.cash_sales_yen, rc.card_sales_yen, rc.komoju_sales_yen, rc.square_sales_yen, \
                rc.expected_yen, rc.counted_yen, rc.difference_yen, \
                s.display_name AS staff_name, rc.created_at \
         FROM register_closings rc \
         LEFT JOIN staff s ON s.id = rc.staff_id \
         WHERE rc.branch_id = $2 AND rc.business_date = $1 ORDER BY rc.id DESC",
    )
    .bind(date)
    .bind(branch_id)
    .fetch_all(pool)
    .await?;
    Ok(rows)
}

/// One item-sales row over a range: what was sold, what came
/// back. Bill-level discounts are not attributed to items.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct ItemSalesRow {
    /// Menu item id (0 when the line has none).
    pub item_id: i64,
    /// Line name snapshot.
    pub name: String,
    /// Units sold.
    pub qty_sold: i64,
    /// Units returned in the range (refund business dates).
    pub qty_returned: i64,
    /// Gross: net lines plus their item discounts.
    pub gross_yen: i64,
    /// Item discounts resolved on the lines.
    pub item_discounts_yen: i64,
    /// Amount refunded for this item in the range.
    pub returns_yen: i64,
    /// Net: post-discount lines minus returns.
    pub net_yen: i64,
}

/// Per-item sales for a business-date range (inclusive),
/// sorted by net desc.
pub async fn item_sales(
    pool: &PgPool,
    branch_id: i64,
    from: NaiveDate,
    to: NaiveDate,
) -> Result<Vec<ItemSalesRow>, AppError> {
    let order_days = crate::models::jst::business_days_range_sql(SALES_AT, branch_id, "$1", "$2");
    let rows: Vec<ItemSalesRow> = sqlx::query_as(&format!(
        "WITH sales AS ( \
             SELECT COALESCE(oi.item_id, 0) AS item_id, oi.name AS name, \
                    SUM(oi.quantity)::bigint AS qty_sold, \
                    COALESCE(SUM(oi.line_total_yen + oi.discount_yen), 0)::bigint AS gross_yen, \
                    COALESCE(SUM(oi.discount_yen), 0)::bigint AS item_discounts_yen, \
                    COALESCE(SUM(oi.line_total_yen), 0)::bigint AS net_lines_yen \
             FROM order_items oi JOIN orders o ON o.id = oi.order_id \
             WHERE {order_days} AND o.branch_id = $3 \
               AND o.status NOT IN ('cancelled', 'voided') \
             GROUP BY COALESCE(oi.item_id, 0), oi.name \
         ), returns AS ( \
             SELECT COALESCE(oi.item_id, 0) AS item_id, oi.name AS name, \
                    SUM(ri.quantity)::bigint AS qty_returned, \
                    COALESCE(SUM(ri.amount_yen), 0)::bigint AS returns_yen \
             FROM refund_items ri \
             JOIN refunds r ON r.id = ri.refund_id \
             JOIN order_items oi ON oi.id = ri.order_item_id \
             WHERE r.branch_id = $3 AND r.business_date BETWEEN $1 AND $2 \
               AND {REFUND_ON_LIVE_BILL} \
             GROUP BY COALESCE(oi.item_id, 0), oi.name \
         ) \
         SELECT COALESCE(s.item_id, r.item_id) AS item_id, \
                COALESCE(s.name, r.name) AS name, \
                COALESCE(s.qty_sold, 0) AS qty_sold, \
                COALESCE(r.qty_returned, 0) AS qty_returned, \
                COALESCE(s.gross_yen, 0) AS gross_yen, \
                COALESCE(s.item_discounts_yen, 0) AS item_discounts_yen, \
                COALESCE(r.returns_yen, 0) AS returns_yen, \
                COALESCE(s.net_lines_yen, 0) - COALESCE(r.returns_yen, 0) AS net_yen \
         FROM sales s FULL OUTER JOIN returns r \
           ON r.item_id = s.item_id AND r.name = s.name \
         ORDER BY net_yen DESC, name"
    ))
    .bind(from)
    .bind(to)
    .bind(branch_id)
    .fetch_all(pool)
    .await?;
    Ok(rows)
}

/// The category name a sales line carries when its item or
/// category is gone (the CSV keeps it as is; the screens show
/// the catalogue's name).
pub const UNCATEGORISED: &str = "Uncategorised";

/// One category-sales row over a range.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct CategorySalesRow {
    /// Category name ([`UNCATEGORISED`] when the item is gone).
    pub category_name: String,
    /// Units sold.
    pub qty_sold: i64,
    /// Units returned in the range.
    pub qty_returned: i64,
    /// Gross: net lines plus their item discounts.
    pub gross_yen: i64,
    /// Item discounts resolved on the lines.
    pub item_discounts_yen: i64,
    /// Amount refunded in the range.
    pub returns_yen: i64,
    /// Net: post-discount lines minus returns.
    pub net_yen: i64,
}

/// Per-category sales for a business-date range (inclusive),
/// sorted by net desc.
pub async fn category_sales(
    pool: &PgPool,
    branch_id: i64,
    from: NaiveDate,
    to: NaiveDate,
) -> Result<Vec<CategorySalesRow>, AppError> {
    let order_days = crate::models::jst::business_days_range_sql(SALES_AT, branch_id, "$1", "$2");
    let rows: Vec<CategorySalesRow> = sqlx::query_as(&format!(
        "WITH sales AS ( \
             SELECT COALESCE(mc.name, 'Uncategorised') AS category_name, \
                    SUM(oi.quantity)::bigint AS qty_sold, \
                    COALESCE(SUM(oi.line_total_yen + oi.discount_yen), 0)::bigint AS gross_yen, \
                    COALESCE(SUM(oi.discount_yen), 0)::bigint AS item_discounts_yen, \
                    COALESCE(SUM(oi.line_total_yen), 0)::bigint AS net_lines_yen \
             FROM order_items oi \
             JOIN orders o ON o.id = oi.order_id \
             LEFT JOIN menu_items mi ON mi.id = oi.item_id \
             LEFT JOIN menu_categories mc ON mc.id = mi.category_id \
             WHERE {order_days} AND o.branch_id = $3 \
               AND o.status NOT IN ('cancelled', 'voided') \
             GROUP BY COALESCE(mc.name, 'Uncategorised') \
         ), returns AS ( \
             SELECT COALESCE(mc.name, 'Uncategorised') AS category_name, \
                    SUM(ri.quantity)::bigint AS qty_returned, \
                    COALESCE(SUM(ri.amount_yen), 0)::bigint AS returns_yen \
             FROM refund_items ri \
             JOIN refunds r ON r.id = ri.refund_id \
             JOIN order_items oi ON oi.id = ri.order_item_id \
             LEFT JOIN menu_items mi ON mi.id = oi.item_id \
             LEFT JOIN menu_categories mc ON mc.id = mi.category_id \
             WHERE r.branch_id = $3 AND r.business_date BETWEEN $1 AND $2 \
               AND {REFUND_ON_LIVE_BILL} \
             GROUP BY COALESCE(mc.name, 'Uncategorised') \
         ) \
         SELECT COALESCE(s.category_name, r.category_name) AS category_name, \
                COALESCE(s.qty_sold, 0) AS qty_sold, \
                COALESCE(r.qty_returned, 0) AS qty_returned, \
                COALESCE(s.gross_yen, 0) AS gross_yen, \
                COALESCE(s.item_discounts_yen, 0) AS item_discounts_yen, \
                COALESCE(r.returns_yen, 0) AS returns_yen, \
                COALESCE(s.net_lines_yen, 0) - COALESCE(r.returns_yen, 0) AS net_yen \
         FROM sales s FULL OUTER JOIN returns r \
           ON r.category_name = s.category_name \
         ORDER BY net_yen DESC, category_name"
    ))
    .bind(from)
    .bind(to)
    .bind(branch_id)
    .fetch_all(pool)
    .await?;
    Ok(rows)
}

/// One day row of the range (daily sales) view.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct RangeDayRow {
    /// The business date.
    pub business_date: NaiveDate,
    /// Orders placed that day (cancelled/voided excluded).
    pub order_count: i64,
    /// Post-discount sales: lines less saved bill discount
    /// shares (DV-1).
    pub gross_yen: i64,
    /// Returns dated that day (voids excluded, DV-22).
    pub refunds_yen: i64,
    /// gross - returns.
    pub net_yen: i64,
}

/// Per-day net sales for a period, oldest first; every day of
/// the period appears, sales or not.
pub async fn range_days(
    pool: &PgPool,
    branch_id: i64,
    from: NaiveDate,
    to: NaiveDate,
) -> Result<Vec<RangeDayRow>, AppError> {
    let order_date = business_date_expr(SALES_AT, branch_id);
    let order_days = crate::models::jst::business_days_range_sql(SALES_AT, branch_id, "$1", "$2");
    let rows: Vec<RangeDayRow> = sqlx::query_as(&format!(
        "WITH days AS ( \
             SELECT generate_series($1::date, $2::date, '1 day'::interval)::date AS d \
         ), sales AS ( \
             SELECT {order_date} AS d, COUNT(*)::bigint AS order_count, \
                    COALESCE(SUM( \
                        (SELECT COALESCE(SUM(oi.line_total_yen), 0) FROM order_items oi \
                          WHERE oi.order_id = o.id) \
                      - (SELECT COALESCE(SUM(s.discount_yen), 0) FROM order_discount_shares s \
                          WHERE s.order_id = o.id)), 0)::bigint AS gross_yen \
             FROM orders o \
             WHERE {order_days} AND o.branch_id = $3 \
               AND o.status NOT IN ('cancelled', 'voided') \
             GROUP BY {order_date} \
         ), refunds AS ( \
             SELECT r.business_date AS d, \
                    COALESCE(SUM(r.amount_yen), 0)::bigint AS refunds_yen \
             FROM refunds r WHERE r.branch_id = $3 AND r.business_date BETWEEN $1 AND $2 \
               AND r.kind = 'return' AND {REFUND_ON_LIVE_BILL} \
             GROUP BY business_date \
         ) \
         SELECT days.d AS business_date, \
                COALESCE(s.order_count, 0) AS order_count, \
                COALESCE(s.gross_yen, 0) AS gross_yen, \
                COALESCE(r.refunds_yen, 0) AS refunds_yen, \
                COALESCE(s.gross_yen, 0) - COALESCE(r.refunds_yen, 0) AS net_yen \
         FROM days \
         LEFT JOIN sales s ON s.d = days.d \
         LEFT JOIN refunds r ON r.d = days.d \
         ORDER BY days.d"
    ))
    .bind(from)
    .bind(to)
    .bind(branch_id)
    .fetch_all(pool)
    .await?;
    Ok(rows)
}

/// The register's Popular today row (UX-C6): the menu items
/// sold most on the branch's current business date, by
/// quantity, most first, ties by name. Every channel counts;
/// cancelled and voided orders do not, nor do custom lines
/// (no menu item). Returns up to `limit` item IDs; the
/// register drops the ones it could not add right now.
pub async fn popular_item_ids_today(
    pool: &PgPool,
    branch_id: i64,
    limit: i64,
) -> Result<Vec<i64>, AppError> {
    let today = business_date_expr("now()", branch_id);
    let order_day = crate::models::jst::business_day_sql("o.created_at", branch_id, &today);
    let ids: Vec<i64> = sqlx::query_scalar(&format!(
        "SELECT oi.item_id FROM order_items oi JOIN orders o ON o.id = oi.order_id \
         WHERE o.branch_id = $1 AND {order_day} \
           AND o.status NOT IN ('cancelled', 'voided') AND oi.item_id IS NOT NULL \
         GROUP BY oi.item_id \
         ORDER BY SUM(oi.quantity) DESC, MIN(oi.name), oi.item_id \
         LIMIT $2"
    ))
    .bind(branch_id)
    .bind(limit)
    .fetch_all(pool)
    .await?;
    Ok(ids)
}
