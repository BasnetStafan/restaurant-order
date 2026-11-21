//! Template structs for the staff dining-table page.

use askama::Template;

use crate::validation::FieldError;

/// One row of the table list.
pub struct TableRow {
    /// Table ID (form targets).
    pub id: i64,
    /// The table's label.
    pub label: String,
    /// The rename input's value: the label, or the text a
    /// refused rename was typed with (U8).
    pub rename_value: String,
    /// Whether the table currently accepts sessions.
    pub is_active: bool,
    /// "Active" or "Inactive".
    pub status_label: String,
    /// Badge modifier (the EC state classes).
    pub state_class: &'static str,
    /// Last update, as JST wall-clock text.
    pub updated_text: String,
    /// The one-time form ticket this row's rename form
    /// carries.
    pub form_ticket: String,
}

/// The dining-table page: create form, the one-time token URL
/// notice, and the table list with its per-row actions.
#[derive(Template)]
#[template(path = "staff/pages/tables.html")]
pub struct TableListTemplate {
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
    /// The one-time ordering URL to print, shown once after a
    /// creation or regeneration (taken from the flash slot).
    pub flash_url: Option<String>,
    /// A page-level error from a per-row action (rename).
    pub page_error: Option<String>,
    /// Create-form label value (kept after a validation error).
    pub form_label: String,
    /// Create-form validation errors.
    pub errors: Vec<FieldError>,
    /// All tables, by label.
    pub rows: Vec<TableRow>,
}
