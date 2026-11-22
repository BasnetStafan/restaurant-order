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
