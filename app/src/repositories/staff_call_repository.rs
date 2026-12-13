//! Staff calls: the table-side "call a staff member"
//! button. One open call per table session; the floor
//! screen lists open calls until a staff member resolves
//! one. The call belongs to the table session, like the
//! cart and the bill - no customer identity is stored.

use chrono::{DateTime, Utc};
use sqlx::PgPool;

use crate::error::AppError;

/// The fixed call reasons (UX-G3), in the order the guest sheet
/// shows them. The database check holds the same list.
pub const REASONS: [&str; 4] = ["water", "cutlery", "question", "other"];

/// Whether a posted reason is one of the fixed four.
pub fn is_reason(code: &str) -> bool {
    REASONS.contains(&code)
}

/// One open call as the floor screen shows it.
#[derive(sqlx::FromRow)]
pub struct OpenCall {
    /// Call ID (the resolve target).
    pub id: i64,
    /// The calling table session.
    pub table_session_id: i64,
    /// The calling table's label.
    pub table_label: String,
    /// The reason codes, in the order they were sent (UX-G3;
    /// empty on a call made before reasons existed).
    pub reasons: Vec<String>,
    /// When the call was placed.
    pub created_at: DateTime<Utc>,
}

/// Opens a call for the table session with one reason, or,
/// when a call is already open, appends the reason to it
/// (UQ5-5; a reason already on the call is not repeated).
/// Returns true when a new call was created. `reason` must be
/// one of [`REASONS`]; the database check refuses any other.
pub async fn open_call(
    pool: &PgPool,
    table_session_id: i64,
    reason: &str,
) -> Result<bool, AppError> {
    let mut tx = pool.begin().await?;
    // Serialise calls from the table's phones on the session
    // row, so two simultaneous first calls cannot both insert.
    sqlx::query("SELECT id FROM table_sessions WHERE id = $1 FOR UPDATE")
        .bind(table_session_id)
        .execute(&mut *tx)
        .await?;
    let appended = sqlx::query(
        "UPDATE staff_calls \
         SET reasons = CASE WHEN $2 = ANY(reasons) THEN reasons \
                            ELSE array_append(reasons, $2) END \
         WHERE table_session_id = $1 AND resolved_at IS NULL",
    )
    .bind(table_session_id)
    .bind(reason)
    .execute(&mut *tx)
    .await?
    .rows_affected();
    let created = if appended == 0 {
        sqlx::query(
            "INSERT INTO staff_calls (table_session_id, reasons) \
             SELECT $1, ARRAY[$2]::TEXT[] WHERE NOT EXISTS (\
                 SELECT 1 FROM staff_calls \
                 WHERE table_session_id = $1 AND resolved_at IS NULL)",
        )
        .bind(table_session_id)
        .bind(reason)
        .execute(&mut *tx)
        .await?
        .rows_affected()
            > 0
    } else {
        false
    };
    tx.commit().await?;
    Ok(created)
}

/// The reasons on the table session's open call, or None when
/// no call is open (the guest sheet ticks the reasons sent).
pub async fn open_call_reasons(
    pool: &PgPool,
    table_session_id: i64,
) -> Result<Option<Vec<String>>, AppError> {
    let reasons = sqlx::query_scalar::<_, Vec<String>>(
        "SELECT reasons FROM staff_calls \
         WHERE table_session_id = $1 AND resolved_at IS NULL \
         ORDER BY id LIMIT 1",
    )
    .bind(table_session_id)
    .fetch_optional(pool)
    .await?;
    Ok(reasons)
}

/// Every open call, oldest first (the floor screen's list).
pub async fn list_open(pool: &PgPool, branch_id: i64) -> Result<Vec<OpenCall>, AppError> {
    let calls = sqlx::query_as::<_, OpenCall>(
        "SELECT c.id, c.table_session_id, dt.label AS table_label, c.reasons, c.created_at \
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
