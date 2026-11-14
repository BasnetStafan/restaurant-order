//! Order persistence: placement inserts (transactional),
//! reads, and staff status changes.

use sqlx::PgPool;

use crate::error::AppError;
use crate::models::ordering::{LineOption, Order, OrderItem, OrderItemWithOptions, OrderWithItems};

const ORDER_COLUMNS: &str = "id, kind, table_session_id, status, total_yen, pickup_number, \
    customer_name, customer_phone, payment_method, created_at, updated_at";
const ITEM_COLUMNS: &str = "id, item_id, name, name_en, unit_price_yen, quantity, \
    tax_rate, printer_target, line_total_yen, note";

/// One snapshot line to insert at placement, built by the
/// ordering service from the cart and the current master data.
pub struct NewOrderItem {
    /// Master item ID (kept for reporting; snapshots rule).
    pub item_id: i64,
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

pub async fn insert_order(
    conn: &mut sqlx::PgConnection,
    kind: &str,
    table_session_id: Option<i64>,
    status: &str,
    total_yen: i64,
    takeout: Option<&TakeoutPlacement>,
) -> Result<i64, AppError> {
    let id: i64 = sqlx::query_scalar(
        "INSERT INTO orders (kind, table_session_id, status, total_yen, \
                             pickup_number, customer_name, customer_phone, payment_method) \
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8) RETURNING id",
    )
    .bind(kind)
    .bind(table_session_id)
    .bind(status)
    .bind(total_yen)
    .bind(takeout.map(|t| t.pickup_number.as_str()))
    .bind(takeout.map(|t| t.customer_name.as_str()))
    .bind(takeout.map(|t| t.customer_phone.as_str()))
    .bind(takeout.map(|t| t.payment_method.as_str()))
    .fetch_one(&mut *conn)
    .await?;
    Ok(id)
}

/// Counts today's takeout orders (JST day) — the pickup
/// sequence base. Call inside the placement transaction,
/// under the advisory lock, so the number stays unique.
pub async fn count_todays_takeout(conn: &mut sqlx::PgConnection) -> Result<i64, AppError> {
    let count: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM orders
          WHERE kind = 'takeout'
            AND created_at >= (date_trunc('day', now() AT TIME ZONE 'Asia/Tokyo')
                               AT TIME ZONE 'Asia/Tokyo')",
    )
    .fetch_one(&mut *conn)
    .await?;
    Ok(count)
}

/// Finds today's takeout order by pickup number and phone
/// (the status-page lookup; pickup numbers repeat daily, so
/// the pair plus the day scope identifies the order).
pub async fn find_takeout_for_status(
    pool: &PgPool,
    pickup_number: &str,
    phone: &str,
) -> Result<Option<Order>, AppError> {
    let order = sqlx::query_as::<_, Order>(&format!(
        "SELECT {ORDER_COLUMNS} FROM orders
          WHERE kind = 'takeout' AND pickup_number = $1 AND customer_phone = $2
            AND created_at >= (date_trunc('day', now() AT TIME ZONE 'Asia/Tokyo')
                               AT TIME ZONE 'Asia/Tokyo')
          ORDER BY id DESC LIMIT 1"
    ))
    .bind(pickup_number)
    .bind(phone)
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
          line_total_yen, note, printer_target) \
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10) RETURNING id",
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
    .fetch_one(&mut *conn)
    .await?;
    for option in &item.options {
        sqlx::query(
            "INSERT INTO order_item_options \
             (order_item_id, option_name, value_name, price_delta_yen) \
             VALUES ($1, $2, $3, $4)",
        )
        .bind(item_id)
        .bind(&option.option_name)
        .bind(&option.value_name)
        .bind(option.price_delta_yen)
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
            "SELECT 0::BIGINT AS option_value_id, option_name, value_name, price_delta_yen \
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
pub async fn list_for_table_session(
    pool: &PgPool,
    table_session_id: i64,
) -> Result<Vec<Order>, AppError> {
    let orders = sqlx::query_as::<_, Order>(&format!(
        "SELECT {ORDER_COLUMNS} FROM orders WHERE table_session_id = $1 ORDER BY id"
    ))
    .bind(table_session_id)
    .fetch_all(pool)
    .await?;
    Ok(orders)
}

/// One row of the staff orders list: the order plus its table
/// label when it is a dine-in order.
#[derive(Debug, sqlx::FromRow)]
pub struct StaffOrderRow {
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
    /// Lifecycle status.
    pub status: String,
    /// Snapshot total, whole yen.
    pub total_yen: i64,
    /// When placed.
    pub created_at: chrono::DateTime<chrono::Utc>,
}

/// Today's orders for the staff list (JST day boundary),
/// optionally narrowed by kind, status or table session.
pub async fn list_today(
    pool: &PgPool,
    kind: Option<&str>,
    status: Option<&str>,
    table_session_id: Option<i64>,
) -> Result<Vec<StaffOrderRow>, AppError> {
    let rows = sqlx::query_as::<_, StaffOrderRow>(
        "SELECT o.id, o.kind, o.table_session_id, o.pickup_number, dt.label AS table_label, \
         o.status, o.total_yen, o.created_at \
         FROM orders o \
         LEFT JOIN table_sessions ts ON ts.id = o.table_session_id \
         LEFT JOIN dining_tables dt ON dt.id = ts.table_id \
         WHERE o.created_at >= date_trunc('day', now() AT TIME ZONE 'Asia/Tokyo') \
             AT TIME ZONE 'Asia/Tokyo' \
         AND ($1::TEXT IS NULL OR o.kind = $1) \
         AND (($2::TEXT IS NULL AND o.status <> 'awaiting_payment') OR o.status = $2) \
         AND ($3::BIGINT IS NULL OR o.table_session_id = $3) \
         ORDER BY o.id DESC",
    )
    .bind(kind)
    .bind(status)
    .bind(table_session_id)
    .fetch_all(pool)
    .await?;
    Ok(rows)
}

/// Today's takeout orders placed under one phone number,
/// newest first (the takeout regular's history: the status
/// page recognises a returning phone by the number it
/// ordered with - no account, by the phone-only rule).
pub async fn list_today_by_phone(pool: &PgPool, phone: &str) -> Result<Vec<Order>, AppError> {
    let orders = sqlx::query_as::<_, Order>(&format!(
        "SELECT {ORDER_COLUMNS} FROM orders \
         WHERE kind = 'takeout' AND customer_phone = $1 \
         AND created_at >= date_trunc('day', now() AT TIME ZONE 'Asia/Tokyo') \
             AT TIME ZONE 'Asia/Tokyo' \
         ORDER BY id DESC"
    ))
    .bind(phone)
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
pub async fn set_status(
    pool: &PgPool,
    id: i64,
    status: &str,
    updated_by: Option<i64>,
) -> Result<(), AppError> {
    sqlx::query("UPDATE orders SET status = $2, updated_by = $3 WHERE id = $1")
        .bind(id)
        .bind(status)
        .bind(updated_by)
        .execute(pool)
        .await?;
    Ok(())
}
