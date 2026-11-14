//! Staff-surface controllers (English back office): sign-in,
//! the dashboard, and the master-data screens.

pub mod accounts;
pub mod auth;
pub mod billing;
pub mod categories;
pub mod content;
pub mod dashboard;
pub mod items;
pub mod options;
pub mod orders;
pub mod tables;

use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use sqlx::PgPool;
use tower_sessions::Session;

use crate::error::AppError;
use crate::repositories::audit_repository;

/// Session key for the one-time table ordering URL shown after
/// a table creation or token regeneration.
const FLASH_TABLE_URL: &str = "flash_table_url";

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

/// Stores the one-time table ordering URL for the next list
/// render.
pub async fn set_flash_table_url(session: &Session, url: String) {
    let _ = session.insert(FLASH_TABLE_URL, url).await;
}

/// Takes the one-time table ordering URL, clearing it so it is
/// shown exactly once.
pub async fn take_flash_table_url(session: &Session) -> Option<String> {
    let value = session.get::<String>(FLASH_TABLE_URL).await.ok().flatten();
    if value.is_some() {
        let _ = session.remove::<String>(FLASH_TABLE_URL).await;
    }
    value
}

/// A plain 500 for failures a form cannot show: details go to
/// the log only.
pub fn server_error(context: &str, err: &AppError) -> Response {
    tracing::error!("{context}: {err}");
    (StatusCode::INTERNAL_SERVER_ERROR, "Internal Server Error").into_response()
}

/// A plain 404 for a missing record.
pub fn not_found() -> Response {
    (StatusCode::NOT_FOUND, "Not Found").into_response()
}
