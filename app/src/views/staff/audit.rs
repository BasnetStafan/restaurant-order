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
    /// The CSV export href carrying the active filters.
    pub export_href: String,
}

/// Serializes audit entries as CSV with the export
/// convention (csv crate, UTF-8 with BOM — the menu
/// export's shape): one row per entry, JST timestamps,
/// "-" for an unknown actor.
pub fn audit_csv(entries: &[crate::models::audit::AuditEntry]) -> String {
    let mut writer = csv::Writer::from_writer(Vec::new());
    let _ = writer.write_record([
        "timestamp_jst",
        "staff",
        "action",
        "target_type",
        "target_id",
        "detail",
    ]);
    for entry in entries {
        let cells = [
            super::jst_text(entry.created_at),
            entry.staff_name.clone().unwrap_or_else(|| "-".to_string()),
            entry.action.clone(),
            entry.target_type.clone().unwrap_or_default(),
            entry.target_id.map(|id| id.to_string()).unwrap_or_default(),
            entry.detail.clone().unwrap_or_default(),
        ];
        // App review M5: the detail can carry a typed login
        // email; no cell may start a spreadsheet formula.
        let _ = writer.write_record(
            cells
                .iter()
                .map(|cell| crate::csv_cell::safe_cell(cell).into_owned()),
        );
    }
    let bytes = writer.into_inner().unwrap_or_default();
    let mut out = String::from("\u{feff}");
    out.push_str(&String::from_utf8_lossy(&bytes));
    out
}

/// The audit list's rows region (HTMX build): the
/// fragment the filters swap.
#[derive(Template)]
#[template(path = "staff/parts/audit_rows.html")]
pub struct AuditRowsTemplate {
    /// The staff text catalogue (UX-X7 empty states).
    pub text: crate::staff_text::StaffText,
    /// The page's audit entries, newest first.
    pub rows: Vec<AuditRow>,
    /// The list pager.
    pub pager: crate::pagination::Pager,
}
