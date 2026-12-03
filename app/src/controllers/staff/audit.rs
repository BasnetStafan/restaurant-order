//! The audit log page (/admin/audit, F-8): the full
//! staff-activity record behind the dashboard's
//! latest-10 — filterable by an action/target text and
//! paginated with the shared admin pager. Read-only:
//! entries are written by the actions themselves
//! (super::audit), never from here.

use axum::extract::{Query, State};
use axum::response::Response;
use serde::Deserialize;
use sqlx::PgPool;
use tower_sessions::Session;

use crate::controllers::render;
use crate::repositories::audit_repository;
use crate::session::CurrentStaff;
use crate::views::staff::audit::AuditLogTemplate;
use crate::views::staff::dashboard::AuditRow;

/// Query of the audit page: the filter text and the
/// pager position.
#[derive(Deserialize)]
pub struct ListQuery {
    /// Filter text: matched (case-insensitive substring)
    /// against the action and the target type.
    pub q: Option<String>,
    /// The list page (1-based; clamped by the pager).
    pub page: Option<i64>,
}

/// GET /admin/audit — one page of audit entries under
/// the filter.
pub async fn list(
    State(pool): State<PgPool>,
    session: Session,
    CurrentStaff(staff): CurrentStaff,
    Query(query): Query<ListQuery>,
) -> Response {
    let (branch_id, branches) = crate::session::branch_context(&pool, &session, &staff).await;
    let filter = query
        .q
        .as_deref()
        .map(str::trim)
        .filter(|term| !term.is_empty());
    let per_page = crate::config::CONFIG.staff_per_page;
    let total = match audit_repository::count_filtered(&pool, filter).await {
        Ok(total) => total,
        Err(e) => return super::server_error("audit count failed", &e),
    };
    let (limit, offset) = crate::pagination::page_window(query.page.unwrap_or(1), total, per_page);
    let entries = match audit_repository::list_page(&pool, filter, limit, offset).await {
        Ok(entries) => entries,
        Err(e) => return super::server_error("audit list load failed", &e),
    };
    let pager =
        crate::pagination::pager(
            query.page.unwrap_or(1),
            total,
            per_page,
            |page| match filter {
                Some(term) => format!(
                    "/admin/audit?q={}&page={page}",
                    super::urlencoding_component(term)
                ),
                None => format!("/admin/audit?page={page}"),
            },
        );
    render(AuditLogTemplate {
        asset_version: crate::asset_fingerprint().to_string(),
        text: crate::session::staff_text(&session).await,
        staff_name: staff.display_name.clone(),
        can_counter_entry: staff.has_permission(crate::models::staff::PERMISSION_ORDER_UPDATE),
        can_settings: staff.has_permission(crate::models::staff::PERMISSION_SETTINGS),
        nav_access: crate::views::staff::NavAccess::from_identity(&staff),
        nav: "audit",
        branch_id,
        branches,
        filter_value: filter.unwrap_or_default().to_string(),
        rows: entries.into_iter().map(AuditRow::from_entry).collect(),
        pager,
    })
}
