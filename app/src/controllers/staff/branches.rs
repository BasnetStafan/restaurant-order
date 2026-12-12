//! Staff branch administration (platform programme
//! W1): the branch list and create/edit forms, the
//! activate/deactivate toggle, and the sidebar branch
//! switch. The pages sit behind the `settings`
//! permission; the switch itself is open to any
//! signed-in staff member (the working branch is a
//! view context, not a permission).

use axum::Form;
use axum::extract::{Path, Query, State};
use axum::response::{IntoResponse, Redirect, Response};
use serde::Deserialize;
use sqlx::PgPool;
use tower_sessions::Session;

use crate::controllers::render;
use crate::error::AppError;
use crate::models::staff::{PERMISSION_SETTINGS, StaffIdentity};
use crate::repositories::branch_repository;
use crate::services::branch_admin::{self, BranchForm};
use crate::session::{CurrentStaff, SESSION_BRANCH_ID};
use crate::validation::FieldError;
use crate::views::staff::branches::{BranchEditTemplate, BranchListTemplate, BranchRow};
use crate::views::staff::jst_text;

/// Refuses the request unless the signed-in member holds
/// the settings permission (the accounts-page gate).
async fn gate(pool: &PgPool, staff_id: i64) -> Option<Response> {
    match crate::services::staff_auth::has_permission(pool, staff_id, PERMISSION_SETTINGS).await {
        Ok(true) => None,
        Ok(false) => Some(super::forbidden(
            crate::staff_text::current().msg_branches_are_not_permitted,
            "Your staff account does not hold the settings permission, \
             which branch management requires.",
        )),
        Err(e) => Some(super::server_error("branch gate check failed", &e)),
    }
}

/// The list/edit pages' query flags.
#[derive(Debug, Deserialize)]
pub struct BranchListQuery {
    /// Set after a successful save redirect.
    pub saved: Option<String>,
    /// `all=1` shows inactive branches too (HTMX build:
    /// active-only is the default view).
    pub all: Option<String>,
}

/// The branch list page (GET /admin/branches).
pub async fn list_page(
    State(pool): State<PgPool>,
    session: Session,
    CurrentStaff(staff): CurrentStaff,
    Query(query): Query<BranchListQuery>,
) -> Response {
    if let Some(response) = gate(&pool, staff.id).await {
        return response;
    }
    let (branch_id, branches) = crate::session::branch_context(&pool, &session, &staff).await;
    let all = match branch_repository::list_branches(&pool).await {
        Ok(rows) => rows,
        Err(e) => return super::server_error("branch list load failed", &e),
    };
    let show_all = query.all.is_some();
    let rows = all
        .iter()
        .filter(|branch| show_all || branch.is_active)
        .map(|branch| BranchRow {
            id: branch.id,
            name: branch.name.clone(),
            name_en: if branch.name_en.is_empty() {
                "-".to_string()
            } else {
                branch.name_en.clone()
            },
            display_order: branch.display_order,
            is_current: branch.id == branch_id,
            status_label: if branch.is_active {
                crate::staff_text::current().msg_active
            } else {
                crate::staff_text::current().msg_inactive
            }
            .to_string(),
            state_class: if branch.is_active { "is-ok" } else { "is-off" },
            updated_text: jst_text(branch.updated_at),
            is_active: branch.is_active,
        })
        .collect();
    render(BranchListTemplate {
        asset_version: crate::asset_fingerprint().to_string(),
        text: crate::session::staff_text(&session).await,
        staff_name: staff.display_name.clone(),
        can_counter_entry: staff.has_permission(crate::models::staff::PERMISSION_ORDER_UPDATE),
        can_settings: staff.has_permission(PERMISSION_SETTINGS),
        nav_access: crate::views::staff::NavAccess::from_identity(&staff),
        nav: "branches",
        branch_id,
        branches,
        notice: None,
        saved: query.saved.is_some(),
        rows,
        show_all,
        all_href: if show_all {
            "/admin/branches".to_string()
        } else {
            "/admin/branches?all=1".to_string()
        },
    })
}

/// Builds the branch form from explicit values (shared
/// by the new/edit pages, the validation re-render and
/// the fragment answers).
#[allow(clippy::too_many_arguments)]
async fn build_form(
    pool: &PgPool,
    session: &Session,
    staff: &StaffIdentity,
    heading: &str,
    action: String,
    name: &str,
    name_en: &str,
    address: &str,
    phone: &str,
    display_order: &str,
    code: (&str, &str),
    is_active: bool,
    show_active_toggle: bool,
    active_action: String,
    saved: bool,
    message: Option<String>,
    errors: Vec<FieldError>,
) -> BranchEditTemplate {
    let (branch_id, branches) = crate::session::branch_context(pool, session, staff).await;
    let text = crate::session::staff_text(session).await;
    // DV-5: `code` is (field value, stored code); the link
    // shows the stored code, so a refused edit never shows a
    // link that does not work.
    let (code_value, stored_code) = code;
    let code_field = crate::views::staff::branches::BranchCodeField {
        value: code_value.to_string(),
        label: text.branch_code_label.to_string(),
        hint: text.branch_code_hint.to_string(),
        link_label: text.branch_code_link_label.to_string(),
        link: if stored_code.is_empty() {
            String::new()
        } else {
            format!("/takeout/b/{stored_code}")
        },
    };
    BranchEditTemplate {
        asset_version: crate::asset_fingerprint().to_string(),
        text,
        staff_name: staff.display_name.clone(),
        can_counter_entry: staff.has_permission(crate::models::staff::PERMISSION_ORDER_UPDATE),
        can_settings: staff.has_permission(PERMISSION_SETTINGS),
        nav_access: crate::views::staff::NavAccess::from_identity(staff),
        nav: "branches",
        branch_id,
        branches,
        heading: heading.to_string(),
        action,
        saved,
        name: name.to_string(),
        name_en: name_en.to_string(),
        address: address.to_string(),
        phone: phone.to_string(),
        display_order: display_order.to_string(),
        code_field,
        is_active,
        show_active_toggle,
        active_action,
        message,
        errors,
    }
}

/// Renders the branch form page from explicit values.
#[allow(clippy::too_many_arguments)]
async fn render_form(
    pool: &PgPool,
    session: &Session,
    staff: &StaffIdentity,
    heading: &str,
    action: String,
    name: &str,
    name_en: &str,
    address: &str,
    phone: &str,
    display_order: &str,
    code: (&str, &str),
    is_active: bool,
    show_active_toggle: bool,
    active_action: String,
    saved: bool,
    message: Option<String>,
    errors: Vec<FieldError>,
) -> Response {
    render(
        build_form(
            pool,
            session,
            staff,
            heading,
            action,
            name,
            name_en,
            address,
            phone,
            display_order,
            code,
            is_active,
            show_active_toggle,
            active_action,
            saved,
            message,
            errors,
        )
        .await,
    )
}

/// The HX answer for a branch save or toggle: the
/// rebuilt form region plus the shell branch switcher
/// out of band (a rename or an activation changes what
/// the switcher lists).
fn form_answer(template: &BranchEditTemplate) -> Response {
    let mut html =
        super::fragment(crate::views::staff::branches::BranchFormTemplate::from_edit(template));
    html.push_str(&super::fragment(
        crate::views::staff::branches::BranchSwitcherTemplate::from_edit(template),
    ));
    super::fragment_response(html)
}

/// Builds the edit form from the branch's stored values
/// (the edit page's build, shared with the HX answers).
#[allow(clippy::result_large_err)]
async fn build_edit_form(
    pool: &PgPool,
    session: &Session,
    staff: &StaffIdentity,
    id: i64,
    saved: bool,
    message: Option<String>,
) -> Result<BranchEditTemplate, Response> {
    let branch = match branch_repository::find_branch(pool, id).await {
        Ok(Some(branch)) => branch,
        Ok(None) => return Err(super::not_found()),
        Err(e) => return Err(super::server_error("branch load failed", &e)),
    };
    Ok(build_form(
        pool,
        session,
        staff,
        crate::staff_text::current().msg_edit_branch,
        format!("/admin/branches/{id}"),
        &branch.name,
        &branch.name_en,
        &branch.address,
        &branch.phone,
        &branch.display_order.to_string(),
        (&branch.public_code, &branch.public_code),
        branch.is_active,
        true,
        format!("/admin/branches/{id}/active"),
        saved,
        message,
        Vec::new(),
    )
    .await)
}
/// The new-branch form (GET /admin/branches/new).
pub async fn new_page(
    State(pool): State<PgPool>,
    session: Session,
    CurrentStaff(staff): CurrentStaff,
) -> Response {
    if let Some(response) = gate(&pool, staff.id).await {
        return response;
    }
    render_form(
        &pool,
        &session,
        &staff,
        crate::staff_text::current().msg_new_branch,
        "/admin/branches".to_string(),
        "",
        "",
        "",
        "",
        "",
        ("", ""),
        true,
        false,
        String::new(),
        false,
        None,
        Vec::new(),
    )
    .await
}

/// Creates a branch (POST /admin/branches).
pub async fn create_branch(
    State(pool): State<PgPool>,
    session: Session,
    CurrentStaff(staff): CurrentStaff,
    Form(form): Form<BranchForm>,
) -> Response {
    if let Some(response) = gate(&pool, staff.id).await {
        return response;
    }
    let text = crate::session::staff_text(&session).await;
    match branch_admin::create_branch(&pool, &form, staff.id, &text).await {
        Ok(id) => {
            super::audit(
                &pool,
                Some(staff.id),
                "branch.create",
                Some("branch"),
                Some(id),
                Some(form.name.trim()),
            )
            .await;
            Redirect::to("/admin/branches?saved=1").into_response()
        }
        Err(AppError::Validation(errors)) => {
            render_form(
                &pool,
                &session,
                &staff,
                crate::staff_text::current().msg_new_branch,
                "/admin/branches".to_string(),
                &form.name,
                &form.name_en,
                &form.address,
                &form.phone,
                &form.display_order,
                (form.public_code.as_deref().unwrap_or_default(), ""),
                true,
                false,
                String::new(),
                false,
                None,
                errors,
            )
            .await
        }
        Err(e) => super::server_error("branch create failed", &e),
    }
}

/// The edit form (GET /admin/branches/{id}/edit).
pub async fn edit_page(
    State(pool): State<PgPool>,
    session: Session,
    CurrentStaff(staff): CurrentStaff,
    Path(id): Path<i64>,
    Query(query): Query<BranchListQuery>,
) -> Response {
    if let Some(response) = gate(&pool, staff.id).await {
        return response;
    }
    let branch = match branch_repository::find_branch(&pool, id).await {
        Ok(Some(branch)) => branch,
        Ok(None) => return super::not_found(),
        Err(e) => return super::server_error("branch load failed", &e),
    };
    render_form(
        &pool,
        &session,
        &staff,
        crate::staff_text::current().msg_edit_branch,
        format!("/admin/branches/{id}"),
        &branch.name,
        &branch.name_en,
        &branch.address,
        &branch.phone,
        &branch.display_order.to_string(),
        (&branch.public_code, &branch.public_code),
        branch.is_active,
        true,
        format!("/admin/branches/{id}/active"),
        query.saved.is_some(),
        None,
        Vec::new(),
    )
    .await
}

/// Saves an edit (POST /admin/branches/{id}).
pub async fn update_branch(
    State(pool): State<PgPool>,
    session: Session,
    CurrentStaff(staff): CurrentStaff,
    headers: axum::http::HeaderMap,
    Path(id): Path<i64>,
    Form(form): Form<BranchForm>,
) -> Response {
    let hx = super::is_hx(&headers);
    if let Some(response) = gate(&pool, staff.id).await {
        return response;
    }
    let text = crate::session::staff_text(&session).await;
    match branch_admin::update_branch(&pool, id, &form, staff.id, &text).await {
        Ok(()) => {
            super::audit(
                &pool,
                Some(staff.id),
                "branch.update",
                Some("branch"),
                Some(id),
                Some(form.name.trim()),
            )
            .await;
            if hx {
                return match build_edit_form(&pool, &session, &staff, id, true, None).await {
                    Ok(template) => form_answer(&template),
                    Err(response) => super::hx_full_redirect(response),
                };
            }
            Redirect::to(&format!("/admin/branches/{id}/edit?saved=1")).into_response()
        }
        Err(AppError::NotFound) => super::not_found(),
        Err(AppError::Validation(errors)) => {
            let is_active = branch_repository::find_branch(&pool, id)
                .await
                .ok()
                .flatten()
                .map(|branch| branch.is_active)
                .unwrap_or(true);
            if hx {
                let template = build_form(
                    &pool,
                    &session,
                    &staff,
                    crate::staff_text::current().msg_edit_branch,
                    format!("/admin/branches/{id}"),
                    &form.name,
                    &form.name_en,
                    &form.address,
                    &form.phone,
                    &form.display_order,
                    (form.public_code.as_deref().unwrap_or_default(), ""),
                    is_active,
                    true,
                    format!("/admin/branches/{id}/active"),
                    false,
                    None,
                    errors,
                )
                .await;
                return form_answer(&template);
            }
            render_form(
                &pool,
                &session,
                &staff,
                crate::staff_text::current().msg_edit_branch,
                format!("/admin/branches/{id}"),
                &form.name,
                &form.name_en,
                &form.address,
                &form.phone,
                &form.display_order,
                (form.public_code.as_deref().unwrap_or_default(), ""),
                is_active,
                true,
                format!("/admin/branches/{id}/active"),
                false,
                None,
                errors,
            )
            .await
        }
        Err(e) => super::server_error("branch update failed", &e),
    }
}

/// The activate/deactivate form.
#[derive(Debug, Deserialize)]
pub struct BranchActiveForm {
    /// "1" to activate, anything else deactivates.
    pub active: String,
}

/// Toggles a branch's active state (POST
/// /admin/branches/{id}/active).
pub async fn set_active(
    State(pool): State<PgPool>,
    session: Session,
    CurrentStaff(staff): CurrentStaff,
    headers: axum::http::HeaderMap,
    Path(id): Path<i64>,
    Form(form): Form<BranchActiveForm>,
) -> Response {
    let hx = super::is_hx(&headers);
    if let Some(response) = gate(&pool, staff.id).await {
        return response;
    }
    let active = form.active == "1";
    match branch_admin::set_branch_active(&pool, id, active, staff.id).await {
        Ok(()) => {
            super::audit(
                &pool,
                Some(staff.id),
                if active {
                    "branch.activate"
                } else {
                    "branch.deactivate"
                },
                Some("branch"),
                Some(id),
                None,
            )
            .await;
            if hx {
                return match build_edit_form(&pool, &session, &staff, id, true, None).await {
                    Ok(template) => form_answer(&template),
                    Err(response) => super::hx_full_redirect(response),
                };
            }
            Redirect::to("/admin/branches?saved=1").into_response()
        }
        Err(AppError::NotFound) => super::not_found(),
        Err(AppError::Conflict(message)) => {
            let branch = match branch_repository::find_branch(&pool, id).await {
                Ok(Some(branch)) => branch,
                Ok(None) => return super::not_found(),
                Err(e) => return super::server_error("branch load failed", &e),
            };
            if hx {
                let template = build_form(
                    &pool,
                    &session,
                    &staff,
                    crate::staff_text::current().msg_edit_branch,
                    format!("/admin/branches/{id}"),
                    &branch.name,
                    &branch.name_en,
                    &branch.address,
                    &branch.phone,
                    &branch.display_order.to_string(),
                    (&branch.public_code, &branch.public_code),
                    branch.is_active,
                    true,
                    format!("/admin/branches/{id}/active"),
                    false,
                    Some(message),
                    Vec::new(),
                )
                .await;
                return form_answer(&template);
            }
            render_form(
                &pool,
                &session,
                &staff,
                crate::staff_text::current().msg_edit_branch,
                format!("/admin/branches/{id}"),
                &branch.name,
                &branch.name_en,
                &branch.address,
                &branch.phone,
                &branch.display_order.to_string(),
                (&branch.public_code, &branch.public_code),
                branch.is_active,
                true,
                format!("/admin/branches/{id}/active"),
                false,
                Some(message),
                Vec::new(),
            )
            .await
        }
        Err(e) => super::server_error("branch toggle failed", &e),
    }
}

/// The sidebar switch form.
#[derive(Debug, Deserialize)]
pub struct BranchSwitchForm {
    /// The branch to work in.
    pub branch_id: String,
}

/// Switches the working branch (POST /admin/branch).
/// The posted ID is validated server-side: it must name
/// an ACTIVE branch; anything else is ignored and the
/// current context stands (W1).
pub async fn switch_branch(
    State(pool): State<PgPool>,
    session: Session,
    CurrentStaff(staff): CurrentStaff,
    Form(form): Form<BranchSwitchForm>,
) -> Response {
    if let Ok(id) = form.branch_id.trim().parse::<i64>() {
        match branch_repository::is_active(&pool, id).await {
            Ok(true) => {
                // DV-4: an active branch outside the account's
                // reach is refused and audited; the stored
                // selection is left as it was.
                let reach = crate::session::branch_reach(&pool, &staff).await;
                if !reach.contains(id) {
                    super::audit(
                        &pool,
                        Some(staff.id),
                        "branch.switch_refused",
                        Some("branch"),
                        Some(id),
                        None,
                    )
                    .await;
                    let text = crate::session::staff_text(&session).await;
                    return super::forbidden(
                        text.branch_switch_refused_heading,
                        text.branch_switch_refused_body,
                    );
                }
                let _ = session.insert(SESSION_BRANCH_ID, id).await;
            }
            // Unknown or inactive IDs are ignored, as before.
            Ok(false) => {}
            Err(e) => return super::server_error("branch switch check failed", &e),
        }
    }
    Redirect::to("/admin").into_response()
}
