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

/// The branch-scope condition on placeholder `$n` (phase 6,
/// SEC-4): NULL is every entry; a branch keeps entries whose
/// actor's home branch is it or who is assigned to it. Rows
/// with no actor (system rows) need the unscoped view.
fn scope_condition(n: usize) -> String {
    format!(
        "(${n}::BIGINT IS NULL OR EXISTS (SELECT 1 FROM staff sx WHERE sx.id = a.staff_id \
         AND (sx.home_branch_id = ${n} OR EXISTS (SELECT 1 FROM staff_branches sb \
         WHERE sb.staff_id = sx.id AND sb.branch_id = ${n}))))"
    )
}

/// The business-date filter (the central range rule), or the
/// unfiltered condition, which still names the parameter so
/// both forms bind alike.
fn date_condition(param: &str, date: Option<(chrono::NaiveDate, i64)>) -> String {
    match date {
        Some((_, branch_id)) => {
            crate::models::jst::business_day_sql("a.created_at", branch_id, param)
        }
        None => format!("{param}::DATE IS NULL"),
    }
}

/// The filter pattern for the audit log page: the typed
/// text wrapped in `%`, matched against the action and
/// the target type (F-8). None when not filtering.
fn filter_pattern(filter: Option<&str>) -> Option<String> {
    filter.map(|term| format!("%{term}%"))
}

/// How many audit entries match the filter (the audit
/// page's pager total). `scope_branch` (phase 6, SEC-4)
/// keeps only entries made by staff of that branch (home or
/// assigned); None is every entry (owner / super admin).
/// `date` is a business date and the branch whose day start
/// it runs by: the day report links here for its date, so an
/// action at 00:20 is found under the day it belongs to.
pub async fn count_filtered(
    pool: &PgPool,
    filter: Option<&str>,
    staff_id: Option<i64>,
    family: Option<&str>,
    date: Option<(chrono::NaiveDate, i64)>,
    scope_branch: Option<i64>,
) -> Result<i64, AppError> {
    let day = date_condition("$4", date);
    let count: i64 = sqlx::query_scalar(&format!(
        "SELECT count(*) FROM staff_audit_logs a
          WHERE ($1::TEXT IS NULL OR a.action ILIKE $1 OR a.target_type ILIKE $1)
            AND ($2::BIGINT IS NULL OR a.staff_id = $2)
            AND ($3::TEXT IS NULL OR a.action LIKE $3)
            AND {day}
            AND {scope}",
        scope = scope_condition(5)
    ))
    .bind(filter_pattern(filter))
    .bind(staff_id)
    .bind(family.map(|family| format!("{family}.%")))
    .bind(date.map(|(day, _)| day))
    .bind(scope_branch)
    .fetch_one(pool)
    .await?;
    Ok(count)
}

/// One page of audit entries, newest first, under the
/// filter (the audit log page, F-8), within `scope_branch`
/// as [`count_filtered`] reads it.
#[allow(clippy::too_many_arguments)]
pub async fn list_page(
    pool: &PgPool,
    filter: Option<&str>,
    staff_id: Option<i64>,
    family: Option<&str>,
    date: Option<(chrono::NaiveDate, i64)>,
    limit: i64,
    offset: i64,
    scope_branch: Option<i64>,
) -> Result<Vec<AuditEntry>, AppError> {
    let day = date_condition("$6", date);
    let entries = sqlx::query_as::<_, AuditEntry>(&format!(
        "SELECT a.id, a.staff_id, s.display_name AS staff_name, a.action, \
         a.target_type, a.target_id, a.detail, a.created_at \
         FROM staff_audit_logs a LEFT JOIN staff s ON s.id = a.staff_id \
         WHERE ($1::TEXT IS NULL OR a.action ILIKE $1 OR a.target_type ILIKE $1) \
           AND ($4::BIGINT IS NULL OR a.staff_id = $4) \
           AND ($5::TEXT IS NULL OR a.action LIKE $5) \
           AND {day} \
           AND {scope} \
         ORDER BY a.id DESC LIMIT $2 OFFSET $3",
        scope = scope_condition(7)
    ))
    .bind(filter_pattern(filter))
    .bind(limit)
    .bind(offset)
    .bind(staff_id)
    .bind(family.map(|family| format!("{family}.%")))
    .bind(date.map(|(day, _)| day))
    .bind(scope_branch)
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
