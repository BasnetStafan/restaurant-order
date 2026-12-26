//! Template structs for the customer landing page (homepage).

use askama::Template;

use crate::views::customer::NoticeBand;

/// One dish card on the homepage (signature or popular):
/// language-resolved by the controller so the template
/// only renders.
pub struct DishCard {
    /// Display name in the active language.
    pub name: String,
    /// The other language's name (small caps line); may be empty.
    pub sub_name: String,
    /// Card description in the active language; may be empty.
    pub description: String,
    /// Formatted price, e.g. "¥1,300".
    pub price_label: String,
    /// Medium dish photo URL, when the item has a photo.
    pub image: Option<String>,
}

/// The customer landing page: the public homepage — hero,
/// signature and popular dishes, the shop story, and the
/// shop profile with the published content-page links.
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
    /// Published notices for the band under the header.
    pub notices: Vec<NoticeBand>,
    /// Recommended items as signature cards.
    pub signatures: Vec<DishCard>,
    /// Popular items as compact cards.
    pub popular: Vec<DishCard>,
    /// Story section photo URL (falls back to the hero).
    pub story_image: Option<String>,
    /// The shop's homepage copy in the guest's language
    /// (phase 4): empty fields hide their block.
    pub landing: HomeLanding,
}

/// The homepage copy as the page shows it.
pub struct HomeLanding {
    /// Line above the hero title; empty hides it.
    pub tagline: String,
    /// The hero title (the neutral default when unset).
    pub hero_title: String,
    /// The story heading (the catalogue default when unset).
    pub story_title: String,
    /// The story text; empty hides the story block.
    pub story_body: String,
    /// The moving band text; empty hides the band.
    pub marquee: String,
}
