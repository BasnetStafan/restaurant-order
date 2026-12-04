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
    /// Whether English is the active language.
    pub en: bool,
    /// Resolved UI strings.
    pub t: crate::customer_text::UiText,
    /// Footer/profile data (shop profile + page links).
    pub chrome: crate::views::customer::CustomerChrome,
    /// Hero photo URL (a highlighted item's dish photo);
    /// None keeps the designed medallion visual.
    pub hero_image: Option<String>,
}
