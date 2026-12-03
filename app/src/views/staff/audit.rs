//! Template structs for the audit log page (/admin/audit,
//! F-8): the dashboard's latest-10 grown into a full,
//! filterable, paginated record.

use askama::Template;

use crate::views::staff::dashboard::AuditRow;

/// The audit log page.
#[derive(Template)]
#[template(path = "staff/pages/audit.html")]
pub struct AuditLogTemplate {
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
    /// The filter text to echo into the filter input;
    /// empty when not filtering.
    pub filter_value: String,
    /// The page's audit entries, newest first.
    pub rows: Vec<AuditRow>,
    /// The list pager (the shared admin pager).
    pub pager: crate::pagination::Pager,
    /// The person filter's options (HTMX build).
    pub staff_options: Vec<super::items::SelectOption>,
    /// The action-family filter's options.
    pub family_options: Vec<super::items::SelectOption>,
    /// The date filter echo (`YYYY-MM-DD` or empty).
    pub date_value: String,
}

/// The audit list's rows region (HTMX build): the
/// fragment the filters swap.
#[derive(Template)]
#[template(path = "staff/parts/audit_rows.html")]
pub struct AuditRowsTemplate {
    /// The page's audit entries, newest first.
    pub rows: Vec<AuditRow>,
    /// The list pager.
    pub pager: crate::pagination::Pager,
}
