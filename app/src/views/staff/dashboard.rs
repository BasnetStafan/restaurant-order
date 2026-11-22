//! Template structs for the staff dashboard.

use askama::Template;

/// One recent-activity row on the dashboard.
impl AuditRow {
    /// Builds the row from a stored entry (shared by the
    /// dashboard's latest-10 and the audit log page, F-8).
    pub fn from_entry(entry: crate::models::audit::AuditEntry) -> Self {
        Self {
            time_text: crate::views::staff::jst_text(entry.created_at),
            staff_name: entry.staff_name.unwrap_or_else(|| "-".to_string()),
            action: entry.action,
            target_text: match (entry.target_type, entry.target_id) {
                (Some(kind), Some(id)) => format!("{kind} #{id}"),
                (Some(kind), None) => kind,
                _ => String::new(),
            },
            detail: entry.detail.unwrap_or_default(),
        }
    }
}

pub struct AuditRow {
    /// When it happened, as JST wall-clock text.
    pub time_text: String,
    /// Who did it (display name, or "-" when unknown).
    pub staff_name: String,
    /// The dotted action name.
    pub action: String,
    /// What it acted on, for example "menu_item #3".
    pub target_text: String,
    /// Optional human-readable context.
    pub detail: String,
}

/// The staff dashboard: master-data counts and recent
/// activity.
#[derive(Template)]
#[template(path = "staff/pages/dashboard.html")]
pub struct DashboardTemplate {
    /// Fingerprint query value for first-party CSS/JS URLs.
    pub asset_version: String,
    /// The signed-in staff member's display name (layout).
    pub staff_name: String,
    /// Whether the sidebar shows the Counter Entry link (the signed-in member holds the order_update permission).
    pub can_counter_entry: bool,
    /// Whether the sidebar shows the Printers link (the signed-in member holds the settings permission).
    pub can_settings: bool,
    /// Sidebar section key for the layout's active nav state.
    pub nav: &'static str,
    /// How many menu categories exist.
    pub category_count: i64,
    /// How many menu items exist.
    pub item_count: i64,
    /// How many dining tables exist.
    pub table_count: i64,
    /// Recent audit entries, newest first.
    pub audit_rows: Vec<AuditRow>,
    /// Today's date in JST, long English form.
    pub today_text: String,
}
