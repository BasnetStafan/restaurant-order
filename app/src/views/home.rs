//! Template struct for the customer landing page.

use askama::Template;

/// The customer landing page: the shop profile and the
/// published content-page links (Phase B) under the
/// takeout call to action.
#[derive(Template)]
#[template(path = "customer/pages/home.html")]
pub struct HomeTemplate {
    /// Fingerprint query value for first-party CSS/JS URLs.
    pub asset_version: String,
    /// Footer/profile data (shop profile + page links).
    pub chrome: crate::views::customer::CustomerChrome,
}
