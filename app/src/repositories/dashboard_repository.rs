//! Dashboard aggregates (platform programme W4,
//! WORKBOOK_DASHBOARD): the read-only figures the analytics
//! dashboard shows that the reports and register layers do
//! not already compute — order status counts, table
//! occupancy, long-open sessions, the failed-print count and
//! the recent-orders strip. Every yen figure on the
//! dashboard comes from `report_repository` or
//! `register_service::daily_summary`; this module counts
//! things, it never sums money.

use chrono::{DateTime, NaiveDate, Utc};
use sqlx::PgPool;

use crate::error::AppError;
use crate::repositories::report_repository::business_date_expr;

/// A sitting still open this many hours wants a look from
/// the floor (WORKBOOK_DASHBOARD alert A3).
pub const LONG_OPEN_THRESHOLD_HOURS: i64 = 3;

/// Order counts for one business date, bucketed onto the
/// lifecycle this codebase has (WORKBOOK_DASHBOARD D3):
/// pending is `placed`, preparing is `cooking`, completed
/// is `served` + `picked_up`, cancelled is `cancelled` +
/// `voided`. The population is every order of the date —
/// unlike the sales totals, nothing is excluded here; the
/// chips explain the order count's composition.
#[derive(Debug, Default, Clone, sqlx::FromRow)]
pub struct StatusCounts {
    /// `placed`.
    pub pending: i64,
    /// `cooking`.
    pub preparing: i64,
    /// `ready`.
    pub ready: i64,
    /// `served` + `picked_up`.
    pub completed: i64,
    /// `cancelled` + `voided`.
    pub cancelled: i64,
    /// `awaiting_payment` (unpaid takeout).
    pub awaiting_payment: i64,
}

/// Status counts for one business date, branch-scoped.
pub async fn status_counts(
    pool: &PgPool,
    branch_id: i64,
    date: NaiveDate,
) -> Result<StatusCounts, AppError> {
    let order_date = business_date_expr("o.created_at", branch_id);
    let counts: StatusCounts = sqlx::query_as(&format!(
        "SELECT COUNT(*) FILTER (WHERE o.status = 'placed')::bigint AS pending, \
                COUNT(*) FILTER (WHERE o.status = 'cooking')::bigint AS preparing, \
                COUNT(*) FILTER (WHERE o.status = 'ready')::bigint AS ready, \
                COUNT(*) FILTER (WHERE o.status IN ('served', 'picked_up'))::bigint AS completed, \
                COUNT(*) FILTER (WHERE o.status IN ('cancelled', 'voided'))::bigint AS cancelled, \
                COUNT(*) FILTER (WHERE o.status = 'awaiting_payment')::bigint AS awaiting_payment \
         FROM orders o \
         WHERE {order_date} = $1 AND o.branch_id = $2"
    ))
    .bind(date)
    .bind(branch_id)
    .fetch_one(pool)
    .await?;
    Ok(counts)
}

/// Table occupancy right now (WORKBOOK_DASHBOARD D5).
#[derive(Debug, Default, Clone)]
pub struct Occupancy {
    /// Active tables of the branch.
    pub total_tables: i64,
    /// Active tables holding a live session.
    pub occupied_tables: i64,
    /// Live sessions (`open` / `bill_requested`).
    pub active_sessions: i64,
}

/// Occupancy snapshot for the branch.
pub async fn occupancy(pool: &PgPool, branch_id: i64) -> Result<Occupancy, AppError> {
    let total: i64 = sqlx::query_scalar(
        "SELECT COUNT(*)::bigint FROM dining_tables \
         WHERE branch_id = $1 AND is_active",
    )
    .bind(branch_id)
    .fetch_one(pool)
    .await?;
    let occupied: i64 = sqlx::query_scalar(
        "SELECT COUNT(DISTINCT ts.table_id)::bigint \
         FROM table_sessions ts \
         JOIN dining_tables dt ON dt.id = ts.table_id \
         WHERE ts.branch_id = $1 AND dt.is_active \
           AND ts.status IN ('open', 'bill_requested')",
    )
    .bind(branch_id)
    .fetch_one(pool)
    .await?;
    let sessions: i64 = sqlx::query_scalar(
        "SELECT COUNT(*)::bigint FROM table_sessions \
         WHERE branch_id = $1 AND status IN ('open', 'bill_requested')",
    )
    .bind(branch_id)
    .fetch_one(pool)
    .await?;
    Ok(Occupancy {
        total_tables: total,
        occupied_tables: occupied,
        active_sessions: sessions,
    })
}

/// One long-open session (alert A3), oldest first.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct LongOpenSession {
    /// The sitting's table label.
    pub table_label: String,
    /// When the sitting opened.
    pub opened_at: DateTime<Utc>,
}

/// Live sessions open longer than the threshold.
pub async fn long_open_sessions(
    pool: &PgPool,
    branch_id: i64,
) -> Result<Vec<LongOpenSession>, AppError> {
    let rows: Vec<LongOpenSession> = sqlx::query_as(
        "SELECT dt.label AS table_label, ts.opened_at \
         FROM table_sessions ts \
         JOIN dining_tables dt ON dt.id = ts.table_id \
         WHERE ts.branch_id = $1 AND ts.status IN ('open', 'bill_requested') \
           AND ts.opened_at < now() - make_interval(hours => $2) \
         ORDER BY ts.opened_at, ts.id",
    )
    .bind(branch_id)
    .bind(LONG_OPEN_THRESHOLD_HOURS as i32)
    .fetch_all(pool)
    .await?;
    Ok(rows)
}

/// Items at or below their low-stock threshold
/// (alert A5, W6): tracked items whose threshold is
/// set and whose count has reached it, this branch.
/// Active staff accounts (the dashboard's staffing
/// card). Staff are global, not branch-scoped.
pub async fn active_staff_count(pool: &PgPool) -> Result<i64, AppError> {
    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM staff WHERE is_active")
        .fetch_one(pool)
        .await?;
    Ok(count)
}

pub async fn low_stock_count(pool: &PgPool, branch_id: i64) -> Result<i64, AppError> {
    let count: i64 = sqlx::query_scalar(
        "SELECT COUNT(*)::bigint FROM menu_items \
         WHERE branch_id = $1 AND stock_quantity IS NOT NULL \
           AND low_stock_threshold IS NOT NULL \
           AND stock_quantity <= low_stock_threshold",
    )
    .bind(branch_id)
    .fetch_one(pool)
    .await?;
    Ok(count)
}

/// Failed print jobs awaiting attention (alert A1).
pub async fn failed_print_count(pool: &PgPool, branch_id: i64) -> Result<i64, AppError> {
    let count: i64 = sqlx::query_scalar(
        "SELECT COUNT(*)::bigint FROM print_jobs \
         WHERE branch_id = $1 AND status = 'failed'",
    )
    .bind(branch_id)
    .fetch_one(pool)
    .await?;
    Ok(count)
}

/// One recent-orders row (WORKBOOK_DASHBOARD D6).
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct RecentOrder {
    /// Surrogate order ID.
    pub id: i64,
    /// 'dine_in' / 'takeout'.
    pub kind: String,
    /// Lifecycle status.
    pub status: String,
    /// Snapshot total in whole yen.
    pub total_yen: i64,
    /// When the order was placed.
    pub created_at: DateTime<Utc>,
    /// The sitting's table label (dine-in).
    pub table_label: Option<String>,
    /// Daily pickup number (takeout).
    pub pickup_number: Option<String>,
}

/// The branch's latest orders, newest first, all dates.
pub async fn recent_orders(
    pool: &PgPool,
    branch_id: i64,
    limit: i64,
) -> Result<Vec<RecentOrder>, AppError> {
    let rows: Vec<RecentOrder> = sqlx::query_as(
        "SELECT o.id, o.kind, o.status, o.total_yen, o.created_at, \
                dt.label AS table_label, o.pickup_number \
         FROM orders o \
         LEFT JOIN table_sessions ts ON ts.id = o.table_session_id \
         LEFT JOIN dining_tables dt ON dt.id = ts.table_id \
         WHERE o.branch_id = $1 \
         ORDER BY o.id DESC LIMIT $2",
    )
    .bind(branch_id)
    .bind(limit)
    .fetch_all(pool)
    .await?;
    Ok(rows)
}
