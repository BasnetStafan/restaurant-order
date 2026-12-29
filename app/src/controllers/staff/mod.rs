//! Staff-surface controllers (English back office): sign-in,
//! the dashboard, and the master-data screens.

pub mod account;
pub mod accounts;
pub mod audit;
pub mod auth;
pub mod billing;
pub mod branches;
pub mod categories;
pub mod content;
pub mod counter_entry;
pub mod dashboard;
pub mod items;
pub mod kitchen;
pub mod menu_bulk;
pub mod options;
pub mod orders;
pub mod printers;
pub mod tables;

use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use serde::Deserialize;
use serde::de::Error as _;
use sqlx::PgPool;
use tower_sessions::Session;

use crate::error::AppError;
use crate::repositories::audit_repository;

/// Session key for the one-time table ordering URL shown after
/// a table creation or token regeneration.
const FLASH_TABLE_URL: &str = "flash_table_url";
/// Session key: every table's one-time URL after a
/// regenerate-all run (UX-M7).
const FLASH_TABLE_URLS: &str = "flash_table_urls";

/// Deserialises an optional numeric query field: the list
/// forms' "All" options submit an empty value, which must
/// read as None (unset) — never as a parse failure that
/// rejects the whole page with a 400. A typed number reads
/// by the shared rule ([`crate::validation::whole_number`]).
pub fn empty_as_none_i64<'de, D>(deserializer: D) -> Result<Option<i64>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let raw = Option::<String>::deserialize(deserializer)?;
    match raw {
        None => Ok(None),
        Some(text) if text.trim().is_empty() => Ok(None),
        Some(text) => crate::validation::whole_number(&text)
            .map(Some)
            .ok_or_else(|| D::Error::custom("not a whole number")),
    }
}

/// Deserialises an optional numeric field: an empty
/// submitted value reads as None (unset) — never as a
/// parse failure that rejects the whole request with a
/// raw framework error page. A typed number reads by the
/// shared rule ([`crate::validation::whole_number`]).
pub fn empty_as_none_i32<'de, D>(deserializer: D) -> Result<Option<i32>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    use serde::Deserialize;
    let raw = Option::<String>::deserialize(deserializer)?;
    match raw {
        None => Ok(None),
        Some(text) if text.trim().is_empty() => Ok(None),
        Some(text) => crate::validation::whole_number(&text)
            .and_then(|value| i32::try_from(value).ok())
            .map(Some)
            .ok_or_else(|| D::Error::custom("not a whole number")),
    }
}

/// Percent-encodes one query value (notice texts and
/// search terms carry spaces and punctuation;
/// alphanumerics and the unreserved marks pass through).
/// Shared by the staff controllers that build redirect or
/// pager URLs by hand.
pub fn urlencoding_component(value: &str) -> String {
    let mut out = String::new();
    for byte in value.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(byte as char)
            }
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
}

/// Records one audit entry. A failure is logged, never fatal:
/// the audited action has already been decided, and the audit
/// trail must not take the back office down with it.
pub async fn audit(
    pool: &PgPool,
    staff_id: Option<i64>,
    action: &str,
    target_type: Option<&str>,
    target_id: Option<i64>,
    detail: Option<&str>,
) {
    if let Err(e) =
        audit_repository::record(pool, staff_id, action, target_type, target_id, detail).await
    {
        tracing::warn!("audit record failed ({action}): {e}");
    }
}

/// The one-time table ordering URL payload (F-7): the
/// URL itself plus the table's label, so the QR sheet can
/// name the table it belongs to.
#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub struct TableUrlFlash {
    /// The full ordering URL (config base + raw token).
    pub url: String,
    /// The table's label.
    pub label: String,
}

/// Stores the one-time table ordering URL for the next list
/// render.
pub async fn set_flash_table_url(session: &Session, flash: TableUrlFlash) {
    let _ = session.insert(FLASH_TABLE_URL, flash).await;
}

/// Stores every table's one-time ordering URL after a
/// regenerate-all run (UX-M7), for the all-tables sheet. The
/// single-table slot is cleared: its URL no longer works.
pub async fn set_flash_table_urls(session: &Session, flashes: Vec<TableUrlFlash>) {
    let _ = session.remove::<TableUrlFlash>(FLASH_TABLE_URL).await;
    let slot = TableUrlsSlot {
        stored_at: chrono::Utc::now().timestamp(),
        flashes,
    };
    let _ = session.insert(FLASH_TABLE_URLS, slot).await;
}

/// How long the all-tables slot waits to be opened (F8): after
/// this the readable links are dropped unseen, and the tables
/// can be regenerated again to print.
const TABLE_URLS_TTL_SECS: i64 = 30 * 60;

/// The all-tables slot: the readable links and when they were
/// stored.
#[derive(serde::Serialize, serde::Deserialize)]
struct TableUrlsSlot {
    stored_at: i64,
    flashes: Vec<TableUrlFlash>,
}

/// Takes the all-tables slot, clearing it (A2: the sheet
/// shows the readable links once). A slot older than
/// 30 minutes is cleared and reads as empty.
pub async fn take_flash_table_urls(session: &Session) -> Option<Vec<TableUrlFlash>> {
    let slot = session
        .remove::<TableUrlsSlot>(FLASH_TABLE_URLS)
        .await
        .ok()
        .flatten()?;
    let age = chrono::Utc::now().timestamp() - slot.stored_at;
    (0..=TABLE_URLS_TTL_SECS)
        .contains(&age)
        .then_some(slot.flashes)
}

/// Peeks at the one-time table ordering URL WITHOUT
/// clearing it (F-7): the tables list shows the URL and
/// its QR code for as long as the flash lives, and only
/// opening the printable QR sheet consumes it.
pub async fn peek_flash_table_url(session: &Session) -> Option<TableUrlFlash> {
    session
        .get::<TableUrlFlash>(FLASH_TABLE_URL)
        .await
        .ok()
        .flatten()
}

/// Takes the one-time table ordering URL, clearing it so
/// its display ends here.
pub async fn take_flash_table_url(session: &Session) -> Option<TableUrlFlash> {
    let value = session
        .get::<TableUrlFlash>(FLASH_TABLE_URL)
        .await
        .ok()
        .flatten();
    if value.is_some() {
        let _ = session.remove::<TableUrlFlash>(FLASH_TABLE_URL).await;
    }
    value
}

/// A plain 500 for failures a form cannot show: details go to
/// the log only.
pub fn server_error(context: &str, err: &AppError) -> Response {
    tracing::error!("{context}: {err}");
    let text = crate::staff_text::current();
    error_response(
        StatusCode::INTERNAL_SERVER_ERROR,
        text.err_server_heading,
        text.err_server_message,
    )
}

/// The styled 403 for a surface the signed-in staff
/// member may not use (the counter-entry register
/// without its permission).
pub fn forbidden(heading: &str, message: &str) -> Response {
    error_response(StatusCode::FORBIDDEN, heading, message)
}

/// The styled 404 for a missing record (U12).
pub fn not_found() -> Response {
    let text = crate::staff_text::current();
    error_response(
        StatusCode::NOT_FOUND,
        text.err_not_found_heading,
        text.err_not_found_message,
    )
}

/// The styled page for a request the framework could
/// not read (empty or malformed fields): the error
/// backstop's staff face, in the member's language.
pub fn request_error(status: StatusCode, heading: &str, message: &str) -> Response {
    error_response(status, heading, message)
}

/// Renders the staff surface's styled error page (U12):
/// one template for the surface's misses and failures,
/// replacing the bare-text bodies.
fn error_response(status: StatusCode, heading: &str, message: &str) -> Response {
    let mut response = crate::controllers::render(crate::views::staff::error::StaffErrorTemplate {
        text: crate::staff_text::current(),
        asset_version: crate::asset_fingerprint().to_string(),
        heading: heading.to_string(),
        message: message.to_string(),
    });
    *response.status_mut() = status;
    response
}
/// Minimal HTML escaping for a message interpolated
/// into a fragment by hand (flash lines built in code).
pub fn escape_html_text(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// The out-of-band answer for a page's `#hx-flash` slot
/// (UX-X3). An error stays an inline `form-error`
/// (`role="alert"`). A success is an inline line marked
/// `data-toast`: admin.js lifts it into the toast host, and
/// without JavaScript it simply stays on the page.
pub fn oob_flash(message: &str, is_error: bool) -> String {
    let message = escape_html_text(message);
    if is_error {
        format!(
            "<div id=\"hx-flash\" hx-swap-oob=\"true\"><p class=\"form-error\" role=\"alert\">{message}</p></div>"
        )
    } else {
        format!(
            "<div id=\"hx-flash\" hx-swap-oob=\"true\"><p class=\"admin-flash\" role=\"status\" data-toast>{message}</p></div>"
        )
    }
}

/// Empties the page's flash line out of band: the answer of an
/// action that has nothing of its own to say there, so an
/// earlier refusal never stands beside a later success.
pub fn oob_flash_clear() -> String {
    "<div id=\"hx-flash\" hx-swap-oob=\"true\" aria-live=\"polite\"></div>".to_string()
}

/// The in-shell permission refusal (HTMX build, P1):
/// renders the refusal INSIDE the staff layout, naming
/// the permission and the active accounts that hold it,
/// so a refused operator knows who to ask instead of
/// hitting a dead end. Presentation only — the gate
/// itself is unchanged.
pub async fn forbidden_in_shell(
    pool: &PgPool,
    session: &Session,
    staff: &crate::models::staff::StaffIdentity,
    permission: &str,
    heading: &str,
    message: &str,
) -> Response {
    let (branch_id, branches) = crate::session::branch_context(pool, session, staff).await;
    let holders = crate::repositories::staff_repository::list_active_permission_holders(
        pool, permission, branch_id,
    )
    .await
    .unwrap_or_default();
    let mut response =
        crate::controllers::render(crate::views::staff::error::ForbiddenShellTemplate {
            asset_version: crate::asset_fingerprint().to_string(),
            text: crate::session::staff_text(session).await,
            staff_name: staff.display_name.clone(),
            can_counter_entry: staff.has_permission(crate::models::staff::PERMISSION_ORDER_UPDATE),
            can_settings: staff.has_permission(crate::models::staff::PERMISSION_SETTINGS),
            nav_access: crate::views::staff::NavAccess::from_identity(staff),
            nav: "",
            branch_id,
            branches,
            heading: heading.to_string(),
            message: message.to_string(),
            permission_label: crate::staff_text::current()
                .permission_label(permission)
                .to_string(),
            holders,
        });
    *response.status_mut() = StatusCode::FORBIDDEN;
    response
}

/// Whether the request came from htmx.
pub fn is_hx(headers: &axum::http::HeaderMap) -> bool {
    headers
        .get("hx-request")
        .and_then(|value| value.to_str().ok())
        == Some("true")
}

/// Renders one Askama template to a string (the
/// fragment answers for htmx swaps). A render failure
/// is logged and yields an empty fragment rather than
/// failing the request — the operator's screen keeps
/// its last good state and the poll retries.
pub fn fragment<T: askama::Template>(view: T) -> String {
    match view.render() {
        Ok(html) => html,
        Err(error) => {
            tracing::error!("staff fragment render failed: {error}");
            String::new()
        }
    }
}

/// An HTML fragment answer for an htmx request.
pub fn fragment_response(html: String) -> Response {
    axum::response::Html(html).into_response()
}

/// The change card (UX-C2) for an htmx answer: swapped out
/// of band into the layout's `#change-card-slot`, so every
/// staff page shows it the same way whatever region the
/// action itself swaps. Empty when there is no card.
pub fn change_card_oob(card: Option<crate::views::staff::ChangeCardTemplate>) -> String {
    match card {
        Some(card) => format!(
            "<div id=\"change-card-slot\" hx-swap-oob=\"true\">{}</div>",
            fragment(card)
        ),
        None => String::new(),
    }
}

/// Appends HTML (an out-of-band swap) to an htmx answer that
/// was already built. An empty addition leaves it untouched.
pub async fn append_html(response: Response, extra: String) -> Response {
    if extra.is_empty() {
        return response;
    }
    let (mut parts, body) = response.into_parts();
    match axum::body::to_bytes(body, usize::MAX).await {
        Ok(bytes) => {
            let mut html = bytes.to_vec();
            html.extend_from_slice(extra.as_bytes());
            parts.headers.remove(axum::http::header::CONTENT_LENGTH);
            Response::from_parts(parts, axum::body::Body::from(html))
        }
        Err(error) => {
            tracing::error!("htmx answer body read failed: {error}");
            Response::from_parts(parts, axum::body::Body::empty())
        }
    }
}

/// Converts a redirect answer into the htmx-native
/// equivalent: when an HX request cannot be answered
/// with a fragment (the gate, a vanished context), the
/// `HX-Redirect` header makes the client navigate in
/// full — the same destination the plain postback
/// would have reached. Non-redirect answers pass
/// through unchanged.
pub fn hx_full_redirect(response: Response) -> Response {
    if response.status().is_redirection()
        && let Some(location) = response
            .headers()
            .get(axum::http::header::LOCATION)
            .cloned()
    {
        let mut converted = Response::new(axum::body::Body::empty());
        converted.headers_mut().insert("hx-redirect", location);
        return converted;
    }
    response
}

pub mod register;
pub mod reports;
pub mod service;
pub mod setup;
pub mod takeout_gate;
