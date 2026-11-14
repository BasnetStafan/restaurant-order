//! Menu options as a master registry (Phase D): option
//! groups (size, spiciness, toppings) and their values are
//! registered once and attached to any number of menu
//! items. The customer picks exactly one value per group
//! attached to the item; each value may move the price by
//! a delta.

use chrono::{DateTime, Utc};
use sqlx::FromRow;

/// One registered option group (for example "Size").
/// The customer picks exactly one of its values on every
/// item the group is attached to.
#[derive(Debug, Clone, FromRow)]
pub struct OptionGroup {
    /// Surrogate group ID.
    pub id: i64,
    /// Group name as registered (Japanese).
    pub name: String,
    /// Optional English name for the customer toggle.
    pub name_en: Option<String>,
    /// Row creation time.
    pub created_at: DateTime<Utc>,
    /// Last update time, maintained by the shared trigger.
    pub updated_at: DateTime<Utc>,
}

/// One selectable value inside a registry group (for
/// example "Large, +100 yen").
#[derive(Debug, Clone, FromRow)]
pub struct OptionValue {
    /// Surrogate value ID.
    pub id: i64,
    /// The group this value belongs to.
    pub group_id: i64,
    /// Value name as registered (Japanese).
    pub name: String,
    /// Optional English name for the customer toggle.
    pub name_en: Option<String>,
    /// Signed price change in whole yen when chosen.
    pub price_delta_yen: i64,
    /// Sort key within the group.
    pub display_order: i32,
    /// Inactive values are not offered.
    pub is_active: bool,
    /// Row creation time.
    pub created_at: DateTime<Utc>,
    /// Last update time, maintained by the shared trigger.
    pub updated_at: DateTime<Utc>,
}

/// A registry group with its values, as the item page and
/// the staff screens need them together.
#[derive(Debug, Clone)]
pub struct OptionGroupWithValues {
    /// The group.
    pub group: OptionGroup,
    /// Its values, in display order.
    pub values: Vec<OptionValue>,
}
