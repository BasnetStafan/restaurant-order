//! Template structs for the dine-in customer pages. Every
//! page struct carries the layout's fields: the resolved UI
//! strings, the bound table's label and the cart count.

use askama::Template;

use super::{CustomerChrome, NoticeBand};
use crate::customer_text::UiText;

/// One category block on the menu page.
pub struct MenuGroup {
    /// Category ID (the board anchor is `cat-<id>`).
    pub id: i64,
    /// Category display name (language-resolved).
    pub name: String,
    /// Its items.
    pub items: Vec<MenuListItem>,
    /// Its subcategory blocks (W5), each with their own
    /// items; empty for flat categories and for the
    /// subcategory blocks themselves.
    pub subgroups: Vec<MenuGroup>,
}

/// One item card on the menu page.
pub struct MenuListItem {
    /// Item ID (detail link target).
    pub id: i64,
    /// Display name (language-resolved).
    pub name: String,
    /// The card's search key (C-11): the Japanese and
    /// English names together, so the menu search finds
    /// the item by either name in either language mode.
    pub search_name: String,
    /// Display description (language-resolved, may be empty).
    pub description: String,
    /// Formatted price.
    pub price_text: String,
    /// Sold out: shown, greyed, not orderable.
    pub sold_out: bool,
    /// Outside its availability window (W5): shown with
    /// the not-available badge, not orderable. The
    /// sold-out badge wins when both apply.
    pub unavailable: bool,
    /// Card image: the thumbnail derivative of the item's
    /// image, or the no-image asset when unset.
    pub image_src: String,
    /// The card photo's `srcset` (small variant and thumbnail),
    /// empty when the small variant does not exist (GUX-17).
    pub image_srcset: String,
    /// The card's one tax line beside the price (GUX-6, D16).
    pub card_tax_text: &'static str,
    /// Tax-class note under the price (the tax-display rule).
    pub tax_note: String,
    /// Whether the item has option groups (the card then
    /// links to the item page instead of quick-adding).
    pub has_options: bool,
    /// Highlight badge label ("人気" / "おすすめ" / localized),
    /// empty when the item carries no highlight flag.
    pub highlight_label: String,
    /// Every tag code, space-separated, for the chip filter (UX-G2).
    pub tags_attr: String,
    /// Staff have checked the allergens (UQ5-6); unchecked
    /// items read "ask staff" and every allergen chip hides them.
    pub allergens_checked: bool,
    /// The icons shown on the card (at most 4): (code, label).
    pub tag_icons: Vec<(String, String)>,
    /// Tags beyond the first 4 ("+n").
    pub tag_more: usize,
}

/// The menu's chip row, legend and note (UX-G2, UQ5-7).
#[derive(Debug, Clone, Default)]
pub struct MenuFiltersView {
    /// Whether any item on this menu carries a tag: the chip
    /// row, the legend link and the note show only then.
    pub show: bool,
    /// The chips: (key, label); keys are `vegetarian` or `no-{code}`.
    pub chips: Vec<(String, String)>,
    /// Every icon with its label, for the legend.
    pub legend: Vec<(String, String)>,
}

/// The item page's tag list (UX-G2, C06-A6).
#[derive(Debug, Clone, Default)]
pub struct ItemTagsView {
    /// The item's tags in words: (code, label).
    pub rows: Vec<(String, String)>,
    /// Staff have checked the allergens (UQ5-6).
    pub checked: bool,
    /// Whether any of the rows is an allergen.
    pub has_allergen: bool,
}

/// The dine-in menu page.
#[derive(Template)]
#[template(path = "customer/pages/menu.html")]
pub struct MenuTemplate {
    /// Fingerprint query value for first-party CSS/JS URLs.
    pub asset_version: String,
    /// Whether English is the active language.
    pub en: bool,
    /// Resolved UI strings.
    pub t: UiText,
    /// The bound table's label.
    pub table_label: String,
    /// Items in the shared cart.
    pub cart_count: i32,
    /// Category blocks in display order.
    pub groups: Vec<MenuGroup>,
    /// The notice band: published notices (Phase B); the
    /// config announcement appears only when none are
    /// published. Empty hides the band.
    pub notices: Vec<NoticeBand>,
    /// Footer data (shop profile + page links).
    pub chrome: CustomerChrome,
    /// This sitting's recently ordered items (the rail).
    pub recent_orders: Vec<RecentOrderView>,
    /// The menu's highlight-flagged items (the popular
    /// rail); the page renders the rail at two or more.
    pub popular_items: Vec<MenuListItem>,
    /// The persistent bottom cart bar.
    pub bar: CartBarView,
    /// Whether a staff call is currently open for the table.
    pub call_active: bool,
    /// The open call's reason codes (UX-G3), ticked on the sheet.
    pub call_reasons: Vec<String>,
    /// One-shot flash message (a detail-page add landed back
    /// here), rendered as a toast; None on a plain visit.
    pub flash: Option<String>,
    /// Whether ordering is frozen (bill requested, PD-1): the
    /// banner shows and the add buttons are hidden.
    pub frozen: bool,
    /// The frozen-bill banner (UX-G1) when frozen.
    pub banner: Option<super::FrozenBanner>,
    /// The chip row, legend and note (UX-G2).
    pub filters: MenuFiltersView,
}

/// One option group on the item page.
pub struct OptionGroupView {
    /// Group ID (form field suffix).
    pub id: i64,
    /// Display name (language-resolved).
    pub name: String,
    /// Its selectable values.
    pub values: Vec<OptionValueView>,
    /// Multi-select group (W5): checkboxes instead of
    /// radios.
    pub multi: bool,
    /// Whether a pick is required on this item (W5).
    pub required: bool,
    /// The required/optional legend marker (W5),
    /// language-resolved.
    pub marker: String,
    /// The pick-bounds hint for a multi group (W5);
    /// empty for single groups.
    pub hint: String,
    /// The "no choice" radio's state (W5): single-select
    /// optional groups only.
    pub none_checked: bool,
}

/// One selectable option value.
pub struct OptionValueView {
    /// Value ID (submitted value).
    pub id: i64,
    /// Display name (language-resolved).
    pub name: String,
    /// Price-delta text, e.g. "+￥100"; empty for no delta.
    pub delta_text: String,
    /// The same delta as a signed yen amount, for the
    /// modal's live price.
    pub delta_yen: i64,
    /// Whether this value is pre-selected (the first).
    pub checked: bool,
}

/// The item detail / option picker page.
#[derive(Template)]
#[template(path = "customer/pages/item.html")]
pub struct ItemTemplate {
    /// Fingerprint query value for first-party CSS/JS URLs.
    pub asset_version: String,
    /// Whether English is the active language.
    pub en: bool,
    /// Resolved UI strings.
    pub t: UiText,
    /// The bound table's label.
    pub table_label: String,
    /// Items in the shared cart.
    pub cart_count: i32,
    /// Footer data (shop profile + page links).
    pub chrome: CustomerChrome,
    /// Item ID (form target).
    pub item_id: i64,
    /// Display name (language-resolved).
    pub name: String,
    /// Display description (language-resolved).
    pub description: String,
    /// Formatted price.
    pub price_text: String,
    /// The item's base price in yen, for the modal's
    /// live price.
    pub price_yen: i64,
    /// Sold out: the add form is not rendered.
    pub sold_out: bool,
    /// Outside the availability window (W5): the add
    /// form is not rendered either.
    pub unavailable: bool,
    /// Option groups with values.
    pub option_groups: Vec<OptionGroupView>,
    /// A refusal message from the last add attempt, if any.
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
    /// The tax included in the price, formatted (the
    /// tax-display rule: 内消費税).
    pub tax_amount_text: String,
    /// Owning category ID (breadcrumb anchor target).
    pub category_id: i64,
    /// Owning category name, language-resolved (breadcrumb).
    pub category_name: String,
    /// The persistent bottom cart bar.
    pub bar: CartBarView,
    /// Whether a staff call is currently open for the table.
    pub call_active: bool,
    /// The open call's reason codes (UX-G3), ticked on the sheet.
    pub call_reasons: Vec<String>,
    /// The frozen-bill banner (UX-G1): while it shows, the
    /// page renders no add form.
    pub banner: Option<super::FrozenBanner>,
    /// The tag list and note (UX-G2).
    pub tags: ItemTagsView,
}

/// One line on the cart page.
#[derive(Debug, Clone)]
pub struct CartLineView {
    /// Cart line ID (update form target).
    pub line_id: i64,
    /// Display name (language-resolved where the snapshot of
    /// names allows; cart lines show the registered name and
    /// the English name when the toggle is on).
    pub name: String,
    /// Chosen options summary, e.g. "サイズ: 大盛り".
    pub options_text: String,
    /// Formatted unit price.
    pub unit_price_text: String,
    /// Quantity.
    pub quantity: i32,
    /// Formatted line total.
    pub line_total_text: String,
    /// The free-text note, when given.
    pub note: String,
    /// Whether the line cannot be ordered right now: the page
    /// marks it and offers to remove it.
    pub unavailable: bool,
}

/// The shared cart page.
#[derive(Template)]
#[template(path = "customer/pages/cart.html")]
pub struct CartTemplate {
    /// Fingerprint query value for first-party CSS/JS URLs.
    pub asset_version: String,
    /// Whether English is the active language.
    pub en: bool,
    /// Resolved UI strings.
    pub t: UiText,
    /// The bound table's label.
    pub table_label: String,
    /// Items in the shared cart.
    pub cart_count: i32,
    /// Footer data (shop profile + page links).
    pub chrome: CustomerChrome,
    /// The cart lines.
    pub lines: Vec<CartLineView>,
    /// Formatted cart total.
    pub total_text: String,
    /// The same total in yen, posted with the order as the total
    /// the guest confirmed (CF-D3).
    pub total_yen: i64,
    /// Per-tax-class rows: (rate label, subtotal, included
    /// tax) - the EC cart's 内消費税 summary.
    pub tax_rows: Vec<(String, String, String)>,
    /// A refusal message from the last placement attempt.
    pub error: Option<String>,
    /// Whether ordering is currently frozen (bill requested).
    pub frozen: bool,
    /// The frozen-bill banner (UX-G1) when frozen.
    pub banner: Option<super::FrozenBanner>,
    /// The cart signature (UX-G5): the refresh compares it,
    /// and the review sheet (UX-G4) sends it with the order.
    pub signature: String,
    /// The review sheet's title (UX-G4), with the quantity.
    pub review_title: String,
}

/// One dish of a placed round.
#[derive(Debug, Clone)]
pub struct RoundLineView {
    /// "name ×2 — total".
    pub text: String,
    /// The chosen options, "Group: Value / …"; empty when none.
    pub options_text: String,
    /// The guest's note; empty when none.
    pub note: String,
}

/// One placed round on the history page.
#[derive(Clone)]
pub struct RoundView {
    /// Who placed the round (KR-1): "Phone n" or "Staff entry";
    /// None for rounds from before phones were recorded.
    pub who_text: Option<String>,
    /// Order ID.
    pub id: i64,
    /// "Cancelled" for a round that is not charged, else None.
    pub status_label: Option<String>,
    /// Placement time as JST text.
    pub time_text: String,
    /// Its dishes.
    pub lines: Vec<RoundLineView>,
    /// Formatted round total.
    pub total_text: String,
    /// Whether the round can be reordered into the cart.
    pub reorderable: bool,
}

/// The table session's order history page.
#[derive(Template)]
#[template(path = "customer/pages/orders.html")]
pub struct OrdersTemplate {
    /// Fingerprint query value for first-party CSS/JS URLs.
    pub asset_version: String,
    /// Whether English is the active language.
    pub en: bool,
    /// Resolved UI strings.
    pub t: UiText,
    /// The bound table's label.
    pub table_label: String,
    /// Items in the shared cart.
    pub cart_count: i32,
    /// Footer data (shop profile + page links).
    pub chrome: CustomerChrome,
    /// Whether a staff call is currently open for the
    /// session (the call block shows its waiting state).
    pub call_active: bool,
    /// The open call's reason codes (UX-G3), ticked on the sheet.
    pub call_reasons: Vec<String>,
    /// The just-placed order's ID (confirmation banner).
    pub placed_id: Option<i64>,
    /// A reorder outcome notice, when a reorder just ran.
    pub reorder_notice: Option<String>,
    /// All rounds of the sitting, newest first.
    pub rounds: Vec<RoundView>,
    /// Formatted grand total of all rounds.
    pub grand_total_text: String,
}

/// The orders page's rounds region as a fragment (the
/// verification build): the page's periodic refresh
/// re-reads this region instead of reloading the page.
/// The placed banner and the staff-call block live
/// outside the region (the call block has its own
/// fragment answer).
#[derive(Template)]
#[template(path = "customer/parts/orders_rounds.html")]
pub struct OrdersRoundsTemplate {
    /// Resolved UI strings.
    pub t: UiText,
    /// All rounds of the sitting, newest first.
    pub rounds: Vec<RoundView>,
    /// Formatted grand total of all rounds.
    pub grand_total_text: String,
}

impl OrdersRoundsTemplate {
    /// Builds the fragment from a built orders page.
    pub fn from_page(page: &OrdersTemplate) -> Self {
        Self {
            t: page.t.clone(),
            rounds: page.rounds.clone(),
            grand_total_text: page.grand_total_text.clone(),
        }
    }
}

/// C-04c (KR-1): the phone's visit to this table has ended —
/// the bill was paid, or staff removed the phone. Two exits: the
/// top page and takeout.
#[derive(Template)]
#[template(path = "customer/pages/visit_ended.html")]
pub struct VisitEndedTemplate {
    /// Fingerprint query value for first-party CSS/JS URLs.
    pub asset_version: String,
    /// Whether English is the active language.
    pub en: bool,
    /// Resolved UI strings.
    pub t: UiText,
    /// The shop's name, shown above the heading.
    pub shop_name: String,
    /// Whether the takeout exit shows (the takeout switch).
    pub takeout_on: bool,
}

/// The notice for a phone without a table (never scanned, or it
/// lost the table: phones reset, QR code made anew, table out of
/// use): scan the code again.
#[derive(Template)]
#[template(path = "customer/pages/scan_again.html")]
pub struct ScanAgainTemplate {
    /// Fingerprint query value for first-party CSS/JS URLs.
    pub asset_version: String,
    /// Whether English is the active language.
    pub en: bool,
    /// Resolved UI strings.
    pub t: UiText,
    /// The message to show (from messages.rs, localized).
    pub message: String,
    /// The shop's name, shown above the heading.
    pub shop_name: String,
    /// Whether the takeout exit shows (the takeout switch).
    pub takeout_on: bool,
}

/// The polite refusal page (bad QR, inactive table): a single
/// message on the plain customer layout.
#[derive(Template)]
#[template(path = "customer/pages/table_error.html")]
pub struct TableErrorTemplate {
    /// Fingerprint query value for first-party CSS/JS URLs.
    pub asset_version: String,
    /// Whether English is the active language.
    pub en: bool,
    /// Resolved UI strings.
    pub t: UiText,
    /// The message to show (from messages.rs, localized).
    pub message: String,
    /// The shop's name, shown above the message (C-07):
    /// the profile name on refusal paths, the config
    /// fallback on failure paths.
    pub shop_name: String,
    /// Whether the takeout exit shows (the takeout switch).
    pub takeout_on: bool,
}

/// The persistent bottom cart bar (the QR-ordering
/// standard): cart count and total with the view-cart
/// action, always one thumb away while ordering.
pub struct CartBarView {
    /// Items in the cart.
    pub count: i32,
    /// Formatted cart total.
    pub total_text: String,
    /// The cart page this bar leads to.
    pub href: String,
    /// The button label (language-resolved).
    pub view_label: String,
    /// The shared cart's signature (UX-G5); empty on the
    /// takeout front, whose cart belongs to one phone.
    pub signature: String,
}

/// One entry of the menu's recently-ordered rail.
pub struct RecentOrderView {
    /// Item ID (the chip links to the item page).
    pub id: i64,
    /// Display name (language-resolved).
    pub name: String,
}

/// The add-to-cart confirmation toast fragment, swapped
/// out-of-band by the quick-add answer (the EC pattern:
/// views/storefront/parts/cart_toast.html there).
#[derive(Template)]
#[template(path = "customer/parts/cart_toast.html")]
pub struct CartToastTemplate {
    /// Toast close button label (language-resolved, U18).
    pub close_label: String,
    /// The confirmation message.
    pub message: String,
    /// A refused add (GBUG-4): the toast in its refusal form,
    /// announced as an alert.
    pub refused: bool,
}

/// The header cart badge fragment (the EC pattern:
/// parts/cart_badge.html there).
#[derive(Template)]
#[template(path = "customer/parts/cart_badge.html")]
pub struct CartBadgeTemplate {
    /// Items in the cart.
    pub count: i32,
    /// Whether this copy is an out-of-band replacement.
    pub oob: bool,
}

/// The bottom cart bar fragment, included by pages and
/// swapped out-of-band by the quick-add answer.
#[derive(Template)]
#[template(path = "customer/parts/cart_bar.html")]
pub struct CartBarTemplate {
    /// The bar's data.
    pub bar: CartBarView,
    /// Whether this copy is an out-of-band replacement.
    pub oob: bool,
}

/// The cart lines region as a fragment (the postback
/// build): a line update answers this region.
#[derive(Template)]
#[template(path = "customer/parts/cart_lines.html")]
pub struct CartLinesTemplate {
    /// Resolved UI strings.
    pub t: UiText,
    /// The cart lines.
    pub lines: Vec<CartLineView>,
    /// Formatted cart total.
    pub total_text: String,
    /// The same total in yen (CF-D3).
    pub total_yen: i64,
    /// Per-tax-class rows.
    pub tax_rows: Vec<(String, String, String)>,
    /// A refusal message, when any.
    pub error: Option<String>,
    /// Whether ordering is frozen.
    pub frozen: bool,
    /// The frozen-bill banner when frozen.
    pub banner: Option<super::FrozenBanner>,
    /// The cart signature (UX-G5).
    pub signature: String,
    /// The review sheet's title (UX-G4).
    pub review_title: String,
}

impl CartLinesTemplate {
    /// Builds the fragment from a built cart page.
    pub fn from_page(page: &CartTemplate) -> Self {
        Self {
            t: page.t.clone(),
            lines: page.lines.clone(),
            total_text: page.total_text.clone(),
            total_yen: page.total_yen,
            tax_rows: page.tax_rows.clone(),
            error: page.error.clone(),
            frozen: page.frozen,
            banner: page.banner.clone(),
            signature: page.signature.clone(),
            review_title: page.review_title.clone(),
        }
    }
}

/// The staff-call block as a fragment (the postback
/// build): a call answers the block in its waiting
/// state, wherever the customer is standing.
#[derive(Template)]
#[template(path = "customer/parts/call_staff_block.html")]
pub struct CallStaffBlockTemplate {
    /// Resolved UI strings.
    pub t: UiText,
    /// Whether a call is already open.
    pub call_active: bool,
    /// The open call's reason codes (UX-G3), ticked on the sheet.
    pub call_reasons: Vec<String>,
    /// Whether the block swaps out-of-band (the call-staff answer).
    pub call_oob: bool,
}

/// The shared-cart summary (UX-G5, `GET /cart/summary`): the
/// cart bar with the signature, and whether ordering is now
/// frozen (the phone then stops asking).
#[derive(Template)]
#[template(path = "customer/parts/cart_summary.html")]
pub struct CartSummaryTemplate {
    /// The cart bar, carrying the signature.
    pub bar: CartBarView,
    /// Whether the session is no longer open.
    pub frozen: bool,
}
