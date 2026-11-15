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

use crate::controllers::render;
use crate::error::AppError;
use crate::models::staff::StaffIdentity;
use crate::repositories::staff_repository;
use crate::services::staff_admin::{self, StaffCreateForm, StaffEditForm};
use crate::session::CurrentStaff;
use crate::validation::FieldError;
use crate::views::staff::accounts::{StaffEditTemplate, StaffListTemplate, StaffRow};
use crate::views::staff::jst_text;

/// The ?saved=1 flag the PRG redirects carry.
#[derive(Debug, Deserialize)]
pub struct SavedQuery {
    /// Present after a successful save redirect.
    pub saved: Option<String>,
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
) -> StaffEditTemplate {
    StaffEditTemplate {
        asset_version: crate::asset_fingerprint().to_string(),
        staff_name: staff.display_name.clone(),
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
    }
}

/// GET /admin/staff — the account list.
pub async fn list(State(pool): State<PgPool>, CurrentStaff(staff): CurrentStaff) -> Response {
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
            id: account.id,
            display_name: account.display_name,
            email: account.email,
        })
        .collect();
    render(StaffListTemplate {
        asset_version: crate::asset_fingerprint().to_string(),
        staff_name: staff.display_name.clone(),
        nav: "staff",
        rows,
    })
}

/// GET /admin/staff/new — the blank register form.
pub async fn new_page(CurrentStaff(staff): CurrentStaff) -> Response {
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
    ))
}

/// POST /admin/staff — registers one account.
pub async fn create(
    State(pool): State<PgPool>,
    CurrentStaff(staff): CurrentStaff,
    Form(form): Form<StaffCreateForm>,
) -> Response {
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
        Err(AppError::Validation(errors)) => render(edit_template(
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
        )),
        Err(e) => super::server_error("staff create failed", &e),
    }
}

/// GET /admin/staff/{id}/edit — the edit form.
pub async fn edit_page(
    State(pool): State<PgPool>,
    CurrentStaff(staff): CurrentStaff,
    Path(id): Path<i64>,
    Query(query): Query<SavedQuery>,
) -> Response {
    let target = match staff_repository::find_identity_by_id(&pool, id).await {
        Ok(Some(target)) => target,
        Ok(None) => return super::not_found(),
        Err(e) => return super::server_error("staff load failed", &e),
    };
    render(edit_template(
        &staff,
        "Edit Staff",
        format!("/admin/staff/{id}"),
        query.saved.is_some(),
        target.display_name,
        target.email,
        target.is_active,
        true,
        None,
        Vec::new(),
    ))
}

/// POST /admin/staff/{id} — applies one edit.
pub async fn update(
    State(pool): State<PgPool>,
    CurrentStaff(staff): CurrentStaff,
    Path(id): Path<i64>,
    Form(form): Form<StaffEditForm>,
) -> Response {
    match staff_admin::update_staff(&pool, id, &form, staff.id).await {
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
        Err(AppError::Validation(errors)) => render(edit_template(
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
        )),
        Err(AppError::Conflict(message)) => {
            let target = staff_repository::find_identity_by_id(&pool, id)
                .await
                .ok()
                .flatten();
            match target {
                Some(target) => render(edit_template(
                    &staff,
                    "Edit Staff",
                    format!("/admin/staff/{id}"),
                    false,
                    target.display_name,
                    target.email,
                    target.is_active,
                    true,
                    Some(message),
                    Vec::new(),
                )),
                None => super::not_found(),
            }
        }
        Err(AppError::NotFound) => super::not_found(),
        Err(e) => super::server_error("staff update failed", &e),
    }
}
