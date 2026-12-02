//! Template structs for the staff dashboard (the admin
//! home): the AirREGI-style tile menu, plus the shared
//! recent-activity row.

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

/// One tile on the admin home menu: a working link into
/// a section the signed-in staff member may open (the
/// controller only builds tiles whose section gate the
/// member passes, mirroring the sidebar's visibility
/// and each page's own gate).
pub struct HomeTile {
    /// The section the tile opens.
    pub href: &'static str,
    /// The tile's bold label.
    pub label: &'static str,
    /// The one-line description under the label.
    pub description: &'static str,
    /// The icon key the template matches to its inline
    /// SVG (first-party shapes only, no external assets).
    pub icon: &'static str,
    /// The visually primary tile (the tables order
    /// entry): larger, accent-filled.
    pub primary: bool,
}

/// The staff dashboard: the admin home menu.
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
    /// The home menu's tiles, in display order.
    pub tiles: Vec<HomeTile>,
    /// Today's date in JST, long English form.
    pub today_text: String,
}
