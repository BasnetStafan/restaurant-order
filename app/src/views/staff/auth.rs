//! Template struct for the staff login page.

use askama::Template;

/// The staff login page. It stands alone (no staff layout):
/// there is no signed-in identity to show yet.
#[derive(Template)]
#[template(path = "staff/pages/login.html")]
pub struct LoginTemplate {
    /// Fingerprint query value for first-party CSS/JS URLs.
    pub asset_version: String,
    /// The resolved staff strings (W3): the login page
    /// stands alone, so it carries the catalogue itself.
    pub text: crate::staff_text::StaffText,
    /// The failure notice to show, when the last attempt failed
    /// or was throttled. The wording comes from messages.rs via
    /// the controller; the query string only names the case.
    pub error: Option<String>,
    /// The email to prefill (the failed attempt's, U19).
    pub email: String,
}
