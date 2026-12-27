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

/// One category card in the homepage's menu at a glance,
/// language-resolved by the controller.
pub struct GlanceCard {
    /// The category's id (the dish list's element id).
    pub id: i64,
    /// Category name in the active language.
    pub name: String,
    /// "13 dishes" / "13品".
    pub count_label: String,
    /// "from ¥350" / "¥350〜".
    pub from_label: String,
    /// Thumbnail URL of the lead photo, when any.
    pub image: Option<String>,
    /// The category's visible dishes, shown when the dish
    /// count is opened.
    pub dishes: Vec<HomeDishView>,
}

/// One dish in a homepage dish list, language-resolved.
pub struct HomeDishView {
    /// Display name in the active language.
    pub name: String,
    /// The other language's name; may be empty.
    pub sub_name: String,
    /// Card text in the active language; may be empty.
    pub description: String,
    /// Formatted price, e.g. "¥550".
    pub price_label: String,
    /// Thumbnail URL, when the dish has a photo.
    pub image: Option<String>,
    /// Badge label ("Popular" / "Recommended"), when set.
    pub badge: Option<&'static str>,
}

/// One food and drink section: a category the shop picked,
/// its story and a row of its dishes.
pub struct SectionCard {
    /// The category's id (anchor and the full list's id).
    pub id: i64,
    /// Category name in the active language.
    pub name: String,
    /// The story in the active language; may be empty.
    pub story: String,
    /// Every visible dish, badges first.
    pub dishes: Vec<HomeDishView>,
    /// "13 dishes" / "13品".
    pub count_label: String,
}

/// The visit section's map, when one is set and its file is
/// on disk.
pub struct VisitMap {
    /// Medium map image URL.
    pub image: String,
    /// The maps link, when set.
    pub link: Option<String>,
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
    /// Search and sharing tags for the page head.
    pub seo: crate::seo::HomeSeo,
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
    /// The menu at a glance: one card per visible category.
    pub glance: Vec<GlanceCard>,
    /// The food and drink sections, in the shop's order.
    pub sections: Vec<SectionCard>,
    /// The visit section's map image, when set.
    pub map: Option<VisitMap>,
    /// The maps link when set (shown even without an image).
    pub map_link: Option<String>,
    /// Where the hero's menu button points: the menu at a
    /// glance, else the signatures; None hides the button.
    pub menu_anchor: Option<&'static str>,
}

impl HomeTemplate {
    /// Whether the visit section has anything to show.
    pub fn has_visit(&self) -> bool {
        !self.chrome.address.is_empty()
            || !self.chrome.phone.is_empty()
            || !self.chrome.opening_hours.is_empty()
            || self.map.is_some()
            || self.map_link.is_some()
    }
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
