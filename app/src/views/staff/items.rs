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
#[derive(Debug, Clone)]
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
    /// Whether the item carries an availability window
    /// (W5): the list shows the Scheduled marker.
    pub scheduled: bool,
    /// Whether stock tracking is on for this item (W6).
    pub stock_tracked: bool,
    /// The stock count as text (W6); empty when
    /// untracked (the template shows a dash).
    pub stock_text: String,
    /// At or below the low-stock threshold (W6): the
    /// row shows the Low badge.
    pub stock_low: bool,
    /// Tracked and at zero (W6): the row shows the
    /// sold-out badge beside the count.
    pub stock_out: bool,
    /// The item photo's thumbnail URL, when it has one
    /// (the Photos toggle's cell).
    pub image_url: Option<String>,
}

/// The items list's rows region (HTMX build): the
/// fragment the filter swaps.
#[derive(Template)]
#[template(path = "staff/parts/items_rows.html")]
pub struct ItemsRowsTemplate {
    /// The resolved staff strings.
    pub text: crate::staff_text::StaffText,
    /// The low-stock badge label.
    pub low_label: String,
    /// A refusal banner carried over a redirect.
    pub error: Option<String>,
    /// The rows.
    pub rows: Vec<ItemRow>,
    /// The list pager.
    pub pager: crate::pagination::Pager,
}

/// One item row (HTMX build): the fragment the sold-out
/// toggle and the stock adjust swap in place.
#[derive(Template)]
#[template(path = "staff/parts/item_row.html")]
pub struct ItemRowTemplate {
    /// The resolved staff strings.
    pub text: crate::staff_text::StaffText,
    /// The low-stock badge label.
    pub low_label: String,
    /// The row.
    pub row: ItemRow,
}

/// The item list page, with its category filter.
#[derive(Template)]
#[template(path = "staff/pages/items.html")]
pub struct ItemListTemplate {
    /// Fingerprint query value for first-party CSS/JS URLs.
    pub asset_version: String,
    /// The resolved staff strings (W3): the shared layout
    /// renders its chrome from the catalogue.
    pub text: crate::staff_text::StaffText,
    /// The signed-in staff member's display name (layout).
    pub staff_name: String,
    /// Whether the sidebar shows the Counter Entry link (the signed-in member holds the order_update permission).
    pub can_counter_entry: bool,
    /// Whether the sidebar shows the Printers link (the signed-in member holds the settings permission).
    pub can_settings: bool,
    /// Which gated sections the layout shows this member (W2; see NavAccess).
    pub nav_access: super::NavAccess,
    /// Sidebar section key for the layout's active nav state.
    pub nav: &'static str,
    /// The working branch (W1): the layout switcher's
    /// current value.
    pub branch_id: i64,
    /// The active branches (W1): the layout switcher
    /// renders only when this holds more than one.
    pub branches: Vec<crate::models::branch::BranchOption>,
    /// Filter options: "All categories" plus every category.
    pub category_options: Vec<SelectOption>,
    /// Stock filter options (W6): All / Low / Out /
    /// Tracked / Untracked.
    pub stock_filter_options: Vec<SelectOption>,
    /// A stock-adjustment refusal to banner (W6), from
    /// the redirect query; None on a plain visit.
    pub error: Option<String>,
    /// The low-stock badge label (W6), resolved for the
    /// staff locale.
    pub low_label: String,
    /// The name search text to echo into the filter input
    /// (F-10); empty when not searching.
    pub search_value: String,
    /// Stat-strip counts for the branch: active items.
    pub stat_active: i64,
    /// Stat-strip counts: sold-out items.
    pub stat_sold_out: i64,
    /// Stat-strip counts: active categories.
    pub stat_categories: i64,
    /// Stat-strip counts: option groups.
    pub stat_option_groups: i64,
    /// The items under the current filter, in menu order.
    pub rows: Vec<ItemRow>,
    /// The list pager (Batch 5).
    pub pager: crate::pagination::Pager,
    /// Quick-register rows (reskin build): blank item
    /// rows rendered under the list, one save for all.
    pub quick_rows: Vec<QuickRow>,
    /// Whether the quick register just saved (the PRG
    /// redirect back to this page says so).
    pub quick_saved: bool,
}

/// One blank quick-register row (reskin build).
pub struct QuickRow {
    /// Row position (the submitted field names index it).
    pub index: usize,
    /// Category options for this row's select.
    pub category_options: Vec<SelectOption>,
}

/// The item create/edit form. Same one-struct contract as the
/// category form: values come from the record, the rejected
/// submission, or blank, so typed input is never lost.
#[derive(Template)]
#[template(path = "staff/pages/item_edit.html")]
pub struct ItemEditTemplate {
    /// Fingerprint query value for first-party CSS/JS URLs.
    pub asset_version: String,
    /// The resolved staff strings (W3): the shared layout
    /// renders its chrome from the catalogue.
    pub text: crate::staff_text::StaffText,
    /// The signed-in staff member's display name (layout).
    pub staff_name: String,
    /// Whether the sidebar shows the Counter Entry link (the signed-in member holds the order_update permission).
    pub can_counter_entry: bool,
    /// Whether the sidebar shows the Printers link (the signed-in member holds the settings permission).
    pub can_settings: bool,
    /// Which gated sections the layout shows this member (W2; see NavAccess).
    pub nav_access: super::NavAccess,
    /// Sidebar section key for the layout's active nav state.
    pub nav: &'static str,
    /// The working branch (W1): the layout switcher's
    /// current value.
    pub branch_id: i64,
    /// The active branches (W1): the layout switcher
    /// renders only when this holds more than one.
    pub branches: Vec<crate::models::branch::BranchOption>,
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
    /// The availability window section (W5).
    pub window: super::WindowFormView,
    /// Product code field value (reskin build).
    pub code_value: String,
    /// Barcode field value (reskin build).
    pub barcode_value: String,
    /// Cost price field value (reskin build), as typed.
    pub cost_price_value: String,
    /// Low-stock threshold field value (W6), as typed.
    pub stock_threshold_value: String,
    /// Initial-stock field value (W6, create form), as
    /// typed.
    pub initial_stock_value: String,
    /// The current stock state on the edit page (W6):
    /// "12" or "Not tracked"; None on the create form,
    /// where the stock section shows the initial-stock
    /// field instead.
    pub stock_current_text: Option<String>,
    /// A stock-adjustment refusal from the editor's
    /// stock form (W6), via the redirect query.
    pub stock_error: Option<String>,
}
