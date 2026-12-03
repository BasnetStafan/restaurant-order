//! Sales report queries (AirREGI programme Phase 6, design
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
//! cancelled and voided orders excluded); *how it was paid*
//! comes from captured payments. A payment belongs to the
//! business date of its capture: `created_at` for counter
//! payments (inserted captured), `updated_at` for KOMOJU
//! payments (that is when the status flips to captured).

use std::collections::BTreeMap;

use chrono::NaiveDate;
use sqlx::PgPool;

use crate::error::AppError;

/// The one SQL fragment implementing the business-date rule
/// of design section 5.2 for a TIMESTAMPTZ expression.
pub(crate) fn business_date_expr(ts_expr: &str, branch_id: i64) -> String {
    // The cutoff is the branch's own shop-profile value
    // (W1). The branch ID is server-resolved, never a
    // request value, so inlining it is safe.
    format!(
        "(({ts_expr} AT TIME ZONE 'Asia/Tokyo') - \
         COALESCE((SELECT business_day_start FROM shop_profile WHERE branch_id = {branch_id}), '00:00'::time)::interval)::date"
    )
}

/// The capture instant of a payment (design section 5.2):
/// KOMOJU captures land on `updated_at`, counter payments are
/// created already captured.
const CAPTURE_EXPR: &str = "CASE WHEN p.method = 'komoju' THEN p.updated_at ELSE p.created_at END";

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
    /// Post-discount sales from orders: SUM(orders.total_yen).
    pub orders_net_yen: i64,
    /// Item discounts resolved on the day's order lines.
    pub item_discounts_yen: i64,
    /// Bill discounts resolved on the day's orders.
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
    let order_date = business_date_expr("o.created_at", branch_id);
    let totals: DayOrderTotals = sqlx::query_as(&format!(
        "SELECT COALESCE(SUM(o.total_yen), 0)::bigint AS orders_net_yen, \
                COALESCE(SUM(o.bill_discount_yen), 0)::bigint AS bill_discounts_yen, \
                COUNT(*)::bigint AS order_count, \
                COUNT(*) FILTER (WHERE o.kind = 'dine_in')::bigint AS dine_in_count, \
                COUNT(*) FILTER (WHERE o.kind = 'takeout')::bigint AS takeout_count, \
                COUNT(*) FILTER (WHERE o.entered_by_staff_id IS NOT NULL)::bigint \
                    AS counter_entered_count, \
                0::bigint AS item_discounts_yen \
         FROM orders o \
         WHERE {order_date} = $1 AND o.branch_id = $2 \
           AND o.status NOT IN ('cancelled', 'voided')"
    ))
    .bind(date)
    .bind(branch_id)
    .fetch_one(pool)
    .await?;
    let item_discounts: i64 = sqlx::query_scalar(&format!(
        "SELECT COALESCE(SUM(oi.discount_yen), 0)::bigint \
         FROM order_items oi JOIN orders o ON o.id = oi.order_id \
         WHERE {order_date} = $1 AND o.branch_id = $2 \
           AND o.status NOT IN ('cancelled', 'voided')"
    ))
    .bind(date)
    .bind(branch_id)
    .fetch_one(pool)
    .await?;
    Ok(DayOrderTotals {
        item_discounts_yen: item_discounts,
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
    let capture_date = business_date_expr(CAPTURE_EXPR, branch_id);
    let rows: Vec<MethodTotal> = sqlx::query_as(&format!(
        "SELECT p.method, COALESCE(SUM(p.amount_yen), 0)::bigint AS amount_yen, \
                COUNT(*)::bigint AS payment_count \
         FROM payments p \
         WHERE p.branch_id = $2 AND p.status = 'captured' AND {capture_date} = $1 \
         GROUP BY p.method ORDER BY p.method"
    ))
    .bind(date)
    .bind(branch_id)
    .fetch_all(pool)
    .await?;
    Ok(rows)
}

/// Refund totals for one business date (the refund's own
/// stored business date, design section 5.2).
#[derive(Debug, Default, Clone, sqlx::FromRow)]
pub struct DayRefundTotals {
    /// All refunds of the date, every method.
    pub refunds_yen: i64,
    /// Refund rows of the date.
    pub refund_count: i64,
}

pub async fn day_refund_totals(
    pool: &PgPool,
    branch_id: i64,
    date: NaiveDate,
) -> Result<DayRefundTotals, AppError> {
    let totals: DayRefundTotals = sqlx::query_as(
        "SELECT COALESCE(SUM(amount_yen), 0)::bigint AS refunds_yen, \
                COUNT(*)::bigint AS refund_count \
         FROM refunds WHERE branch_id = $2 AND business_date = $1",
    )
    .bind(date)
    .bind(branch_id)
    .fetch_one(pool)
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

/// Per-rate bases for one business date: order lines grouped
/// by their snapshot rate, each order's bill discount
/// apportioned across its own rate groups pro-rata by value
/// (largest remainder, design section 3.4), refunds of the
/// date subtracted per the returned lines' rates (section
/// 2.4). Session-level bill discounts are not stored per
/// order and are not apportioned here; they still show in
/// the day's payment totals.
pub async fn day_tax_bases(
    pool: &PgPool,
    branch_id: i64,
    date: NaiveDate,
) -> Result<Vec<TaxRateBase>, AppError> {
    let order_date = business_date_expr("o.created_at", branch_id);
    // (order id, rate, post-item-discount line subtotal)
    let line_rows: Vec<(i64, i32, i64)> = sqlx::query_as(&format!(
        "SELECT o.id, oi.tax_rate, COALESCE(SUM(oi.line_total_yen), 0)::bigint \
         FROM order_items oi JOIN orders o ON o.id = oi.order_id \
         WHERE {order_date} = $1 AND o.branch_id = $2 \
           AND o.status NOT IN ('cancelled', 'voided') \
         GROUP BY o.id, oi.tax_rate"
    ))
    .bind(date)
    .bind(branch_id)
    .fetch_all(pool)
    .await?;
    let discount_rows: Vec<(i64, i64)> = sqlx::query_as(&format!(
        "SELECT o.id, o.bill_discount_yen FROM orders o \
         WHERE {order_date} = $1 AND o.branch_id = $2 \
           AND o.status NOT IN ('cancelled', 'voided') \
           AND o.bill_discount_yen > 0"
    ))
    .bind(date)
    .bind(branch_id)
    .fetch_all(pool)
    .await?;
    let discounts: BTreeMap<i64, i64> = discount_rows.into_iter().collect();

    // Group line subtotals per order, then per rate.
    let mut per_order: BTreeMap<i64, Vec<(i32, i64)>> = BTreeMap::new();
    for (order_id, rate, subtotal) in line_rows {
        per_order
            .entry(order_id)
            .or_default()
            .push((rate, subtotal));
    }
    let mut bases: BTreeMap<i32, i64> = BTreeMap::new();
    for (order_id, groups) in per_order {
        let discount = discounts.get(&order_id).copied().unwrap_or(0);
        let shares = apportion_discount(&groups, discount);
        for ((rate, subtotal), share) in groups.iter().zip(shares.iter()) {
            *bases.entry(*rate).or_insert(0) += subtotal - share;
        }
    }

    // Refunds of this date, per returned line's rate.
    let refund_rows: Vec<(i32, i64)> = sqlx::query_as(
        "SELECT oi.tax_rate, COALESCE(SUM(ri.amount_yen), 0)::bigint \
         FROM refund_items ri \
         JOIN refunds r ON r.id = ri.refund_id \
         JOIN order_items oi ON oi.id = ri.order_item_id \
         WHERE r.branch_id = $2 AND r.business_date = $1 \
         GROUP BY oi.tax_rate",
    )
    .bind(date)
    .bind(branch_id)
    .fetch_all(pool)
    .await?;
    for (rate, amount) in refund_rows {
        *bases.entry(rate).or_insert(0) -= amount;
    }

    let mode = crate::models::tax::TaxRounding::configured();
    Ok(bases
        .into_iter()
        .map(|(rate_percent, base_yen)| TaxRateBase {
            rate_percent,
            base_yen,
            tax_yen: crate::models::tax::tax_from_inclusive(base_yen, rate_percent, mode),
        })
        .collect())
}

/// Apportions a bill discount across one order's rate groups
/// pro-rata by value: floor shares, then the residual yen go
/// one at a time to the largest fractional parts, ties broken
/// by higher rate first (design section 3.4).
fn apportion_discount(groups: &[(i32, i64)], discount: i64) -> Vec<i64> {
    let mut shares = vec![0i64; groups.len()];
    if discount <= 0 || groups.is_empty() {
        return shares;
    }
    let total: i64 = groups.iter().map(|(_, subtotal)| *subtotal).sum();
    if total <= 0 {
        return shares;
    }
    let discount = discount.min(total);
    let mut fractions: Vec<(i64, i32, usize)> = Vec::with_capacity(groups.len());
    let mut assigned = 0i64;
    for (idx, (rate, subtotal)) in groups.iter().enumerate() {
        let raw = discount * subtotal;
        shares[idx] = raw / total;
        assigned += shares[idx];
        fractions.push((raw % total, *rate, idx));
    }
    fractions.sort_by(|a, b| b.0.cmp(&a.0).then(b.1.cmp(&a.1)));
    let mut residual = discount - assigned;
    for (_, _, idx) in fractions {
        if residual <= 0 {
            break;
        }
        shares[idx] += 1;
        residual -= 1;
    }
    shares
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
                rc.cash_sales_yen, rc.card_sales_yen, rc.komoju_sales_yen, \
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
    let order_date = business_date_expr("o.created_at", branch_id);
    let rows: Vec<ItemSalesRow> = sqlx::query_as(&format!(
        "WITH sales AS ( \
             SELECT COALESCE(oi.item_id, 0) AS item_id, oi.name AS name, \
                    SUM(oi.quantity)::bigint AS qty_sold, \
                    COALESCE(SUM(oi.line_total_yen + oi.discount_yen), 0)::bigint AS gross_yen, \
                    COALESCE(SUM(oi.discount_yen), 0)::bigint AS item_discounts_yen, \
                    COALESCE(SUM(oi.line_total_yen), 0)::bigint AS net_lines_yen \
             FROM order_items oi JOIN orders o ON o.id = oi.order_id \
             WHERE {order_date} BETWEEN $1 AND $2 AND o.branch_id = $3 \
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

/// One category-sales row over a range.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct CategorySalesRow {
    /// Category name ('Uncategorised' when the item is gone).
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
    let order_date = business_date_expr("o.created_at", branch_id);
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
             WHERE {order_date} BETWEEN $1 AND $2 AND o.branch_id = $3 \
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
    /// Post-discount sales from orders.
    pub gross_yen: i64,
    /// Refunds dated that day.
    pub refunds_yen: i64,
    /// gross - refunds.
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
    let order_date = business_date_expr("o.created_at", branch_id);
    let rows: Vec<RangeDayRow> = sqlx::query_as(&format!(
        "WITH days AS ( \
             SELECT generate_series($1::date, $2::date, '1 day'::interval)::date AS d \
         ), sales AS ( \
             SELECT {order_date} AS d, COUNT(*)::bigint AS order_count, \
                    COALESCE(SUM(o.total_yen), 0)::bigint AS gross_yen \
             FROM orders o \
             WHERE {order_date} BETWEEN $1 AND $2 AND o.branch_id = $3 \
               AND o.status NOT IN ('cancelled', 'voided') \
             GROUP BY {order_date} \
         ), refunds AS ( \
             SELECT business_date AS d, \
                    COALESCE(SUM(amount_yen), 0)::bigint AS refunds_yen \
             FROM refunds WHERE branch_id = $3 AND business_date BETWEEN $1 AND $2 \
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
