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
use axum::response::Response;
use serde::Deserialize;
use serde::de::Error as _;
use sqlx::PgPool;
use tower_sessions::Session;

use crate::error::AppError;
use crate::repositories::audit_repository;

/// Session key for the one-time table ordering URL shown after
/// a table creation or token regeneration.
const FLASH_TABLE_URL: &str = "flash_table_url";

/// Deserialises an optional numeric query field: the list
/// forms' "All" options submit an empty value, which must
/// read as None (unset) — never as a parse failure that
/// rejects the whole page with a 400. Real values parse
/// exactly as serde's own i64 reading did.
pub fn empty_as_none_i64<'de, D>(deserializer: D) -> Result<Option<i64>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let raw = Option::<String>::deserialize(deserializer)?;
    match raw {
        None => Ok(None),
        Some(text) if text.trim().is_empty() => Ok(None),
        Some(text) => text.parse::<i64>().map(Some).map_err(D::Error::custom),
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
#[derive(serde::Serialize, serde::Deserialize)]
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
    error_response(
        StatusCode::INTERNAL_SERVER_ERROR,
        "Something went wrong",
        "The action could not be completed. Please try again; if it keeps happening, note the time and what you were doing.",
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
    error_response(
        StatusCode::NOT_FOUND,
        "Page not found",
        "That page or record does not exist — it may have been removed, or the address is mistyped.",
    )
}

/// Renders the staff surface's styled error page (U12):
/// one template for the surface's misses and failures,
/// replacing the bare-text bodies.
fn error_response(status: StatusCode, heading: &str, message: &str) -> Response {
    let mut response = crate::controllers::render(crate::views::staff::error::StaffErrorTemplate {
        asset_version: crate::asset_fingerprint().to_string(),
        heading: heading.to_string(),
        message: message.to_string(),
    });
    *response.status_mut() = status;
    response
}
pub mod register;
pub mod reports;
pub mod service;
