//! The audit log page (/admin/audit, F-8): the full
//! staff-activity record behind the dashboard's
//! latest-10 — filterable by an action/target text and
//! paginated with the shared admin pager. Read-only:
//! entries are written by the actions themselves
//! (super::audit), never from here.

use axum::extract::{Query, State};
use axum::http::header;
use axum::response::{IntoResponse, Response};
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
    #[serde(default, deserialize_with = "super::empty_as_none_i64")]
    pub page: Option<i64>,
    /// Person filter: a staff account ID (HTMX build).
    #[serde(default, deserialize_with = "super::empty_as_none_i64")]
    pub staff: Option<i64>,
    /// Action-family filter: the action's prefix before
    /// the first dot (HTMX build).
    pub family: Option<String>,
    /// Date filter: one JST business date (HTMX build).
    pub date: Option<String>,
}

/// The action families the filter offers: (prefix,
/// operator label).
/// The action families the filter offers: (prefix, the
/// catalogue label for the current request's language).
fn families() -> Vec<(&'static str, &'static str)> {
    let text = crate::staff_text::current();
    vec![
        ("order", text.msg_orders),
        ("billing", text.msg_billing),
        ("counter_entry", text.msg_counter_entry),
        ("menu_item", text.msg_menu_items),
        ("menu_category", text.msg_categories),
        ("register", text.msg_register),
        ("staff", text.msg_staff_accounts),
        ("branch", text.msg_branches),
        ("table", text.msg_tables),
        ("content_page", text.msg_content_pages),
        ("print", text.msg_printing),
    ]
}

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
                let AuditLogTemplate {
                    rows, pager, text, ..
                } = template;
                super::fragment_response(super::fragment(
                    crate::views::staff::audit::AuditRowsTemplate { text, rows, pager },
                ))
            } else {
                render(template)
            }
        }
        Err(response) => super::hx_full_redirect(response),
    }
}

/// The page's filters, parsed once for the list and
/// the CSV export so both read identical inputs.
struct Filters<'a> {
    /// Free-text filter (action / target-type substring).
    filter: Option<&'a str>,
    /// Action-family prefix, validated against `families()`.
    family: Option<&'a str>,
    /// One JST business date.
    date: Option<chrono::NaiveDate>,
}

/// Parses the query's filter fields (the list's rules:
/// blank text is no filter, an unknown family is no
/// filter, an unparseable date is no filter).
fn parse_filters(query: &ListQuery) -> Filters<'_> {
    Filters {
        filter: query
            .q
            .as_deref()
            .map(str::trim)
            .filter(|term| !term.is_empty()),
        family: query
            .family
            .as_deref()
            .filter(|family| families().iter().any(|(key, _)| key == family)),
        date: query
            .date
            .as_deref()
            .and_then(|text| chrono::NaiveDate::parse_from_str(text.trim(), "%Y-%m-%d").ok()),
    }
}

/// The export's row cap: far beyond a day's activity,
/// small enough to build in one response.
const EXPORT_LIMIT: i64 = 5000;

/// The audit log's gate (phase 6, SEC-4, decision D5): the
/// `reports` permission, read fresh from the account row on
/// every request, as the reports screens do.
async fn gate(pool: &PgPool, staff_id: i64) -> Option<Response> {
    match crate::services::staff_auth::has_permission(
        pool,
        staff_id,
        crate::models::staff::PERMISSION_REPORTS,
    )
    .await
    {
        Ok(true) => None,
        Ok(false) => Some(super::forbidden(
            crate::staff_text::current().audit_forbidden_title,
            &crate::staff_text::current().no_permission(crate::models::staff::PERMISSION_REPORTS),
        )),
        Err(e) => Some(super::server_error("permission check failed", &e)),
    }
}

/// The branch the account's audit view is limited to: None
/// for owners and super administrators (every entry), else
/// the working branch.
async fn audit_scope(
    pool: &PgPool,
    session: &Session,
    staff: &crate::models::staff::StaffIdentity,
) -> Option<i64> {
    match crate::session::branch_reach(pool, staff).await {
        crate::models::staff::BranchReach::All => None,
        crate::models::staff::BranchReach::Listed(_) => {
            Some(crate::session::working_branch(pool, session, staff).await)
        }
    }
}

/// GET /admin/audit/export — the filtered audit log as
/// a CSV download. Same access and scope as the page
/// itself (phase 6: `reports`, the working branch).
pub async fn export(
    State(pool): State<PgPool>,
    session: Session,
    CurrentStaff(staff): CurrentStaff,
    Query(query): Query<ListQuery>,
) -> Response {
    if let Some(response) = gate(&pool, staff.id).await {
        return response;
    }
    let scope = audit_scope(&pool, &session, &staff).await;
    let branch_id = crate::session::working_branch(&pool, &session, &staff).await;
    let filters = parse_filters(&query);
    let entries = match audit_repository::list_page(
        &pool,
        filters.filter,
        query.staff,
        filters.family,
        filters.date.map(|day| (day, branch_id)),
        EXPORT_LIMIT,
        0,
        scope,
    )
    .await
    {
        Ok(entries) => entries,
        Err(e) => return super::server_error("audit export load failed", &e),
    };
    csv_download(
        crate::views::staff::audit::audit_csv(&entries),
        "audit-log.csv",
    )
}

/// A CSV file download response (the menu export's
/// shape: text/csv + attachment filename).
fn csv_download(body: String, filename: &str) -> Response {
    let mut response = body.into_response();
    let headers = response.headers_mut();
    headers.insert(
        header::CONTENT_TYPE,
        header::HeaderValue::from_static("text/csv; charset=utf-8"),
    );
    if let Ok(value) =
        header::HeaderValue::from_str(&format!("attachment; filename=\"{filename}\""))
    {
        headers.insert(header::CONTENT_DISPOSITION, value);
    }
    response
}

#[allow(clippy::result_large_err)]
async fn build_list(
    pool: &PgPool,
    session: &Session,
    staff: &crate::models::staff::StaffIdentity,
    query: &ListQuery,
) -> Result<AuditLogTemplate, Response> {
    if let Some(response) = gate(pool, staff.id).await {
        return Err(response);
    }
    let scope = audit_scope(pool, session, staff).await;
    let (branch_id, branches) = crate::session::branch_context(pool, session, staff).await;
    let Filters {
        filter,
        family,
        date,
    } = parse_filters(query);
    let per_page = crate::config::CONFIG.staff_per_page;
    let total = match audit_repository::count_filtered(
        pool,
        filter,
        query.staff,
        family,
        date.map(|day| (day, branch_id)),
        scope,
    )
    .await
    {
        Ok(total) => total,
        Err(e) => return Err(super::server_error("audit count failed", &e)),
    };
    let (limit, offset) = crate::pagination::page_window(query.page.unwrap_or(1), total, per_page);
    let entries = match audit_repository::list_page(
        pool,
        filter,
        query.staff,
        family,
        date.map(|day| (day, branch_id)),
        limit,
        offset,
        scope,
    )
    .await
    {
        Ok(entries) => entries,
        Err(e) => return Err(super::server_error("audit list load failed", &e)),
    };
    // UX-M8: one batch per target kind for the whole page.
    let targets = match crate::services::audit_text::resolve(pool, &entries).await {
        Ok(targets) => targets,
        Err(e) => return Err(super::server_error("audit targets load failed", &e)),
    };
    let text = crate::session::staff_text(session).await;
    let rows: Vec<AuditRow> = entries
        .into_iter()
        .map(|entry| AuditRow::readable(&text, &targets, entry))
        .collect();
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
            label: crate::staff_text::current().msg_anyone.to_string(),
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
            label: crate::staff_text::current().msg_all_actions.to_string(),
            selected: family.is_none(),
        }];
        for (key, label) in families() {
            options.push(crate::views::staff::items::SelectOption {
                value: key.to_string(),
                label: label.to_string(),
                selected: family == Some(key),
            });
        }
        options
    };
    Ok(AuditLogTemplate {
        asset_version: crate::asset_fingerprint().to_string(),
        text,
        staff_name: staff.display_name.clone(),
        can_counter_entry: staff.has_permission(crate::models::staff::PERMISSION_ORDER_UPDATE),
        can_settings: staff.has_permission(crate::models::staff::PERMISSION_SETTINGS),
        nav_access: crate::views::staff::NavAccess::from_identity(staff),
        nav: "audit",
        branch_id,
        branches,
        filter_value: filter.unwrap_or_default().to_string(),
        rows,
        pager,
        staff_options,
        family_options,
        date_value: date
            .map(|date| date.format("%Y-%m-%d").to_string())
            .unwrap_or_default(),
        export_href: {
            let mut href = "/admin/audit/export?".to_string();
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
            href.trim_end_matches(['?', '&']).to_string()
        },
    })
}
