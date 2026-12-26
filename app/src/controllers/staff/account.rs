//! The signed-in member's own account (W2): the
//! self-service password change. Any signed-in staff
//! member may open it — there is deliberately no
//! permission gate, because the authorising credential
//! is knowledge of the CURRENT password, which the
//! service verifies before anything is written.

use axum::Form;
use axum::extract::{Query, State};
use axum::response::{IntoResponse, Redirect, Response};
use serde::Deserialize;
use sqlx::PgPool;
use tower_sessions::Session;

use crate::controllers::render;
use crate::error::AppError;
use crate::services::staff_admin;
use crate::session::CurrentStaff;
use crate::validation::FieldError;
use crate::views::staff::account::PasswordChangeTemplate;

/// The page's query string.
#[derive(Debug, Deserialize)]
pub struct PasswordQuery {
    /// The saved flag of the post-change redirect.
    pub saved: Option<String>,
}

/// Builds the page with the layout context resolved.
async fn page(
    pool: &PgPool,
    session: &Session,
    staff: &crate::models::staff::StaffIdentity,
    saved: bool,
    message: Option<String>,
    errors: Vec<FieldError>,
) -> Response {
    let (branch_id, branches) = crate::session::branch_context(pool, session, staff).await;
    render(PasswordChangeTemplate {
        asset_version: crate::asset_fingerprint().to_string(),
        text: crate::session::staff_text(session).await,
        staff_name: staff.display_name.clone(),
        can_counter_entry: staff.has_permission(crate::models::staff::PERMISSION_ORDER_UPDATE),
        can_settings: staff.has_permission(crate::models::staff::PERMISSION_SETTINGS),
        nav_access: crate::views::staff::NavAccess::from_identity(staff),
        nav: "",
        branch_id,
        branches,
        saved,
        message,
        errors,
    })
}

/// The change-password form.
pub async fn password_page(
    State(pool): State<PgPool>,
    session: Session,
    CurrentStaff(staff): CurrentStaff,
    Query(query): Query<PasswordQuery>,
) -> Response {
    page(
        &pool,
        &session,
        &staff,
        query.saved.is_some(),
        None,
        Vec::new(),
    )
    .await
}

/// The change-password submission.
#[derive(Debug, Deserialize)]
pub struct PasswordChangeForm {
    /// The member's current password (verified first).
    pub current_password: String,
    /// The new password (12+ characters).
    pub password: String,
    /// The new password again.
    pub password_confirm: String,
}

/// Applies the change: success lands back on the form
/// with the saved flash and an audit row; a validation
/// failure re-renders the form with its field errors.
pub async fn password_change(
    State(pool): State<PgPool>,
    session: Session,
    CurrentStaff(staff): CurrentStaff,
    Form(form): Form<PasswordChangeForm>,
) -> Response {
    match staff_admin::change_own_password(
        &pool,
        staff.id,
        &form.current_password,
        &form.password,
        &form.password_confirm,
    )
    .await
    {
        Ok(()) => {
            // Phase 6 (SEC-5): every other session of this
            // account ends; this one stays signed in.
            let ended = crate::session::end_staff_sessions(&pool, staff.id, session.id()).await;
            super::audit(
                &pool,
                Some(staff.id),
                "staff.password_change",
                Some("staff"),
                Some(staff.id),
                Some(&format!(
                    "own password changed; {ended} other session(s) ended"
                )),
            )
            .await;
            Redirect::to("/admin/account/password?saved=1").into_response()
        }
        Err(AppError::Validation(errors)) => {
            page(&pool, &session, &staff, false, None, errors).await
        }
        Err(e) => super::server_error("changing the password failed", &e),
    }
}
