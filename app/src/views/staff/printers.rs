//! Template structs for the printer setup page
//! (/admin/printers): per-station channel/host/port/
//! MAC/format with the source of every effective
//! value, and the CloudPRNT connection block.

use askama::Template;

use crate::validation::FieldError;
use crate::views::staff::items::SelectOption;

/// One station's block on the setup page.
#[derive(Debug, Clone)]
pub struct StationSettingsView {
    /// "Kitchen printer" / "Counter printer".
    pub title: String,
    /// Field-name prefix ("kitchen" / "counter").
    pub prefix: String,
    /// Channel choices with the effective one selected.
    pub channel_options: Vec<SelectOption>,
    /// Where the effective channel came from.
    pub channel_source: String,
    /// Effective host.
    pub host: String,
    /// Where the effective host came from.
    pub host_source: String,
    /// Effective port, as text.
    pub port: String,
    /// Where the effective port came from.
    pub port_source: String,
    /// Effective MAC (canonical form when set).
    pub mac: String,
    /// Where the effective MAC came from.
    pub mac_source: String,
    /// Format choices with the effective one selected.
    pub format_options: Vec<SelectOption>,
    /// Where the effective format came from.
    pub format_source: String,
    /// The station's own CloudPRNT user name (blank when
    /// the station uses the shared login, S3-05).
    pub auth_username: String,
    /// The station's own-login state in words.
    pub auth_state: String,
    /// The station credential field's state text (whether
    /// one is set for this station; never the value).
    pub auth_credential_state: String,
}

/// The printer setup page.
#[derive(Template)]
#[template(path = "staff/pages/printers.html")]
pub struct PrintersTemplate {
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
    /// Whether the page was just saved.
    pub saved: bool,
    /// Validation errors from a refused save.
    pub errors: Vec<FieldError>,
    /// Kitchen station block.
    pub kitchen: StationSettingsView,
    /// Counter station block.
    pub counter: StationSettingsView,
    /// Effective CloudPRNT user name (an identifier,
    /// shown; the credential never is).
    pub cloudprnt_username: String,
    /// Where the user name came from.
    pub username_source: String,
    /// The credential's state in words: whether one is
    /// set and from which layer. Never the value.
    pub credential_state: String,
    /// The exact CloudPRNT server URL to paste into
    /// each printer's own web page, derived from this
    /// request.
    pub cloudprnt_url: String,
    /// The one-time form ticket the setup form carries.
    pub form_ticket: String,
    /// The stale-save explanation, when the page was
    /// re-rendered from a refused stale save.
    pub stale_message: Option<String>,
}

/// The printer setup form region as a fragment (the
/// postback build): the settings save answers this
/// region.
#[derive(Template)]
#[template(path = "staff/parts/printers_form.html")]
pub struct PrintersFormTemplate {
    /// Whether the page was just saved.
    pub saved: bool,
    /// Validation errors from a refused save.
    pub errors: Vec<FieldError>,
    /// Kitchen station block.
    pub kitchen: StationSettingsView,
    /// Counter station block.
    pub counter: StationSettingsView,
    /// Effective CloudPRNT user name.
    pub cloudprnt_username: String,
    /// Where the user name came from.
    pub username_source: String,
    /// The credential's state in words.
    pub credential_state: String,
    /// The exact CloudPRNT server URL for the printers.
    pub cloudprnt_url: String,
    /// The one-time form ticket.
    pub form_ticket: String,
    /// The stale-save explanation, when any.
    pub stale_message: Option<String>,
    /// The resolved staff strings (the test print, UX-M3).
    pub text: crate::staff_text::StaffText,
}

/// One test print's inline result (UX-M3, S-40): the line
/// under a station's Test print button. While the job is
/// waiting it asks for its state again every 2 s.
#[derive(Template)]
#[template(path = "staff/parts/printer_test_state.html")]
pub struct PrinterTestStateTemplate {
    /// The test job's ID.
    pub job_id: i64,
    /// sending, waiting, printed or failed (the CSS state).
    pub state: &'static str,
    /// The line in the staff language.
    pub message: String,
    /// Whether the job is still waiting (the line polls).
    pub pending: bool,
}

impl PrintersFormTemplate {
    /// Builds the fragment from a built setup page.
    pub fn from_page(page: &PrintersTemplate) -> Self {
        Self {
            saved: page.saved,
            errors: page.errors.clone(),
            kitchen: page.kitchen.clone(),
            counter: page.counter.clone(),
            cloudprnt_username: page.cloudprnt_username.clone(),
            username_source: page.username_source.clone(),
            credential_state: page.credential_state.clone(),
            cloudprnt_url: page.cloudprnt_url.clone(),
            form_ticket: page.form_ticket.clone(),
            stale_message: page.stale_message.clone(),
            text: page.text.clone(),
        }
    }
}
