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
    voided_at, voided_by, cancel_reason, split_from, priority, created_at, updated_at";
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
            AND pickup_number = $1 AND customer_phone = $2 AND split_from IS NULL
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

/// The columns of a [`StaffOrderRow`], over `orders o` and
/// [`STAFF_ROW_JOINS`].
const STAFF_ROW_COLUMNS: &str = "o.id, o.kind, o.table_session_id, o.pickup_number, \
     o.payment_method, dt.label AS table_label, o.status, o.priority, o.total_yen, \
     o.created_at, o.customer_name, o.entered_by_staff_id, s.display_name AS entered_by_name";

/// The joins behind [`STAFF_ROW_COLUMNS`].
const STAFF_ROW_JOINS: &str = "LEFT JOIN table_sessions ts ON ts.id = o.table_session_id \
     LEFT JOIN dining_tables dt ON dt.id = ts.table_id \
     LEFT JOIN staff s ON s.id = o.entered_by_staff_id";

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

/// An order (alias `o`) with nothing for the kitchen: every
/// line is prepared at the counter. The kitchen display never
/// shows it, so the floor looks after it (Service).
const COUNTER_ONLY: &str = "NOT EXISTS (SELECT 1 FROM order_items oi \
     WHERE oi.order_id = o.id AND oi.printer_target = 'kitchen')";

/// The order-id branch of the board's search; 18 digits always
/// fit a BIGINT, so a longer number finds nothing instead of
/// failing the cast.
const ID_SEARCH: &str = "^[0-9]{1,18}$";

/// The board's role preset (UX-K6): which of today's orders it
/// lists. It is applied by the query, never to a rendered page,
/// so no matching order hides on a later page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BoardPreset {
    /// Every order.
    All,
    /// What the kitchen owes: placed and cooking.
    Kitchen,
    /// What the floor owes: ready, dine-in cooking, and the
    /// orders with nothing for the kitchen from placement.
    Service,
}

impl BoardPreset {
    /// The preset of a request value; None for anything else.
    pub fn parse(raw: &str) -> Option<Self> {
        match raw {
            "all" => Some(Self::All),
            "kitchen" => Some(Self::Kitchen),
            "service" => Some(Self::Service),
            _ => None,
        }
    }

    /// The request value.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::All => "all",
            Self::Kitchen => "kitchen",
            Self::Service => "service",
        }
    }

    /// The SQL condition on `o`.
    fn sql(self) -> String {
        match self {
            Self::All => "TRUE".to_string(),
            Self::Kitchen => {
                format!("(o.status IN ('placed', 'cooking') AND NOT ({COUNTER_ONLY}))")
            }
            Self::Service => format!(
                "(o.status = 'ready' OR (o.kind = 'dine_in' AND o.status = 'cooking') \
                  OR (o.status IN ('placed', 'cooking') AND {COUNTER_ONLY}))"
            ),
        }
    }
}

/// The board's view tab, applied by the query like the preset.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BoardTab {
    /// Every order of the preset.
    All,
    /// Orders still being worked.
    InFlight,
    /// Orders with an unresolved failed print job.
    Print,
}

impl BoardTab {
    /// The tab of a request value; All for anything else.
    pub fn parse(raw: &str) -> Self {
        match raw {
            "inflight" => Self::InFlight,
            "print" => Self::Print,
            _ => Self::All,
        }
    }

    /// The request value.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::All => "all",
            Self::InFlight => "inflight",
            Self::Print => "print",
        }
    }

    /// The SQL condition on `o`.
    fn sql(self) -> String {
        match self {
            Self::All => "TRUE".to_string(),
            Self::InFlight => {
                "o.status NOT IN ('served', 'picked_up', 'cancelled', 'voided')".to_string()
            }
            Self::Print => format!(
                "EXISTS (SELECT 1 FROM print_jobs j WHERE j.order_id = o.id AND {})",
                crate::repositories::print_job_repository::UNRESOLVED_FAILED
            ),
        }
    }
}

/// The board's filters: the form's (kind, status, table,
/// search) and the role preset.
#[derive(Debug, Clone, Copy)]
pub struct BoardFilter<'a> {
    /// "dine_in" / "takeout"; None for both.
    pub kind: Option<&'a str>,
    /// One status; None hides awaiting_payment (prepay orders
    /// are not the floor's business until paid and placed).
    pub status: Option<&'a str>,
    /// One table session.
    pub table_session_id: Option<i64>,
    /// Pickup number part, phone ending or exact order ID.
    pub search: Option<&'a str>,
    /// The role preset.
    pub preset: BoardPreset,
}

/// The board filter's SQL over today's orders (the branch's
/// current business date, ROB-3), shared by the list and its
/// counts: $1 kind, $2 status, $3 table session, $4 branch,
/// $5 search.
fn today_where(branch_id: i64, preset: BoardPreset) -> String {
    format!(
        "{} AND o.branch_id = $4 \
 AND ($1::TEXT IS NULL OR o.kind = $1) \
 AND (($2::TEXT IS NULL AND o.status <> 'awaiting_payment') OR o.status = $2) \
 AND ($3::BIGINT IS NULL OR o.table_session_id = $3) \
 AND ($5::TEXT IS NULL OR o.pickup_number ILIKE '%' || $5 || '%' \
      OR o.customer_phone LIKE '%' || $5 \
      OR (CASE WHEN $5 ~ '{ID_SEARCH}' THEN o.id = $5::BIGINT ELSE FALSE END)) \
 AND {}",
        since_business_day_start_sql("o.created_at", branch_id),
        preset.sql()
    )
}

/// The board's tab counts over every matching order, not
/// just the rendered page (DV-8): (all, in flight, printing
/// problems). The active tab's count is the pager's total.
pub async fn count_today_tabs(
    pool: &PgPool,
    branch_id: i64,
    filter: &BoardFilter<'_>,
) -> Result<(i64, i64, i64), AppError> {
    let today = today_where(branch_id, filter.preset);
    let counts: (i64, i64, i64) = sqlx::query_as(&format!(
        "SELECT count(*), count(*) FILTER (WHERE {inflight}), count(*) FILTER (WHERE {print}) \
         FROM orders o WHERE {today}",
        inflight = BoardTab::InFlight.sql(),
        print = BoardTab::Print.sql(),
    ))
    .bind(filter.kind)
    .bind(filter.status)
    .bind(filter.table_session_id)
    .bind(branch_id)
    .bind(filter.search)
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
                OR (CASE WHEN $4 ~ '{ID_SEARCH}' THEN o.id = $4::BIGINT ELSE FALSE END))",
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
pub async fn list_today_paged(
    pool: &PgPool,
    branch_id: i64,
    filter: &BoardFilter<'_>,
    tab: BoardTab,
    limit: i64,
    offset: i64,
) -> Result<Vec<StaffOrderRow>, AppError> {
    let today = today_where(branch_id, filter.preset);
    let rows = sqlx::query_as::<_, StaffOrderRow>(&format!(
        "SELECT {STAFF_ROW_COLUMNS} FROM orders o {STAFF_ROW_JOINS} \
         WHERE {today} AND {tab} \
         ORDER BY o.id DESC LIMIT $6 OFFSET $7",
        tab = tab.sql()
    ))
    .bind(filter.kind)
    .bind(filter.status)
    .bind(filter.table_session_id)
    .bind(branch_id)
    .bind(filter.search)
    .bind(limit)
    .bind(offset)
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
         WHERE kind = 'takeout' AND branch_id = $2 AND customer_phone = $1 AND split_from IS NULL \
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

/// Moves `quantity` portions of one line (all of it, options and
/// note included, when that is the whole line) into a new order
/// with the same table, guest, status and history. Totals are the
/// caller's.
pub async fn split_line_in_tx(
    conn: &mut sqlx::PgConnection,
    order_id: i64,
    line_id: i64,
    quantity: i32,
    whole_line: bool,
) -> Result<i64, AppError> {
    let new_id: i64 = sqlx::query_scalar(
        "INSERT INTO orders (kind, table_session_id, status, pickup_number, customer_name, \
                             customer_phone, payment_method, entered_by_staff_id, branch_id, \
                             priority, sales_at, phone_id, created_at, split_from) \
         SELECT kind, table_session_id, status, pickup_number, customer_name, \
                customer_phone, payment_method, entered_by_staff_id, branch_id, \
                priority, sales_at, phone_id, created_at, COALESCE(split_from, id) \
         FROM orders WHERE id = $1 RETURNING id",
    )
    .bind(order_id)
    .fetch_one(&mut *conn)
    .await?;
    sqlx::query(
        "INSERT INTO order_status_events (order_id, branch_id, from_status, to_status, staff_id, created_at) \
         SELECT $2, branch_id, from_status, to_status, staff_id, created_at \
         FROM order_status_events WHERE order_id = $1 ORDER BY id",
    )
    .bind(order_id)
    .bind(new_id)
    .execute(&mut *conn)
    .await?;
    if whole_line {
        sqlx::query("UPDATE order_items SET order_id = $2 WHERE id = $1")
            .bind(line_id)
            .bind(new_id)
            .execute(&mut *conn)
            .await?;
        return Ok(new_id);
    }
    let new_line: i64 = sqlx::query_scalar(
        "INSERT INTO order_items (order_id, item_id, name, name_en, unit_price_yen, quantity, \
                                  tax_rate, line_total_yen, note, printer_target, tax_kind, \
                                  allergen_tags) \
         SELECT $2, item_id, name, name_en, unit_price_yen, $3, tax_rate, unit_price_yen * $3, \
                note, printer_target, tax_kind, allergen_tags \
         FROM order_items WHERE id = $1 RETURNING id",
    )
    .bind(line_id)
    .bind(new_id)
    .bind(quantity)
    .fetch_one(&mut *conn)
    .await?;
    sqlx::query(
        "INSERT INTO order_item_options (order_item_id, option_name, value_name, price_delta_yen, \
                                         option_name_en, value_name_en) \
         SELECT $2, option_name, value_name, price_delta_yen, option_name_en, value_name_en \
         FROM order_item_options WHERE order_item_id = $1 ORDER BY id",
    )
    .bind(line_id)
    .bind(new_line)
    .execute(&mut *conn)
    .await?;
    sqlx::query(
        "UPDATE order_items SET quantity = quantity - $2, \
                line_total_yen = line_total_yen - unit_price_yen * $2 WHERE id = $1",
    )
    .bind(line_id)
    .bind(quantity)
    .execute(&mut *conn)
    .await?;
    Ok(new_id)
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

/// The branch's open orders with nothing for the kitchen, of
/// today and of earlier days, oldest first (at most the newest
/// 200): the kitchen display never shows them, so the service
/// view does, from the moment they are placed.
pub async fn list_open_counter_only(
    pool: &PgPool,
    branch_id: i64,
) -> Result<Vec<StaffOrderRow>, AppError> {
    let mut rows = sqlx::query_as::<_, StaffOrderRow>(&format!(
        "SELECT {STAFF_ROW_COLUMNS} FROM orders o {STAFF_ROW_JOINS} \
         WHERE o.branch_id = $1 AND o.status IN ('placed', 'cooking', 'ready') \
           AND {COUNTER_ONLY} \
         ORDER BY o.created_at DESC, o.id DESC LIMIT 200"
    ))
    .bind(branch_id)
    .fetch_all(pool)
    .await?;
    rows.reverse();
    Ok(rows)
}

/// Whether an order has nothing for the kitchen.
pub async fn is_counter_only(pool: &PgPool, id: i64) -> Result<bool, AppError> {
    let found: bool = sqlx::query_scalar(&format!(
        "SELECT EXISTS (SELECT 1 FROM orders o WHERE o.id = $1 AND {COUNTER_ONLY})"
    ))
    .bind(id)
    .fetch_one(pool)
    .await?;
    Ok(found)
}

/// A dine-in order served today, with when.
#[derive(Debug, sqlx::FromRow)]
pub struct ServedOrderRow {
    /// The order.
    #[sqlx(flatten)]
    pub order: StaffOrderRow,
    /// When it was marked served (its latest serving).
    pub served_at: chrono::DateTime<chrono::Utc>,
}

/// The dine-in orders last served in the current business day,
/// latest first by the time they were served, whenever they
/// were placed.
pub async fn list_just_served(
    pool: &PgPool,
    branch_id: i64,
    limit: i64,
) -> Result<Vec<ServedOrderRow>, AppError> {
    let today = since_business_day_start_sql("e.created_at", branch_id);
    let rows = sqlx::query_as::<_, ServedOrderRow>(&format!(
        "SELECT {STAFF_ROW_COLUMNS}, ev.served_at \
         FROM (SELECT e.order_id, max(e.created_at) AS served_at FROM order_status_events e \
               WHERE e.branch_id = $1 AND e.to_status = 'served' AND {today} \
               GROUP BY e.order_id) ev \
         JOIN orders o ON o.id = ev.order_id {STAFF_ROW_JOINS} \
         WHERE o.kind = 'dine_in' AND o.status = 'served' \
         ORDER BY ev.served_at DESC, o.id DESC LIMIT $2"
    ))
    .bind(branch_id)
    .bind(limit)
    .fetch_all(pool)
    .await?;
    Ok(rows)
}

/// The table label of a dine-in order.
pub async fn table_label(pool: &PgPool, id: i64) -> Result<Option<String>, AppError> {
    let label: Option<String> = sqlx::query_scalar(
        "SELECT dt.label FROM orders o \
         JOIN table_sessions ts ON ts.id = o.table_session_id \
         JOIN dining_tables dt ON dt.id = ts.table_id WHERE o.id = $1",
    )
    .bind(id)
    .fetch_optional(pool)
    .await?;
    Ok(label)
}

/// Whether this member moved the order within the last 0.7 s: a
/// second step that soon is the other half of a double tap, not
/// a decision.
pub async fn moved_just_now(pool: &PgPool, id: i64, staff_id: i64) -> Result<bool, AppError> {
    let found: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM order_status_events \
          WHERE order_id = $1 AND staff_id = $2 AND from_status IS NOT NULL \
            AND created_at > now() - interval '700 milliseconds')",
    )
    .bind(id)
    .bind(staff_id)
    .fetch_one(pool)
    .await?;
    Ok(found)
}
