//! Template structs for the staff orders (floor) page.

use askama::Template;

use crate::views::staff::items::SelectOption;

/// One order row on the floor page.
pub struct StaffOrderRowView {
    /// ``Staff entry · <name>`` for counter-entered
    /// orders; None for phone orders.
    pub entered_by_label: Option<String>,
    /// Order ID.
    pub id: i64,
    /// "Dine-in" or "Takeout".
    pub kind_label: String,
    /// Table label (dine-in) or pickup number (takeout);
    /// "-" when neither applies.
    pub place_label: String,
    /// Current status.
    pub status: String,
    /// Badge modifier (the EC state classes).
    pub status_class: &'static str,
    /// Formatted total.
    pub total_text: String,
    /// Placement time as JST text.
    pub time_text: String,
    /// The next status this order may advance to, with its
    /// button label; None when the order is final.
    pub next: Option<(String, String)>,
    /// Whether a cancel action is offered.
    pub can_cancel: bool,
    /// Takeout payment state (RP-08): "Prepaid" for a
    /// KOMOJU order, "Pay at pickup" for a pickup order;
    /// None for dine-in rows, which carry no badge.
    pub payment_label: Option<String>,
    /// Badge modifier for the payment label (the settled
    /// state wears the public/delivered tint).
    pub payment_class: &'static str,
    /// Failed print jobs attached to this order (Session 3):
    /// shown as a warning badge with a reprint button.
    pub failed_jobs: Vec<i64>,
    /// The order carries the staff urgency flag (W7).
    pub urgent: bool,
    /// The preparation time the status history proves
    /// (W7), e.g. "12 min"; None while unproven.
    pub prep_text: Option<String>,
    /// Whether advancing this order collects a pay-at-
    /// pickup payment (design section 5.4): the advance
    /// form then asks for the method and tendered amount.
    pub needs_pickup_payment: bool,
}

/// The staff orders page: today's orders with kind / status /
/// table filters and the status-advance actions.
#[derive(Template)]
#[template(path = "staff/pages/orders.html")]
pub struct StaffOrdersTemplate {
    /// Fingerprint query value for first-party CSS/JS URLs.
    pub asset_version: String,
    /// The resolved staff strings (W3): the shared layout
    /// renders its chrome from the catalogue.
    pub text: crate::staff_text::StaffText,
    /// The signed-in staff member's display name (layout).
    pub staff_name: String,
    /// Whether the sidebar shows the Counter Entry link (the signed-in member holds the order_update permission).
    pub can_counter_entry: bool,
    /// Whether the sidebar shows the Printers link (the signed-in member holds the settings permission).
    pub can_settings: bool,
    /// Which gated sections the layout shows this member (W2; see NavAccess).
    pub nav_access: super::NavAccess,
    /// Sidebar section key for the layout's active nav state.
    pub nav: &'static str,
    /// The working branch (W1): the layout switcher's
    /// current value.
    pub branch_id: i64,
    /// The active branches (W1): the layout switcher
    /// renders only when this holds more than one.
    pub branches: Vec<crate::models::branch::BranchOption>,
    /// Kind filter options ("", dine_in, takeout).
    pub kind_options: Vec<SelectOption>,
    /// Status filter options.
    pub status_options: Vec<SelectOption>,
    /// Table filter options (table session IDs + labels).
    pub table_options: Vec<SelectOption>,
    /// The current kind filter value (form echo).
    pub kind_value: String,
    /// The current status filter value (form echo).
    pub status_value: String,
    /// The current table filter value (form echo).
    pub table_value: String,
    /// The active free-text search (W7).
    pub q_value: String,
    /// The filtered rows, newest first.
    pub rows: Vec<StaffOrderRowView>,
    /// A page-level error (e.g. an illegal transition).
    pub page_error: Option<String>,
    /// Open payment alerts (M7): captures that could not be
    /// applied, awaiting a staff check + provider refund.
    pub payment_alerts: Vec<PaymentAlertRow>,
    /// Failed print jobs across all orders (Session 3): the
    /// floor's printing alert.
    pub failed_print_jobs: Vec<FailedPrintRow>,
    /// In-flight print jobs (pending/claimed, Batch 3b):
    /// paper the floor is still waiting on.
    pub inflight_print_jobs: Vec<InFlightPrintRow>,
    /// Open staff calls from tables (the call-staff alert),
    /// rendered in the same alert pattern as print failures.
    pub open_calls: Vec<OpenCallView>,
    /// The list pager (Batch 5).
    pub pager: crate::pagination::Pager,
}

/// One open payment alert on the floor screen (M7).
pub struct PaymentAlertRow {
    /// Alert ID (the resolve form target).
    pub id: i64,
    /// The payment concerned, as text (row ID + method +
    /// amount).
    pub payment_text: String,
    /// Human-readable problem label.
    pub reason_text: String,
    /// The alert detail recorded with the refusal.
    pub detail: String,
    /// When the alert was raised, as JST text.
    pub time_text: String,
}

/// One open staff call on the floor screen.
pub struct OpenCallView {
    /// Call ID (the resolve form target).
    pub id: i64,
    /// The calling table's label.
    pub table_label: String,
    /// When the call was placed, as JST text.
    pub time_text: String,
}

/// One failed print job row in the floor alert.
/// One in-flight print job on the orders board (Batch
/// 3b): paper queued or claimed but not yet confirmed.
pub struct InFlightPrintRow {
    /// Job ID.
    pub id: i64,
    /// Where the paper is going.
    pub target: String,
    /// What kind of paper.
    pub kind: String,
    /// The order it belongs to (text, may be "-").
    pub order_text: String,
    /// "pending" or "claimed".
    pub status: String,
    /// Attempts so far.
    pub attempts: i32,
    /// When the job was queued, as JST wall-clock text.
    pub queued_text: String,
}

pub struct FailedPrintRow {
    /// Job ID (reprint form target).
    pub id: i64,
    /// Where the paper should have gone.
    pub target: String,
    /// What kind of paper.
    pub kind: String,
    /// The order it belongs to (text, may be "-").
    pub order_text: String,
    /// Attempts so far.
    pub attempts: i32,
    /// Last error message.
    pub last_error: String,
}
