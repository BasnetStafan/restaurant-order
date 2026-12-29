//! Template structs for the counter order entry screen
//! (the register): the entry page with its menu, cart
//! and placement form, and the per-item page where
//! options and quantity are chosen.

use askama::Template;

use crate::views::staff::items::SelectOption;

/// One menu item on the register, in its category.
#[derive(Clone)]
pub struct RegisterItem {
    /// Master item ID (the item page's target).
    pub id: i64,
    /// Item name in the reader's language (the kitchen ticket
    /// prints the registered one either way).
    pub name: String,
    /// What the search looks in: the registered name and the
    /// English one, whichever language is shown.
    pub search_text: String,
    /// Formatted tax-inclusive price.
    pub price_text: String,
    /// Sold-out items show but cannot be added.
    pub sold_out: bool,
    /// Outside its availability window (W5): the tile
    /// shows the Unavailable badge and cannot be added.
    pub unavailable: bool,
    /// Whether the item carries option groups: a tile
    /// tap on an option item opens its page, while a
    /// plain item adds instantly (the reference
    /// register's own split).
    pub has_options: bool,
    /// UX-C5: the item's barcode (trimmed; empty when none),
    /// for the counter's scanner lookup.
    pub barcode: String,
}

/// The takeout placement form's fields as typed, shown again
/// after a refusal.
#[derive(Clone, Default)]
pub struct PlaceFields {
    /// Bill discount kind ("yen" / "percent" / "").
    pub bill_discount_kind: String,
    /// Bill discount value.
    pub bill_discount_value: String,
    /// Bill discount receipt label.
    pub bill_discount_label: String,
    /// Whether Pay now was chosen.
    pub pay_now: bool,
    /// Whether Pay now is by card.
    pub pay_card: bool,
    /// The amount received.
    pub tendered_yen: String,
    /// The field the refusal is about, empty for none.
    pub fix: String,
}

/// What the takeout order will be recorded at with the bill
/// discount typed so far, as the server computes it.
#[derive(Clone, Default)]
pub struct BillQuoteView {
    /// Why the typed discount cannot be used.
    pub error: Option<String>,
    /// "After discount …" line, when a discount applies.
    pub after_text: Option<String>,
    /// The amount to collect in yen.
    pub collect_yen: i64,
    /// The amount to collect, formatted.
    pub collect_text: String,
}

/// The quote answer: the line under the discount fields and,
/// out of band, the Pay now panel's amount to collect.
#[derive(Template)]
#[template(path = "staff/parts/pos_quote_answer.html")]
pub struct PosQuoteAnswerTemplate {
    /// The resolved staff strings.
    pub text: crate::staff_text::StaffText,
    /// The quote.
    pub quote: BillQuoteView,
}

/// One menu category with its orderable items.
pub struct RegisterCategory {
    /// Category name in the reader's language.
    pub name: String,
    /// The category's colour slot (0-5) in the shared
    /// six-colour cycle: the register paints the category
    /// tile solid in it and edges its item tiles with it,
    /// the reference POS's category-row arrangement.
    pub color_index: usize,
    /// The category's active items, in menu order.
    pub items: Vec<RegisterItem>,
}

/// One cart line on the slip.
#[derive(Clone)]
pub struct RegisterLine {
    /// Cart line ID (the line-edit forms' target).
    pub id: i64,
    /// Item name now, in the reader's language; a custom item's
    /// as typed.
    pub name: String,
    /// The chosen options as "Group: Value" text, when
    /// the line carries any.
    pub options_text: Option<String>,
    /// The kitchen note, when given.
    pub note: Option<String>,
    /// How many.
    pub quantity: i32,
    /// Formatted line total.
    pub line_total_text: String,
    /// Whether this is the line just added (F-6): the
    /// register highlights it on return.
    pub just_added: bool,
    /// Whether the item is now unavailable (sold out or
    /// inactive since the line was added): the recalled
    /// draft flags it on the register.
    pub unavailable: bool,
    /// The line's item discount summary ("10% off -¥120"),
    /// when a discount is set.
    pub discount_text: Option<String>,
    /// The line's discount kind for the form ("yen" /
    /// "percent" / "" when unset).
    pub discount_kind: String,
    /// The line's discount entered value for the form.
    pub discount_value: String,
    /// Why the discount just typed was refused, shown beside the
    /// field, which then holds what was typed.
    pub discount_error: Option<String>,
    /// Formatted unit price (options included).
    pub unit_price_text: String,
    /// Whether this is a custom (ad-hoc) line: no master
    /// item stands behind it.
    pub is_custom: bool,
    /// The eat-in / takeout toggle's shown state
    /// ("eat_in" / "takeout"): the line's resolved mode (the
    /// stored toggle, or the cart's default).
    pub tax_kind: String,
    /// The tax note under the line ("Reduced rate (8%)
    /// applies" / "Standard rate (10%)"), from the
    /// EFFECTIVE rate.
    pub tax_note: String,
    /// When the line entered the cart, JST HH:MM (the
    /// reference slip shows it beside each line).
    pub created_text: String,
}

/// One held draft on the register home's strip and the
/// drafts list: label, creator, size and age.
#[derive(Debug, Clone)]
pub struct HeldDraft {
    /// Draft ID (the recall link's target).
    pub id: i64,
    /// Label or auto-label (creation time + first item).
    pub label_text: String,
    /// Creator's display name.
    pub creator_name: String,
    /// Number of cart lines.
    pub line_count: usize,
    /// Formatted current total (live prices).
    pub total_text: String,
    /// Age / last-touched text.
    pub age_text: String,
    /// Whether this is the draft currently open.
    pub is_current: bool,
}

/// The register page (/admin/counter-entry).
#[derive(Template)]
#[template(path = "staff/pages/counter_entry.html")]
pub struct CounterEntryTemplate {
    /// The change card after a cash Pay now (UX-C2),
    /// rendered HTML; None otherwise.
    pub change_card: Option<String>,
    /// Fingerprint query value for first-party CSS/JS URLs.
    pub asset_version: String,
    /// The resolved staff strings (W3): the shared layout
    /// renders its chrome from the catalogue.
    pub text: crate::staff_text::StaffText,
    /// The signed-in staff member's display name (layout).
    pub staff_name: String,
    /// Sidebar section key for the layout's active nav state.
    pub nav: &'static str,
    /// The working branch (W1): the layout switcher's
    /// current value.
    pub branch_id: i64,
    /// The active branches (W1): the layout switcher
    /// renders only when this holds more than one.
    pub branches: Vec<crate::models::branch::BranchOption>,
    /// Whether the sidebar shows the register link (the
    /// layout's field; always true on this page).
    pub can_counter_entry: bool,
    /// Whether the sidebar shows the Printers link (the signed-in member holds the settings permission).
    pub can_settings: bool,
    /// Which gated sections the layout shows this member (W2; see NavAccess).
    pub nav_access: super::NavAccess,
    /// The active mode: "dine_in" or "takeout".
    pub mode: String,
    /// Whether the takeout mode is active.
    pub is_takeout: bool,
    /// Whether the branch takes takeout (RS-04): off hides
    /// the Takeout mode button.
    pub takeout_on: bool,
    /// A refusal or notice to show above the register.
    pub message: Option<String>,
    /// The success line after a placement ("Order #…").
    pub placed_text: Option<String>,
    /// Table choices for the dine-in picker.
    pub table_options: Vec<SelectOption>,
    /// The chosen table, when any.
    pub table_id: Option<i64>,
    /// The chosen table's session status text, when a
    /// table is chosen ("Open", "Bill requested", ...).
    pub session_state: Option<String>,
    /// Whether the chosen session is frozen (bill
    /// requested or beyond): adding is refused, exactly
    /// as on the customer's phone.
    pub session_frozen: bool,
    /// The menu, grouped by category.
    pub categories: Vec<RegisterCategory>,
    /// Popular today (UX-C6): up to 8 items the register can
    /// add now, sold most today; empty hides the row.
    pub popular: Vec<RegisterItem>,
    /// The working cart's lines.
    pub lines: Vec<RegisterLine>,
    /// Whether the cart is empty (placement disabled).
    pub cart_empty: bool,
    /// Formatted cart total.
    pub total_text: String,
    /// The cart total in yen (the Pay now panel's amount to collect, UX-C1).
    pub total_yen: i64,
    /// Total item count across lines (the slip footer's
    /// "N items").
    pub item_count: i32,
    /// Open held receipts (the register header's
    /// "Receipts (n)"; takeout mode).
    pub receipts_count: usize,
    /// The chosen table's label ("Table 3"), dine-in.
    pub table_label: Option<String>,
    /// The billing page for the chosen table's session
    /// (the slip's Separate accounting / payment link),
    /// when a session is open.
    pub billing_href: Option<String>,
    /// When the chosen session opened (receipt-info tab).
    pub session_opened_text: Option<String>,
    /// The working draft's shown label (receipt-info tab,
    /// takeout mode).
    pub draft_label_text: Option<String>,
    /// Per-tax-class summary rows: (rate label, class
    /// subtotal, tax included) — the shared cart tax
    /// presentation.
    pub tax_rows: Vec<(String, String, String)>,
    /// Takeout name field echo.
    pub name_value: String,
    /// Takeout phone field echo.
    pub phone_value: String,
    /// The rest of the placement form as typed.
    pub place: PlaceFields,
    /// The amount to collect with the typed bill discount.
    pub quote: BillQuoteView,
    /// The working draft's ID (takeout mode), carried by
    /// every register form so actions stay on the draft.
    pub draft_id: Option<i64>,
    /// The held receipts strip (takeout mode): every open
    /// draft, shared across staff.
    pub held_drafts: Vec<HeldDraft>,
    /// The slip's tax context for new lines, chosen with
    /// the slip-panel selector ("eat_in" / "takeout");
    /// None leaves new lines in the cart's default mode.
    pub tax_context: Option<String>,
    /// The working branch's name (the slip's branch
    /// chip, audit §2).
    pub branch_name: String,
    /// The slip footer's one-line rate summary
    /// ("2 lines at 8% · 3 lines at 10%"); empty when
    /// the cart is empty.
    pub tax_summary_text: String,
}

/// The slip fragment (HTMX build): the register's
/// `#current-order` section on its own, rendered by the
/// page template as an include and by the register's
/// mutation handlers as the HX answer. Field-for-field
/// the slip half of CounterEntryTemplate.
#[derive(Template)]
#[template(path = "staff/parts/slip.html")]
pub struct SlipTemplate {
    /// "dine_in" / "takeout".
    pub mode: String,
    /// Whether takeout mode.
    pub is_takeout: bool,
    /// The dine-in table carried through, when any.
    pub table_id: Option<i64>,
    /// The working draft carried through, when any.
    pub draft_id: Option<i64>,
    /// The slip's tax context for new lines.
    pub tax_context: Option<String>,
    /// The session state line, when a session exists.
    pub session_state: Option<String>,
    /// Whether the session's bill was requested.
    pub session_frozen: bool,
    /// The current draft's label (takeout info tab).
    pub draft_label_text: Option<String>,
    /// "Table X" for the info tab.
    pub table_label: Option<String>,
    /// When the session opened (info tab).
    pub session_opened_text: Option<String>,
    /// The signed-in staff member's name (info tab).
    pub staff_name: String,
    /// The slip's lines.
    pub lines: Vec<RegisterLine>,
    /// Whether the cart is empty.
    pub cart_empty: bool,
    /// Per-rate rows (rate label, subtotal, tax).
    pub tax_rows: Vec<(String, String, String)>,
    /// Total item count across lines.
    pub item_count: i32,
    /// Formatted cart total.
    pub total_text: String,
    /// The cart total in yen (the Pay now panel's amount to collect, UX-C1).
    pub total_yen: i64,
    /// The billing page for the session, when any.
    pub billing_href: Option<String>,
    /// Takeout name field echo.
    pub name_value: String,
    /// Takeout phone field echo.
    pub phone_value: String,
    /// The rest of the placement form as typed.
    pub place: PlaceFields,
    /// The amount to collect with the typed bill discount.
    pub quote: BillQuoteView,
    /// The working branch's name (branch chip).
    pub branch_name: String,
    /// The one-line rate summary for the footer.
    pub tax_summary_text: String,
    /// The resolved staff strings (stepper labels).
    pub text: crate::staff_text::StaffText,
}

/// The register action bar fragment (HTMX build): the
/// `.pos-menu` action strip whose buttons depend on the
/// cart's state; swapped out-of-band with the slip.
#[derive(Template)]
#[template(path = "staff/parts/pos_actionbar.html")]
pub struct PosActionbarTemplate {
    /// Whether the cart is empty.
    pub cart_empty: bool,
    /// Whether the session's bill was requested.
    pub session_frozen: bool,
    /// Whether takeout mode.
    pub is_takeout: bool,
    /// The billing page for the session, when any.
    pub billing_href: Option<String>,
    /// The dine-in table carried through, when any.
    pub table_id: Option<i64>,
    /// The slip's line count (the narrow-screen slip button).
    pub item_count: i32,
    /// The slip's formatted total (the narrow-screen slip button).
    pub total_text: String,
    /// The resolved staff strings (DV-16).
    pub text: crate::staff_text::StaffText,
}

/// The item sheet fragment (HTMX build): the register
/// item page's content as an overlay over the register,
/// the slip still visible behind it. Field-for-field
/// the item half of CounterEntryItemTemplate.
#[derive(Template)]
#[template(path = "staff/parts/item_sheet.html")]
pub struct ItemSheetTemplate {
    /// The resolved staff strings (option markers).
    pub text: crate::staff_text::StaffText,
    /// The register mode carried through.
    pub mode: String,
    /// The dine-in table carried through, when any.
    pub table_id: Option<i64>,
    /// The working draft carried through, when any.
    pub draft_id: Option<i64>,
    /// Master item ID.
    pub item_id: i64,
    /// Item name in the reader's language.
    pub name: String,
    /// Formatted tax-inclusive price.
    pub price_text: String,
    /// The tax-inclusive price in yen (live total base).
    pub price_yen: i64,
    /// Item description, when registered.
    pub description: String,
    /// Whether the item is sold out (no form is shown).
    pub sold_out: bool,
    /// Whether the item is outside its window.
    pub unavailable: bool,
    /// The item's option groups.
    pub option_groups: Vec<RegisterOptionGroup>,
    /// A refusal to show.
    pub message: Option<String>,
    /// The register's tax context for new lines.
    pub tax_context: Option<String>,
    /// The URL back to the register with its context.
    pub back_href: String,
    /// "Already on this slip: ×N" when the working cart
    /// already carries the item.
    pub on_slip_text: Option<String>,
}

/// The held-receipts list page
/// (/admin/counter-entry/drafts).
#[derive(Template)]
#[template(path = "staff/pages/drafts.html")]
pub struct DraftsTemplate {
    /// Fingerprint query value for first-party CSS/JS URLs.
    pub asset_version: String,
    /// The resolved staff strings (W3): the shared layout
    /// renders its chrome from the catalogue.
    pub text: crate::staff_text::StaffText,
    /// The signed-in staff member's display name (layout).
    pub staff_name: String,
    /// Sidebar section key for the layout's active nav state.
    pub nav: &'static str,
    /// The working branch (W1): the layout switcher's
    /// current value.
    pub branch_id: i64,
    /// The active branches (W1): the layout switcher
    /// renders only when this holds more than one.
    pub branches: Vec<crate::models::branch::BranchOption>,
    /// Whether the sidebar shows the register link.
    pub can_counter_entry: bool,
    /// Whether the sidebar shows the Printers link.
    pub can_settings: bool,
    /// Which gated sections the layout shows this member (W2; see NavAccess).
    pub nav_access: super::NavAccess,
    /// A refusal or notice to show.
    pub message: Option<String>,
    /// Every open draft.
    pub drafts: Vec<HeldDraft>,
}

/// One option value on the register item page.
#[derive(Clone)]
pub struct RegisterOptionValue {
    /// Master value ID (the submitted value).
    pub id: i64,
    /// Value name in the reader's language.
    pub name: String,
    /// Formatted signed price delta ("+¥100"), empty
    /// when the delta is zero.
    pub delta_text: String,
    /// The signed price delta in yen (the item sheet's
    /// live total reads it from the input's data).
    pub delta_yen: i64,
    /// Whether the radio starts checked (the first
    /// value of each group, like the customer page).
    pub checked: bool,
}

/// One option group on the register item page (W5
/// rules, the phone flow's own: single or multi select,
/// required per attachment).
#[derive(Clone)]
pub struct RegisterOptionGroup {
    /// Master group ID (the radio name's suffix).
    pub id: i64,
    /// Group name in the reader's language.
    pub name: String,
    /// The group's active values.
    pub values: Vec<RegisterOptionValue>,
    /// Multi-select group: checkboxes instead of radios.
    pub multi: bool,
    /// Whether a pick is required on this item.
    pub required: bool,
    /// The pick-bounds hint for a multi group (staff
    /// wording); empty for single groups.
    pub hint: String,
    /// The "no choice" radio's state: single-select
    /// optional groups only.
    pub none_checked: bool,
}

/// The register item page
/// (/admin/counter-entry/item/{id}): options, quantity
/// and note for one item, mirroring the customer's item
/// page in staff chrome.
#[derive(Template)]
#[template(path = "staff/pages/counter_entry_item.html")]
pub struct CounterEntryItemTemplate {
    /// Fingerprint query value for first-party CSS/JS URLs.
    pub asset_version: String,
    /// The resolved staff strings (W3): the shared layout
    /// renders its chrome from the catalogue.
    pub text: crate::staff_text::StaffText,
    /// The signed-in staff member's display name (layout).
    pub staff_name: String,
    /// Sidebar section key for the layout's active nav state.
    pub nav: &'static str,
    /// The working branch (W1): the layout switcher's
    /// current value.
    pub branch_id: i64,
    /// The active branches (W1): the layout switcher
    /// renders only when this holds more than one.
    pub branches: Vec<crate::models::branch::BranchOption>,
    /// Whether the sidebar shows the register link.
    pub can_counter_entry: bool,
    /// Whether the sidebar shows the Printers link (the signed-in member holds the settings permission).
    pub can_settings: bool,
    /// Which gated sections the layout shows this member (W2; see NavAccess).
    pub nav_access: super::NavAccess,
    /// The register mode carried through ("dine_in" /
    /// "takeout").
    pub mode: String,
    /// The dine-in table carried through, when any.
    pub table_id: Option<i64>,
    /// The working draft carried through (takeout), when
    /// any.
    pub draft_id: Option<i64>,
    /// Master item ID.
    pub item_id: i64,
    /// Item name in the reader's language.
    pub name: String,
    /// Formatted tax-inclusive price.
    pub price_text: String,
    /// The tax-inclusive price in yen (the item sheet's
    /// live total base).
    pub price_yen: i64,
    /// Item description, when registered.
    pub description: String,
    /// Whether the item is sold out (no form is shown).
    pub sold_out: bool,
    /// Whether the item is outside its availability
    /// window (W5; no form is shown).
    pub unavailable: bool,
    /// The item's option groups.
    pub option_groups: Vec<RegisterOptionGroup>,
    /// A refusal to show (e.g. the session froze between
    /// the menu and this page).
    pub message: Option<String>,
    /// The register's tax context for new lines, carried
    /// through so an add can stamp a brand-new line.
    pub tax_context: Option<String>,
    /// The URL back to the register with its context.
    pub back_href: String,
}

/// The held-receipts strip as an out-of-band fragment
/// (the postback build): a takeout placement changes
/// the held set, so the strip refreshes with the slip.
#[derive(Template)]
#[template(path = "staff/parts/held_strip_oob.html")]
pub struct HeldStripTemplate {
    /// The staff text catalogue (UX-X7 empty states).
    pub text: crate::staff_text::StaffText,
    /// Whether the register is in takeout mode.
    pub is_takeout: bool,
    /// The branch's held drafts.
    pub held_drafts: Vec<HeldDraft>,
}

impl HeldStripTemplate {
    /// Builds the fragment from a built register page.
    pub fn from_page(page: &CounterEntryTemplate) -> Self {
        Self {
            text: page.text.clone(),
            is_takeout: page.is_takeout,
            held_drafts: page.held_drafts.clone(),
        }
    }
}
