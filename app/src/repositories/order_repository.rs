//! Order persistence: placement inserts (transactional),
//! reads, and staff status changes.

use sqlx::PgPool;

use crate::error::AppError;
use crate::models::jst::since_business_day_start_sql;
use crate::models::ordering::{
    LineOption, Order, OrderItem, OrderItemWithOptions, OrderStatusEvent, OrderWithItems,
};

const ORDER_COLUMNS: &str = "id, branch_id, kind, table_session_id, status, total_yen, pickup_number, \
    customer_name, customer_phone, payment_method, entered_by_staff_id, \
    bill_discount_kind, bill_discount_value, bill_discount_yen, bill_discount_label, \
    voided_at, voided_by, cancel_reason, priority, created_at, updated_at";
const ITEM_COLUMNS: &str = "id, item_id, name, name_en, unit_price_yen, quantity, \
    tax_rate, printer_target, line_total_yen, note, discount_kind, discount_value, discount_yen, \
    allergen_tags";

/// One snapshot line to insert at placement, built by the
/// ordering service from the cart and the current master data.
pub struct NewOrderItem {
    /// Master item ID (kept for reporting; snapshots rule);
    /// None for a custom (ad-hoc) register line.
    pub item_id: Option<i64>,
    /// Item name snapshot.
    pub name: String,
    /// Item English name snapshot.
    pub name_en: Option<String>,
    /// Unit price snapshot (options included), whole yen.
    pub unit_price_yen: i64,
    /// How many.
    pub quantity: i32,
    /// Tax class snapshot (percent).
    pub tax_rate: i32,
    /// Line total snapshot, whole yen.
    pub line_total_yen: i64,
    /// Free-text note snapshot.
    pub note: Option<String>,
    /// Print routing of the item at placement.
    pub printer_target: String,
    /// Chosen option snapshots.
    pub options: Vec<LineOption>,
    /// Item discount kind as entered ('yen'/'percent').
    pub discount_kind: Option<String>,
    /// Item discount value as entered (yen or percent).
    pub discount_value: Option<i64>,
    /// Item discount resolved to yen for this line.
    pub discount_yen: i64,
    /// Where the line is consumed ('eat_in' / 'takeout'),
    /// written on every line placed since DV-2; older rows
    /// may be NULL. `tax_rate` above is the EFFECTIVE rate
    /// the item's class gives in this mode.
    pub tax_kind: Option<String>,
}

/// The bill discount of an order being placed (design
/// section 3.4): entered form plus the resolved yen.
pub struct OrderBillDiscount {
    /// 'yen' or 'percent'.
    pub kind: String,
    /// The entered value (yen amount or whole percent).
    pub value: i64,
    /// The resolved discount in yen.
    pub resolved_yen: i64,
    /// The receipt label (coupon name etc.), when given.
    pub label: Option<String>,
}

/// Inserts the order row inside the placement transaction;
/// returns its new ID.
/// The takeout fields of an order being placed (Session 4).
pub struct TakeoutPlacement {
    /// The assigned pickup number.
    pub pickup_number: String,
    /// Customer name.
    pub customer_name: String,
    /// Customer phone.
    pub customer_phone: String,
    /// pickup / komoju.
    pub payment_method: String,
}

#[allow(clippy::too_many_arguments)]
pub async fn insert_order(
    conn: &mut sqlx::PgConnection,
    kind: &str,
    table_session_id: Option<i64>,
    status: &str,
    total_yen: i64,
    takeout: Option<&TakeoutPlacement>,
    entered_by_staff_id: Option<i64>,
    branch_id: i64,
) -> Result<i64, AppError> {
    insert_order_with_discount(
        conn,
        kind,
        table_session_id,
        status,
        total_yen,
        takeout,
        entered_by_staff_id,
        None,
        branch_id,
    )
    .await
}

/// [`insert_order`] with the order's bill discount columns.
#[allow(clippy::too_many_arguments)]
pub async fn insert_order_with_discount(
    conn: &mut sqlx::PgConnection,
    kind: &str,
    table_session_id: Option<i64>,
    status: &str,
    total_yen: i64,
    takeout: Option<&TakeoutPlacement>,
    entered_by_staff_id: Option<i64>,
    bill_discount: Option<&OrderBillDiscount>,
    branch_id: i64,
) -> Result<i64, AppError> {
    let id: i64 = sqlx::query_scalar(
        "INSERT INTO orders (kind, table_session_id, status, total_yen, \
                             pickup_number, customer_name, customer_phone, payment_method, \
                             entered_by_staff_id, bill_discount_kind, bill_discount_value, \
                             bill_discount_yen, bill_discount_label, branch_id) \
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14) RETURNING id",
    )
    .bind(kind)
    .bind(table_session_id)
    .bind(status)
    .bind(total_yen)
    .bind(takeout.map(|t| t.pickup_number.as_str()))
    .bind(takeout.map(|t| t.customer_name.as_str()))
    .bind(takeout.map(|t| t.customer_phone.as_str()))
    .bind(takeout.map(|t| t.payment_method.as_str()))
    .bind(entered_by_staff_id)
    .bind(bill_discount.map(|d| d.kind.as_str()))
    .bind(bill_discount.map(|d| d.value))
    .bind(bill_discount.map(|d| d.resolved_yen).unwrap_or(0))
    .bind(bill_discount.and_then(|d| d.label.as_deref()))
    .bind(branch_id)
    .fetch_one(&mut *conn)
    .await?;
    // W7: the order's birth event — the first row of its
    // status history, written in the placement
    // transaction itself.
    record_status_event_in_tx(conn, id, None, status, entered_by_staff_id).await?;
    Ok(id)
}

/// The next pickup number of the branch's current business
/// date (Part B): a per-branch, per-day counter that only
/// ever goes up, so a number is never handed out twice in a
/// day, even when orders are later removed. Call inside the
/// placement transaction; the row lock serialises
/// concurrent placements.
pub async fn next_pickup_sequence(
    conn: &mut sqlx::PgConnection,
    branch_id: i64,
) -> Result<i64, AppError> {
    let business_date =
        crate::repositories::report_repository::business_date_expr("now()", branch_id);
    let next: i32 = sqlx::query_scalar(&format!(
        "INSERT INTO pickup_sequences (branch_id, business_date, last_number) \
         VALUES ($1, {business_date}, 1) \
         ON CONFLICT (branch_id, business_date) \
         DO UPDATE SET last_number = pickup_sequences.last_number + 1 \
         RETURNING last_number"
    ))
    .bind(branch_id)
    .fetch_one(&mut *conn)
    .await?;
    Ok(i64::from(next))
}

/// Finds today's takeout order by pickup number and phone
/// (the status-page lookup; pickup numbers repeat daily, so
/// the pair plus the day scope identifies the order).
pub async fn find_takeout_for_status(
    pool: &PgPool,
    branch_id: i64,
    pickup_number: &str,
    phone: &str,
) -> Result<Option<Order>, AppError> {
    let today = since_business_day_start_sql("created_at", branch_id);
    let order = sqlx::query_as::<_, Order>(&format!(
        "SELECT {ORDER_COLUMNS} FROM orders
          WHERE kind = 'takeout' AND branch_id = $3
            AND pickup_number = $1 AND customer_phone = $2
            AND {today}
          ORDER BY id DESC LIMIT 1"
    ))
    .bind(pickup_number)
    .bind(phone)
    .bind(branch_id)
    .fetch_optional(pool)
    .await?;
    Ok(order)
}

/// Inserts one snapshot line (and its options) inside the
/// placement transaction.
pub async fn insert_order_item(
    conn: &mut sqlx::PgConnection,
    order_id: i64,
    item: &NewOrderItem,
) -> Result<(), AppError> {
    let item_id: i64 = sqlx::query_scalar(
        "INSERT INTO order_items \
         (order_id, item_id, name, name_en, unit_price_yen, quantity, tax_rate, \
          line_total_yen, note, printer_target, discount_kind, discount_value, discount_yen, \
          tax_kind, allergen_tags) \
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, \
                 COALESCE((SELECT ARRAY(SELECT tag FROM unnest(m.diet_tags) AS tag \
                                        WHERE tag <> ALL (ARRAY['vegetarian', 'spicy'])) \
                           FROM menu_items m WHERE m.id = $2), '{}')) \
         RETURNING id",
    )
    .bind(order_id)
    .bind(item.item_id)
    .bind(&item.name)
    .bind(&item.name_en)
    .bind(item.unit_price_yen)
    .bind(item.quantity)
    .bind(item.tax_rate)
    .bind(item.line_total_yen)
    .bind(&item.note)
    .bind(&item.printer_target)
    .bind(item.discount_kind.as_deref())
    .bind(item.discount_value)
    .bind(item.discount_yen)
    .bind(item.tax_kind.as_deref())
    .fetch_one(&mut *conn)
    .await?;
    for option in &item.options {
        sqlx::query(
            "INSERT INTO order_item_options \
             (order_item_id, option_name, value_name, price_delta_yen, \
              option_name_en, value_name_en) \
             VALUES ($1, $2, $3, $4, $5, $6)",
        )
        .bind(item_id)
        .bind(&option.option_name)
        .bind(&option.value_name)
        .bind(option.price_delta_yen)
        .bind(option.option_name_en.as_deref())
        .bind(option.value_name_en.as_deref())
        .execute(&mut *conn)
        .await?;
    }
    Ok(())
}

/// Loads an order with its snapshot lines.
pub async fn find_with_items(pool: &PgPool, id: i64) -> Result<Option<OrderWithItems>, AppError> {
    let order =
        sqlx::query_as::<_, Order>(&format!("SELECT {ORDER_COLUMNS} FROM orders WHERE id = $1"))
            .bind(id)
            .fetch_optional(pool)
            .await?;
    let Some(order) = order else {
        return Ok(None);
    };
    let items = list_items(pool, order.id).await?;
    Ok(Some(OrderWithItems { order, items }))
}

/// The snapshot lines of one order, with their options.
pub async fn list_items(
    pool: &PgPool,
    order_id: i64,
) -> Result<Vec<OrderItemWithOptions>, AppError> {
    let items = sqlx::query_as::<_, OrderItem>(&format!(
        "SELECT {ITEM_COLUMNS} FROM order_items WHERE order_id = $1 ORDER BY id"
    ))
    .bind(order_id)
    .fetch_all(pool)
    .await?;
    let mut result = Vec::new();
    for item in items {
        let options = sqlx::query_as::<_, LineOption>(
            "SELECT 0::BIGINT AS option_value_id, option_name, value_name, price_delta_yen, \
                    option_name_en, value_name_en \
             FROM order_item_options WHERE order_item_id = $1 ORDER BY id",
        )
        .bind(item.id)
        .fetch_all(pool)
        .await?;
        result.push(OrderItemWithOptions { item, options });
    }
    Ok(result)
}

/// Every order of one table session, oldest first (the bill
/// and the history both read rounds in placement order).
/// The distinct menu items a session has ordered, in
/// rail order (newest round first, lines in their stored
/// order, first sighting wins) — ONE query for the menu
/// page's recently-ordered rail (D7; was one list_items
/// call per past order, each itself N+1).
pub async fn recent_item_ids(pool: &PgPool, table_session_id: i64) -> Result<Vec<i64>, AppError> {
    let rows: Vec<(i64,)> = sqlx::query_as(
        "SELECT oi.item_id FROM order_items oi \
         JOIN orders o ON o.id = oi.order_id \
         WHERE o.table_session_id = $1 AND oi.item_id IS NOT NULL \
         ORDER BY o.id DESC, oi.id",
    )
    .bind(table_session_id)
    .fetch_all(pool)
    .await?;
    let mut ids: Vec<i64> = Vec::new();
    for (item_id,) in rows {
        if !ids.contains(&item_id) {
            ids.push(item_id);
        }
    }
    Ok(ids)
}

pub async fn list_for_table_session(
    db: impl sqlx::PgExecutor<'_>,
    table_session_id: i64,
) -> Result<Vec<Order>, AppError> {
    let orders = sqlx::query_as::<_, Order>(&format!(
        "SELECT {ORDER_COLUMNS} FROM orders WHERE table_session_id = $1 ORDER BY id"
    ))
    .bind(table_session_id)
    .fetch_all(db)
    .await?;
    Ok(orders)
}

/// One row of the staff orders list: the order plus its table
/// label when it is a dine-in order.
#[derive(Debug, sqlx::FromRow)]
pub struct StaffOrderRow {
    /// The staff member who entered the order at the
    /// counter, when it was not a phone order.
    pub entered_by_staff_id: Option<i64>,
    /// That staff member's display name (the board
    /// label's text).
    pub entered_by_name: Option<String>,
    /// Order ID.
    pub id: i64,
    /// "dine_in" or "takeout".
    pub kind: String,
    /// The table session, for dine-in rows.
    pub table_session_id: Option<i64>,
    /// The dining table's label, for dine-in rows.
    pub table_label: Option<String>,
    /// The pickup number, for takeout rows.
    pub pickup_number: Option<String>,
    /// How a takeout order is paid (RP-08): "pickup" or
    /// "komoju"; NULL for dine-in rows.
    pub payment_method: Option<String>,
    /// Customer name (takeout rows), for the kitchen and
    /// service cards.
    pub customer_name: Option<String>,
    /// Lifecycle status.
    pub status: String,
    /// Staff-set urgency flag (W7): "normal" or "urgent".
    pub priority: String,
    /// Snapshot total, whole yen.
    pub total_yen: i64,
    /// When the order was placed.
    pub created_at: chrono::DateTime<chrono::Utc>,
}

/// The today filter shared by the staff floor list and its
/// count: the branch's current business date (ROB-3), with the kind / status /
/// table-session refinements. A NULL status hides
/// awaiting_payment (prepay orders are not the floor's
/// business until they are paid and placed).
fn today_where(branch_id: i64) -> String {
    format!(
        "{} \
 AND ($1::TEXT IS NULL OR o.kind = $1) \
 AND (($2::TEXT IS NULL AND o.status <> 'awaiting_payment') OR o.status = $2) \
 AND ($3::BIGINT IS NULL OR o.table_session_id = $3) \
 AND ($7::TEXT IS NULL OR o.pickup_number ILIKE '%' || $7 || '%' \
      OR o.customer_phone LIKE '%' || $7 \
      OR ($7 ~ '^[0-9]+$' AND o.id = $7::BIGINT))",
        since_business_day_start_sql("o.created_at", branch_id)
    )
}

/// How many of today's orders match the floor filters
/// (the pager's total).
pub async fn count_today(
    pool: &PgPool,
    branch_id: i64,
    kind: Option<&str>,
    status: Option<&str>,
    table_session_id: Option<i64>,
    search: Option<&str>,
) -> Result<i64, AppError> {
    let today = today_where(branch_id);
    let count: i64 = sqlx::query_scalar(&format!(
        "SELECT count(*) FROM orders o WHERE {today} AND o.branch_id = $4"
    ))
    .bind(kind)
    .bind(status)
    .bind(table_session_id)
    .bind(branch_id)
    .bind(None::<i64>)
    .bind(None::<i64>)
    .bind(search)
    .fetch_one(pool)
    .await?;
    Ok(count)
}

/// The board's tab counts over every matching order, not
/// just the rendered page (DV-8): (in flight, printing
/// problems). Same filters as [`count_today`].
pub async fn count_today_tabs(
    pool: &PgPool,
    branch_id: i64,
    kind: Option<&str>,
    status: Option<&str>,
    table_session_id: Option<i64>,
    search: Option<&str>,
) -> Result<(i64, i64), AppError> {
    let today = today_where(branch_id);
    let counts: (i64, i64) = sqlx::query_as(&format!(
        "SELECT \
           count(*) FILTER (WHERE o.status NOT IN ('served', 'picked_up', 'cancelled', 'voided')), \
           count(*) FILTER (WHERE EXISTS (SELECT 1 FROM print_jobs j \
                                          WHERE j.order_id = o.id AND {failed})) \
         FROM orders o WHERE {today} AND o.branch_id = $4",
        failed = crate::repositories::print_job_repository::UNRESOLVED_FAILED
    ))
    .bind(kind)
    .bind(status)
    .bind(table_session_id)
    .bind(branch_id)
    .bind(None::<i64>)
    .bind(None::<i64>)
    .bind(search)
    .fetch_one(pool)
    .await?;
    Ok(counts)
}

/// Per-status counts of today's orders for the board's
/// stat chips: the dashboard's status mapping
/// (dashboard_repository::status_counts) over the
/// board's own day scope and filters — kind, table and
/// search apply; the status filter does not, so the
/// chips explain the full distribution the filter is
/// choosing from.
#[derive(Debug, Default, Clone, sqlx::FromRow)]
pub struct TodayStatusCounts {
    /// Orders placed, not yet cooking.
    pub pending: i64,
    /// Orders cooking.
    pub preparing: i64,
    /// Orders ready to serve / pick up.
    pub ready: i64,
    /// Orders served or picked up.
    pub completed: i64,
    /// Orders cancelled or voided.
    pub cancelled: i64,
}

/// Counts today's orders by status group for one branch.
pub async fn count_today_by_status(
    pool: &PgPool,
    branch_id: i64,
    kind: Option<&str>,
    table_session_id: Option<i64>,
    search: Option<&str>,
) -> Result<TodayStatusCounts, AppError> {
    let today = since_business_day_start_sql("o.created_at", branch_id);
    let counts: TodayStatusCounts = sqlx::query_as(&format!(
        "SELECT COUNT(*) FILTER (WHERE o.status = 'placed')::bigint AS pending, \
                COUNT(*) FILTER (WHERE o.status = 'cooking')::bigint AS preparing, \
                COUNT(*) FILTER (WHERE o.status = 'ready')::bigint AS ready, \
                COUNT(*) FILTER (WHERE o.status IN ('served', 'picked_up'))::bigint AS completed, \
                COUNT(*) FILTER (WHERE o.status IN ('cancelled', 'voided'))::bigint AS cancelled \
         FROM orders o \
         WHERE {today} \
           AND o.branch_id = $3 \
           AND ($1::TEXT IS NULL OR o.kind = $1) \
           AND ($2::BIGINT IS NULL OR o.table_session_id = $2) \
           AND ($4::TEXT IS NULL OR o.pickup_number ILIKE '%' || $4 || '%' \
                OR o.customer_phone LIKE '%' || $4 \
                OR ($4 ~ '^[0-9]+$' AND o.id = $4::BIGINT))",
    ))
    .bind(kind)
    .bind(table_session_id)
    .bind(branch_id)
    .bind(search)
    .fetch_one(pool)
    .await?;
    Ok(counts)
}

/// One page of today's orders for the staff floor,
/// newest first.
#[allow(clippy::too_many_arguments)]
pub async fn list_today_paged(
    pool: &PgPool,
    branch_id: i64,
    kind: Option<&str>,
    status: Option<&str>,
    table_session_id: Option<i64>,
    limit: i64,
    offset: i64,
    search: Option<&str>,
) -> Result<Vec<StaffOrderRow>, AppError> {
    let today = today_where(branch_id);
    let rows = sqlx::query_as::<_, StaffOrderRow>(&format!(
        "SELECT o.id, o.kind, o.table_session_id, o.pickup_number, o.payment_method, dt.label AS table_label, \
         o.status, o.priority, o.total_yen, o.created_at, o.customer_name, \
         o.entered_by_staff_id, s.display_name AS entered_by_name \
         FROM orders o \
         LEFT JOIN table_sessions ts ON ts.id = o.table_session_id \
         LEFT JOIN dining_tables dt ON dt.id = ts.table_id \
         LEFT JOIN staff s ON s.id = o.entered_by_staff_id \
         WHERE {today} AND o.branch_id = $6 \
         ORDER BY o.id DESC LIMIT $4 OFFSET $5"
    ))
    .bind(kind)
    .bind(status)
    .bind(table_session_id)
    .bind(limit)
    .bind(offset)
    .bind(branch_id)
    .bind(search)
    .fetch_all(pool)
    .await?;
    Ok(rows)
}

/// The (table session, label) pairs that have orders
/// today — the floor's table-filter options, from ONE
/// DISTINCT query instead of a second full list (D3).
pub async fn list_today_table_options(
    pool: &PgPool,
    branch_id: i64,
) -> Result<Vec<(i64, String)>, AppError> {
    let today = since_business_day_start_sql("o.created_at", branch_id);
    let rows: Vec<(i64, String)> = sqlx::query_as(&format!(
        "SELECT DISTINCT o.table_session_id, dt.label \
         FROM orders o \
         JOIN table_sessions ts ON ts.id = o.table_session_id \
         JOIN dining_tables dt ON dt.id = ts.table_id \
         WHERE o.branch_id = $1
           AND {today} \
         ORDER BY o.table_session_id DESC",
    ))
    .bind(branch_id)
    .fetch_all(pool)
    .await?;
    Ok(rows)
}

/// The snapshot lines of MANY orders at once (D2): two
/// ANY(…) queries — one for the items, one for their
/// options — grouped by order in memory. The per-order
/// `list_items` loop made the billing list cost
/// orders × (1 + items) round trips.
pub async fn list_items_for_orders(
    pool: &PgPool,
    order_ids: &[i64],
) -> Result<std::collections::HashMap<i64, Vec<OrderItemWithOptions>>, AppError> {
    if order_ids.is_empty() {
        return Ok(std::collections::HashMap::new());
    }
    let mut conn = pool.acquire().await?;
    list_items_for_orders_on(&mut conn, order_ids).await
}

/// [`list_items_for_orders`] on one connection, for reads
/// inside a transaction (app review M1).
pub async fn list_items_for_orders_on(
    conn: &mut sqlx::PgConnection,
    order_ids: &[i64],
) -> Result<std::collections::HashMap<i64, Vec<OrderItemWithOptions>>, AppError> {
    let mut by_order: std::collections::HashMap<i64, Vec<OrderItemWithOptions>> =
        std::collections::HashMap::new();
    if order_ids.is_empty() {
        return Ok(by_order);
    }
    #[derive(sqlx::FromRow)]
    struct ItemRow {
        order_id: i64,
        #[sqlx(flatten)]
        item: OrderItem,
    }
    let item_rows = sqlx::query_as::<_, ItemRow>(&format!(
        "SELECT order_id, {ITEM_COLUMNS} FROM order_items \
         WHERE order_id = ANY($1) ORDER BY order_id, id"
    ))
    .bind(order_ids)
    .fetch_all(&mut *conn)
    .await?;
    let item_ids: Vec<i64> = item_rows.iter().map(|row| row.item.id).collect();
    #[derive(sqlx::FromRow)]
    struct OptionRow {
        order_item_id: i64,
        option_name: String,
        value_name: String,
        price_delta_yen: i64,
        option_name_en: Option<String>,
        value_name_en: Option<String>,
    }
    let option_rows = sqlx::query_as::<_, OptionRow>(
        "SELECT order_item_id, option_name, value_name, price_delta_yen, \
                option_name_en, value_name_en \
         FROM order_item_options WHERE order_item_id = ANY($1) ORDER BY id",
    )
    .bind(&item_ids)
    .fetch_all(&mut *conn)
    .await?;
    let mut options_by_item: std::collections::HashMap<i64, Vec<LineOption>> =
        std::collections::HashMap::new();
    for row in option_rows {
        options_by_item
            .entry(row.order_item_id)
            .or_default()
            .push(LineOption {
                option_value_id: 0,
                option_name: row.option_name,
                value_name: row.value_name,
                price_delta_yen: row.price_delta_yen,
                option_name_en: row.option_name_en,
                value_name_en: row.value_name_en,
            });
    }
    for row in item_rows {
        let options = options_by_item.remove(&row.item.id).unwrap_or_default();
        by_order
            .entry(row.order_id)
            .or_default()
            .push(OrderItemWithOptions {
                item: row.item,
                options,
            });
    }
    Ok(by_order)
}

/// Today's takeout orders placed under one phone number,
/// newest first (the takeout regular's history: the status
/// page recognises a returning phone by the number it
/// ordered with - no account, by the phone-only rule).
pub async fn list_today_by_phone(
    pool: &PgPool,
    branch_id: i64,
    phone: &str,
) -> Result<Vec<Order>, AppError> {
    let today = since_business_day_start_sql("created_at", branch_id);
    let orders = sqlx::query_as::<_, Order>(&format!(
        "SELECT {ORDER_COLUMNS} FROM orders \
         WHERE kind = 'takeout' AND branch_id = $2 AND customer_phone = $1 \
         AND {today} \
         ORDER BY id DESC"
    ))
    .bind(phone)
    .bind(branch_id)
    .fetch_all(pool)
    .await?;
    Ok(orders)
}

/// One order by ID (no lines).
pub async fn find(pool: &PgPool, id: i64) -> Result<Option<Order>, AppError> {
    let order =
        sqlx::query_as::<_, Order>(&format!("SELECT {ORDER_COLUMNS} FROM orders WHERE id = $1"))
            .bind(id)
            .fetch_optional(pool)
            .await?;
    Ok(order)
}

/// Moves an order to a new status, stamping the acting staff.
/// Moves an order to `status` ONLY from `expected` (M9):
/// the conditional write is the race guard — two staff
/// actions (or a staff action and the sweeper) cannot both
/// win on a stale read. Returns whether the row moved.
pub async fn set_status(
    pool: &PgPool,
    id: i64,
    expected: &str,
    status: &str,
    updated_by: Option<i64>,
) -> Result<bool, AppError> {
    let mut tx = pool.begin().await?;
    let done = sqlx::query(
        "UPDATE orders SET status = $2, updated_by = $3 \
         WHERE id = $1 AND status = $4",
    )
    .bind(id)
    .bind(status)
    .bind(updated_by)
    .bind(expected)
    .execute(&mut *tx)
    .await?;
    if done.rows_affected() != 1 {
        tx.rollback().await?;
        return Ok(false);
    }
    // W7: the move and its history row commit together.
    record_status_event_in_tx(&mut tx, id, Some(expected), status, updated_by).await?;
    tx.commit().await?;
    Ok(true)
}

/// Records one status transition in the caller's
/// transaction (W7): the append-only history row for a
/// move, with the branch read off the order itself. The
/// status writers (set_status, the void paths, the
/// capture/sweeper moves) call this so no transition can
/// happen off the record.
pub async fn record_status_event_in_tx(
    conn: &mut sqlx::PgConnection,
    order_id: i64,
    from_status: Option<&str>,
    to_status: &str,
    staff_id: Option<i64>,
) -> Result<(), AppError> {
    sqlx::query(
        "INSERT INTO order_status_events \
             (order_id, branch_id, from_status, to_status, staff_id) \
         SELECT id, branch_id, $2, $3, $4 FROM orders WHERE id = $1",
    )
    .bind(order_id)
    .bind(from_status)
    .bind(to_status)
    .bind(staff_id)
    .execute(&mut *conn)
    .await?;
    Ok(())
}

/// The session's bill total inside a transaction: the sum
/// of its non-cancelled orders (the live figure; callers
/// prefer the session's frozen total when one is set).
pub async fn total_for_session_in_tx(
    tx: &mut sqlx::PgConnection,
    table_session_id: i64,
) -> Result<i64, AppError> {
    let total: i64 = sqlx::query_scalar(
        "SELECT COALESCE(SUM(total_yen)::BIGINT, 0) FROM orders
          WHERE table_session_id = $1 AND status NOT IN ('cancelled', 'voided')",
    )
    .bind(table_session_id)
    .fetch_one(&mut *tx)
    .await?;
    Ok(total)
}

/// The same conditional write inside the caller's
/// transaction (M9), for writers that must move companion
/// rows atomically; returns whether the row moved.
pub async fn set_status_in_tx(
    conn: &mut sqlx::PgConnection,
    id: i64,
    expected: &str,
    status: &str,
    updated_by: Option<i64>,
) -> Result<bool, AppError> {
    let done = sqlx::query(
        "UPDATE orders SET status = $2, updated_by = $3 \
         WHERE id = $1 AND status = $4",
    )
    .bind(id)
    .bind(status)
    .bind(updated_by)
    .bind(expected)
    .execute(&mut *conn)
    .await?;
    if done.rows_affected() == 1 {
        record_status_event_in_tx(conn, id, Some(expected), status, updated_by).await?;
        return Ok(true);
    }
    Ok(false)
}

/// Persists the cancellation reason on an order inside the
/// caller's transaction (the cancel's companion write).
pub async fn set_cancel_reason_in_tx(
    conn: &mut sqlx::PgConnection,
    id: i64,
    reason: &str,
) -> Result<(), AppError> {
    sqlx::query("UPDATE orders SET cancel_reason = $2 WHERE id = $1")
        .bind(id)
        .bind(reason)
        .execute(&mut *conn)
        .await?;
    Ok(())
}

/// The status history of MANY orders at once (W7): the
/// board, KDS and service views derive preparation
/// durations from these rows without a per-order query.
pub async fn list_status_events_for_orders(
    pool: &PgPool,
    order_ids: &[i64],
) -> Result<std::collections::HashMap<i64, Vec<OrderStatusEvent>>, AppError> {
    let mut by_order: std::collections::HashMap<i64, Vec<OrderStatusEvent>> =
        std::collections::HashMap::new();
    if order_ids.is_empty() {
        return Ok(by_order);
    }
    let events = sqlx::query_as::<_, OrderStatusEvent>(
        "SELECT id, order_id, branch_id, from_status, to_status, staff_id, created_at \
         FROM order_status_events WHERE order_id = ANY($1) ORDER BY order_id, created_at, id",
    )
    .bind(order_ids)
    .fetch_all(pool)
    .await?;
    for event in events {
        by_order.entry(event.order_id).or_default().push(event);
    }
    Ok(by_order)
}

/// Open floor orders created before `before` (the
/// KDS leftovers strip, HTMX build): the same row
/// shape as [`list_floor_orders`] without its
/// business-date floor, so an order left open from a
/// previous business date stays visible — in the strip,
/// never mixed into today's columns. `before` is the
/// same boundary the columns use (`all_day::business_day_start`).
pub async fn list_open_orders_before(
    pool: &PgPool,
    branch_id: i64,
    statuses: &[&str],
    before: chrono::DateTime<chrono::Utc>,
) -> Result<Vec<StaffOrderRow>, AppError> {
    let rows = sqlx::query_as::<_, StaffOrderRow>(
        "SELECT o.id, o.kind, o.table_session_id, o.pickup_number, o.payment_method, \
         dt.label AS table_label, o.status, o.priority, o.total_yen, o.created_at, \
         o.customer_name, o.entered_by_staff_id, s.display_name AS entered_by_name \
         FROM orders o \
         LEFT JOIN table_sessions ts ON ts.id = o.table_session_id \
         LEFT JOIN dining_tables dt ON dt.id = ts.table_id \
         LEFT JOIN staff s ON s.id = o.entered_by_staff_id \
         WHERE o.branch_id = $1 AND o.status = ANY($2) \
           AND o.created_at < $3 \
         ORDER BY (o.priority = 'urgent') DESC, o.created_at ASC, o.id ASC",
    )
    .bind(branch_id)
    .bind(statuses)
    .bind(before)
    .fetch_all(pool)
    .await?;
    Ok(rows)
}

/// Today's orders of one branch in the given statuses, for
/// the live work screens (W7 KDS + service view): the current
/// business date (ROB-3), urgent first, then oldest first —
/// waiting time is the priority on a live board.
pub async fn list_floor_orders(
    pool: &PgPool,
    branch_id: i64,
    statuses: &[&str],
) -> Result<Vec<StaffOrderRow>, AppError> {
    let today = since_business_day_start_sql("o.created_at", branch_id);
    let rows = sqlx::query_as::<_, StaffOrderRow>(&format!(
        "SELECT o.id, o.kind, o.table_session_id, o.pickup_number, o.payment_method, \
         dt.label AS table_label, o.status, o.priority, o.total_yen, o.created_at, \
         o.customer_name, o.entered_by_staff_id, s.display_name AS entered_by_name \
         FROM orders o \
         LEFT JOIN table_sessions ts ON ts.id = o.table_session_id \
         LEFT JOIN dining_tables dt ON dt.id = ts.table_id \
         LEFT JOIN staff s ON s.id = o.entered_by_staff_id \
         WHERE o.branch_id = $1 AND o.status = ANY($2) \
           AND {today} \
         ORDER BY (o.priority = 'urgent') DESC, o.created_at ASC, o.id ASC",
    ))
    .bind(branch_id)
    .bind(statuses)
    .fetch_all(pool)
    .await?;
    Ok(rows)
}

/// Sets the staff urgency flag on one order (W7);
/// returns whether the row exists.
pub async fn set_priority(pool: &PgPool, id: i64, priority: &str) -> Result<bool, AppError> {
    let done = sqlx::query("UPDATE orders SET priority = $2 WHERE id = $1")
        .bind(id)
        .bind(priority)
        .execute(pool)
        .await?;
    Ok(done.rows_affected() == 1)
}

/// UX-C8: how many orders a table session has placed since a
/// moment (an Undo is refused once the cart it would refill
/// has been placed).
pub async fn session_orders_since(
    pool: &PgPool,
    table_session_id: i64,
    since: chrono::DateTime<chrono::Utc>,
) -> Result<i64, AppError> {
    let count: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM orders WHERE table_session_id = $1 AND created_at >= $2",
    )
    .bind(table_session_id)
    .bind(since)
    .fetch_one(pool)
    .await?;
    Ok(count)
}
