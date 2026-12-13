//! Staff audit log persistence (append-only).

use sqlx::PgPool;

use crate::error::AppError;
use crate::models::audit::AuditEntry;

/// Appends one audit entry. Callers treat a failure as
/// non-fatal (logged, never shown): the action itself has
/// already been decided by the time it is recorded.
pub async fn record(
    db: impl sqlx::PgExecutor<'_>,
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
    .execute(db)
    .await?;
    Ok(())
}

/// The filter pattern for the audit log page: the typed
/// text wrapped in `%`, matched against the action and
/// the target type (F-8). None when not filtering.
fn filter_pattern(filter: Option<&str>) -> Option<String> {
    filter.map(|term| format!("%{term}%"))
}

/// How many audit entries match the filter (the audit
/// page's pager total).
pub async fn count_filtered(
    pool: &PgPool,
    filter: Option<&str>,
    staff_id: Option<i64>,
    family: Option<&str>,
    date: Option<chrono::NaiveDate>,
) -> Result<i64, AppError> {
    let count: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM staff_audit_logs a
          WHERE ($1::TEXT IS NULL OR a.action ILIKE $1 OR a.target_type ILIKE $1)
            AND ($2::BIGINT IS NULL OR a.staff_id = $2)
            AND ($3::TEXT IS NULL OR a.action LIKE $3)
            AND ($4::DATE IS NULL OR (a.created_at AT TIME ZONE 'Asia/Tokyo')::date = $4)",
    )
    .bind(filter_pattern(filter))
    .bind(staff_id)
    .bind(family.map(|family| format!("{family}.%")))
    .bind(date)
    .fetch_one(pool)
    .await?;
    Ok(count)
}

/// One page of audit entries, newest first, under the
/// filter (the audit log page, F-8).
pub async fn list_page(
    pool: &PgPool,
    filter: Option<&str>,
    staff_id: Option<i64>,
    family: Option<&str>,
    date: Option<chrono::NaiveDate>,
    limit: i64,
    offset: i64,
) -> Result<Vec<AuditEntry>, AppError> {
    let entries = sqlx::query_as::<_, AuditEntry>(
        "SELECT a.id, a.staff_id, s.display_name AS staff_name, a.action, \
         a.target_type, a.target_id, a.detail, a.created_at \
         FROM staff_audit_logs a LEFT JOIN staff s ON s.id = a.staff_id \
         WHERE ($1::TEXT IS NULL OR a.action ILIKE $1 OR a.target_type ILIKE $1) \
           AND ($4::BIGINT IS NULL OR a.staff_id = $4) \
           AND ($5::TEXT IS NULL OR a.action LIKE $5) \
           AND ($6::DATE IS NULL OR (a.created_at AT TIME ZONE 'Asia/Tokyo')::date = $6) \
         ORDER BY a.id DESC LIMIT $2 OFFSET $3",
    )
    .bind(filter_pattern(filter))
    .bind(limit)
    .bind(offset)
    .bind(staff_id)
    .bind(family.map(|family| format!("{family}.%")))
    .bind(date)
    .fetch_all(pool)
    .await?;
    Ok(entries)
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
