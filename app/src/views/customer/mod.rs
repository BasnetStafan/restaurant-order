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
    /// Whether the default branch takes takeout orders
    /// (first-release scope, RS-03): off hides every takeout
    /// link on the plain customer pages.
    pub takeout_on: bool,
}

/// One entry of the notice band at the top of the menus:
/// a published DB notice (Phase B), language-resolved.
pub struct NoticeBand {
    /// Notice title (may be empty).
    pub title: String,
    /// Notice body.
    pub body: String,
}

/// The frozen-bill banner (UX-G1), one shared part on the
/// menu, item and cart pages: who froze the bill decides the
/// words (UQ-1 (a)), so the guest never reads something
/// untrue.
#[derive(Debug, Clone)]
pub struct FrozenBanner {
    /// The title line.
    pub title: &'static str,
    /// The guidance line.
    pub guidance: &'static str,
    /// The link to the bill page (C-09).
    pub bill_label: &'static str,
}

impl FrozenBanner {
    /// The banner for a table session's state, or None while
    /// the session is open. `bill_started_by` is set when
    /// staff started the bill (DV-13); `voided` when staff
    /// cancelled it afterwards (CF-D7).
    pub fn for_session(
        status: &str,
        voided: bool,
        bill_started_by: Option<i64>,
        t: &crate::customer_text::UiText,
    ) -> Option<Self> {
        let (title, guidance) = match status {
            _ if voided => (t.bill_voided_title, t.bill_voided_guidance),
            "open" => return None,
            "bill_requested" if bill_started_by.is_some() => {
                (t.frozen_title_staff, t.frozen_guidance)
            }
            "bill_requested" => (t.frozen_title_guest, t.frozen_guidance),
            _ => (t.frozen_title_closed, t.frozen_closed_guidance),
        };
        Some(Self {
            title,
            guidance,
            bill_label: t.view_bill,
        })
    }
}
