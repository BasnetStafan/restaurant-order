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
    /// Whether a visit is open on the table: a new QR would end
    /// the one in use, so the button is off.
    pub seated: bool,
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
    /// Whether its slip already went to the printer: the panel
    /// then leaves the page where it is.
    pub printed: bool,
}

/// The printable QR sheet for one table's ordering URL
/// (/admin/tables/qr, F-7).
#[derive(Template)]
#[template(path = "staff/pages/table_qr.html")]
pub struct TableQrTemplate {
    /// What the staff layout shows.
    pub page: super::StaffPage,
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
super::shows!(TableQrTemplate, page: super::StaffPage);

/// The dining-table page: create form, the one-time token URL
/// notice, and the table list with its per-row actions.
#[derive(Template)]
#[template(path = "staff/pages/tables.html")]
pub struct TableListTemplate {
    /// What the staff layout shows.
    pub page: super::StaffPage,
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
super::shows!(TableListTemplate, page: super::StaffPage);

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

/// The table list region: the rows and the pager of the page it
/// is part of.
#[derive(Template)]
#[template(path = "staff/parts/tables_list.html")]
pub struct TablesListTemplate(pub TableListTemplate);
super::shows!(TablesListTemplate, 0: TableListTemplate);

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

/// The table page's body region: the one-time URL block, the
/// page error, the create form and the list, swapped in place
/// after a table is created.
#[derive(Template)]
#[template(path = "staff/parts/tables_body.html")]
pub struct TablesBodyTemplate(pub TableListTemplate);
super::shows!(TablesBodyTemplate, 0: TableListTemplate);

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
    /// What the staff layout shows.
    pub page: super::StaffPage,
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
super::shows!(TableQrAllTemplate, page: super::StaffPage);
