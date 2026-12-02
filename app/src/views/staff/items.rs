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
    /// Category colour slot (0-5): the category's rank in
    /// display order, modulo the register tile palette size,
    /// so the list's category chip matches the register tile
    /// colour for the same category.
    pub category_color: usize,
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
    /// Badge modifier (the EC state classes).
    pub state_class: &'static str,
}

/// The item list page, with its category filter.
#[derive(Template)]
#[template(path = "staff/pages/items.html")]
pub struct ItemListTemplate {
    /// Fingerprint query value for first-party CSS/JS URLs.
    pub asset_version: String,
    /// The signed-in staff member's display name (layout).
    pub staff_name: String,
    /// Whether the sidebar shows the Counter Entry link (the signed-in member holds the order_update permission).
    pub can_counter_entry: bool,
    /// Whether the sidebar shows the Printers link (the signed-in member holds the settings permission).
    pub can_settings: bool,
    /// Sidebar section key for the layout's active nav state.
    pub nav: &'static str,
    /// Filter options: "All categories" plus every category.
    pub category_options: Vec<SelectOption>,
    /// The name search text to echo into the filter input
    /// (F-10); empty when not searching.
    pub search_value: String,
    /// The items under the current filter, in menu order.
    pub rows: Vec<ItemRow>,
    /// The list pager (Batch 5).
    pub pager: crate::pagination::Pager,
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
    /// Whether the sidebar shows the Counter Entry link (the signed-in member holds the order_update permission).
    pub can_counter_entry: bool,
    /// Whether the sidebar shows the Printers link (the signed-in member holds the settings permission).
    pub can_settings: bool,
    /// Sidebar section key for the layout's active nav state.
    pub nav: &'static str,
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
    /// Highlight select options (none / popular / recommended).
    pub highlight_options: Vec<SelectOption>,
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
    /// The item's ID on the edit page; None on the create
    /// form, where the image section is not offered yet.
    pub item_id: Option<i64>,
    /// The item's current image path, when one is attached.
    pub image_path: Option<String>,
    /// Thumbnail derivative of the current image, for the
    /// edit page preview (falls back to the original).
    pub image_thumb: Option<String>,
    /// An image-upload refusal to show, when the upload
    /// handler re-renders this page.
    pub image_error: Option<String>,
    /// The one-time form ticket the edit form carries
    /// (empty on the create form).
    pub form_ticket: String,
    /// The stale-save explanation, when the edit page
    /// was reached from a refused stale save.
    pub stale_message: Option<String>,
}
