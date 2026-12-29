//! A branch of the shop (platform programme W1).
//!
//! Every scoped row — tables, menu, sessions, orders,
//! payments, register rows — belongs to exactly one
//! branch. With one branch the system behaves exactly
//! as it did before branches existed; the branch only
//! becomes visible in the staff UI once a second one
//! exists (docs/workbooks/WORKBOOK_BRANCHES.md).

use chrono::{DateTime, Utc};
use sqlx::FromRow;

/// One branch row.
#[derive(Debug, Clone, FromRow)]
pub struct Branch {
    /// Branch ID (the default branch is 1).
    pub id: i64,
    /// Japanese name (required).
    pub name: String,
    /// English name (may be empty).
    pub name_en: String,
    /// Street address (may be empty).
    pub address: String,
    /// Phone number (may be empty).
    pub phone: String,
    /// Whether the branch is open for business.
    pub is_active: bool,
    /// Sort key on branch lists.
    pub display_order: i32,
    /// Public code for the branch's takeout link,
    /// `/takeout/b/<code>` (DV-5): lowercase, unique.
    pub public_code: String,
    /// Creation timestamp.
    pub created_at: DateTime<Utc>,
    /// Last update timestamp.
    pub updated_at: DateTime<Utc>,
}

/// One branch as the layout switcher and the account
/// form's select offer it: an ID and a display name.
#[derive(Debug, Clone)]
pub struct BranchOption {
    /// Branch ID.
    pub id: i64,
    /// Display name in the staff member's language: the English
    /// name for an English account when the branch has one, the
    /// registered name otherwise.
    pub name: String,
}

impl From<&Branch> for BranchOption {
    fn from(branch: &Branch) -> Self {
        Self {
            id: branch.id,
            name: crate::staff_text::current()
                .own_name(&branch.name, Some(&branch.name_en))
                .to_string(),
        }
    }
}
