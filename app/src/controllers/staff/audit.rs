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
    /// Person filter: a staff account ID (HTMX build).
    pub staff: Option<i64>,
    /// Action-family filter: the action's prefix before
    /// the first dot (HTMX build).
    pub family: Option<String>,
    /// Date filter: one JST business date (HTMX build).
    pub date: Option<String>,
}

/// The action families the filter offers: (prefix,
/// operator label).
const FAMILIES: &[(&str, &str)] = &[
    ("order", "Orders"),
    ("billing", "Billing"),
    ("counter_entry", "Counter entry"),
    ("menu_item", "Menu items"),
    ("menu_category", "Categories"),
    ("register", "Register"),
    ("staff", "Staff accounts"),
    ("branch", "Branches"),
    ("table", "Tables"),
    ("content_page", "Content pages"),
    ("print", "Printing"),
];

/// GET /admin/audit — one page of audit entries under
/// the filter.
pub async fn list(
    State(pool): State<PgPool>,
    session: Session,
    CurrentStaff(staff): CurrentStaff,
    headers: axum::http::HeaderMap,
    Query(query): Query<ListQuery>,
) -> Response {
    match build_list(&pool, &session, &staff, &query).await {
        Ok(template) => {
            if super::is_hx(&headers) {
                let AuditLogTemplate { rows, pager, .. } = template;
                super::fragment_response(super::fragment(
                    crate::views::staff::audit::AuditRowsTemplate { rows, pager },
                ))
            } else {
                render(template)
            }
        }
        Err(response) => super::hx_full_redirect(response),
    }
}

#[allow(clippy::result_large_err)]
async fn build_list(
    pool: &PgPool,
    session: &Session,
    staff: &crate::models::staff::StaffIdentity,
    query: &ListQuery,
) -> Result<AuditLogTemplate, Response> {
    let (branch_id, branches) = crate::session::branch_context(pool, session, staff).await;
    let filter = query
        .q
        .as_deref()
        .map(str::trim)
        .filter(|term| !term.is_empty());
    let family = query
        .family
        .as_deref()
        .filter(|family| FAMILIES.iter().any(|(key, _)| key == family));
    let date = query
        .date
        .as_deref()
        .and_then(|text| chrono::NaiveDate::parse_from_str(text.trim(), "%Y-%m-%d").ok());
    let per_page = crate::config::CONFIG.staff_per_page;
    let total =
        match audit_repository::count_filtered(pool, filter, query.staff, family, date).await {
            Ok(total) => total,
            Err(e) => return Err(super::server_error("audit count failed", &e)),
        };
    let (limit, offset) = crate::pagination::page_window(query.page.unwrap_or(1), total, per_page);
    let entries =
        match audit_repository::list_page(pool, filter, query.staff, family, date, limit, offset)
            .await
        {
            Ok(entries) => entries,
            Err(e) => return Err(super::server_error("audit list load failed", &e)),
        };
    let pager = crate::pagination::pager(query.page.unwrap_or(1), total, per_page, |page| {
        let mut href = "/admin/audit?".to_string();
        if let Some(term) = filter {
            href.push_str(&format!("q={}&", super::urlencoding_component(term)));
        }
        if let Some(staff_id) = query.staff {
            href.push_str(&format!("staff={staff_id}&"));
        }
        if let Some(family) = family {
            href.push_str(&format!("family={family}&"));
        }
        if let Some(date) = date {
            href.push_str(&format!("date={}&", date.format("%Y-%m-%d")));
        }
        href.push_str(&format!("page={page}"));
        href
    });
    let staff_options = {
        let mut options = vec![crate::views::staff::items::SelectOption {
            value: String::new(),
            label: "Anyone".to_string(),
            selected: query.staff.is_none(),
        }];
        if let Ok(accounts) = crate::repositories::staff_repository::list_staff(pool).await {
            for account in accounts {
                options.push(crate::views::staff::items::SelectOption {
                    value: account.id.to_string(),
                    label: account.display_name,
                    selected: query.staff == Some(account.id),
                });
            }
        }
        options
    };
    let family_options = {
        let mut options = vec![crate::views::staff::items::SelectOption {
            value: String::new(),
            label: "All actions".to_string(),
            selected: family.is_none(),
        }];
        for (key, label) in FAMILIES {
            options.push(crate::views::staff::items::SelectOption {
                value: key.to_string(),
                label: label.to_string(),
                selected: family == Some(*key),
            });
        }
        options
    };
    Ok(AuditLogTemplate {
        asset_version: crate::asset_fingerprint().to_string(),
        text: crate::session::staff_text(session).await,
        staff_name: staff.display_name.clone(),
        can_counter_entry: staff.has_permission(crate::models::staff::PERMISSION_ORDER_UPDATE),
        can_settings: staff.has_permission(crate::models::staff::PERMISSION_SETTINGS),
        nav_access: crate::views::staff::NavAccess::from_identity(staff),
        nav: "audit",
        branch_id,
        branches,
        filter_value: filter.unwrap_or_default().to_string(),
        rows: entries.into_iter().map(AuditRow::from_entry).collect(),
        pager,
        staff_options,
        family_options,
        date_value: date
            .map(|date| date.format("%Y-%m-%d").to_string())
            .unwrap_or_default(),
    })
}
