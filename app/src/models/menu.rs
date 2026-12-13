//! Menu master data: categories and the items inside them.
//!
//! Names and descriptions are Japanese first; the optional
//! `*_en` fields feed the dine-in front's English toggle
//! (Session 2). An item's tax rate is the consumption-tax class
//! (10 dine-in standard, 8 takeout reduced) and its printer
//! target routes the ticket (kitchen or counter).

use chrono::{DateTime, NaiveDate, NaiveTime, Utc};
use sqlx::FromRow;

/// An availability window (W5, workbook section 3): the
/// optional date range, weekday mask and time-of-day range
/// a category or item carries. Every field None means
/// "no restriction on that axis"; all None = always
/// available. The mask's bit 0 is Monday, bit 6 Sunday.
#[derive(Debug, Clone, Copy, Default)]
pub struct AvailabilityWindow {
    /// First date (JST) the row is available, when set.
    pub from: Option<NaiveDate>,
    /// Last date (JST) the row is available, when set.
    pub to: Option<NaiveDate>,
    /// Weekday mask (bit 0 = Monday .. bit 6 = Sunday).
    pub weekdays: Option<i16>,
    /// Time of day the window opens, when set.
    pub start: Option<NaiveTime>,
    /// Time of day the window closes (exclusive), when set.
    pub end: Option<NaiveTime>,
}

impl AvailabilityWindow {
    /// Whether the window restricts nothing (all fields
    /// unset): the displays' "has a schedule" test.
    pub fn is_unrestricted(&self) -> bool {
        self.from.is_none()
            && self.to.is_none()
            && self.weekdays.is_none()
            && self.start.is_none()
            && self.end.is_none()
    }
}

/// One menu category, in staff display order.
#[derive(Debug, Clone, FromRow)]
pub struct MenuCategory {
    /// Surrogate category ID.
    pub id: i64,
    /// The branch this row belongs to (W1).
    pub branch_id: i64,
    /// The parent category (W5 subcategories); None is a
    /// top-level category. Two levels maximum, enforced in
    /// the catalog service.
    pub parent_id: Option<i64>,
    /// Category name as registered (Japanese).
    pub name: String,
    /// Optional English name for the dine-in toggle.
    pub name_en: Option<String>,
    /// Sort key within the menu; lower shows first.
    pub display_order: i32,
    /// Inactive categories and their items leave the menu.
    pub is_active: bool,
    /// Availability window start date (W5); None = open.
    pub available_from: Option<NaiveDate>,
    /// Availability window end date (W5); None = open.
    pub available_to: Option<NaiveDate>,
    /// Availability weekday mask (W5); None = every day.
    pub available_weekdays: Option<i16>,
    /// Availability window start time (W5); None = open.
    pub available_start_time: Option<NaiveTime>,
    /// Availability window end time (W5); None = open.
    pub available_end_time: Option<NaiveTime>,
    /// Short name (reskin build): shown on the register
    /// and the home menu in place of the full name when
    /// set; None (or blank) falls back to the full name.
    pub short_name: Option<String>,
    /// Optional category code (reskin build): master-data
    /// identifier, shown on the registration screen.
    pub code: Option<String>,
    /// Stored tile colour (reskin build): an index into
    /// [`CATEGORY_COLORS`]; None keeps the rotation colour
    /// the register used before the field existed.
    pub color_index: Option<i32>,
    /// The branch's seeded "Uncategorised" category
    /// (reskin build): items of a deleted category land
    /// here; the row itself cannot be deleted or renamed.
    pub is_system: bool,
    /// Row creation time.
    pub created_at: DateTime<Utc>,
    /// Last update time, maintained by the shared trigger.
    pub updated_at: DateTime<Utc>,
}

/// The fixed category colour palette (reskin build): the
/// twelve colours the registration screen's picker offers,
/// in picker order. The first six are the register's
/// historical rotation colours, unchanged, so an unstored
/// (rotation) colour looks exactly as it always has.
pub const CATEGORY_COLORS: [&str; 12] = [
    "#0B8BD4", "#E8833A", "#3D9E63", "#7C5CBF", "#D45D5D", "#2A9D8F", "#4C6FFF", "#C2188B",
    "#7A9A01", "#8D6E63", "#546E7A", "#B58900",
];

impl MenuCategory {
    /// The name order-entry and home surfaces show: the
    /// short name when one is registered, else the full
    /// name.
    pub fn display_name(&self) -> &str {
        match self.short_name.as_deref() {
            Some(short) if !short.trim().is_empty() => short,
            _ => &self.name,
        }
    }

    /// The palette index this category renders with: the
    /// stored choice, or the rotation position the caller
    /// passes (its index among the branch's categories).
    pub fn effective_color(&self, rotation: usize) -> usize {
        match self.color_index {
            Some(index) if (0..12).contains(&index) => index as usize,
            _ => rotation % CATEGORY_COLORS.len(),
        }
    }

    /// This category's availability window (W5).
    pub fn window(&self) -> AvailabilityWindow {
        AvailabilityWindow {
            from: self.available_from,
            to: self.available_to,
            weekdays: self.available_weekdays,
            start: self.available_start_time,
            end: self.available_end_time,
        }
    }
}

/// The 8 allergen tags (UX-G2), in display order.
pub const ALLERGEN_TAGS: [&str; 8] = [
    "egg",
    "milk",
    "wheat",
    "buckwheat",
    "peanut",
    "shrimp",
    "crab",
    "walnut",
];
/// The dietary tags (UX-G2), in display order.
pub const DIETARY_TAGS: [&str; 2] = ["vegetarian", "spicy"];

/// Whether a code is one of the fixed ten tags.
pub fn is_diet_tag(code: &str) -> bool {
    ALLERGEN_TAGS.contains(&code) || DIETARY_TAGS.contains(&code)
}

/// Whether a code is one of the 8 allergens.
pub fn is_allergen(code: &str) -> bool {
    ALLERGEN_TAGS.contains(&code)
}

/// Puts tag codes into the fixed display order, dropping
/// unknown codes and repeats.
pub fn ordered_tags<S: AsRef<str>>(codes: &[S]) -> Vec<String> {
    ALLERGEN_TAGS
        .iter()
        .chain(DIETARY_TAGS.iter())
        .filter(|tag| codes.iter().any(|code| code.as_ref() == **tag))
        .map(|tag| tag.to_string())
        .collect()
}

/// One menu item.
#[derive(Debug, Clone, FromRow)]
pub struct MenuItem {
    /// Surrogate item ID.
    pub id: i64,
    /// The category this item belongs to.
    pub category_id: i64,
    /// Item name as registered (Japanese).
    /// The branch this row belongs to (W1).
    pub branch_id: i64,
    pub name: String,
    /// Optional English name for the dine-in toggle.
    pub name_en: Option<String>,
    /// Optional description as registered (Japanese).
    pub description: Option<String>,
    /// Optional English description for the dine-in toggle.
    pub description_en: Option<String>,
    /// Tax-inclusive price in whole yen.
    pub price_yen: i64,
    /// Consumption-tax class: 'standard' or 'reduced'
    /// (spec section 5.4).
    pub tax_class: String,
    /// Print routing: "kitchen" or "counter".
    pub printer_target: String,
    /// Sold-out items show on the menu but cannot be ordered.
    pub is_sold_out: bool,
    /// Inactive items leave the menu entirely.
    pub is_active: bool,
    /// Optional uploaded image path (image upload arrives later).
    pub image_path: Option<String>,
    /// Card highlight flag: "", "popular" or "recommended".
    pub highlight: String,
    /// Sort key within the category; lower shows first.
    pub display_order: i32,
    /// Availability window start date (W5); None = open.
    pub available_from: Option<NaiveDate>,
    /// Availability window end date (W5); None = open.
    pub available_to: Option<NaiveDate>,
    /// Availability weekday mask (W5); None = every day.
    pub available_weekdays: Option<i16>,
    /// Availability window start time (W5); None = open.
    pub available_start_time: Option<NaiveTime>,
    /// Availability window end time (W5); None = open.
    pub available_end_time: Option<NaiveTime>,
    /// Units on hand (W6); None = untracked, and an
    /// untracked item never blocks and never decrements.
    pub stock_quantity: Option<i64>,
    /// Low-stock warning level (W6); None = no warning.
    /// Staff-only: customers never see counts.
    pub low_stock_threshold: Option<i64>,
    /// Product code (reskin build): optional master-data
    /// identifier; the staff items search matches it.
    pub code: Option<String>,
    /// Barcode (reskin build): optional; the staff items
    /// search matches it.
    pub barcode: Option<String>,
    /// Cost price in whole yen (reskin build): staff-only
    /// master data (原価); no money path reads it.
    pub cost_price_yen: Option<i64>,
    /// Allergen and dietary tags from the fixed set (UX-G2).
    pub diet_tags: Vec<String>,
    /// Staff have checked this item's allergens (UQ5-6).
    pub allergens_checked: bool,
    /// Row creation time.
    pub created_at: DateTime<Utc>,
    /// Last update time, maintained by the shared trigger.
    pub updated_at: DateTime<Utc>,
}

impl MenuItem {
    /// The rate this item is taxed at when consumed in
    /// `mode` ('eat_in' / 'takeout').
    pub fn effective_rate(&self, mode: &str) -> i32 {
        crate::models::tax::effective_rate(&self.tax_class, mode)
    }

    /// Whether the item presents as sold out (W6): the
    /// manual flag, or a tracked stock that has reached
    /// zero. ONE display rule — every surface that badges
    /// the flag badges an empty stock identically
    /// (workbook STOCK section 2).
    pub fn effectively_sold_out(&self) -> bool {
        self.is_sold_out || self.stock_quantity == Some(0)
    }

    /// Whether a tracked item sits at or below its
    /// low-stock threshold (W6): the staff list highlight
    /// and the dashboard alert's test. Zero counts (an
    /// empty shelf is low by definition here).
    pub fn is_low_stock(&self) -> bool {
        match (self.stock_quantity, self.low_stock_threshold) {
            (Some(stock), Some(threshold)) => stock <= threshold,
            _ => false,
        }
    }

    /// This item's availability window (W5).
    pub fn window(&self) -> AvailabilityWindow {
        AvailabilityWindow {
            from: self.available_from,
            to: self.available_to,
            weekdays: self.available_weekdays,
            start: self.available_start_time,
            end: self.available_end_time,
        }
    }
}

/// One row of the staff item list: the item's list fields plus
/// its category's name.
#[derive(Debug, Clone, FromRow)]
pub struct MenuItemListRow {
    /// Surrogate item ID.
    pub id: i64,
    /// The category this item belongs to.
    pub category_id: i64,
    /// The category's registered name.
    pub category_name: String,
    /// Parent category's name when the owning category is
    /// a subcategory (W5); the list composes the two.
    pub category_parent_name: Option<String>,
    /// Whether the item carries any availability window
    /// field (W5): the list's Scheduled marker.
    pub has_window: bool,
    /// The branch this row belongs to (W1).
    pub branch_id: i64,
    /// Item name as registered (Japanese).
    pub name: String,
    /// Optional English name for the dine-in toggle.
    pub name_en: Option<String>,
    /// Tax-inclusive price in whole yen.
    pub price_yen: i64,
    /// Consumption-tax class: 'standard' or 'reduced'
    /// (spec section 5.4).
    pub tax_class: String,
    /// Print routing: "kitchen" or "counter".
    pub printer_target: String,
    /// Sold-out items show on the menu but cannot be ordered.
    pub is_sold_out: bool,
    /// Inactive items leave the menu entirely.
    pub is_active: bool,
    /// Sort key within the category; lower shows first.
    pub display_order: i32,
    /// Optional uploaded image path (the list's Photos
    /// toggle renders its thumbnail).
    pub image_path: Option<String>,
    /// Units on hand (W6); None = untracked.
    pub stock_quantity: Option<i64>,
    /// Low-stock warning level (W6); None = no warning.
    pub low_stock_threshold: Option<i64>,
}

impl MenuItemListRow {
    /// True when the item is tracked, has a threshold,
    /// and sits at or below it (W6): the list's Low
    /// badge and nothing customer-facing.
    pub fn is_low_stock(&self) -> bool {
        match (self.stock_quantity, self.low_stock_threshold) {
            (Some(stock), Some(threshold)) => stock <= threshold,
            _ => false,
        }
    }
}
