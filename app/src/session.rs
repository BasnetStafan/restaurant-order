//! Session keys and helpers for the staff surface, plus the
//! CSRF token helpers shared by the CSRF middleware.
//!
//! One identity exists behind a session: the staff member.
//! (The customer surface is anonymous in Session 1; Session 2
//! adds the table-session keys next to these.) The session
//! record itself lives in PostgreSQL (see
//! [`crate::session_store`]).

use axum::extract::FromRequestParts;
use axum::http::StatusCode;
use axum::http::request::Parts;
use axum::response::Redirect;
use rand::Rng;
use sha2::{Digest, Sha256};
use sqlx::PgPool;
use tower_sessions::Session;

use crate::hmac_util::hex_encode;
use crate::models::staff::StaffIdentity;
use crate::repositories::staff_repository;

/// Session key for the signed-in staff member's ID.
pub const SESSION_STAFF_ID: &str = "staff_id";
/// Session key for the per-session CSRF token.
pub const SESSION_CSRF_TOKEN: &str = "csrf_token";
/// Session key for the credential fingerprint the CSRF token
/// was last reconciled against (see [`crate::csrf`]).
pub const SESSION_CSRF_FINGERPRINT: &str = "csrf_fingerprint";
/// Session key for the dine-in front's language choice
/// ("ja" or "en"), kept per phone session.
pub const SESSION_LANG: &str = "lang";
/// Session key (customer phone session) for the bound table
/// session's ID, set by the QR entry point.
pub const SESSION_TABLE_SESSION_ID: &str = "table_session_id";
/// Session key (customer phone session) for the SHA-256
/// fingerprint of the table token the phone scanned, set by
/// the QR entry point beside the table session ID. The
/// binding dies with the token (RP-06): regeneration
/// replaces the table's stored hash, the fingerprint stops
/// matching, and the phone must scan the new QR.
pub const SESSION_TABLE_TOKEN_HASH: &str = "table_token_hash";
/// Session key (customer phone session) for the takeout cart
/// key, created on first use in Session 4.
pub const SESSION_CART_KEY: &str = "cart_key";

/// The phone's own latest takeout order (prepay ownership).
pub const SESSION_TAKEOUT_ORDER_ID: &str = "takeout_order_id";

/// Generates a 256-bit random token as lowercase hex: CSRF
/// tokens and dining-table tokens.
pub(crate) fn generate_token() -> String {
    let mut rng = rand::thread_rng();
    (0..32)
        .map(|_| format!("{:02x}", rng.r#gen::<u8>()))
        .collect()
}

/// Resolves the client IP for throttling and access control:
/// the proxy's first `x-forwarded-for` entry when proxy headers
/// are trusted (`TRUST_PROXY_HEADERS=1`), otherwise the peer
/// address.
pub fn client_ip(addr: &std::net::SocketAddr, headers: &axum::http::HeaderMap) -> String {
    if std::env::var("TRUST_PROXY_HEADERS").as_deref() == Ok("1")
        && let Some(first) = headers
            .get("x-forwarded-for")
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.split(',').next())
    {
        return first.trim().to_string();
    }
    addr.ip().to_string()
}

/// Constant-time string comparison for token checks, so a
/// correct prefix cannot be probed through response timing.
pub fn constant_time_eq(a: &str, b: &str) -> bool {
    let (a, b) = (a.as_bytes(), b.as_bytes());
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for i in 0..a.len() {
        diff |= a[i] ^ b[i];
    }
    diff == 0
}

/// Returns the session's CSRF token, creating and storing one
/// on first use.
pub async fn csrf_token(session: &Session) -> String {
    if let Ok(Some(token)) = session.get::<String>(SESSION_CSRF_TOKEN).await {
        return token;
    }
    let token = generate_token();
    let _ = session.insert(SESSION_CSRF_TOKEN, token.clone()).await;
    token
}

/// Whether a submitted token matches the session's CSRF token.
pub async fn csrf_valid(session: &Session, submitted: &str) -> bool {
    match session.get::<String>(SESSION_CSRF_TOKEN).await {
        Ok(Some(token)) => !submitted.is_empty() && constant_time_eq(&token, submitted),
        _ => false,
    }
}

/// Replaces the session's CSRF token with a fresh one; returns
/// the new token.
pub async fn csrf_rotate(session: &Session) -> String {
    let token = generate_token();
    let _ = session.insert(SESSION_CSRF_TOKEN, token.clone()).await;
    token
}

/// The 403 answered when a CSRF check fails. The staff surface
/// is English; the customer surface shares this body in
/// Session 2 (revisit then if a Japanese body is wanted).
pub fn forbidden() -> (StatusCode, &'static str) {
    (
        StatusCode::FORBIDDEN,
        "Invalid request. Please reload the page and try again.",
    )
}

/// The credential state the CSRF middleware reconciles the
/// session's token against.
pub enum CredentialState {
    /// The staff member's current credential fingerprint.
    Fingerprint(String),
    /// The session is being torn down; nothing may be written
    /// back into the record it deletes. (No Session 1 flow
    /// produces this; the variant is part of the middleware
    /// contract.)
    TornDown,
}

/// Derives a credential fingerprint from secret-bearing fields:
/// each field is length-prefixed so field boundaries can never
/// be shifted to a colliding concatenation.
fn derive_credential_fingerprint(fields: &[&str]) -> String {
    let mut hasher = Sha256::new();
    for field in fields {
        hasher.update((field.len() as u64).to_be_bytes());
        hasher.update(field.as_bytes());
    }
    hex_encode(&hasher.finalize())
}

/// Loads the signed-in staff identity for a session, if any.
///
/// A disabled account resolves as signed out on every request,
/// so deactivation takes effect immediately — no session-store
/// surgery is needed to cut access. A failed lookup means
/// signed out, never an error.
pub async fn current_staff(pool: &PgPool, session: &Session) -> Option<StaffIdentity> {
    let staff_id = session.get::<i64>(SESSION_STAFF_ID).await.ok()??;
    match staff_repository::find_identity_by_id(pool, staff_id).await {
        Ok(identity) => identity.filter(|s| s.is_active),
        Err(e) => {
            tracing::error!(staff_id, "current staff lookup failed: {e}");
            None
        }
    }
}

/// The credential state for the session's staff member, or
/// None when signed out or the row cannot be loaded.
pub async fn credential_state(pool: &PgPool, session: &Session) -> Option<CredentialState> {
    let staff_id = session.get::<i64>(SESSION_STAFF_ID).await.ok()??;
    match staff_repository::find_staff_auth_by_id(pool, staff_id).await {
        Ok(Some(staff)) => Some(CredentialState::Fingerprint(derive_credential_fingerprint(
            &[&staff.password_hash, &staff.email],
        ))),
        Ok(None) => None,
        Err(e) => {
            tracing::error!(staff_id, "credential fingerprint load failed: {e}");
            None
        }
    }
}

/// Reads the session the session layer attached to the request.
fn session_from(parts: &Parts) -> Option<Session> {
    parts.extensions.get::<Session>().cloned()
}

/// The signed-in staff identity when present, as an extractor:
/// never rejects, for handlers that render differently when
/// signed in (the login page).
pub struct OptionalCurrentStaff(pub Option<StaffIdentity>);

impl FromRequestParts<PgPool> for OptionalCurrentStaff {
    type Rejection = std::convert::Infallible;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &PgPool,
    ) -> Result<Self, Self::Rejection> {
        let Some(session) = session_from(parts) else {
            return Ok(Self(None));
        };
        Ok(Self(current_staff(state, &session).await))
    }
}

/// The signed-in staff identity, for staff-only handlers.
/// Signed-out requests are redirected to the login page
/// instead of seeing an error.
pub struct CurrentStaff(pub StaffIdentity);

impl FromRequestParts<PgPool> for CurrentStaff {
    type Rejection = Redirect;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &PgPool,
    ) -> Result<Self, Self::Rejection> {
        match OptionalCurrentStaff::from_request_parts(parts, state).await {
            Ok(OptionalCurrentStaff(Some(staff))) => Ok(Self(staff)),
            _ => Err(Redirect::to("/admin")),
        }
    }
}
