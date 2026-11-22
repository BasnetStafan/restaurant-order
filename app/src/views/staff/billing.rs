//! Template structs for the staff billing screens.

use askama::Template;

/// One billable session row on the billing list.
pub struct BillingRow {
    /// Table session ID (detail link).
    pub session_id: i64,
    /// Table label.
    pub table_label: String,
    /// Session status (open / bill_requested / closed).
    pub state: String,
    /// Badge modifier (the EC payment classes).
    pub state_class: &'static str,
    /// Formatted bill total.
    pub total_text: String,
    /// Formatted captured total.
    pub paid_text: String,
    /// Formatted remaining balance.
    pub remaining_text: String,
    /// "Paying at register" when the customer chose the
    /// counter from the bill page, else empty.
    pub register_note: String,
}

/// The billing list: live sessions with a bill.
#[derive(Template)]
#[template(path = "staff/pages/billing.html")]
pub struct BillingListTemplate {
    /// Fingerprint query value for first-party CSS/JS URLs.
    pub asset_version: String,
    /// The signed-in staff member's display name (layout).
    pub staff_name: String,
    /// Whether the sidebar shows the Counter Entry link (the signed-in member holds the order_update permission).
    pub can_counter_entry: bool,
    /// Whether the sidebar shows the Printers link (the signed-in member holds the settings permission).
    pub can_settings: bool,
    /// Sidebar section key for the layout's active nav state.
    pub nav: &'static str,
    /// The rows.
    pub rows: Vec<BillingRow>,
    /// A page-level error carried over a redirect.
    pub page_error: Option<String>,
    /// The list pager (Batch 5).
    pub pager: crate::pagination::Pager,
}

/// The billing detail for one session.
#[derive(Template)]
#[template(path = "staff/pages/billing_detail.html")]
pub struct BillingDetailTemplate {
    /// Fingerprint query value for first-party CSS/JS URLs.
    pub asset_version: String,
    /// The signed-in staff member's display name (layout).
    pub staff_name: String,
    /// Whether the sidebar shows the Counter Entry link (the signed-in member holds the order_update permission).
    pub can_counter_entry: bool,
    /// Whether the sidebar shows the Printers link (the signed-in member holds the settings permission).
    pub can_settings: bool,
    /// Sidebar section key for the layout's active nav state.
    pub nav: &'static str,
    /// Table session ID.
    pub session_id: i64,
    /// Table label.
    pub table_label: String,
    /// Session status.
    pub state: String,
    /// Itemised lines across the session's orders:
    /// preformatted "name ×qty — total" strings with option
    /// sub-lines joined by " / ".
    pub lines: Vec<String>,
    /// (rate, subtotal, tax) formatted rows.
    pub tax_rows: Vec<(String, String, String)>,
    /// Formatted grand total.
    pub total_text: String,
    /// (method, amount, status, time, tendered/change
    /// detail) payment rows; the detail is set for cash
    /// payments that recorded a tendered amount.
    pub payments: Vec<(String, String, String, String, Option<String>)>,
    /// Formatted total tendered across captured cash
    /// payments, when any recorded a tendered amount.
    pub tendered_text: Option<String>,
    /// Formatted total change across captured payments,
    /// when any change is due back to the customer.
    pub change_text: Option<String>,
    /// Formatted captured total.
    pub paid_text: String,
    /// Formatted remaining balance.
    pub remaining_text: String,
    /// Remaining balance in yen (cash form hint).
    pub remaining_yen: i64,
    /// What the counter would record right now: the
    /// remaining balance minus what live phone payments
    /// already cover (M3), formatted.
    pub collect_text: String,
    /// The same, in yen (form guards).
    pub collect_yen: i64,
    /// A note naming the amount being paid by phone, when
    /// a phone payment is in flight.
    pub pending_text: Option<String>,
    /// The pay-at-the-register intent line ("Paying at
    /// register - ..."), when the customer chose it.
    pub register_text: Option<String>,
    /// A page-level error carried over a redirect.
    pub page_error: Option<String>,
    /// A page-level confirmation carried over a redirect
    /// (the change to return after a cash payment).
    pub page_notice: Option<String>,
    /// The session's newest receipt job, when one exists:
    /// the closed page's Reprint receipt action re-queues
    /// it (RP-01).
    pub receipt_job_id: Option<i64>,
}
