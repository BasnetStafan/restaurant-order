//! Staff audit log persistence (append-only).

use sqlx::PgPool;

use crate::error::AppError;
use crate::models::audit::AuditEntry;

/// Appends one audit entry. Callers treat a failure as
/// non-fatal (logged, never shown): the action itself has
/// already been decided by the time it is recorded.
pub async fn record(
    pool: &PgPool,
    staff_id: Option<i64>,
    action: &str,
    target_type: Option<&str>,
    target_id: Option<i64>,
    detail: Option<&str>,
) -> Result<(), AppError> {
    sqlx::query(
        "INSERT INTO staff_audit_logs (staff_id, action, target_type, target_id, detail) \
         VALUES ($1, $2, $3, $4, $5)",
    )
    .bind(staff_id)
    .bind(action)
    .bind(target_type)
    .bind(target_id)
    .bind(detail)
    .execute(pool)
    .await?;
    Ok(())
}

/// The most recent audit entries, newest first, for the
/// dashboard.
pub async fn list_recent(pool: &PgPool, limit: i64) -> Result<Vec<AuditEntry>, AppError> {
    let entries = sqlx::query_as::<_, AuditEntry>(
        "SELECT a.id, a.staff_id, s.display_name AS staff_name, a.action, \
         a.target_type, a.target_id, a.detail, a.created_at \
         FROM staff_audit_logs a LEFT JOIN staff s ON s.id = a.staff_id \
         ORDER BY a.id DESC LIMIT $1",
    )
    .bind(limit)
    .fetch_all(pool)
    .await?;
    Ok(entries)
}
