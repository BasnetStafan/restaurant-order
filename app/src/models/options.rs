//! Menu options as a master registry (Phase D): option
//! groups (size, spiciness, toppings) and their values are
//! registered once and attached to any number of menu
//! items. The customer picks exactly one value per group
//! attached to the item; each value may move the price by
//! a delta.

use chrono::{DateTime, Utc};
use sqlx::FromRow;

/// One registered option group (for example "Size").
/// Since W5 a group is either `single` (the customer picks
/// one of its values, the original rule) or `multi`
/// (checkboxes bounded by the optional min/max pick
/// counts); whether a pick is required at all is stated
/// per item attachment ([`OptionGroupWithValues::is_required`]).
#[derive(Debug, Clone, FromRow)]
pub struct OptionGroup {
    /// Surrogate group ID.
    pub id: i64,
    /// Group name as registered (Japanese).
    pub name: String,
    /// Optional English name for the customer toggle.
    pub name_en: Option<String>,
    /// Selection kind: "single" or "multi" (W5).
    pub selection_kind: String,
    /// Minimum picks for a `multi` group (W5); None means
    /// the required flag supplies the default.
    pub min_select: Option<i32>,
    /// Maximum picks for a `multi` group (W5); None means
    /// unbounded (up to the number of active values).
    pub max_select: Option<i32>,
    /// Row creation time.
    pub created_at: DateTime<Utc>,
    /// Last update time, maintained by the shared trigger.
    pub updated_at: DateTime<Utc>,
}

impl OptionGroup {
    /// Whether this group offers checkboxes (W5 `multi`).
    pub fn is_multi(&self) -> bool {
        self.selection_kind == "multi"
    }

    /// The effective pick bounds for one attachment (W5,
    /// workbook section 2): (min, max), max None = unbounded.
    /// An explicit min_select always wins; the required flag
    /// only supplies the default when min_select is unset.
    pub fn effective_bounds(&self, is_required: bool) -> (usize, Option<usize>) {
        if !self.is_multi() {
            return if is_required {
                (1, Some(1))
            } else {
                (0, Some(1))
            };
        }
        let min = match self.min_select {
            Some(min) => min.max(0) as usize,
            None => {
                if is_required {
                    1
                } else {
                    0
                }
            }
        };
        let max = self.max_select.map(|max| max.max(0) as usize);
        (min, max)
    }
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
    /// Whether a pick in this group is required on the item
    /// it is attached to (W5; the attachment's flag).
    pub is_required: bool,
}
