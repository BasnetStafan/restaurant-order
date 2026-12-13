//! UX-M2: the setup checklist page and its Home card.

use askama::Template;

/// One checklist row as shown.
#[derive(Debug, Clone)]
pub struct SetupStepView {
    /// The step key (the mark form posts it).
    pub key: &'static str,
    /// The step's label.
    pub label: &'static str,
    /// The page that fixes it.
    pub href: &'static str,
    /// "done", "na" or "open": the row's state class.
    pub state: &'static str,
    /// The state chip's words.
    pub state_text: &'static str,
    /// The viewer holds the permission that fixes it.
    pub can_fix: bool,
}

/// The checklist as a card: rows plus "n of 7 done".
#[derive(Debug, Clone)]
pub struct SetupCardView {
    /// The rows, in step order.
    pub steps: Vec<SetupStepView>,
    /// "5 of 7 done".
    pub progress_text: String,
    /// Settled steps out of all, for the progress bar.
    pub settled: usize,
    /// All steps.
    pub total: usize,
}

/// The checklist page (/admin/setup).
#[derive(Template)]
#[template(path = "staff/pages/setup.html")]
pub struct SetupTemplate {
    /// Fingerprint query value for first-party CSS/JS URLs.
    pub asset_version: String,
    /// The resolved staff strings.
    pub text: crate::staff_text::StaffText,
    /// Signed-in staff display name.
    pub staff_name: String,
    /// Whether the counter-entry link shows.
    pub can_counter_entry: bool,
    /// Whether the settings links show.
    pub can_settings: bool,
    /// Visible navigation sections.
    pub nav_access: super::NavAccess,
    /// Active navigation key.
    pub nav: &'static str,
    /// The branch the session works in.
    pub branch_id: i64,
    /// The branch switcher's options.
    pub branches: Vec<crate::models::branch::BranchOption>,
    /// The checklist.
    pub card: SetupCardView,
    /// Every step settled.
    pub all_settled: bool,
}

/// The checklist rows alone, for the mark/undo htmx answer.
#[derive(Template)]
#[template(path = "staff/parts/setup_list.html")]
pub struct SetupListTemplate {
    /// The resolved staff strings.
    pub text: crate::staff_text::StaffText,
    /// The checklist.
    pub card: SetupCardView,
    /// Every step settled.
    pub all_settled: bool,
}
