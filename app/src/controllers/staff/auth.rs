//! Staff sign-in and sign-out.
//!
//! Failure wording is generic by design (see messages.rs): the
//! query string only names the case, never reflects input, and
//! the throttle is checked before any credential work.

use std::net::SocketAddr;

use axum::Form;
use axum::extract::{ConnectInfo, Query, State};
use axum::response::{IntoResponse, Redirect, Response};
use serde::Deserialize;
use sqlx::PgPool;
use tower_sessions::Session;

use crate::auth_throttle;
use crate::controllers::render;
use crate::error::AppError;
use crate::messages::{STAFF_LOGIN_FAILED_MESSAGE, STAFF_LOGIN_THROTTLED_MESSAGE};
use crate::services::staff_auth;
use crate::session::{OptionalCurrentStaff, SESSION_STAFF_ID};
use crate::views::staff::auth::LoginTemplate;

/// Query of the login page: the failure case, if any.
#[derive(Deserialize)]
pub struct LoginQuery {
    /// "failed" or "throttled"; anything else shows no notice.
    pub error: Option<String>,
}

/// Renders the login page, or bounces a signed-in staff member
/// to the dashboard.
pub async fn login_page(
    current: OptionalCurrentStaff,
    Query(query): Query<LoginQuery>,
) -> Response {
    if current.0.is_some() {
        return Redirect::to("/staff").into_response();
    }
    let error = match query.error.as_deref() {
        Some("throttled") => Some(STAFF_LOGIN_THROTTLED_MESSAGE.to_string()),
        Some("failed") => Some(STAFF_LOGIN_FAILED_MESSAGE.to_string()),
        _ => None,
    };
    render(LoginTemplate {
        asset_version: crate::asset_fingerprint().to_string(),
        error,
    })
}

/// The login form.
#[derive(Deserialize)]
pub struct LoginForm {
    /// Submitted email (normalised by the service).
    pub email: String,
    /// Submitted password.
    pub password: String,
}

/// Attempts one login: on success the staff ID enters the
/// session (the CSRF middleware rotates the token on the
/// identity change) and the dashboard answers.
pub async fn login(
    State(pool): State<PgPool>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    session: Session,
    Form(form): Form<LoginForm>,
) -> Response {
    let ip = addr.ip().to_string();
    let email_key = form.email.trim().to_lowercase();
    if auth_throttle::staff_is_blocked(&email_key, &ip) {
        return Redirect::to("/staff/login?error=throttled").into_response();
    }
    match staff_auth::authenticate(&pool, &form.email, &form.password).await {
        Ok(identity) => {
            auth_throttle::staff_record_success(&email_key, &ip);
            let _ = session.insert(SESSION_STAFF_ID, identity.id).await;
            super::audit(&pool, Some(identity.id), "staff.login", None, None, None).await;
            Redirect::to("/staff").into_response()
        }
        Err(AppError::Conflict(_)) => {
            auth_throttle::staff_record_failure(&email_key, &ip);
            Redirect::to("/staff/login?error=failed").into_response()
        }
        Err(e) => super::server_error("staff login failed", &e),
    }
}

/// Signs out: the whole session record is deleted, not just
/// the identity key, so nothing of the session survives.
pub async fn logout(State(pool): State<PgPool>, session: Session) -> Response {
    let staff_id = session.get::<i64>(SESSION_STAFF_ID).await.ok().flatten();
    let _ = session.delete().await;
    if let Some(id) = staff_id {
        super::audit(&pool, Some(id), "staff.logout", None, None, None).await;
    }
    Redirect::to("/staff/login").into_response()
}
