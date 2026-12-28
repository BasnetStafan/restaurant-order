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
use crate::repositories::{branch_repository, staff_repository};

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

/// Customer session key: this phone's row of the bound visit
/// (KR-1, table_session_phones.id), its right to change it.
pub const SESSION_TABLE_PHONE_ID: &str = "table_phone_id";

/// Customer session key: the "visit to this table ended" notes,
/// (table ID, business date, visit ID) triples (KR-1, TA-4).
pub const SESSION_ENDED_VISITS: &str = "ended_visits";

/// Customer session key: this phone's rows (IDs) of the visits it
/// joined at other tables before the bound one (KR-1, TA-19).
pub const SESSION_OTHER_PHONE_IDS: &str = "other_table_phone_ids";

/// Session key (customer phone session) for the takeout cart
/// key, created on first use in Session 4.
pub const SESSION_CART_KEY: &str = "cart_key";

/// The phone's own latest takeout order (its status page).
pub const SESSION_TAKEOUT_ORDER_ID: &str = "takeout_order_id";
/// Session key: the phone's takeout branch, chosen by a
/// takeout code link `/takeout/b/<code>` (DV-5). Absent
/// means the default branch.
pub const SESSION_TAKEOUT_BRANCH_ID: &str = "takeout_branch_id";
/// Session key (staff session) for the admin-UI language
/// choice ("en" / "ja", platform programme W3). Distinct
/// from the customer surface's SESSION_LANG on purpose:
/// the two surfaces share one session record, and neither
/// surface's toggle may move the other's.
pub const SESSION_STAFF_LANG: &str = "staff_lang";
/// Session key (staff session) for the selected working
/// branch (platform programme W1). Written only by the
/// branch switch endpoint, only after the branch is
/// confirmed active; resolved per request by
/// [`working_branch`], never trusted on its own.
pub const SESSION_BRANCH_ID: &str = "branch_id";

/// Generates a 256-bit random token as lowercase hex: CSRF
/// tokens and dining-table tokens.
pub(crate) fn generate_token() -> String {
    let mut rng = rand::thread_rng();
    (0..32)
        .map(|_| format!("{:02x}", rng.r#gen::<u8>()))
        .collect()
}

/// Resolves the client IP for throttling and access control:
/// with proxy headers trusted (`TRUST_PROXY_HEADERS=1`), the
/// `x-forwarded-for` entry written by the outermost trusted
/// proxy; otherwise the peer address.
pub fn client_ip(addr: &std::net::SocketAddr, headers: &axum::http::HeaderMap) -> String {
    let config = &crate::config::CONFIG;
    if config.trust_proxy_headers
        && let Some(ip) = forwarded_client(headers, config.trusted_proxy_hops)
    {
        return ip;
    }
    addr.ip().to_string()
}

/// The client address from `x-forwarded-for` behind `hops`
/// trusted proxies (app review H5). Each proxy APPENDS the
/// peer it saw, so the trustworthy entries are the right-most
/// `hops`; the left-most of those is the client as the
/// outermost proxy saw it. Entries further left were written
/// by the client and are ignored. Several header lines read
/// as one list, in order. `None` when the header is absent,
/// shorter than `hops`, or the chosen entry is not an IP.
pub fn forwarded_client(headers: &axum::http::HeaderMap, hops: usize) -> Option<String> {
    let entries: Vec<&str> = headers
        .get_all("x-forwarded-for")
        .iter()
        .filter_map(|value| value.to_str().ok())
        .flat_map(|value| value.split(','))
        .map(str::trim)
        .filter(|entry| !entry.is_empty())
        .collect();
    let hops = hops.max(1);
    let entry = entries
        .len()
        .checked_sub(hops)
        .map(|index| entries[index])?;
    entry
        .parse::<std::net::IpAddr>()
        .ok()
        .map(|ip| ip.to_string())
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

/// The working branch of one staff request (W1): the
/// session's selected branch when it names an active
/// branch, else the staff member's home branch when
/// active, else the shop's default branch. Every scoped
/// staff query carries this value as its branch
/// predicate; it is resolved here, server-side, on
/// every request — a branch ID arriving with a request
/// is never used directly. A failed resolution falls
/// back to the home branch (branch 1 in a one-branch
/// shop, where the predicate changes nothing).
pub async fn working_branch(pool: &PgPool, session: &Session, staff: &StaffIdentity) -> i64 {
    // DV-4: a selection outside the account's reach (stored
    // before a role or assignment change, or by a crafted
    // post) is ignored, exactly as if none was selected.
    let reach = branch_reach(pool, staff).await;
    let selected = session
        .get::<i64>(SESSION_BRANCH_ID)
        .await
        .ok()
        .flatten()
        .filter(|id| reach.contains(*id));
    match branch_repository::resolve_working_branch(pool, selected, staff.home_branch_id).await {
        Ok(branch_id) => branch_id,
        Err(e) => {
            tracing::error!("working branch resolution failed: {e}");
            staff.home_branch_id
        }
    }
}

/// The branches one account may work in (DV-4), read fresh
/// per request like its permissions. A failed read of the
/// assigned branches degrades to home only.
pub async fn branch_reach(
    pool: &PgPool,
    staff: &StaffIdentity,
) -> crate::models::staff::BranchReach {
    let assigned = if staff.is_administrator() {
        staff_repository::assigned_branches(pool, staff.id)
            .await
            .unwrap_or_else(|e| {
                tracing::error!("assigned branches load failed: {e}");
                Vec::new()
            })
    } else {
        Vec::new()
    };
    staff.branch_reach(&assigned)
}

/// The staff UI locale for one request (W3): the
/// session's stored choice, resolved through
/// [`crate::staff_text::Locale::parse`] so a missing or
/// bogus value is English. Login seeds the key from the
/// account's stored preference (staff.lang); the language
/// switcher rewrites it.
pub async fn staff_locale(session: &Session) -> crate::staff_text::Locale {
    let raw = session
        .get::<String>(SESSION_STAFF_LANG)
        .await
        .ok()
        .flatten();
    crate::staff_text::Locale::parse(raw.as_deref())
}

/// The resolved staff strings for one request (W3): the
/// single lookup the staff templates receive, mirroring
/// how the customer surface resolves its UiText.
pub async fn staff_text(session: &Session) -> crate::staff_text::StaffText {
    crate::staff_text::texts(staff_locale(session).await)
}

/// The layout's branch context for one staff page: the
/// working branch and the active branches the switcher
/// offers. The switcher renders only when the list has
/// more than one entry, so a one-branch shop's pages
/// are unchanged. A failed read degrades to the working
/// branch alone (no switcher), never to an error page.
pub async fn branch_context(
    pool: &PgPool,
    session: &Session,
    staff: &StaffIdentity,
) -> (i64, Vec<crate::models::branch::BranchOption>) {
    let branch_id = working_branch(pool, session, staff).await;
    let reach = branch_reach(pool, staff).await;
    let mut options = branch_repository::list_active_branches(pool)
        .await
        .map(|branches| {
            branches
                .iter()
                .map(crate::models::branch::BranchOption::from)
                .collect::<Vec<_>>()
        })
        .unwrap_or_else(|e| {
            tracing::error!("branch list for the layout failed: {e}");
            Vec::new()
        });
    // DV-4: the switcher offers only branches inside the
    // reach (plus the working branch itself, which may be
    // the default branch when home is inactive); a one-entry
    // list does not render the switcher at all.
    options.retain(|option| option.id == branch_id || reach.contains(option.id));
    (branch_id, options)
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

/// Ends every session of one staff member except `keep`
/// (phase 6, SEC-5): each unexpired record is decoded through
/// the session store (the revoke page's codec) and deleted
/// when it carries this staff ID. Returns how many ended. A
/// store error is logged and stops the pass; the password
/// change that called it stands, and the audit row records
/// only the sessions actually ended.
pub async fn end_staff_sessions(
    pool: &PgPool,
    staff_id: i64,
    keep: Option<tower_sessions::session::Id>,
) -> usize {
    use std::str::FromStr;
    use tower_sessions::SessionStore;
    let ids = match staff_repository::list_unexpired_session_ids(pool).await {
        Ok(ids) => ids,
        Err(e) => {
            tracing::error!(staff_id, "listing sessions to end failed: {e}");
            return 0;
        }
    };
    let store = tower_sessions_sqlx_store::PostgresStore::new(pool.clone());
    let mut ended = 0;
    for raw in ids {
        let Ok(id) = tower_sessions::session::Id::from_str(&raw) else {
            continue;
        };
        if Some(id) == keep {
            continue;
        }
        let record = match store.load(&id).await {
            Ok(Some(record)) => record,
            Ok(None) => continue,
            Err(e) => {
                tracing::error!(staff_id, "loading a session to end failed: {e}");
                break;
            }
        };
        if record
            .data
            .get(SESSION_STAFF_ID)
            .and_then(serde_json::Value::as_i64)
            != Some(staff_id)
        {
            continue;
        }
        match store.delete(&id).await {
            Ok(()) => ended += 1,
            Err(e) => {
                tracing::error!(staff_id, "ending a session failed: {e}");
                break;
            }
        }
    }
    ended
}

#[cfg(test)]
mod tests {
    use super::forwarded_client;
    use axum::http::{HeaderMap, HeaderValue};

    fn headers(values: &[&str]) -> HeaderMap {
        let mut map = HeaderMap::new();
        for value in values {
            map.append("x-forwarded-for", HeaderValue::from_str(value).unwrap());
        }
        map
    }

    /// App review H5: a client-written left-most entry is
    /// never the answer behind one trusted proxy.
    #[test]
    fn spoofed_left_entry_is_ignored() {
        let map = headers(&["127.0.0.1, 198.51.100.7"]);
        assert_eq!(forwarded_client(&map, 1).as_deref(), Some("198.51.100.7"));
    }

    #[test]
    fn two_trusted_hops_skip_the_inner_proxy() {
        let map = headers(&["10.9.9.9, 198.51.100.7, 10.0.0.2"]);
        assert_eq!(forwarded_client(&map, 2).as_deref(), Some("198.51.100.7"));
    }

    #[test]
    fn header_lines_read_as_one_list() {
        let map = headers(&["127.0.0.1", "198.51.100.7"]);
        assert_eq!(forwarded_client(&map, 1).as_deref(), Some("198.51.100.7"));
    }

    #[test]
    fn short_missing_or_junk_headers_fall_back() {
        assert_eq!(forwarded_client(&HeaderMap::new(), 1), None);
        assert_eq!(forwarded_client(&headers(&["198.51.100.7"]), 2), None);
        assert_eq!(forwarded_client(&headers(&["not-an-ip"]), 1), None);
    }
}
