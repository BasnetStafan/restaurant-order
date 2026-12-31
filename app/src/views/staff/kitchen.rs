//! Template structs for the kitchen display (W7): the
//! full-screen board the kitchen works from — placed,
//! cooking and ready columns of large cards, kitchen
//! lines only.

use crate::services::line_cancel::DishCancel;
use askama::Template;

/// One kitchen line on a card: the snapshot name, the
/// quantity, the chosen options and the line note.
#[derive(Debug, Clone)]
pub struct KdsLine {
    /// Snapshot item name.
    pub name: String,
    /// How many.
    pub quantity: i32,
    /// "Group: Value" option snapshots.
    pub options: Vec<String>,
    /// The line's free-text note, when given.
    pub note: Option<String>,
    /// The allergens at placement (UX-G2, UQ5-2), as
    /// "Allergens: Egg, Wheat"; None when the line has none.
    pub allergens: Option<String>,
    /// Its Cancel button.
    pub cancel: Option<DishCancel>,
}

/// The card's one advance action, when the kitchen owns
/// the order's next transition.
#[derive(Debug, Clone)]
pub struct KdsAction {
    /// The status the advance posts.
    pub to: String,
    /// The button label (catalogue-resolved).
    pub label: String,
}

/// One order on the kitchen display.
#[derive(Debug, Clone)]
pub struct KdsCard {
    /// Order ID.
    pub id: i64,
    /// The order's status: the advance buttons are drawn for it
    /// and post it back.
    pub status: String,
    /// Kind badge (catalogue: dine-in / takeout).
    pub kind_label: String,
    /// Table label or pickup number.
    pub place_label: String,
    /// Customer name (takeout), when recorded.
    pub customer_name: Option<String>,
    /// The staff urgency flag.
    pub urgent: bool,
    /// Age since placement, in the staff language.
    pub age_text: String,
    /// Age escalation class: "", "age-warn", "age-late".
    pub age_class: &'static str,
    /// The order's kitchen-target lines only.
    pub lines: Vec<KdsLine>,
    /// The kitchen's advance action, when it has one.
    pub action: Option<KdsAction>,
    /// Dine-in ready today: serving is the service area's
    /// move, so the card shows the hand-off chip instead of
    /// a button.
    pub with_service: bool,
    /// Takeout ready: waiting for the service hand-over.
    pub ready_chip: bool,
    /// The proven preparation time (ready cards).
    pub prep_text: Option<String>,
    /// The order is in a cancellable status.
    pub can_cancel: bool,
    /// The card can raise the new-order alert (UX-K1): today's
    /// Placed column only, never a leftover.
    pub alert: bool,
    /// A dine-in leftover: the card can close it as served
    /// (UW1-73), whatever open status it was left in.
    pub can_mark_served: bool,
}

/// The kitchen display page. It stands alone (no staff
/// sidebar): a kitchen screen shows the board, the whole
/// board, and nothing but the board.
#[derive(Template)]
#[template(path = "staff/pages/kitchen.html")]
pub struct KitchenTemplate {
    /// Fingerprint query value for first-party CSS/JS URLs.
    pub asset_version: String,
    /// The resolved staff strings (W3 catalogue).
    pub text: crate::staff_text::StaffText,
    /// The signed-in staff member's display name.
    pub staff_name: String,
    /// The working branch's display name.
    pub branch_name: String,
    /// A refusal carried over a redirect, when any.
    pub page_error: Option<String>,
    /// Placed column, urgent first then oldest first.
    pub placed: Vec<KdsCard>,
    /// Cooking column, urgent first then oldest first.
    pub cooking: Vec<KdsCard>,
    /// Ready column (takeout), urgent first then oldest.
    pub ready: Vec<KdsCard>,
    /// Open orders from before the current business
    /// day (HTMX build): the leftovers strip's cards.
    pub leftovers: Vec<KdsCard>,
    /// Leftover cards NOT rendered (the strip caps at 100
    /// so a pathological backlog cannot bloat the board
    /// past the CSRF middleware's page budget).
    pub leftovers_hidden: i64,
    /// UX-K3: the all-day counts (today's Placed + Cooking
    /// kitchen lines per item, most first); empty hides the
    /// strip.
    pub all_day: Vec<crate::services::all_day::AllDayCount>,
    /// The warnings while the kitchen printer is not printing;
    /// empty otherwise.
    pub print_trouble: Vec<String>,
}

/// The KDS board fragment (HTMX build): the columns,
/// the portrait tabs and the leftovers strip, swapped
/// in place on the board's poll and after every card
/// action.
#[derive(Template)]
#[template(path = "staff/parts/kds_board.html")]
pub struct KdsBoardTemplate {
    /// The resolved staff strings (W3 catalogue).
    pub text: crate::staff_text::StaffText,
    /// A refusal from the action just attempted.
    pub page_error: Option<String>,
    /// Placed column.
    pub placed: Vec<KdsCard>,
    /// Cooking column.
    pub cooking: Vec<KdsCard>,
    /// Ready column.
    pub ready: Vec<KdsCard>,
    /// Leftovers from before the business day.
    pub leftovers: Vec<KdsCard>,
    /// Leftover cards NOT rendered (the strip caps at 100
    /// so a pathological backlog cannot bloat the board
    /// past the CSRF middleware's page budget).
    pub leftovers_hidden: i64,
    /// UX-K3: the all-day counts (today's Placed + Cooking
    /// kitchen lines per item, most first); empty hides the
    /// strip.
    pub all_day: Vec<crate::services::all_day::AllDayCount>,
    /// The warnings while the kitchen printer is not printing;
    /// empty otherwise.
    pub print_trouble: Vec<String>,
}
