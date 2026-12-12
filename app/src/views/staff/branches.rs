//! Template structs for the branch pages (W1).

use askama::Template;

use crate::validation::FieldError;

/// One row of the branch list.
pub struct BranchRow {
    /// Branch ID (edit link target).
    pub id: i64,
    /// Japanese name.
    pub name: String,
    /// English name, or "-" when unset.
    pub name_en: String,
    /// Display order in lists.
    pub display_order: i32,
    /// Whether this is the signed-in staff member's
    /// current working branch.
    pub is_current: bool,
    /// "Active" or "Inactive".
    pub status_label: String,
    /// Badge modifier (the EC state classes).
    pub state_class: &'static str,
    /// Last update, as JST wall-clock text.
    pub updated_text: String,
    /// Whether the branch is active (HTMX build: the
    /// list hides inactive branches by default).
    pub is_active: bool,
}

/// The branch list (/admin/branches).
#[derive(Template)]
#[template(path = "staff/pages/branches.html")]
pub struct BranchListTemplate {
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
    /// A notice carried by a redirect, when any.
    pub notice: Option<String>,
    /// Whether to show the "saved" notice.
    pub saved: bool,
    /// All branches, in display order.
    pub rows: Vec<BranchRow>,
    /// Whether inactive branches are shown (HTMX build).
    pub show_all: bool,
    /// Href toggling the inactive-branches view.
    pub all_href: String,
}

/// The branch form's takeout code field (DV-5): its value,
/// catalogue text and, on edit, the branch's takeout link.
#[derive(Debug, Clone)]
pub struct BranchCodeField {
    /// Field value.
    pub value: String,
    /// Field label.
    pub label: String,
    /// Field hint.
    pub hint: String,
    /// Label before the link.
    pub link_label: String,
    /// The stored code's takeout link (edit only; empty on create).
    pub link: String,
}

/// The branch create/edit form. One struct for both.
#[derive(Template)]
#[template(path = "staff/pages/branch_edit.html")]
pub struct BranchEditTemplate {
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
    /// Page heading: "New Branch" or "Edit Branch".
    pub heading: String,
    /// Form POST target.
    pub action: String,
    /// Whether to show the "saved" notice.
    pub saved: bool,
    /// Japanese name field value.
    pub name: String,
    /// English name field value.
    pub name_en: String,
    /// Address field value.
    pub address: String,
    /// Phone field value.
    pub phone: String,
    /// Display order field value.
    pub display_order: String,
    /// The takeout code field (DV-5).
    pub code_field: BranchCodeField,
    /// Active state (edit page only).
    pub is_active: bool,
    /// Whether the activate/deactivate form renders
    /// (edit only).
    pub show_active_toggle: bool,
    /// The toggle form's POST target (edit only).
    pub active_action: String,
    /// A refusal message, when any.
    pub message: Option<String>,
    /// Per-field validation errors.
    pub errors: Vec<FieldError>,
}

/// The branch edit form as a fragment (the postback
/// build): the edit save and the active toggle answer
/// this region.
#[derive(Template)]
#[template(path = "staff/parts/branch_form.html")]
pub struct BranchFormTemplate {
    /// The resolved staff strings (UX-X1).
    pub text: crate::staff_text::StaffText,
    /// Form POST target.
    pub action: String,
    /// Whether to show the "saved" notice.
    pub saved: bool,
    /// Japanese name field value.
    pub name: String,
    /// English name field value.
    pub name_en: String,
    /// Address field value.
    pub address: String,
    /// Phone field value.
    pub phone: String,
    /// Display order field value.
    pub display_order: String,
    /// The takeout code field (DV-5).
    pub code_field: BranchCodeField,
    /// Active state (edit page only).
    pub is_active: bool,
    /// Whether the activate/deactivate form renders.
    pub show_active_toggle: bool,
    /// The toggle form's POST target (edit only).
    pub active_action: String,
    /// A refusal message, when any.
    pub message: Option<String>,
    /// Per-field validation errors.
    pub errors: Vec<FieldError>,
}

impl BranchFormTemplate {
    /// Builds the fragment from a built edit page.
    pub fn from_edit(page: &BranchEditTemplate) -> Self {
        Self {
            text: crate::staff_text::current(),
            action: page.action.clone(),
            saved: page.saved,
            name: page.name.clone(),
            name_en: page.name_en.clone(),
            address: page.address.clone(),
            phone: page.phone.clone(),
            display_order: page.display_order.clone(),
            code_field: page.code_field.clone(),
            is_active: page.is_active,
            show_active_toggle: page.show_active_toggle,
            active_action: page.active_action.clone(),
            message: page.message.clone(),
            errors: page.errors.clone(),
        }
    }
}

/// The shell branch switcher as an out-of-band fragment
/// (the postback build): a branch rename or toggle
/// refreshes the switcher alongside the form region.
#[derive(Template)]
#[template(path = "staff/parts/branch_switcher_oob.html")]
pub struct BranchSwitcherTemplate {
    /// The resolved staff strings (the switcher label).
    pub text: crate::staff_text::StaffText,
    /// The working branch: the switcher's current value.
    pub branch_id: i64,
    /// The active branches the switcher offers.
    pub branches: Vec<crate::models::branch::BranchOption>,
}

impl BranchSwitcherTemplate {
    /// Builds the fragment from a built edit page.
    pub fn from_edit(page: &BranchEditTemplate) -> Self {
        Self {
            text: page.text.clone(),
            branch_id: page.branch_id,
            branches: page.branches.clone(),
        }
    }
}
