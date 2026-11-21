//! Template structs for the staff category pages.

use askama::Template;

use crate::validation::FieldError;

/// One row of the category list.
pub struct CategoryRow {
    /// Category ID (edit link target).
    pub id: i64,
    /// Registered name.
    pub name: String,
    /// English name, or "-" when unset.
    pub name_en: String,
    /// Display order.
    pub display_order: i32,
    /// "Active" or "Inactive".
    pub status_label: String,
    /// Badge modifier (the EC state classes).
    pub state_class: &'static str,
    /// Last update, as JST wall-clock text.
    pub updated_text: String,
}

/// The category list page.
#[derive(Template)]
#[template(path = "staff/pages/categories.html")]
pub struct CategoryListTemplate {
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
    /// All categories, in display order.
    pub rows: Vec<CategoryRow>,
}

/// The category create/edit form. One struct for both: the
/// controller fills the values from the record (edit), from
/// the rejected submission (validation error) or blank (new),
/// so typed input is never lost.
#[derive(Template)]
#[template(path = "staff/pages/category_edit.html")]
pub struct CategoryEditTemplate {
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
    /// Page heading: "New Category" or "Edit Category".
    pub heading: String,
    /// Form POST target.
    pub action: String,
    /// Whether to show the "saved" notice (after the PRG
    /// redirect back to this page).
    pub saved: bool,
    /// Name field value.
    pub name: String,
    /// English name field value.
    pub name_en: String,
    /// Display order field value, as typed.
    pub display_order: String,
    /// Active checkbox state.
    pub is_active: bool,
    /// Per-field validation errors.
    pub errors: Vec<FieldError>,
    /// The one-time form ticket the edit form carries
    /// (empty on the create form).
    pub form_ticket: String,
    /// The stale-save explanation, when the edit page
    /// was reached from a refused stale save.
    pub stale_message: Option<String>,
}
