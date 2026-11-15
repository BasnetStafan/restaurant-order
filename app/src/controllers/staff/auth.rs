//! Staff sign-in and sign-out.
//!
//! Failure wording is generic by design (see messages.rs): the
//! query string only names the case, never reflects input, and
//! the throttle is checked before any credential work.

use std::net::SocketAddr;

use axum::Form;
use axum::extract::{ConnectInfo, Query, State};
use axum::http::HeaderMap;
use axum::response::{IntoResponse, Redirect, Response};
use serde::Deserialize;
use sqlx::PgPool;
use tower_sessions::Session;

use crate::auth_throttle;
use crate::controllers::render;
use crate::error::AppError;
use crate::messages::{STAFF_LOGIN_FAILED_MESSAGE, STAFF_LOGIN_THROTTLED_MESSAGE};
use crate::services::staff_auth;
use crate::session::{CurrentStaff, OptionalCurrentStaff, SESSION_STAFF_ID};
use crate::views::staff::auth::LoginTemplate;

/// Query of the login page: the failure case, if any.
#[derive(Deserialize)]
pub struct LoginQuery {
    /// "failed" or "throttled"; anything else shows no notice.
    pub error: Option<String>,
    /// The email the failed attempt used, echoed back into
    /// the form so a refusal never blanks it (U19).
    pub email: Option<String>,
}

/// The single admin entry point (Basnet's shape, matching
/// the EC store): GET /admin renders the DASHBOARD when
/// signed in and the LOGIN FORM when signed out - there is
/// no /admin/login URL. The login form posts back to
/// /admin itself (the `login` handler below).
pub async fn entry(
    State(pool): State<PgPool>,
    current: OptionalCurrentStaff,
    Query(query): Query<LoginQuery>,
) -> Response {
    match current.0 {
        Some(staff) => super::dashboard::dashboard(State(pool), CurrentStaff(staff)).await,
        None => login_page(OptionalCurrentStaff(None), Query(query)).await,
    }
}

/// Renders the login page, or bounces a signed-in staff member
/// to the dashboard.
pub async fn login_page(
    current: OptionalCurrentStaff,
    Query(query): Query<LoginQuery>,
) -> Response {
    if current.0.is_some() {
        return Redirect::to("/admin").into_response();
    }
    let error = match query.error.as_deref() {
        Some("throttled") => Some(STAFF_LOGIN_THROTTLED_MESSAGE.to_string()),
        Some("failed") => Some(STAFF_LOGIN_FAILED_MESSAGE.to_string()),
        _ => None,
    };
    render(LoginTemplate {
        asset_version: crate::asset_fingerprint().to_string(),
        error,
        email: query.email.clone().unwrap_or_default(),
    })
}

/// Minimal percent-encoding for a query value (the
/// email echo): unreserved bytes pass, the rest encode.
fn urlencoding(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for byte in text.bytes() {
        match byte {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(byte as char)
            }
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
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
    headers: HeaderMap,
    session: Session,
    Form(form): Form<LoginForm>,
) -> Response {
    // S2: the throttle keys on the EFFECTIVE client IP (the
    // guard's own derivation), so through the tunnel each
    // visitor carries their own bucket instead of the whole
    // shop sharing the loopback peer's.
    let ip = crate::staff_ip_guard::effective_ip(&addr, &headers)
        .map(|ip| ip.to_string())
        .unwrap_or_else(|| addr.ip().to_string());
    let email_key = form.email.trim().to_lowercase();
    if auth_throttle::staff_is_blocked(&email_key, &ip) {
        // A throttled attempt leaves the same forensic row
        // as a failed one (D12): email only, never the
        // password or the address beyond the throttle's own
        // in-memory keying.
        super::audit(
            &pool,
            None,
            "staff.login_failed",
            Some("staff"),
            None,
            Some(&email_key),
        )
        .await;
        return Redirect::to(&format!(
            "/admin?error=throttled&email={}",
            urlencoding(&email_key)
        ))
        .into_response();
    }
    match staff_auth::authenticate(&pool, &form.email, &form.password).await {
        Ok(identity) => {
            auth_throttle::staff_record_success(&email_key, &ip);
            // Rotate the session ID at the privilege boundary:
            // the anonymous pre-login ID (which an attacker
            // could have fixed in the victim's browser) must
            // not become the signed-in one.
            let _ = session.cycle_id().await;
            let _ = session.insert(SESSION_STAFF_ID, identity.id).await;
            super::audit(&pool, Some(identity.id), "staff.login", None, None, None).await;
            Redirect::to("/admin").into_response()
        }
        Err(AppError::Conflict(_)) => {
            auth_throttle::staff_record_failure(&email_key, &ip);
            // The forensic trail for brute force (D12):
            // one row per failed attempt, email only.
            super::audit(
                &pool,
                None,
                "staff.login_failed",
                Some("staff"),
                None,
                Some(&email_key),
            )
            .await;
            Redirect::to(&format!(
                "/admin?error=failed&email={}",
                urlencoding(&email_key)
            ))
            .into_response()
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
    Redirect::to("/admin").into_response()
}
