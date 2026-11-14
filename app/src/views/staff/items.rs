//! Template structs for the staff menu item pages.

use askama::Template;

use crate::validation::FieldError;

/// One select option with its selection state resolved.
pub struct SelectOption {
    /// The submitted value.
    pub value: String,
    /// The shown label.
    pub label: String,
    /// Whether this option is the current value.
    pub selected: bool,
}

/// One row of the item list.
pub struct ItemRow {
    /// Item ID (edit link target).
    pub id: i64,
    /// Owning category's name.
    pub category_name: String,
    /// Registered name.
    pub name: String,
    /// Price, formatted with the configured yen symbol.
    pub price_text: String,
    /// Tax class: 8 or 10.
    pub tax_rate: i32,
    /// Print routing: "kitchen" or "counter".
    pub printer_target: String,
    /// Whether the item is currently sold out.
    pub sold_out: bool,
    /// "Active" or "Inactive".
    pub status_label: String,
}

/// The item list page, with its category filter.
#[derive(Template)]
#[template(path = "staff/pages/items.html")]
pub struct ItemListTemplate {
    /// Fingerprint query value for first-party CSS/JS URLs.
    pub asset_version: String,
    /// The signed-in staff member's display name (layout).
    pub staff_name: String,
    /// Filter options: "All categories" plus every category.
    pub category_options: Vec<SelectOption>,
    /// The items under the current filter, in menu order.
    pub rows: Vec<ItemRow>,
}

/// The item create/edit form. Same one-struct contract as the
/// category form: values come from the record, the rejected
/// submission, or blank, so typed input is never lost.
#[derive(Template)]
#[template(path = "staff/pages/item_edit.html")]
pub struct ItemEditTemplate {
    /// Fingerprint query value for first-party CSS/JS URLs.
    pub asset_version: String,
    /// The signed-in staff member's display name (layout).
    pub staff_name: String,
    /// Page heading: "New Item" or "Edit Item".
    pub heading: String,
    /// Form POST target.
    pub action: String,
    /// Whether to show the "saved" notice.
    pub saved: bool,
    /// Category select options with the current value marked.
    pub category_options: Vec<SelectOption>,
    /// Tax-rate select options (8% / 10%).
    pub tax_options: Vec<SelectOption>,
    /// Printer-target select options (kitchen / counter).
    pub printer_options: Vec<SelectOption>,
    /// Name field value.
    pub name: String,
    /// English name field value.
    pub name_en: String,
    /// Description field value.
    pub description: String,
    /// English description field value.
    pub description_en: String,
    /// Price field value, as typed.
    pub price_yen: String,
    /// Display order field value, as typed.
    pub display_order: String,
    /// Sold-out checkbox state.
    pub is_sold_out: bool,
    /// Active checkbox state.
    pub is_active: bool,
    /// Per-field validation errors.
    pub errors: Vec<FieldError>,
}
