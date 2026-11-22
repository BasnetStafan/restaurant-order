//! Template structs for the counter order entry screen
//! (the register): the entry page with its menu, cart
//! and placement form, and the per-item page where
//! options and quantity are chosen.

use askama::Template;

use crate::views::staff::items::SelectOption;

/// One menu item on the register, in its category.
pub struct RegisterItem {
    /// Master item ID (the item page's target).
    pub id: i64,
    /// Item name as registered (Japanese — the name the
    /// kitchen ticket prints).
    pub name: String,
    /// Formatted tax-inclusive price.
    pub price_text: String,
    /// Sold-out items show but cannot be added.
    pub sold_out: bool,
}

/// One menu category with its orderable items.
pub struct RegisterCategory {
    /// Category name as registered.
    pub name: String,
    /// The category's active items, in menu order.
    pub items: Vec<RegisterItem>,
}

/// One cart line on the register.
pub struct RegisterLine {
    /// Cart line ID (the line-edit forms' target).
    pub id: i64,
    /// Item name snapshot (current master name).
    pub name: String,
    /// The chosen options as "Group: Value" text, when
    /// the line carries any.
    pub options_text: Option<String>,
    /// The kitchen note, when given.
    pub note: Option<String>,
    /// How many.
    pub quantity: i32,
    /// Formatted line total.
    pub line_total_text: String,
    /// Whether this is the line just added (F-6): the
    /// register highlights it on return.
    pub just_added: bool,
}

/// The register page (/admin/counter-entry).
#[derive(Template)]
#[template(path = "staff/pages/counter_entry.html")]
pub struct CounterEntryTemplate {
    /// Fingerprint query value for first-party CSS/JS URLs.
    pub asset_version: String,
    /// The signed-in staff member's display name (layout).
    pub staff_name: String,
    /// Sidebar section key for the layout's active nav state.
    pub nav: &'static str,
    /// Whether the sidebar shows the register link (the
    /// layout's field; always true on this page).
    pub can_counter_entry: bool,
    /// Whether the sidebar shows the Printers link (the signed-in member holds the settings permission).
    pub can_settings: bool,
    /// The active mode: "dine_in" or "takeout".
    pub mode: String,
    /// Whether the takeout mode is active.
    pub is_takeout: bool,
    /// A refusal or notice to show above the register.
    pub message: Option<String>,
    /// The success line after a placement ("Order #…").
    pub placed_text: Option<String>,
    /// Table choices for the dine-in picker.
    pub table_options: Vec<SelectOption>,
    /// The chosen table, when any.
    pub table_id: Option<i64>,
    /// The chosen table's session status text, when a
    /// table is chosen ("Open", "Bill requested", ...).
    pub session_state: Option<String>,
    /// Whether the chosen session is frozen (bill
    /// requested or beyond): adding is refused, exactly
    /// as on the customer's phone.
    pub session_frozen: bool,
    /// The menu, grouped by category.
    pub categories: Vec<RegisterCategory>,
    /// The working cart's lines.
    pub lines: Vec<RegisterLine>,
    /// Whether the cart is empty (placement disabled).
    pub cart_empty: bool,
    /// Formatted cart total.
    pub total_text: String,
    /// Per-tax-class summary rows: (rate label, class
    /// subtotal, tax included) — the shared cart tax
    /// presentation.
    pub tax_rows: Vec<(String, String, String)>,
    /// Takeout name field echo.
    pub name_value: String,
    /// Takeout phone field echo.
    pub phone_value: String,
}

/// One option value on the register item page.
pub struct RegisterOptionValue {
    /// Master value ID (the submitted value).
    pub id: i64,
    /// Value name as registered.
    pub name: String,
    /// Formatted signed price delta ("+¥100"), empty
    /// when the delta is zero.
    pub delta_text: String,
    /// Whether the radio starts checked (the first
    /// value of each group, like the customer page).
    pub checked: bool,
}

/// One option group on the register item page: exactly
/// one value is chosen, the phone flow's rule.
pub struct RegisterOptionGroup {
    /// Master group ID (the radio name's suffix).
    pub id: i64,
    /// Group name as registered.
    pub name: String,
    /// The group's active values.
    pub values: Vec<RegisterOptionValue>,
}

/// The register item page
/// (/admin/counter-entry/item/{id}): options, quantity
/// and note for one item, mirroring the customer's item
/// page in staff chrome.
#[derive(Template)]
#[template(path = "staff/pages/counter_entry_item.html")]
pub struct CounterEntryItemTemplate {
    /// Fingerprint query value for first-party CSS/JS URLs.
    pub asset_version: String,
    /// The signed-in staff member's display name (layout).
    pub staff_name: String,
    /// Sidebar section key for the layout's active nav state.
    pub nav: &'static str,
    /// Whether the sidebar shows the register link.
    pub can_counter_entry: bool,
    /// Whether the sidebar shows the Printers link (the signed-in member holds the settings permission).
    pub can_settings: bool,
    /// The register mode carried through ("dine_in" /
    /// "takeout").
    pub mode: String,
    /// The dine-in table carried through, when any.
    pub table_id: Option<i64>,
    /// Master item ID.
    pub item_id: i64,
    /// Item name as registered.
    pub name: String,
    /// Formatted tax-inclusive price.
    pub price_text: String,
    /// Item description, when registered.
    pub description: String,
    /// Whether the item is sold out (no form is shown).
    pub sold_out: bool,
    /// The item's option groups.
    pub option_groups: Vec<RegisterOptionGroup>,
    /// A refusal to show (e.g. the session froze between
    /// the menu and this page).
    pub message: Option<String>,
    /// The URL back to the register with its context.
    pub back_href: String,
}
