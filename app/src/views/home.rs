//! Template struct for the customer landing page.

use askama::Template;

/// The customer landing page (placeholder until Session 2 ordering).
#[derive(Template)]
#[template(path = "customer/pages/home.html")]
pub struct HomeTemplate {
    /// Fingerprint query value for first-party CSS/JS URLs.
    pub asset_version: String,
}
