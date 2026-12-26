//! Content-management data: the shop profile shown to
//! customers, the menu notices, and the free-standing
//! information pages. The restaurant form of the EC store's
//! shop settings, notices and content pages — plain-text
//! bodies throughout, always escaped on render.

use chrono::{DateTime, Utc};
use sqlx::FromRow;

/// The single shop-profile record (the table holds exactly
/// one row, id 1). Edited from the staff Content section;
/// shown in the customer footer.
#[derive(Debug, Clone, FromRow)]
pub struct ShopProfile {
    /// Display name of the shop.
    pub shop_name: String,
    /// Contact phone number, as displayed.
    pub phone: String,
    /// Street address, as displayed.
    pub address: String,
    /// Opening-hours text, as displayed.
    pub opening_hours: String,
    /// Invoice registration number (T + 13 digits) of a
    /// qualified-invoice issuer; empty when the shop is
    /// not registered (RP-14). Printed on receipts.
    pub invoice_registration_number: String,
    /// The qualified-invoice issuer's registered name; empty
    /// prints nothing (first-release scope, RS-10).
    pub invoice_issuer_name: String,
    /// Whether this branch takes takeout orders (RS-01): off
    /// shows the not-available page to guests and gates the
    /// staff takeout screens. Off by default.
    pub takeout_enabled: bool,
    /// Last update time, maintained by the shared trigger.
    pub updated_at: DateTime<Utc>,
}

/// One customer notice: rendered in the band at the top of
/// both customer menus while published.
#[derive(Debug, Clone, FromRow)]
pub struct Notice {
    /// Surrogate notice ID.
    pub id: i64,
    /// Title as registered (Japanese); may be empty.
    pub title: String,
    /// Body as registered (Japanese).
    pub body: String,
    /// Optional English title.
    pub title_en: Option<String>,
    /// Optional English body.
    pub body_en: Option<String>,
    /// Whether the notice is on the customer menus.
    pub is_published: bool,
    /// Sort key within the band.
    pub display_order: i32,
    /// Row creation time.
    pub created_at: DateTime<Utc>,
    /// Last update time, maintained by the shared trigger.
    pub updated_at: DateTime<Utc>,
}

/// One free-standing information page, served to customers
/// at /info/{slug} while published.
#[derive(Debug, Clone, FromRow)]
pub struct ContentPage {
    /// Surrogate page ID.
    pub id: i64,
    /// URL slug (unique, immutable once created is not
    /// enforced — links use the current slug).
    pub slug: String,
    /// Title as registered (Japanese).
    pub title: String,
    /// Optional English title.
    pub title_en: Option<String>,
    /// Body as registered (Japanese), plain text.
    pub body: String,
    /// Optional English body, plain text.
    pub body_en: Option<String>,
    /// Whether the page is served and linked.
    pub is_published: bool,
    /// Row creation time.
    pub created_at: DateTime<Utc>,
    /// Last update time, maintained by the shared trigger.
    pub updated_at: DateTime<Utc>,
}

/// One branch's homepage copy (phase 4, B8): the shop's own
/// words on the guest homepage, Japanese with English twins.
/// Empty strings are "not set".
#[derive(Debug, Clone, Default, FromRow)]
pub struct LandingCopy {
    /// Short line above the hero title (JA).
    pub landing_tagline: String,
    /// Short line above the hero title (EN).
    pub landing_tagline_en: String,
    /// The hero title (JA).
    pub landing_hero_title: String,
    /// The hero title (EN).
    pub landing_hero_title_en: String,
    /// The story heading (JA).
    pub landing_story_title: String,
    /// The story heading (EN).
    pub landing_story_title_en: String,
    /// The story text (JA).
    pub landing_story_body: String,
    /// The story text (EN).
    pub landing_story_body_en: String,
    /// The scrolling band's text (JA).
    pub landing_marquee: String,
    /// The scrolling band's text (EN).
    pub landing_marquee_en: String,
    /// The menu item whose photo illustrates the story.
    pub landing_story_item_id: Option<i64>,
    /// The hero photo picked from the branch's uploaded item
    /// photos (a served upload path); empty picks automatically.
    pub landing_hero_image: String,
}

/// The visit section's map (WORKBOOK_MENU_HOMEPAGE): an
/// uploaded image and an optional maps link, both empty when
/// unset.
#[derive(Debug, Clone, Default, sqlx::FromRow)]
pub struct ShopMap {
    /// Served upload path of the map image, or empty.
    pub map_image_path: String,
    /// The maps link (http/https), or empty.
    pub map_link_url: String,
}

impl LandingCopy {
    /// Picks one field in the guest's language: the English
    /// twin when English is wanted and it is not blank, else
    /// the Japanese value.
    pub fn pick<'a>(ja: &'a str, en_value: &'a str, en: bool) -> &'a str {
        if en && !en_value.trim().is_empty() {
            en_value.trim()
        } else {
            ja.trim()
        }
    }
}

/// One food-and-drink section of a branch's homepage
/// (WORKBOOK_MENU_HOMEPAGE, D9): a category the admin picked,
/// its story in both languages and its place in the order.
/// Listed on Homepage settings with the category's names.
#[derive(Debug, Clone, FromRow)]
pub struct HomepageSectionRow {
    /// Surrogate section ID.
    pub id: i64,
    /// The category the section shows.
    pub category_id: i64,
    /// The category's name (JA).
    pub category_name: String,
    /// The category's English name; may be absent.
    pub category_name_en: Option<String>,
    /// Sort key among the branch's sections.
    pub display_order: i32,
    /// The story (JA); empty when not written.
    pub story: String,
    /// The story (EN); empty when not written.
    pub story_en: String,
}

impl HomepageSectionRow {
    /// The category's English name, or None when it has none
    /// (blank counts as none).
    pub fn english_name(&self) -> Option<&str> {
        self.category_name_en
            .as_deref()
            .map(str::trim)
            .filter(|name| !name.is_empty())
    }
}
