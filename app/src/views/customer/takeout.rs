//! Template structs for the takeout front. Every struct
//! carries the layout's fields: the session language and the
//! resolved UI strings (Japanese by default, English when
//! the phone's toggle says so - the one customer session is
//! shared with the dine-in front).

use askama::Template;

use super::{CustomerChrome, NoticeBand};
use crate::customer_text::UiText;
use crate::views::customer::dinein::{CartBarView, CartLineView, MenuGroup};

/// The takeout menu page.
#[derive(Template)]
#[template(path = "customer/pages/takeout_menu.html")]
pub struct TakeoutMenuTemplate {
    /// Fingerprint query value for first-party CSS/JS URLs.
    pub asset_version: String,
    /// Whether English is the active language.
    pub en: bool,
    /// Resolved UI strings.
    pub t: UiText,
    /// Cart line count for the header.
    pub cart_count: i64,
    /// Category groups with their items.
    pub groups: Vec<MenuGroup>,
    /// The notice band: published notices (Phase B); the
    /// config announcement appears only when none are
    /// published. Empty hides the band.
    pub notices: Vec<NoticeBand>,
    /// Footer data (shop profile + page links).
    pub chrome: CustomerChrome,
    /// This phone's previous order (the rail), when any.
    pub last_order: Option<LastOrderView>,
    /// The persistent bottom cart bar.
    pub bar: CartBarView,
    /// One-shot flash message (a detail-page add landed back
    /// here), rendered as a toast; None on a plain visit.
    pub flash: Option<String>,
    /// The branch a takeout code chose, named on the menu
    /// (DV-5); None on the default takeout page.
    pub branch_name: Option<String>,
    /// The chip row, legend and note (UX-G2).
    pub filters: crate::views::customer::dinein::MenuFiltersView,
}

/// The takeout item page.
#[derive(Template)]
#[template(path = "customer/pages/takeout_item.html")]
pub struct TakeoutItemTemplate {
    /// Fingerprint query value for first-party CSS/JS URLs.
    pub asset_version: String,
    /// Whether English is the active language.
    pub en: bool,
    /// Resolved UI strings.
    pub t: UiText,
    /// Cart line count for the header.
    pub cart_count: i64,
    /// Footer data (shop profile + page links).
    pub chrome: CustomerChrome,
    /// Item ID (form target).
    pub item_id: i64,
    /// Item name.
    pub name: String,
    /// Description ("" when none).
    pub description: String,
    /// Formatted unit price.
    pub price_text: String,
    /// The item's base price in yen, for the modal's
    /// live price.
    pub price_yen: i64,
    /// Sold-out flag: hides the order form.
    pub sold_out: bool,
    /// Outside the availability window (W5): hides the
    /// order form behind the not-available badge.
    pub unavailable: bool,
    /// Option groups with radio values.
    pub groups: Vec<crate::views::customer::dinein::OptionGroupView>,
    /// A refusal message from a failed add.
    pub error: Option<String>,
    /// Quantity input value (1, or the echo of a refused add).
    pub quantity_value: i32,
    /// Note input value (blank, or the echo of a refused add).
    pub note_value: String,
    /// Detail image: the medium derivative, or the
    /// no-image asset when unset.
    pub image_src: String,
    /// Highlight chip label (popular / recommended);
    /// empty when the item carries no highlight flag.
    pub highlight_label: String,
    /// Tax-class note beside the price.
    pub tax_note: String,
    /// The tax included in the price, formatted.
    pub tax_amount_text: String,
    /// Owning category ID (breadcrumb anchor target).
    pub category_id: i64,
    /// Owning category name (breadcrumb).
    pub category_name: String,
    /// The persistent bottom cart bar.
    pub bar: CartBarView,
    /// The tag list and note (UX-G2).
    pub tags: crate::views::customer::dinein::ItemTagsView,
}

/// The takeout cart + checkout page.
#[derive(Template)]
#[template(path = "customer/pages/takeout_cart.html")]
pub struct TakeoutCartTemplate {
    /// Fingerprint query value for first-party CSS/JS URLs.
    pub asset_version: String,
    /// Whether English is the active language.
    pub en: bool,
    /// Resolved UI strings.
    pub t: UiText,
    /// Cart line count for the header.
    pub cart_count: i64,
    /// Footer data (shop profile + page links).
    pub chrome: CustomerChrome,
    /// The cart lines.
    pub lines: Vec<CartLineView>,
    /// Formatted grand total.
    pub total_text: String,
    /// The total in yen, posted back as the one the guest saw.
    pub total_yen: i64,
    /// Per-tax-class rows: (rate label, subtotal, included
    /// tax) - the EC cart's 内消費税 summary.
    pub tax_rows: Vec<(String, String, String)>,
    /// Whether the cart has lines (checkout form shows).
    pub has_lines: bool,
    /// Name field echo after a refused checkout.
    pub name_value: String,
    /// Phone field echo after a refused checkout.
    pub phone_value: String,
    /// A checkout refusal message.
    pub error: Option<String>,
    /// What Order again just did, shown once.
    pub notice: Option<String>,
}

/// The takeout confirmation page.
#[derive(Template)]
#[template(path = "customer/pages/takeout_done.html")]
pub struct TakeoutDoneTemplate {
    /// Fingerprint query value for first-party CSS/JS URLs.
    pub asset_version: String,
    /// Whether English is the active language.
    pub en: bool,
    /// Resolved UI strings.
    pub t: UiText,
    /// Cart line count for the header (0 after placement).
    pub cart_count: i64,
    /// Footer data (shop profile + page links).
    pub chrome: CustomerChrome,
    /// The pickup number to show the counter.
    pub pickup_number: String,
    /// The order's own item lines ("name ×qty — total"),
    /// so the confirmation proves what was ordered.
    pub lines: Vec<String>,
    /// Formatted total.
    pub total_text: String,
    /// Whether the guest still has to pay at pickup.
    pub pay_at_pickup: bool,
    /// The typical wait line (UX-G9), while the order is not ready
    /// and enough history exists.
    pub wait_line: Option<String>,
}

/// The takeout status page (lookup form + result).
#[derive(Template)]
#[template(path = "customer/pages/takeout_status.html")]
pub struct TakeoutStatusTemplate {
    /// Fingerprint query value for first-party CSS/JS URLs.
    pub asset_version: String,
    /// Whether English is the active language.
    pub en: bool,
    /// Resolved UI strings.
    pub t: UiText,
    /// Cart line count for the header.
    pub cart_count: i64,
    /// Footer data (shop profile + page links).
    pub chrome: CustomerChrome,
    /// Lookup result: (pickup number, status label, total).
    pub found: Option<(String, String, String)>,
    /// A not-found message after a lookup.
    pub error: Option<String>,
    /// The found order's ID (the reorder form target).
    pub found_order_id: Option<i64>,
    /// The found order's status code (UX-G7: `ready` shows
    /// the marigold card; the page script watches the change).
    pub found_status: Option<String>,
    /// The typical wait line (UX-G9) while the found order is
    /// Received or Cooking.
    pub wait_line: Option<String>,
    /// The normalised phone the lookup ran with (the
    /// reorder form's verification field); a number that could not
    /// be read is shown again as typed.
    pub phone_value: String,
    /// The pickup number as typed (the lookup form's echo, U19).
    pub pickup_value: String,
    /// Today's other orders under the same phone number
    /// (the returning regular's history).
    pub phone_orders: Vec<PhoneOrderView>,
}

/// The previous-order rail on the takeout menu: the last
/// order this phone placed, with a reorder action.
pub struct LastOrderView {
    /// Order ID (the reorder form target).
    pub order_id: i64,
    /// Its pickup number.
    pub pickup_number: String,
    /// Its item names (snapshots).
    pub item_names: Vec<String>,
    /// Formatted total.
    pub total_text: String,
}

/// One row of the status page's same-phone history.
#[derive(Debug, Clone)]
pub struct PhoneOrderView {
    /// Pickup number.
    pub pickup_number: String,
    /// Status label (language-resolved).
    pub status_label: String,
    /// Formatted total.
    pub total_text: String,
}

/// The takeout cart lines region as a fragment (the
/// postback build): a line update answers this region;
/// the checkout form below it keeps its typed values.
#[derive(Template)]
#[template(path = "customer/parts/takeout_cart_lines.html")]
pub struct TakeoutCartLinesTemplate {
    /// Resolved UI strings.
    pub t: UiText,
    /// The cart lines.
    pub lines: Vec<super::dinein::CartLineView>,
    /// Formatted grand total.
    pub total_text: String,
    /// The total in yen, posted back as the one the guest saw.
    pub total_yen: i64,
    /// Per-tax-class rows.
    pub tax_rows: Vec<(String, String, String)>,
    /// A refusal message, when any.
    pub error: Option<String>,
    /// Whether the cart has lines.
    pub has_lines: bool,
}

impl TakeoutCartLinesTemplate {
    /// Builds the fragment from a built cart page.
    pub fn from_page(page: &TakeoutCartTemplate) -> Self {
        Self {
            t: page.t.clone(),
            lines: page.lines.clone(),
            total_text: page.total_text.clone(),
            total_yen: page.total_yen,
            tax_rows: page.tax_rows.clone(),
            error: page.error.clone(),
            has_lines: page.has_lines,
        }
    }
}

/// The status lookup result region as a fragment (the
/// postback build): the lookup answers this region; the
/// lookup form keeps its typed values.
#[derive(Template)]
#[template(path = "customer/parts/status_result.html")]
pub struct StatusResultTemplate {
    /// Resolved UI strings.
    pub t: UiText,
    /// Lookup result: (pickup number, status label, total).
    pub found: Option<(String, String, String)>,
    /// A not-found message after a lookup.
    pub error: Option<String>,
    /// The found order's ID (the reorder form target).
    pub found_order_id: Option<i64>,
    /// The found order's status code (UX-G7: `ready` shows
    /// the marigold card; the page script watches the change).
    pub found_status: Option<String>,
    /// The typical wait line (UX-G9) while the found order is
    /// Received or Cooking.
    pub wait_line: Option<String>,
    /// The normalised phone the lookup ran with.
    pub phone_value: String,
    /// Today's other orders under the same phone number.
    pub phone_orders: Vec<PhoneOrderView>,
}

impl StatusResultTemplate {
    /// Builds the fragment from a built status page.
    pub fn from_page(page: &TakeoutStatusTemplate) -> Self {
        Self {
            t: page.t.clone(),
            found: page.found.clone(),
            error: page.error.clone(),
            found_order_id: page.found_order_id,
            found_status: page.found_status.clone(),
            wait_line: page.wait_line.clone(),
            phone_value: page.phone_value.clone(),
            phone_orders: page.phone_orders.clone(),
        }
    }
}

/// The takeout not-available page (first-release scope,
/// RS-02): shown for every takeout ordering URL while the
/// branch's takeout switch is off. The shop's name, the
/// language toggle, the explanation and the way back.
#[derive(Template)]
#[template(path = "customer/pages/takeout_off.html")]
pub struct TakeoutOffTemplate {
    /// Fingerprint query value for first-party CSS/JS URLs.
    pub asset_version: String,
    /// Whether English is the active language.
    pub en: bool,
    /// Resolved UI strings.
    pub t: crate::customer_text::UiText,
    /// The shop's name, shown above the heading.
    pub shop_name: String,
}
