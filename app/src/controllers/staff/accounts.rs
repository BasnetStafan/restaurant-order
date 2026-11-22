//! Staff account screens (Phase E): list, register, edit
//! (profile, password reset, activate/deactivate) in the
//! EC admin-account composition. Mutations redirect back
//! to the same page (PRG); guard refusals re-render the
//! edit page with the reason.

use axum::Form;
use axum::extract::{Path, Query, State};
use axum::response::{IntoResponse, Redirect, Response};
use serde::Deserialize;
use sqlx::PgPool;
use tower_sessions::Session;

use crate::controllers::render;
use crate::error::AppError;
use crate::models::staff::{PERMISSION_SETTINGS, StaffIdentity};
use crate::repositories::staff_repository;
use crate::services::form_ticket_service;
use crate::services::staff_admin::{self, StaffCreateForm, StaffEditForm};
use crate::session::CurrentStaff;
use crate::validation::FieldError;
use crate::views::staff::accounts::{
    PermissionRow, StaffEditTemplate, StaffListTemplate, StaffRow,
};
use crate::views::staff::jst_text;

/// The ?saved=1 flag the PRG redirects carry.
#[derive(Debug, Deserialize)]
pub struct SavedQuery {
    /// Present after a successful save redirect.
    pub saved: Option<String>,
    /// Present as "?stale=1" after a refused stale save
    /// (the form-ticket guard): the page explains.
    pub stale: Option<String>,
}

/// The form-ticket scope for one account's edit form
/// (docs/LOCKING_INVENTORY.md).
fn staff_scope(id: i64) -> String {
    format!("staff:{id}")
}

/// Mints a fresh ticket for one account's edit form
/// from its current stamp.
async fn fresh_ticket(pool: &PgPool, session: &Session, id: i64) -> String {
    match staff_repository::find_updated_at(pool, id).await {
        Ok(Some(stamp)) => {
            form_ticket_service::issue(session, &staff_scope(id), stamp.timestamp_micros()).await
        }
        Ok(None) => String::new(),
        Err(e) => {
            // Not silent (CR-30): the form renders
            // ticketless and its save will be refused as
            // stale; this log is the only place that
            // story is visible.
            tracing::error!("staff form-ticket stamp read failed for account {id}: {e}");
            String::new()
        }
    }
}

/// Re-renders the edit form from the account's CURRENT
/// stored values with a refusal message and a fresh
/// ticket: the stale save's landing (nothing the stale
/// form typed is applied or kept).
async fn render_current_edit(
    pool: &PgPool,
    staff: &StaffIdentity,
    session: &Session,
    id: i64,
    message: String,
) -> Response {
    let target = match staff_repository::find_identity_by_id(pool, id).await {
        Ok(target) => target,
        Err(e) => {
            // Logged (CR-22): a failed load must not read
            // as a plain not-found, nor a failed
            // permission read as a revocation.
            tracing::error!("staff re-render load failed for account {id}: {e}");
            None
        }
    };
    match target {
        Some(target) => {
            let permissions = match staff_repository::find_permissions(pool, id).await {
                Ok(permissions) => permissions,
                Err(e) => {
                    tracing::error!("staff permission read failed for account {id}: {e}");
                    Vec::new()
                }
            };
            render(edit_template(
                staff,
                "Edit Staff",
                format!("/admin/staff/{id}"),
                false,
                target.display_name,
                target.email,
                target.is_active,
                true,
                Some(message),
                Vec::new(),
                &permissions,
                fresh_ticket(pool, session, id).await,
            ))
        }
        None => super::not_found(),
    }
}

/// Builds the register/edit form (shared by the new page,
/// the edit page and refusals).
#[allow(clippy::too_many_arguments)]
fn edit_template(
    staff: &StaffIdentity,
    heading: &str,
    action: String,
    saved: bool,
    display_name: String,
    email: String,
    is_active: bool,
    show_active: bool,
    message: Option<String>,
    errors: Vec<FieldError>,
    permissions: &[String],
    form_ticket: String,
) -> StaffEditTemplate {
    StaffEditTemplate {
        asset_version: crate::asset_fingerprint().to_string(),
        staff_name: staff.display_name.clone(),
        can_counter_entry: staff.has_permission(crate::models::staff::PERMISSION_ORDER_UPDATE),
        can_settings: staff.has_permission(crate::models::staff::PERMISSION_SETTINGS),
        nav: "staff",
        heading: heading.to_string(),
        action,
        saved,
        display_name,
        email,
        is_active,
        show_active,
        message,
        errors,
        permission_rows: crate::models::staff::ALL_PERMISSIONS
            .iter()
            .map(|(key, label)| PermissionRow {
                key,
                label,
                checked: permissions.iter().any(|p| p == key),
            })
            .collect(),
        form_ticket,
    }
}

/// The surface's gate: these screens administer the
/// permissions themselves, so they require the settings
/// permission, read fresh from the account row on every
/// request (RP-02) — the printer setup page's pattern. No
/// grant: no list, no form, no save.
async fn gate(pool: &PgPool, staff_id: i64) -> Option<Response> {
    match crate::services::staff_auth::has_permission(pool, staff_id, PERMISSION_SETTINGS).await {
        Ok(true) => None,
        Ok(false) => Some(super::forbidden(
            "Staff accounts are not permitted",
            "Your staff account does not hold the settings permission, \
             which staff account management requires. It can be granted \
             by an account that holds it (Staff Accounts \u{2192} Edit \u{2192} Permissions).",
        )),
        Err(e) => Some(super::server_error("permission check failed", &e)),
    }
}

/// GET /admin/staff — the account list.
pub async fn list(State(pool): State<PgPool>, CurrentStaff(staff): CurrentStaff) -> Response {
    if let Some(response) = gate(&pool, staff.id).await {
        return response;
    }
    let accounts = match staff_repository::list_staff(&pool).await {
        Ok(rows) => rows,
        Err(e) => return super::server_error("staff list load failed", &e),
    };
    let rows = accounts
        .into_iter()
        .map(|account| StaffRow {
            is_self: account.id == staff.id,
            state_label: if account.is_active {
                "Active"
            } else {
                "Inactive"
            }
            .to_string(),
            state_class: if account.is_active {
                "status-public"
            } else {
                "status-archived"
            },
            last_login_text: match account.last_login_at {
                Some(ts) => jst_text(ts),
                None => "Never".to_string(),
            },
            permissions_label: account.permissions_label(),
            id: account.id,
            display_name: account.display_name,
            email: account.email,
        })
        .collect();
    render(StaffListTemplate {
        asset_version: crate::asset_fingerprint().to_string(),
        staff_name: staff.display_name.clone(),
        can_counter_entry: staff.has_permission(crate::models::staff::PERMISSION_ORDER_UPDATE),
        can_settings: staff.has_permission(crate::models::staff::PERMISSION_SETTINGS),
        nav: "staff",
        rows,
    })
}

/// GET /admin/staff/new — the blank register form.
pub async fn new_page(State(pool): State<PgPool>, CurrentStaff(staff): CurrentStaff) -> Response {
    if let Some(response) = gate(&pool, staff.id).await {
        return response;
    }
    render(edit_template(
        &staff,
        "Register Staff",
        "/admin/staff".to_string(),
        false,
        String::new(),
        String::new(),
        true,
        false,
        None,
        Vec::new(),
        &[],
        String::new(),
    ))
}

/// POST /admin/staff — registers one account.
pub async fn create(
    State(pool): State<PgPool>,
    CurrentStaff(staff): CurrentStaff,
    Form(form): Form<StaffCreateForm>,
) -> Response {
    if let Some(response) = gate(&pool, staff.id).await {
        return response;
    }
    match staff_admin::create_staff(&pool, &form, staff.id).await {
        Ok(id) => {
            super::audit(
                &pool,
                Some(staff.id),
                "staff.create",
                Some("staff"),
                Some(id),
                Some(form.email.trim()),
            )
            .await;
            Redirect::to(&format!("/admin/staff/{id}/edit?saved=1")).into_response()
        }
        Err(AppError::Validation(errors)) => {
            let submitted = form.permissions();
            render(edit_template(
                &staff,
                "Register Staff",
                "/admin/staff".to_string(),
                false,
                form.display_name,
                form.email,
                true,
                false,
                None,
                errors,
                &submitted,
                String::new(),
            ))
        }
        Err(e) => super::server_error("staff create failed", &e),
    }
}

/// GET /admin/staff/{id}/edit — the edit form.
pub async fn edit_page(
    State(pool): State<PgPool>,
    CurrentStaff(staff): CurrentStaff,
    session: Session,
    Path(id): Path<i64>,
    Query(query): Query<SavedQuery>,
) -> Response {
    if let Some(response) = gate(&pool, staff.id).await {
        return response;
    }
    let target = match staff_repository::find_identity_by_id(&pool, id).await {
        Ok(Some(target)) => target,
        Ok(None) => return super::not_found(),
        Err(e) => return super::server_error("staff load failed", &e),
    };
    let permissions = match staff_repository::find_permissions(&pool, id).await {
        Ok(permissions) => permissions,
        Err(e) => return super::server_error("staff load failed", &e),
    };
    let message = query
        .stale
        .is_some()
        .then(|| crate::messages::STALE_FORM_MESSAGE.to_string());
    render(edit_template(
        &staff,
        "Edit Staff",
        format!("/admin/staff/{id}"),
        query.saved.is_some(),
        target.display_name,
        target.email,
        target.is_active,
        true,
        message,
        Vec::new(),
        &permissions,
        fresh_ticket(&pool, &session, id).await,
    ))
}

/// POST /admin/staff/{id} — applies one edit.
pub async fn update(
    State(pool): State<PgPool>,
    CurrentStaff(staff): CurrentStaff,
    session: Session,
    Path(id): Path<i64>,
    Form(form): Form<StaffEditForm>,
) -> Response {
    if let Some(response) = gate(&pool, staff.id).await {
        return response;
    }
    // Spend the form ticket first
    // (docs/LOCKING_INVENTORY.md): without a valid
    // ticket the save is refused as stale and the form
    // re-renders from the current stored values.
    let Some(expected) =
        form_ticket_service::consume(&session, &staff_scope(id), &form.form_ticket).await
    else {
        return render_current_edit(
            &pool,
            &staff,
            &session,
            id,
            crate::messages::STALE_FORM_MESSAGE.to_string(),
        )
        .await;
    };
    match staff_admin::update_staff(&pool, id, &form, staff.id, Some(expected)).await {
        Ok(outcome) => {
            let action = if outcome.deactivated {
                "staff.deactivate"
            } else if outcome.activated {
                "staff.activate"
            } else if outcome.password_reset {
                "staff.password_reset"
            } else {
                "staff.update"
            };
            // One audit row, but the detail names EVERY
            // effect of a combined edit (D14): the primary
            // action alone used to hide that a password was
            // also reset, or an account also deactivated.
            let mut effects = vec!["profile updated"];
            if outcome.password_reset {
                effects.push("password reset");
            }
            if outcome.activated {
                effects.push("activated");
            }
            if outcome.deactivated {
                effects.push("deactivated");
            }
            if outcome.permissions_changed {
                effects.push("permissions updated");
            }
            let detail = effects.join("; ");
            super::audit(
                &pool,
                Some(staff.id),
                action,
                Some("staff"),
                Some(id),
                Some(&detail),
            )
            .await;
            Redirect::to(&format!("/admin/staff/{id}/edit?saved=1")).into_response()
        }
        Err(AppError::Validation(errors)) => {
            let submitted = form.permissions();
            render(edit_template(
                &staff,
                "Edit Staff",
                format!("/admin/staff/{id}"),
                false,
                form.display_name,
                form.email,
                form.is_active.is_some(),
                true,
                None,
                errors,
                &submitted,
                fresh_ticket(&pool, &session, id).await,
            ))
        }
        Err(AppError::Conflict(message)) => {
            render_current_edit(&pool, &staff, &session, id, message).await
        }
        Err(AppError::NotFound) => super::not_found(),
        Err(e) => super::server_error("staff update failed", &e),
    }
}
