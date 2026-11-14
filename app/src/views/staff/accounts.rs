//! Template structs for the staff account screens
//! (Phase E): the account list and the register/edit form.

use askama::Template;

use crate::validation::FieldError;

/// One row of the staff list.
pub struct StaffRow {
    /// Account ID (edit link target).
    pub id: i64,
    /// Display name.
    pub display_name: String,
    /// Login email.
    pub email: String,
    /// "Active" or "Inactive".
    pub state_label: String,
    /// Badge modifier (the EC state classes).
    pub state_class: &'static str,
    /// Last login as JST wall-clock text, or "Never".
    pub last_login_text: String,
    /// Whether this row is the signed-in staff member.
    pub is_self: bool,
}

/// The staff account list (/admin/staff).
#[derive(Template)]
#[template(path = "staff/pages/staff_list.html")]
pub struct StaffListTemplate {
    /// Fingerprint query value for first-party CSS/JS URLs.
    pub asset_version: String,
    /// The signed-in staff member's display name (layout).
    pub staff_name: String,
    /// Sidebar section key for the layout's active nav state.
    pub nav: &'static str,
    /// All accounts, oldest first.
    pub rows: Vec<StaffRow>,
}

/// The register/edit form. One struct for both, like the
/// other admin forms: values come from the record, the
/// rejected submission, or blank.
#[derive(Template)]
#[template(path = "staff/pages/staff_edit.html")]
pub struct StaffEditTemplate {
    /// Fingerprint query value for first-party CSS/JS URLs.
    pub asset_version: String,
    /// The signed-in staff member's display name (layout).
    pub staff_name: String,
    /// Sidebar section key for the layout's active nav state.
    pub nav: &'static str,
    /// Page heading: "Register Staff" or "Edit Staff".
    pub heading: String,
    /// Form POST target.
    pub action: String,
    /// Whether to show the "saved" notice.
    pub saved: bool,
    /// Display name field value.
    pub display_name: String,
    /// Email field value.
    pub email: String,
    /// Active checkbox state (edit page; always true when
    /// registering).
    pub is_active: bool,
    /// Whether the active checkbox renders (edit only).
    pub show_active: bool,
    /// A refusal message (lockout guards), when any.
    pub message: Option<String>,
    /// Per-field validation errors.
    pub errors: Vec<FieldError>,
}
