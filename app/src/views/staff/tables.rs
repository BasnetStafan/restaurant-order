//! Template structs for the staff dining-table page.

use askama::Template;

use crate::validation::FieldError;

/// One row of the table list.
#[derive(Debug, Clone)]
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
    /// Whether the QR stopped with a paid bill: the next party
    /// needs a new one.
    pub qr_used: bool,
    /// "Active" or "Inactive".
    pub status_label: String,
    /// Badge modifier (the EC state classes).
    pub state_class: &'static str,
    /// Last update, as JST wall-clock text.
    pub updated_text: String,
    /// The one-time form ticket this row's rename form
    /// carries.
    pub form_ticket: String,
    /// "N seats", or "—" when not recorded (Part B).
    pub seats_text: String,
    /// Why the last action on this row was refused.
    pub errors: Vec<String>,
    /// The deactivation question's second line: the open visit
    /// and what is left to pay, or what deactivating does.
    pub deactivate_detail: String,
    /// The open visit the question names (its session ID; empty
    /// for none).
    pub visit: String,
    /// The seats input's value ("" when not recorded).
    pub seats_value: String,
    /// The seats field's label (catalogue).
    pub seats_label: &'static str,
    /// The row form's save button (catalogue).
    pub save_label: &'static str,
}

/// The one-time URL block on the table list (F-7): the
/// URL, its table's label, and the QR code as inline SVG
/// (generated server-side by the qrcode crate from the
/// server-generated URL — rect geometry only, no user
/// text; the template renders it with Askama's `|safe`,
/// the staff surface's one such use, for exactly that
/// reason).
#[derive(Debug, Clone)]
pub struct TableFlashView {
    /// The full ordering URL.
    pub url: String,
    /// The table's label.
    pub label: String,
    /// The QR code for the URL, as an SVG document.
    pub qr_svg: String,
    /// The QR print ticket (a key into the in-memory link
    /// hold, never a link); "" hides the print form.
    pub print_ticket: String,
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
    /// The guest scan line in Japanese (PD-23): the sheet is
    /// for guests, so both languages print whatever the
    /// staff member's language is.
    pub scan_ja: &'static str,
    /// The guest scan line in English (PD-23).
    pub scan_en: &'static str,
    /// The QR print ticket (a key into the in-memory link
    /// hold, never a link); "" hides the print form.
    pub print_ticket: String,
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
    /// Create-form seats value (kept after a validation error).
    pub form_seats: String,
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
    /// The regenerate-all panel (UX-M7); None unless the
    /// account holds `tables` and `qr_reset` (UQ5-9).
    pub regen_all: Option<RegenAllView>,
}

/// One table row (postback conversion): the fragment
/// the rename, activation and token actions swap in
/// place.
#[derive(Template)]
#[template(path = "staff/parts/table_row.html")]
pub struct TableRowTemplate {
    /// The row.
    pub row: TableRow,
    /// The page being shown (the row forms carry it).
    pub current_page: i64,
    /// The resolved staff strings (DV-16).
    pub text: crate::staff_text::StaffText,
}

/// The table list region (postback conversion): the
/// rows table and its pager.
#[derive(Template)]
#[template(path = "staff/parts/tables_list.html")]
pub struct TablesListTemplate {
    /// The resolved staff strings (the seats column).
    pub text: crate::staff_text::StaffText,
    /// All tables on this page, by label.
    pub rows: Vec<TableRow>,
    /// The list pager.
    pub pager: crate::pagination::Pager,
    /// The page being shown (1-based, clamped).
    pub current_page: i64,
}

/// The one-time ordering URL block (postback
/// conversion): swapped out-of-band after a creation or
/// a token regeneration, the two actions that mint a
/// URL worth showing once.
#[derive(Template)]
#[template(path = "staff/parts/table_flash.html")]
pub struct TableFlashTemplate {
    /// The resolved staff strings (UX-X1).
    pub text: crate::staff_text::StaffText,
    /// The one-time ordering URL block.
    pub flash: TableFlashView,
}

/// The table page's body region (postback conversion):
/// the one-time URL block, the page error, the create
/// form and the list — swapped in place after a table
/// is created, so the new table and its one-time URL
/// land without a reload.
#[derive(Template)]
#[template(path = "staff/parts/tables_body.html")]
pub struct TablesBodyTemplate {
    /// The resolved staff strings (the seats field).
    pub text: crate::staff_text::StaffText,
    /// The one-time ordering URL block, when live.
    pub flash: Option<TableFlashView>,
    /// A page-level error from a per-row action.
    pub page_error: Option<String>,
    /// Create-form label value (kept after a validation error).
    pub form_label: String,
    /// Create-form seats value (kept after a validation error).
    pub form_seats: String,
    /// Create-form validation errors.
    pub errors: Vec<FieldError>,
    /// All tables on this page, by label.
    pub rows: Vec<TableRow>,
    /// The list pager.
    pub pager: crate::pagination::Pager,
    /// The page being shown (1-based, clamped).
    pub current_page: i64,
}

impl TablesBodyTemplate {
    /// Builds the body fragment's view from a built
    /// table list page.
    pub fn from_page(t: &TableListTemplate) -> Self {
        Self {
            text: t.text.clone(),
            flash: t.flash.clone(),
            page_error: t.page_error.clone(),
            form_label: t.form_label.clone(),
            form_seats: t.form_seats.clone(),
            errors: t.errors.clone(),
            rows: t.rows.clone(),
            pager: t.pager.clone(),
            current_page: t.current_page,
        }
    }
}

/// The regenerate-all panel's data (UX-M7).
#[derive(Debug, Clone)]
pub struct RegenAllView {
    /// The working branch's name: the warning names it and
    /// the typed confirmation must match it.
    pub branch_name: String,
    /// "{n} tables · {m} have guests seated …".
    pub counts_text: String,
    /// The warning line, branch name filled in.
    pub warning_text: String,
    /// The panel's one-time form ticket (a double submit runs once).
    pub form_ticket: String,
}

/// One page of the all-tables sheet (UX-M7).
#[derive(Debug, Clone)]
pub struct QrPage {
    /// The table's label.
    pub label: String,
    /// The full ordering URL.
    pub url: String,
    /// The QR code for the URL, as an SVG document.
    pub qr_svg: String,
}

/// The all-tables QR sheet (UX-M7, S-26): one A4 page per
/// table; opening it uses up the one-time slot (A2).
#[derive(Template)]
#[template(path = "staff/pages/table_qr_all.html")]
pub struct TableQrAllTemplate {
    /// Fingerprint query value for first-party CSS/JS URLs.
    pub asset_version: String,
    /// The resolved staff strings.
    pub text: crate::staff_text::StaffText,
    /// The signed-in staff member's display name (layout).
    pub staff_name: String,
    /// Whether the sidebar shows the Counter Entry link.
    pub can_counter_entry: bool,
    /// Whether the sidebar shows the Printers link.
    pub can_settings: bool,
    /// Which gated sections the layout shows this member.
    pub nav_access: super::NavAccess,
    /// Sidebar section key for the layout's active nav state.
    pub nav: &'static str,
    /// The working branch (layout switcher).
    pub branch_id: i64,
    /// The active branches (layout switcher).
    pub branches: Vec<crate::models::branch::BranchOption>,
    /// The branch name on each page (multi-branch shops only).
    pub branch_name: String,
    /// The screen-only header line, count filled in.
    pub head_text: String,
    /// One page per table, natural label order.
    pub pages: Vec<QrPage>,
    /// The guest scan line in Japanese (PD-23).
    pub scan_ja: &'static str,
    /// The guest scan line in English (PD-23).
    pub scan_en: &'static str,
    /// The QR print ticket (a key into the in-memory link
    /// hold, never a link); "" hides the print form.
    pub print_ticket: String,
}
