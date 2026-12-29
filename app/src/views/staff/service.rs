//! Template struct for the service view (W7): the floor
//! staff's focused page — takeout orders ready for
//! pickup, dine-in orders to serve, what was just
//! served, and the open staff calls.

use askama::Template;

/// UX-K5: one table's unhandled work on the service view —
/// its open calls and its dine-in orders to serve, in one
/// card (W4-R2).
#[derive(Debug, Clone)]
pub struct TableCard {
    /// The table's label.
    pub table_label: String,
    /// The card's summary after the label, e.g.
    /// "Serve 2 · Call: Water" (staff language).
    pub summary: String,
    /// The table's open calls, oldest first.
    pub calls: Vec<super::orders::OpenCallView>,
    /// The table's orders to serve, oldest first.
    pub orders: Vec<ServiceRow>,
}

/// One order row of the service view.
#[derive(Debug, Clone)]
pub struct ServiceRow {
    /// Order ID.
    pub id: i64,
    /// Table label or pickup number.
    pub place_label: String,
    /// Customer name (takeout), when recorded.
    pub customer_name: Option<String>,
    /// The order's lines as one summary ("2x Ramen, 1x Gyoza").
    pub items_text: String,
    /// How long the order has waited in its current
    /// state, in the staff language.
    pub age_text: String,
    /// The staff urgency flag.
    pub urgent: bool,
    /// A dine-in order the kitchen has marked ready: the row
    /// carries the chip and raises the alert (UW1-78, 79).
    pub ready_to_serve: bool,
    /// Nothing for the kitchen: the floor prepares and serves
    /// the order, so it is listed from placement (CF-D5).
    pub from_counter: bool,
    /// The order's status: the button is drawn for it and
    /// posts it back.
    pub status: String,
    /// The status the row's button moves the order to.
    pub next: &'static str,
    /// The row raises the new-work alert (UX-K1).
    pub alert: bool,
    /// The refusal of the action just tried on this order.
    pub refusal: super::orders::RowRefusal,
    /// Payment label (takeout): pay at pickup.
    pub payment_label: Option<String>,
    /// A pay-at-pickup order: the hand-over collects the
    /// money, so the form carries method + tendered.
    pub needs_pickup_payment: bool,
    /// A ready, unpaid takeout order the signed-in register
    /// admin may comp ("Remove from bill", DV-3).
    pub can_comp: bool,
    /// The proven preparation time, when the history
    /// yields one.
    pub prep_text: Option<String>,
    /// When the order was placed / served, as JST text.
    pub time_text: String,
    /// The amount due at pickup, formatted (HTMX
    /// build, audit §3.6): pickup rows lead with it.
    pub due_text: String,
    /// The amount due in yen (the change-due readout's
    /// collect figure; the server re-validates the
    /// tendered amount when the pickup is recorded).
    pub due_yen: i64,
}

/// The service board fragment (HTMX build): the calls,
/// pickup, serve and served sections, swapped in place
/// on the board poll and after every action.
#[derive(Template)]
#[template(path = "staff/parts/service_board.html")]
pub struct ServiceBoardTemplate {
    /// The resolved staff strings (W3 catalogue).
    pub text: crate::staff_text::StaffText,
    /// A refusal from the action just attempted.
    pub page_error: Option<String>,
    /// Takeout orders ready for pickup.
    pub pickups: Vec<ServiceRow>,
    /// Whether the pickup table shows (RS-05): the branch
    /// takes takeout, or a takeout order is still waiting.
    pub show_pickups: bool,
    /// UX-K5: one card per table (calls and orders to
    /// serve), the oldest unhandled event first.
    pub tables: Vec<TableCard>,
    /// Dine-in orders of earlier days with nothing for the
    /// kitchen, still open: only this screen shows them.
    pub leftovers: Vec<ServiceRow>,
    /// The latest dine-in orders served today.
    pub just_served: Vec<ServiceRow>,
}

/// The service view page (admin chrome; nav "service").
#[derive(Template)]
#[template(path = "staff/pages/service.html")]
pub struct ServiceTemplate {
    /// Fingerprint query value for first-party CSS/JS URLs.
    pub asset_version: String,
    /// The resolved staff strings (W3 catalogue).
    pub text: crate::staff_text::StaffText,
    /// The signed-in staff member's display name (layout).
    pub staff_name: String,
    /// Layout: the register link's gate.
    pub can_counter_entry: bool,
    /// Layout: the settings links' gate.
    pub can_settings: bool,
    /// Layout: which gated sections show (W2).
    pub nav_access: super::NavAccess,
    /// Sidebar section key for the layout's active state.
    pub nav: &'static str,
    /// The working branch (layout switcher).
    pub branch_id: i64,
    /// The active branches (layout switcher).
    pub branches: Vec<crate::models::branch::BranchOption>,
    /// A refusal carried over a redirect, when any.
    pub page_error: Option<String>,
    /// Takeout orders ready for pickup, oldest first.
    pub pickups: Vec<ServiceRow>,
    /// Whether the pickup table shows (RS-05): the branch
    /// takes takeout, or a takeout order is still waiting.
    pub show_pickups: bool,
    /// UX-K5: one card per table — its open calls and its
    /// dine-in orders cooking or ready (service marks them served),
    /// the oldest unhandled event first.
    pub tables: Vec<TableCard>,
    /// Dine-in orders of earlier days with nothing for the
    /// kitchen, still open: only this screen shows them.
    pub leftovers: Vec<ServiceRow>,
    /// The latest dine-in orders served today (max 10).
    pub just_served: Vec<ServiceRow>,
}
