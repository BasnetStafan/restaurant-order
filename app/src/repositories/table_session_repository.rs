//! Table session persistence.

use sqlx::PgPool;

use crate::error::AppError;
use crate::models::ordering::TableSession;

const COLUMNS: &str = "id, table_id, status, opened_at, closed_at, created_at, updated_at, register_pay_at, register_pay_amount_yen";

/// The table's live session (open or bill_requested), if any.
/// At most one can exist — a partial unique index enforces it.
pub async fn find_live_by_table(
    pool: &PgPool,
    table_id: i64,
) -> Result<Option<TableSession>, AppError> {
    let session = sqlx::query_as::<_, TableSession>(&format!(
        "SELECT {COLUMNS} FROM table_sessions \
         WHERE table_id = $1 AND status IN ('open', 'bill_requested') ORDER BY id DESC"
    ))
    .bind(table_id)
    .fetch_optional(pool)
    .await?;
    Ok(session)
}

/// One table session by ID.
pub async fn find_by_id(pool: &PgPool, id: i64) -> Result<Option<TableSession>, AppError> {
    let session = sqlx::query_as::<_, TableSession>(&format!(
        "SELECT {COLUMNS} FROM table_sessions WHERE id = $1"
    ))
    .bind(id)
    .fetch_optional(pool)
    .await?;
    Ok(session)
}

/// Opens a session for the table unless a live one already
/// exists (the insert is ignored on the partial unique index),
/// so concurrent first scans converge on one session.
pub async fn open_for_table(pool: &PgPool, table_id: i64) -> Result<TableSession, AppError> {
    sqlx::query(
        "INSERT INTO table_sessions (table_id) VALUES ($1) \
         ON CONFLICT (table_id) WHERE status IN ('open', 'bill_requested') DO NOTHING",
    )
    .bind(table_id)
    .execute(pool)
    .await?;
    match find_live_by_table(pool, table_id).await? {
        Some(session) => Ok(session),
        None => Err(AppError::Conflict(
            "table session could not be opened".to_string(),
        )),
    }
}

/// Moves a session to a new status, stamping closed_at when
/// it closes.
pub async fn set_status(pool: &PgPool, id: i64, status: &str) -> Result<(), AppError> {
    sqlx::query(
        "UPDATE table_sessions SET status = $2, \
         closed_at = CASE WHEN $2 = 'closed' THEN now() ELSE closed_at END \
         WHERE id = $1",
    )
    .bind(id)
    .bind(status)
    .execute(pool)
    .await?;
    Ok(())
}

/// Sessions the billing list cares about: live ones (open /
/// bill_requested) plus today's closed ones, newest first.
pub async fn list_billable(pool: &PgPool) -> Result<Vec<TableSession>, AppError> {
    let sessions = sqlx::query_as::<_, TableSession>(
        "SELECT * FROM table_sessions
          WHERE status IN ('open', 'bill_requested')
             OR (status = 'closed'
                 AND closed_at >= (date_trunc('day', now() AT TIME ZONE 'Asia/Tokyo')
                                   AT TIME ZONE 'Asia/Tokyo'))
          ORDER BY id DESC",
    )
    .fetch_all(pool)
    .await?;
    Ok(sessions)
}

/// Records the customer's pay-at-the-register intent: the
/// first tap wins (the WHERE clause keeps repeats from
/// moving the time or the amount), so the intent is
/// idempotent by construction.
pub async fn record_register_pay_intent(
    pool: &PgPool,
    session_id: i64,
    amount_yen: i64,
) -> Result<(), AppError> {
    sqlx::query(
        "UPDATE table_sessions \
         SET register_pay_at = now(), register_pay_amount_yen = $2 \
         WHERE id = $1 AND register_pay_at IS NULL",
    )
    .bind(session_id)
    .bind(amount_yen)
    .execute(pool)
    .await?;
    Ok(())
}
