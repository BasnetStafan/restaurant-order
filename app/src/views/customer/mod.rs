//! Template structs for the customer surface.

pub mod billing;
pub mod dinein;
pub mod info;
pub mod takeout;

/// One published content-page link for the customer footer.
pub struct InfoLink {
    /// The page address, /info/{slug}.
    pub href: String,
    /// Link label (language-resolved, JA fallback).
    pub label: String,
}

/// The customer chrome data every page layout renders in
/// its footer: the DB shop profile (Phase B) plus the
/// published content-page links. Loaded per render by
/// controllers::customer::customer_chrome.
pub struct CustomerChrome {
    /// Shop display name (profile, else the config name).
    pub shop_name: String,
    /// Contact phone, as displayed (may be empty).
    pub phone: String,
    /// Street address, as displayed (may be empty).
    pub address: String,
    /// Opening-hours text, as displayed (may be empty).
    pub opening_hours: String,
    /// Published content pages, by slug.
    pub info_links: Vec<InfoLink>,
}

/// One entry of the notice band at the top of the menus:
/// a published DB notice (Phase B), language-resolved.
pub struct NoticeBand {
    /// Notice title (may be empty).
    pub title: String,
    /// Notice body.
    pub body: String,
}
