//! Staff accounts: the only signed-in identity in this system.
//! Customers never register; they order through a table token or
//! the takeout flow.

use chrono::{DateTime, Utc};
use sqlx::FromRow;

/// Permission key: counter order entry — the register
/// screen where staff enter a verbally placed order
/// (dine-in or takeout). Granted per staff member on
/// the account form; checked server-side on every
/// register request, never cached in the session, so a
/// revocation bites on the very next request.
pub const PERMISSION_ORDER_UPDATE: &str = "order_update";

/// Permission key for the settings surfaces: the printer
/// setup page and staff account management (RP-02).
pub const PERMISSION_SETTINGS: &str = "settings";
/// Register closing, cash movements and refunds
/// (AirREGI programme, design section 4.3).
pub const PERMISSION_REGISTER_ADMIN: &str = "register_admin";

/// Every grantable permission with its label for the
/// account form and the account list, in display
/// order. The EC admin model's catalogue shape: the
/// form, the list summary and the checks all read this
/// one list, so a new permission is a row here, a
/// checkbox field on BOTH account forms (create and
/// edit), a line in the forms' shared `permissions_from`
/// helper, and its check. The edit form's field is not
/// optional: the account save replaces the stored set
/// wholesale from the edit form's checkboxes, so a key
/// with no checkbox there would be wiped by any
/// account edit (CR-20).
pub const ALL_PERMISSIONS: &[(&str, &str)] = &[
    (PERMISSION_ORDER_UPDATE, "Counter order entry"),
    (PERMISSION_SETTINGS, "Settings & staff accounts"),
    (
        PERMISSION_REGISTER_ADMIN,
        "Register closing, cash & refunds",
    ),
];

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
    /// Granted permission keys (the `ALL_PERMISSIONS`
    /// catalogue); empty means no grants — default deny.
    pub permissions: Vec<String>,
    /// When the account last signed in successfully.
    pub last_login_at: Option<DateTime<Utc>>,
    /// Row creation time.
    pub created_at: DateTime<Utc>,
    /// Last update time, maintained by the shared trigger.
    pub updated_at: DateTime<Utc>,
}

impl StaffSummary {
    /// The granted permissions' labels for the account
    /// list: "—" when the account holds none.
    pub fn permissions_label(&self) -> String {
        let labels: Vec<&str> = ALL_PERMISSIONS
            .iter()
            .filter(|(key, _)| self.permissions.iter().any(|p| p == key))
            .map(|(_, label)| *label)
            .collect();
        if labels.is_empty() {
            "—".to_string()
        } else {
            labels.join(", ")
        }
    }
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
    /// The account's granted permission keys, read fresh
    /// with the identity on every request — a grant or
    /// revocation is visible on the very next page load,
    /// exactly like the active flag.
    pub permissions: Vec<String>,
}

impl StaffIdentity {
    /// Whether the account currently holds a permission.
    pub fn has_permission(&self, key: &str) -> bool {
        self.permissions.iter().any(|held| held == key)
    }
}
