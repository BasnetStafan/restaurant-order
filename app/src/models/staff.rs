//! Staff accounts: the only signed-in identity in this system.
//! Customers never register; they order through a table token or
//! the takeout flow.

use chrono::{DateTime, Utc};
use sqlx::FromRow;

/// A staff account row, including the password hash. Only the
/// repository and the auth service handle this shape; handlers
/// receive [`StaffIdentity`] instead.
#[derive(Debug, Clone, FromRow)]
pub struct Staff {
    /// Surrogate staff ID.
    pub id: i64,
    /// Login email, stored lowercased.
    pub email: String,
    /// Argon2id password hash.
    pub password_hash: String,
    /// Name shown on the staff surface.
    pub display_name: String,
    /// Disabled accounts resolve as signed out on every request.
    pub is_active: bool,
    /// When the account last signed in successfully.
    pub last_login_at: Option<DateTime<Utc>>,
    /// Row creation time.
    pub created_at: DateTime<Utc>,
    /// Last update time, maintained by the shared trigger.
    pub updated_at: DateTime<Utc>,
}

/// One staff account for the admin list (Phase E): the
/// identity fields plus the last-login stamp. Never carries
/// credential material.
#[derive(Debug, Clone, FromRow)]
pub struct StaffSummary {
    /// Surrogate staff ID.
    pub id: i64,
    /// Login email, stored lowercased.
    pub email: String,
    /// Name shown on the staff surface.
    pub display_name: String,
    /// Disabled accounts resolve as signed out on every request.
    pub is_active: bool,
    /// When the account last signed in successfully.
    pub last_login_at: Option<DateTime<Utc>>,
    /// Row creation time.
    pub created_at: DateTime<Utc>,
    /// Last update time, maintained by the shared trigger.
    pub updated_at: DateTime<Utc>,
}

/// A staff account without credential material: the identity
/// handlers and templates work with.
#[derive(Debug, Clone, FromRow)]
pub struct StaffIdentity {
    /// Surrogate staff ID.
    pub id: i64,
    /// Login email, stored lowercased.
    pub email: String,
    /// Name shown on the staff surface.
    pub display_name: String,
    /// Disabled accounts resolve as signed out on every request.
    pub is_active: bool,
}
