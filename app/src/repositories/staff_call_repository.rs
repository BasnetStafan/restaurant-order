//! Staff calls: the table-side "call a staff member"
//! button. One open call per table session; the floor
//! screen lists open calls until a staff member resolves
//! one. The call belongs to the table session, like the
//! cart and the bill - no customer identity is stored.

use chrono::{DateTime, Utc};
use sqlx::PgPool;

use crate::error::AppError;

/// One open call as the floor screen shows it.
#[derive(sqlx::FromRow)]
pub struct OpenCall {
    /// Call ID (the resolve target).
    pub id: i64,
    /// The calling table session.
    pub table_session_id: i64,
    /// The calling table's label.
    pub table_label: String,
    /// When the call was placed.
    pub created_at: DateTime<Utc>,
}

/// Opens a call for the table session, unless one is
/// already open. Returns true when a new call was created.
pub async fn open_call(pool: &PgPool, table_session_id: i64) -> Result<bool, AppError> {
    let affected = sqlx::query(
        "INSERT INTO staff_calls (table_session_id) \
         SELECT $1 WHERE NOT EXISTS (\
             SELECT 1 FROM staff_calls \
             WHERE table_session_id = $1 AND resolved_at IS NULL)",
    )
    .bind(table_session_id)
    .execute(pool)
    .await?
    .rows_affected();
    Ok(affected > 0)
}

/// Whether the table session currently has an open call.
pub async fn has_open_call(pool: &PgPool, table_session_id: i64) -> Result<bool, AppError> {
    let open: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM staff_calls \
         WHERE table_session_id = $1 AND resolved_at IS NULL)",
    )
    .bind(table_session_id)
    .fetch_one(pool)
    .await?;
    Ok(open)
}

/// Every open call, oldest first (the floor screen's list).
pub async fn list_open(pool: &PgPool, branch_id: i64) -> Result<Vec<OpenCall>, AppError> {
    let calls = sqlx::query_as::<_, OpenCall>(
        "SELECT c.id, c.table_session_id, dt.label AS table_label, c.created_at \
         FROM staff_calls c \
         JOIN table_sessions ts ON ts.id = c.table_session_id \
         JOIN dining_tables dt ON dt.id = ts.table_id \
         WHERE c.resolved_at IS NULL AND ts.branch_id = $1 \
         ORDER BY c.created_at, c.id",
    )
    .bind(branch_id)
    .fetch_all(pool)
    .await?;
    Ok(calls)
}

/// The branch one open call belongs to, through its
/// session (W1): the resolve handler's branch guard.
pub async fn branch_of_call(pool: &PgPool, id: i64) -> Result<Option<i64>, AppError> {
    let branch = sqlx::query_scalar::<_, i64>(
        "SELECT ts.branch_id FROM staff_calls c \
         JOIN table_sessions ts ON ts.id = c.table_session_id WHERE c.id = $1",
    )
    .bind(id)
    .fetch_optional(pool)
    .await?;
    Ok(branch)
}

/// Resolves one call (the staff member is on their way).
pub async fn resolve(pool: &PgPool, id: i64) -> Result<(), AppError> {
    sqlx::query("UPDATE staff_calls SET resolved_at = now() WHERE id = $1 AND resolved_at IS NULL")
        .bind(id)
        .execute(pool)
        .await?;
    Ok(())
}
