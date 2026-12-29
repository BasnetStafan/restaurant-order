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
    /// The granted permissions' labels ("—" when none).
    pub permissions_label: String,
    /// The account's role label ("Custom" when no role
    /// is stored) (W2).
    pub role_label: String,
    /// Whether the account is active (the list's
    /// default view hides inactive accounts).
    pub is_active: bool,
    /// How many permissions the account holds.
    pub permissions_count: usize,
}

/// The staff list's rows region (HTMX build): the
/// fragment the search and the active-only toggle swap.
#[derive(Template)]
#[template(path = "staff/parts/staff_rows.html")]
pub struct StaffRowsTemplate {
    /// The rows (after filtering).
    pub rows: Vec<StaffRow>,
    /// Whether inactive accounts are shown.
    pub show_all: bool,
    /// The toggle link's href (flips `all`).
    pub all_href: String,
    /// The pager (DV-14).
    pub pager: crate::pagination::Pager,
    /// The text catalogue (pager words).
    pub text: crate::staff_text::StaffText,
}

/// One role option on the account form's role picker
/// (W2): the Custom entry (empty key) or one catalogue
/// role, with its bundle for the form's client-side
/// checkbox sync.
#[derive(Debug, Clone)]
pub struct RoleRow {
    /// The role key the option submits ("" = Custom).
    pub key: &'static str,
    /// The display label.
    pub label: String,
    /// The bundle's permission keys, comma-joined (""
    /// for Custom: the checkboxes rule).
    pub perms: String,
    /// Whether this option is the account's current
    /// selection.
    pub selected: bool,
}

/// One active staff session on the sessions page (W2).
#[derive(Debug, Clone)]
pub struct SessionRow {
    /// The session record's ID (the revoke form's value).
    pub session_id: String,
    /// The signed-in staff member's display name.
    pub staff_label: String,
    /// The signed-in staff member's email.
    pub email: String,
    /// When the session expires, as JST wall-clock text.
    pub expires_text: String,
    /// Whether this row is the viewer's own session.
    pub is_current: bool,
}

/// The admin session view (/admin/staff/sessions) (W2):
/// every unexpired staff session, with revocation.
#[derive(Template)]
#[template(path = "staff/pages/staff_sessions.html")]
pub struct StaffSessionsTemplate {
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
    /// A notice from a revocation redirect, when any.
    pub message: Option<String>,
    /// The active staff sessions, soonest expiry first.
    pub rows: Vec<SessionRow>,
}

/// One additional-branch checkbox on the account form
/// (DV-4): an active branch other than the home branch.
#[derive(Debug, Clone)]
pub struct ExtraBranchRow {
    /// Branch ID (the field is `extra_branch_<id>`).
    pub id: i64,
    /// Branch name.
    pub name: String,
    /// Whether the account has it assigned.
    pub checked: bool,
}

/// The account form's "Additional branches" fieldset (DV-4).
#[derive(Debug, Clone)]
pub struct ExtraBranches {
    /// Fieldset label.
    pub label: String,
    /// What the assignments mean.
    pub hint: String,
    /// One row per other active branch.
    pub rows: Vec<ExtraBranchRow>,
}

/// One permission checkbox on the account form: the
/// catalogue row plus its granted state for the account
/// being edited.
#[derive(Debug, Clone)]
pub struct PermissionRow {
    /// The permission key (the checkbox value).
    pub key: &'static str,
    /// The display label.
    pub label: &'static str,
    /// Whether the account currently holds it.
    pub checked: bool,
    /// A preset-only key (UQ5-9): shown read-only, never a tick.
    pub locked: bool,
}

/// The staff account list (/admin/staff).
#[derive(Template)]
#[template(path = "staff/pages/staff_list.html")]
pub struct StaffListTemplate {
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
    /// All accounts, oldest first.
    pub rows: Vec<StaffRow>,
    /// The name/email search echo.
    pub search_value: String,
    /// Whether inactive accounts are shown.
    pub show_all: bool,
    /// The toggle link's href (flips `all`).
    pub all_href: String,
    /// The pager (DV-14).
    pub pager: crate::pagination::Pager,
}

/// The register/edit form. One struct for both, like the
/// other admin forms: values come from the record, the
/// rejected submission, or blank.
#[derive(Template)]
#[template(path = "staff/pages/staff_edit.html")]
pub struct StaffEditTemplate {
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
    /// Whether the account on record is active: the question on
    /// unticking compares with this, not with a refused form.
    pub was_active: bool,
    /// Whether the active checkbox renders (edit only).
    pub show_active: bool,
    /// A refusal message (lockout guards), when any.
    pub message: Option<String>,
    /// Per-field validation errors.
    pub errors: Vec<FieldError>,
    /// The permission checkboxes with granted states.
    pub permission_rows: Vec<PermissionRow>,
    /// The role picker's options with the current
    /// selection (W2).
    pub role_rows: Vec<RoleRow>,
    /// The account's home branch (W1): the branch a
    /// fresh sign-in starts in.
    pub home_branch_id: i64,
    /// The active branches the home-branch select
    /// offers (W1).
    pub home_branches: Vec<crate::models::branch::BranchOption>,
    /// The one-time form ticket the edit form carries
    /// (empty on the register form).
    pub form_ticket: String,
    /// The additional-branches fieldset (DV-4).
    pub extra_branches: ExtraBranches,
    /// The account's stored language (PD-33): 'en' / 'ja',
    /// empty for no stored preference (English).
    pub lang_value: String,
    /// The language field's label.
    pub lang_label: &'static str,
    /// The language field's help line.
    pub lang_help: &'static str,
    /// The deactivate confirmation (UX-X2): title,
    /// consequence and action label.
    pub deactivate_confirm: (&'static str, &'static str, &'static str),
}

/// The staff register/edit form as a fragment (the
/// postback build): the edit save answers this region;
/// the register page keeps the full-page answer.
#[derive(Template)]
#[template(path = "staff/parts/staff_form.html")]
pub struct StaffFormTemplate {
    /// The staff text catalogue (the saved toast, UX-X3).
    pub text: crate::staff_text::StaffText,
    /// Form POST target.
    pub action: String,
    /// Whether to show the "saved" notice.
    pub saved: bool,
    /// Display name field value.
    pub display_name: String,
    /// Email field value.
    pub email: String,
    /// Active checkbox state.
    pub is_active: bool,
    /// Whether the account on record is active: the question on
    /// unticking compares with this, not with a refused form.
    pub was_active: bool,
    /// Whether the active checkbox renders (edit only).
    pub show_active: bool,
    /// A refusal message, when any.
    pub message: Option<String>,
    /// Per-field validation errors.
    pub errors: Vec<FieldError>,
    /// The permission checkboxes with granted states.
    pub permission_rows: Vec<PermissionRow>,
    /// The role picker's options.
    pub role_rows: Vec<RoleRow>,
    /// The account's home branch.
    pub home_branch_id: i64,
    /// The active branches the home-branch select offers.
    pub home_branches: Vec<crate::models::branch::BranchOption>,
    /// The one-time form ticket.
    pub form_ticket: String,
    /// The additional-branches fieldset (DV-4).
    pub extra_branches: ExtraBranches,
    /// The account's stored language (PD-33): 'en' / 'ja',
    /// empty for no stored preference (English).
    pub lang_value: String,
    /// The language field's label.
    pub lang_label: &'static str,
    /// The language field's help line.
    pub lang_help: &'static str,
    /// The deactivate confirmation (UX-X2): title,
    /// consequence and action label.
    pub deactivate_confirm: (&'static str, &'static str, &'static str),
}

impl StaffFormTemplate {
    /// Builds the fragment from a built edit page.
    pub fn from_edit(page: &StaffEditTemplate) -> Self {
        Self {
            text: page.text.clone(),
            action: page.action.clone(),
            saved: page.saved,
            display_name: page.display_name.clone(),
            email: page.email.clone(),
            is_active: page.is_active,
            was_active: page.was_active,
            show_active: page.show_active,
            message: page.message.clone(),
            errors: page.errors.clone(),
            permission_rows: page.permission_rows.clone(),
            role_rows: page.role_rows.clone(),
            home_branch_id: page.home_branch_id,
            home_branches: page.home_branches.clone(),
            form_ticket: page.form_ticket.clone(),
            extra_branches: page.extra_branches.clone(),
            lang_value: page.lang_value.clone(),
            lang_label: page.lang_label,
            lang_help: page.lang_help,
            deactivate_confirm: page.deactivate_confirm,
        }
    }
}

/// The sessions list region as a fragment (the
/// postback build): a revocation answers this region.
#[derive(Template)]
#[template(path = "staff/parts/staff_sessions_list.html")]
pub struct StaffSessionsListTemplate {
    /// The staff text catalogue (UX-X7 empty states).
    pub text: crate::staff_text::StaffText,
    /// A notice from a revocation, when any.
    pub message: Option<String>,
    /// The active staff sessions.
    pub rows: Vec<SessionRow>,
}

impl StaffSessionsListTemplate {
    /// Builds the fragment from a built sessions page.
    pub fn from_page(page: &StaffSessionsTemplate) -> Self {
        Self {
            text: page.text.clone(),
            message: page.message.clone(),
            rows: page.rows.clone(),
        }
    }
}
