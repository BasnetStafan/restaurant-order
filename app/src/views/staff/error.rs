//! The staff surface's styled error page (U12): a
//! standalone template — an error can occur before (or
//! without) a signed-in layout context.

use askama::Template;

/// A styled staff error page (404 / 500).
#[derive(Template)]
#[template(path = "staff/pages/error.html")]
pub struct StaffErrorTemplate {
    /// The resolved staff strings (UX-X1).
    pub text: crate::staff_text::StaffText,
    /// Fingerprint query value for first-party CSS/JS URLs.
    pub asset_version: String,
    /// Page heading ("Page not found" / "Something went wrong").
    pub heading: String,
    /// The explanation line.
    pub message: String,
}

/// The in-shell permission refusal (HTMX build, P1):
/// rendered INSIDE the staff layout, naming the
/// permission and the accounts that hold it, so a
/// refused operator knows exactly who to ask.
#[derive(Template)]
#[template(path = "staff/pages/forbidden_shell.html")]
pub struct ForbiddenShellTemplate {
    /// Fingerprint query value for first-party CSS/JS URLs.
    pub asset_version: String,
    /// The resolved staff strings (W3).
    pub text: crate::staff_text::StaffText,
    /// The signed-in staff member's display name (layout).
    pub staff_name: String,
    /// Whether the sidebar shows the Counter Entry link.
    pub can_counter_entry: bool,
    /// Whether the sidebar shows the Printers link.
    pub can_settings: bool,
    /// Which gated sections the layout shows this member.
    pub nav_access: super::NavAccess,
    /// Sidebar section key (empty: nothing highlighted).
    pub nav: &'static str,
    /// The working branch (W1).
    pub branch_id: i64,
    /// The active branches (W1).
    pub branches: Vec<crate::models::branch::BranchOption>,
    /// Page heading.
    pub heading: String,
    /// The explanation line.
    pub message: String,
    /// The permission's operator-facing label.
    pub permission_label: String,
    /// (display name, email) of active holders.
    pub holders: Vec<(String, String)>,
}

/// The in-shell page for a screen the branch has switched
/// off (first-release scope, RS-04): rendered inside the
/// staff layout with a heading, an explanation and the
/// ways on.
#[derive(Template)]
#[template(path = "staff/pages/switched_off.html")]
pub struct SwitchedOffTemplate {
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
    /// Sidebar section key.
    pub nav: &'static str,
    /// The working branch (W1).
    pub branch_id: i64,
    /// The active branches (W1).
    pub branches: Vec<crate::models::branch::BranchOption>,
    /// Page heading.
    pub heading: String,
    /// The explanation line.
    pub message: String,
    /// (href, label) exits, the first one primary.
    pub exits: Vec<(String, String)>,
}
