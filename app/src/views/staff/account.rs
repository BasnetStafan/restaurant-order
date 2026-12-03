//! The signed-in member's own account page (W2): the
//! self-service password change form.

use askama::Template;

use crate::validation::FieldError;

/// The change-password page (/admin/account/password):
/// reachable by every signed-in staff member from the
/// sidebar footer.
#[derive(Template)]
#[template(path = "staff/pages/password_change.html")]
pub struct PasswordChangeTemplate {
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
    /// Whether the change just saved (the PRG landing).
    pub saved: bool,
    /// A refusal message, when the save was refused.
    pub message: Option<String>,
    /// Per-field validation errors.
    pub errors: Vec<FieldError>,
}
