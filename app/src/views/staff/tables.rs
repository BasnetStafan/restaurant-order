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

/// The one-time URL block on the table list (F-7): the
/// URL, its table's label, and the QR code as inline SVG
/// (generated server-side by the qrcode crate from the
/// server-generated URL — rect geometry only, no user
/// text; the template renders it with Askama's `|safe`,
/// the staff surface's one such use, for exactly that
/// reason).
pub struct TableFlashView {
    /// The full ordering URL.
    pub url: String,
    /// The table's label.
    pub label: String,
    /// The QR code for the URL, as an SVG document.
    pub qr_svg: String,
}

/// The printable QR sheet for one table's ordering URL
/// (/admin/tables/qr, F-7).
#[derive(Template)]
#[template(path = "staff/pages/table_qr.html")]
pub struct TableQrTemplate {
    /// Fingerprint query value for first-party CSS/JS URLs.
    pub asset_version: String,
    /// The resolved staff strings (W3): the shared layout
    /// renders its chrome from the catalogue.
    pub text: crate::staff_text::StaffText,
    /// The signed-in staff member's display name (layout).
    pub staff_name: String,
    /// Whether the sidebar shows the Counter Entry link.
    pub can_counter_entry: bool,
    /// Whether the sidebar shows the Printers link.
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
    /// The table's label.
    pub label: String,
    /// The full ordering URL.
    pub url: String,
    /// The QR code for the URL, as an SVG document.
    pub qr_svg: String,
    /// The branch name shown beside the table label
    /// (W1): set only when the shop has more than one
    /// branch, empty otherwise so a one-branch shop's
    /// sheet is unchanged.
    pub branch_name: String,
}

/// The dining-table page: create form, the one-time token URL
/// notice, and the table list with its per-row actions.
#[derive(Template)]
#[template(path = "staff/pages/tables.html")]
pub struct TableListTemplate {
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
    /// The one-time ordering URL block, shown after a
    /// creation or regeneration while its flash lives
    /// (peeked, not taken — opening the QR sheet is what
    /// consumes it, F-7).
    pub flash: Option<TableFlashView>,
    /// A page-level error from a per-row action (rename).
    pub page_error: Option<String>,
    /// Create-form label value (kept after a validation error).
    pub form_label: String,
    /// Create-form validation errors.
    pub errors: Vec<FieldError>,
    /// All tables, by label.
    pub rows: Vec<TableRow>,
    /// The list pager (the Batch 5 pattern, RP-17).
    pub pager: crate::pagination::Pager,
    /// The page being shown (1-based, clamped): the row
    /// action forms carry it so an action returns staff
    /// to the page the row was on.
    pub current_page: i64,
}
