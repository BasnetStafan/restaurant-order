//! Menu master data: categories and the items inside them.
//!
//! Names and descriptions are Japanese first; the optional
//! `*_en` fields feed the dine-in front's English toggle
//! (Session 2). An item's tax rate is the consumption-tax class
//! (10 dine-in standard, 8 takeout reduced) and its printer
//! target routes the ticket (kitchen or counter).

use chrono::{DateTime, Utc};
use sqlx::FromRow;

/// One menu category, in staff display order.
#[derive(Debug, Clone, FromRow)]
pub struct MenuCategory {
    /// Surrogate category ID.
    pub id: i64,
    /// Category name as registered (Japanese).
    pub name: String,
    /// Optional English name for the dine-in toggle.
    pub name_en: Option<String>,
    /// Sort key within the menu; lower shows first.
    pub display_order: i32,
    /// Inactive categories and their items leave the menu.
    pub is_active: bool,
    /// Row creation time.
    pub created_at: DateTime<Utc>,
    /// Last update time, maintained by the shared trigger.
    pub updated_at: DateTime<Utc>,
}

/// One menu item.
#[derive(Debug, Clone, FromRow)]
pub struct MenuItem {
    /// Surrogate item ID.
    pub id: i64,
    /// The category this item belongs to.
    pub category_id: i64,
    /// Item name as registered (Japanese).
    pub name: String,
    /// Optional English name for the dine-in toggle.
    pub name_en: Option<String>,
    /// Optional description as registered (Japanese).
    pub description: Option<String>,
    /// Optional English description for the dine-in toggle.
    pub description_en: Option<String>,
    /// Tax-inclusive price in whole yen.
    pub price_yen: i64,
    /// Consumption-tax class: 10 or 8 (percent).
    pub tax_rate: i32,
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
    /// Row creation time.
    pub created_at: DateTime<Utc>,
    /// Last update time, maintained by the shared trigger.
    pub updated_at: DateTime<Utc>,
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
    /// Item name as registered (Japanese).
    pub name: String,
    /// Optional English name for the dine-in toggle.
    pub name_en: Option<String>,
    /// Tax-inclusive price in whole yen.
    pub price_yen: i64,
    /// Consumption-tax class: 10 or 8 (percent).
    pub tax_rate: i32,
    /// Print routing: "kitchen" or "counter".
    pub printer_target: String,
    /// Sold-out items show on the menu but cannot be ordered.
    pub is_sold_out: bool,
    /// Inactive items leave the menu entirely.
    pub is_active: bool,
    /// Sort key within the category; lower shows first.
    pub display_order: i32,
}
