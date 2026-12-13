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
/// (register programme, design section 4.3).
pub const PERMISSION_REGISTER_ADMIN: &str = "register_admin";

/// Permission key: billing screens — the bill list, the
/// bill detail, starting a bill, recording a counter
/// payment and reprinting a receipt (W2). The discount
/// action keeps its own `order_update` gate and the
/// money-out actions (unlock, void, refund) keep
/// `register_admin`; this key opens the surface itself.
pub const PERMISSION_BILLING: &str = "billing";
/// Permission key: the orders board — the order list and
/// its working actions (advance, cancel, reprint, staff
/// calls, payment alerts). The board also opens to the
/// `service` and `kitchen` keys (W2): the floor and the
/// kitchen work from the same list until W7 gives them
/// their own screens. Voiding and refunding from the
/// board keep the `register_admin` gate.
pub const PERMISSION_ORDERS: &str = "orders";
/// Permission key: the kitchen surface (W2). Gates the
/// orders board today; the W7 kitchen display gates on
/// it alone.
pub const PERMISSION_KITCHEN: &str = "kitchen";
/// Permission key: the service (floor) surface (W2).
/// Gates the orders board today; the W7 service view
/// gates on it alone.
pub const PERMISSION_SERVICE: &str = "service";
/// Permission key: menu management — categories, items
/// (including sold-out and image actions) and the option
/// registry (W2).
pub const PERMISSION_MENU: &str = "menu";
/// Permission key: dining-table management and the QR
/// sheet (W2).
pub const PERMISSION_TABLES: &str = "tables";
/// Permission key: shop content — the shop profile,
/// notices and content pages (W2).
pub const PERMISSION_CONTENT: &str = "content";
/// Permission key: the sales report screens (W2).
pub const PERMISSION_REPORTS: &str = "reports";
/// Permission key: regenerate and print every table QR of a
/// branch at once (UX-M7, UQ5-9). Held only by the Super
/// Administrator and Restaurant Owner presets; never a tick
/// on the account form (see [`PRESET_ONLY_PERMISSIONS`]).
pub const PERMISSION_QR_RESET: &str = "qr_reset";

/// Keys a role preset can carry but the account form never
/// offers as a tick (UQ5-9): Custom never holds them, and the
/// save keeps them only when the chosen role's bundle does.
pub const PRESET_ONLY_PERMISSIONS: &[&str] = &[PERMISSION_QR_RESET];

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
    (PERMISSION_BILLING, "Billing"),
    (PERMISSION_ORDERS, "Orders board"),
    (PERMISSION_KITCHEN, "Kitchen display"),
    (PERMISSION_SERVICE, "Service (floor)"),
    (PERMISSION_MENU, "Menu management"),
    (PERMISSION_TABLES, "Tables & QR"),
    (PERMISSION_CONTENT, "Shop content"),
    (PERMISSION_REPORTS, "Sales reports"),
    (
        PERMISSION_REGISTER_ADMIN,
        "Register closing, cash & refunds",
    ),
    (PERMISSION_SETTINGS, "Settings & staff accounts"),
];

/// Role key: the bootstrap / platform owner (W2).
pub const ROLE_SUPER_ADMIN: &str = "super_admin";
/// Role key: the restaurant's owner (W2).
pub const ROLE_OWNER: &str = "owner";
/// Role key: a manager scoped to their home branch (W2).
pub const ROLE_BRANCH_MANAGER: &str = "branch_manager";
/// Role key: full operations without staff management (W2).
pub const ROLE_ADMINISTRATOR: &str = "administrator";
/// Role key: register + billing (W2).
pub const ROLE_CASHIER: &str = "cashier";
/// Role key: kitchen only (W2).
pub const ROLE_KITCHEN: &str = "kitchen";
/// Role key: floor service (W2).
pub const ROLE_SERVICE: &str = "service";

/// Every permission key: the Super Administrator and
/// Restaurant Owner bundles (including the preset-only
/// `qr_reset`, UQ5-9).
const ALL_PERMISSION_KEYS: &[&str] = &[
    PERMISSION_ORDER_UPDATE,
    PERMISSION_SETTINGS,
    PERMISSION_REGISTER_ADMIN,
    PERMISSION_BILLING,
    PERMISSION_ORDERS,
    PERMISSION_KITCHEN,
    PERMISSION_SERVICE,
    PERMISSION_MENU,
    PERMISSION_TABLES,
    PERMISSION_CONTENT,
    PERMISSION_REPORTS,
    PERMISSION_QR_RESET,
];

/// Every permission key except `settings`: the Branch
/// Manager and Administrator bundles ("all but staff
/// management" — at today's key granularity the settings
/// key also carries printers and branches; see
/// docs/workbooks/WORKBOOK_ROLES.md section 3).
const ALL_BUT_SETTINGS_KEYS: &[&str] = &[
    PERMISSION_ORDER_UPDATE,
    PERMISSION_REGISTER_ADMIN,
    PERMISSION_BILLING,
    PERMISSION_ORDERS,
    PERMISSION_KITCHEN,
    PERMISSION_SERVICE,
    PERMISSION_MENU,
    PERMISSION_TABLES,
    PERMISSION_CONTENT,
    PERMISSION_REPORTS,
];

/// One named role (W2): a preset bundle of permission
/// keys applied at account save. The stored grant set
/// stays the source of truth for every request-time
/// check — a role is how grants get assigned, never a
/// second check path.
pub struct RoleDef {
    /// The stored role key (`staff.role`).
    pub key: &'static str,
    /// The label the account form and list show.
    pub label: &'static str,
    /// The permission keys a save with this role stores.
    pub permissions: &'static [&'static str],
}

/// The named roles, in account-form display order.
pub const ALL_ROLES: &[RoleDef] = &[
    RoleDef {
        key: ROLE_SUPER_ADMIN,
        label: "Super Administrator",
        permissions: ALL_PERMISSION_KEYS,
    },
    RoleDef {
        key: ROLE_OWNER,
        label: "Restaurant Owner",
        permissions: ALL_PERMISSION_KEYS,
    },
    RoleDef {
        key: ROLE_BRANCH_MANAGER,
        label: "Branch Manager",
        permissions: ALL_BUT_SETTINGS_KEYS,
    },
    RoleDef {
        key: ROLE_ADMINISTRATOR,
        label: "Administrator",
        permissions: ALL_BUT_SETTINGS_KEYS,
    },
    RoleDef {
        key: ROLE_CASHIER,
        label: "Cashier",
        permissions: &[PERMISSION_ORDER_UPDATE, PERMISSION_BILLING],
    },
    RoleDef {
        key: ROLE_KITCHEN,
        label: "Kitchen Staff",
        permissions: &[PERMISSION_KITCHEN],
    },
    RoleDef {
        key: ROLE_SERVICE,
        label: "Service Staff",
        permissions: &[PERMISSION_SERVICE, PERMISSION_ORDERS],
    },
];

/// The role definition for a stored role key, if it is
/// one of the catalogue's roles.
pub fn role_def(key: &str) -> Option<&'static RoleDef> {
    ALL_ROLES.iter().find(|role| role.key == key)
}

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
    /// The branch this account works by default (W1):
    /// the working branch a fresh sign-in starts in.
    pub home_branch_id: i64,
    /// The named role a save last applied (W2); None is
    /// Custom — the grant set was ticked by hand.
    pub role: Option<String>,
    /// The account's stored admin-UI language (W3):
    /// 'en' / 'ja', None for no stored preference (which
    /// resolves to English). Validated in code on every
    /// read and write (staff_text::Locale::parse).
    pub lang: Option<String>,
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
    /// The branch this account works by default (W1):
    /// the working branch a fresh sign-in starts in.
    pub home_branch_id: i64,
    /// The named role a save last applied (W2); None is
    /// Custom.
    pub role: Option<String>,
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
        let text = crate::staff_text::current();
        let labels: Vec<&str> = ALL_PERMISSIONS
            .iter()
            .map(|(key, _)| *key)
            .chain(PRESET_ONLY_PERMISSIONS.iter().copied())
            .filter(|key| self.permissions.iter().any(|p| p == key))
            .map(|key| text.permission_label(key))
            .collect();
        if labels.is_empty() {
            "—".to_string()
        } else {
            labels.join(", ")
        }
    }

    /// The account's role label for the list: the
    /// catalogue label, or "Custom" when no role is
    /// stored (the grants were ticked by hand).
    pub fn role_label(&self) -> String {
        match &self.role {
            Some(key) => crate::staff_text::current()
                .role_label(key)
                .map(str::to_string)
                .unwrap_or_else(|| key.clone()),
            None => crate::staff_text::current().role_custom.to_string(),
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
    /// The branch this account works by default (W1):
    /// the working branch a fresh sign-in starts in.
    pub home_branch_id: i64,
    /// The named role a save last applied (W2); None is
    /// Custom. Read fresh with the identity, so the
    /// Branch Manager branch restriction (workbook
    /// section 4) follows role changes on the next
    /// request like any grant change.
    pub role: Option<String>,
    /// The account's stored admin-UI language (W3), read
    /// fresh with the identity like the role; the login
    /// flow seeds the session's language from it.
    pub lang: Option<String>,
}

impl StaffIdentity {
    /// Whether the account currently holds a permission.
    pub fn has_permission(&self, key: &str) -> bool {
        self.permissions.iter().any(|held| held == key)
    }

    /// Whether the account's stored role is Branch
    /// Manager: their working branch is pinned to their
    /// home branch (W2, workbook section 4).
    pub fn is_branch_manager(&self) -> bool {
        self.role.as_deref() == Some(ROLE_BRANCH_MANAGER)
    }

    /// Whether the account's stored role is Administrator:
    /// the one role whose reach is its home branch plus the
    /// branches assigned on the account form (DV-4).
    pub fn is_administrator(&self) -> bool {
        self.role.as_deref() == Some(ROLE_ADMINISTRATOR)
    }

    /// The branches this account may work in (DV-4).
    /// `assigned` is the account's `staff_branches` rows;
    /// only an Administrator's are used.
    pub fn branch_reach(&self, assigned: &[i64]) -> BranchReach {
        match self.role.as_deref() {
            Some(ROLE_OWNER | ROLE_SUPER_ADMIN) => BranchReach::All,
            Some(ROLE_ADMINISTRATOR) => {
                let mut ids = vec![self.home_branch_id];
                ids.extend(assigned.iter().filter(|id| **id != self.home_branch_id));
                BranchReach::Listed(ids)
            }
            _ => BranchReach::Listed(vec![self.home_branch_id]),
        }
    }
}

/// Which branches an account may work in (DV-4): Owner and
/// Super Administrator every branch; Administrator home plus
/// assigned; every other role, Custom included, home only.
/// Whether a branch is active is checked separately.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BranchReach {
    /// Every branch.
    All,
    /// Only these branch IDs (home first).
    Listed(Vec<i64>),
}

impl BranchReach {
    /// Whether the reach includes a branch.
    pub fn contains(&self, branch_id: i64) -> bool {
        match self {
            BranchReach::All => true,
            BranchReach::Listed(ids) => ids.contains(&branch_id),
        }
    }
}

#[cfg(test)]
mod reach_tests {
    use super::*;

    fn identity(role: Option<&str>) -> StaffIdentity {
        StaffIdentity {
            id: 7,
            email: "a@example.com".to_string(),
            display_name: "A".to_string(),
            is_active: true,
            permissions: Vec::new(),
            home_branch_id: 2,
            role: role.map(str::to_string),
            lang: None,
        }
    }

    /// DV-4: the reach of every role.
    #[test]
    fn reach_by_role() {
        for role in [ROLE_OWNER, ROLE_SUPER_ADMIN] {
            assert_eq!(identity(Some(role)).branch_reach(&[5]), BranchReach::All);
        }
        assert_eq!(
            identity(Some(ROLE_ADMINISTRATOR)).branch_reach(&[2, 5]),
            BranchReach::Listed(vec![2, 5])
        );
        for role in [
            Some(ROLE_BRANCH_MANAGER),
            Some(ROLE_CASHIER),
            Some(ROLE_KITCHEN),
            Some(ROLE_SERVICE),
            None,
        ] {
            let reach = identity(role).branch_reach(&[5]);
            assert_eq!(reach, BranchReach::Listed(vec![2]));
            assert!(reach.contains(2) && !reach.contains(5));
        }
        assert!(BranchReach::All.contains(99));
    }
}
