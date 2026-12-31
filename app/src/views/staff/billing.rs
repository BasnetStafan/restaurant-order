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
    /// True when the session is waiting for its bill to
    /// be settled (bill_requested): the row leads with it.
    pub bill_requested: bool,
    /// "waiting 12 min" / "waiting 1 h 05" for a
    /// bill-requested row (from the row's last update).
    pub elapsed_text: Option<String>,
}

/// The billing list: live sessions with a bill.
#[derive(Template)]
#[template(path = "staff/pages/billing.html")]
pub struct BillingListTemplate {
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
    /// The rows.
    pub rows: Vec<BillingRow>,
    /// A page-level error carried over a redirect.
    pub page_error: Option<String>,
    /// The list pager (Batch 5).
    pub pager: crate::pagination::Pager,
    /// Summary card: the open balance across unsettled
    /// sessions, formatted (an em dash when the
    /// population is too large to sum honestly).
    pub sum_open_balance: String,
    /// Summary card: the open-balance sub-line.
    pub sum_open_sub: String,
    /// Summary card: how many bills are unsettled.
    pub sum_unsettled_count: i64,
    /// Summary card: the unsettled sub-line.
    pub sum_unsettled_sub: String,
    /// Summary card: today's settled total, formatted.
    pub sum_settled: String,
    /// Summary card: the settled sub-line.
    pub sum_settled_sub: String,
    /// Whether settled (closed) sessions are shown.
    pub show_settled: bool,
    /// The toggle link's href (flips `settled`).
    pub settled_href: String,
    /// True when the floor tiles are the showing view
    /// (the default); false for the session list.
    pub view_tiles: bool,
    /// The floor tiles (built only in tiles view).
    pub tiles: Vec<BillingTile>,
    /// The view toggle's tiles href.
    pub tiles_href: String,
    /// The view toggle's list href.
    pub list_href: String,
}

/// One phone of the visit on the S-12 Phones panel (KR-1).
#[derive(Clone)]
pub struct BillPhoneView {
    /// Its number within the visit (the remove route's key).
    pub phone_no: i32,
    /// "Phone n".
    pub label: String,
    /// "Joined 19:40".
    pub joined_text: String,
    /// "Removed" / "Reset" once ended; None while live.
    pub state_text: Option<String>,
}

/// One table on the billing floor: its live state at a
/// glance. Free tables carry no session; occupied and
/// bill-requested tiles link straight to the bill.
pub struct BillingTile {
    /// Dining table ID (the rearrange mode's save key).
    pub table_id: i64,
    /// Table label.
    pub table_label: String,
    /// "N seats", when the table's seats are recorded.
    pub seats_text: Option<String>,
    /// "free" | "occupied" | "bill" (style hook).
    pub status: &'static str,
    /// The status line in the staff language.
    pub status_label: String,
    /// The open session's total (occupied/bill only).
    pub total_text: Option<String>,
    /// Time since the session opened (occupied/bill only).
    pub elapsed_text: Option<String>,
    /// The bill's session (occupied/bill only).
    pub session_id: Option<i64>,
    /// "{n} phones" at the live visit (KR-1).
    pub phones_text: Option<String>,
    /// "New phone · 19:40" when a phone joined late (TQ-2).
    pub new_phone_text: Option<String>,
    /// "Blocked attempt · 19:05": a refused attempt at this table
    /// today (TA-10), free tables included.
    pub blocked_text: Option<String>,
    /// The "Inactive" mark of a table deactivated while its
    /// visit is still to be paid; None on every other tile.
    pub inactive_text: Option<String>,
    /// A free table whose QR stopped with its paid bill.
    pub qr_used: bool,
}

/// The billing floor tiles (HTMX build): the fragment
/// the view toggle swaps in.
#[derive(Template)]
#[template(path = "staff/parts/billing_tiles.html")]
pub struct BillingTilesTemplate {
    /// The resolved staff strings (the rearrange bar).
    pub text: crate::staff_text::StaffText,
    /// The floor tiles.
    pub tiles: Vec<BillingTile>,
    /// Area access (the empty floor's Add a table link).
    pub nav_access: super::NavAccess,
}

/// The billing list's rows region (HTMX build): the
/// fragment the settled toggle and the pager swap.
#[derive(Template)]
#[template(path = "staff/parts/billing_rows.html")]
pub struct BillingRowsTemplate {
    /// The staff text catalogue (UX-X7 empty states).
    pub text: crate::staff_text::StaffText,
    /// The rows.
    pub rows: Vec<BillingRow>,
    /// A page-level error carried over a redirect.
    pub page_error: Option<String>,
    /// The list pager.
    pub pager: crate::pagination::Pager,
    /// Whether settled (closed) sessions are shown.
    pub show_settled: bool,
    /// The toggle link's href (flips `settled`).
    pub settled_href: String,
}

/// The billing detail's body (HTMX build): everything
/// below the page head — summary, items, payments,
/// discount, refunds and the action sections — swapped
/// as one fragment after a payment or a discount save.
#[derive(Template)]
#[template(path = "staff/parts/bill_body.html")]
pub struct BillingBodyTemplate {
    /// The resolved staff strings (the discount block).
    pub text: crate::staff_text::StaffText,
    /// Table session ID.
    pub session_id: i64,
    /// Session status.
    pub state: String,
    /// Session status as a staff-facing label.
    pub state_label: String,
    /// Itemised lines across the session's orders.
    pub lines: Vec<String>,
    /// The visit's phones (KR-1, the Phones panel); empty when
    /// none joined or the visit is closed.
    pub phones: Vec<BillPhoneView>,
    /// (rate, subtotal, tax) formatted rows.
    pub tax_rows: Vec<(String, String, String)>,
    /// Formatted grand total.
    pub total_text: String,
    /// (method, amount, status, time, detail) rows.
    pub payments: Vec<(String, String, String, String, Option<String>)>,
    /// Formatted total tendered, when any.
    pub tendered_text: Option<String>,
    /// Formatted total change, when any.
    pub change_text: Option<String>,
    /// The catalogue's no-change line, when an exact
    /// cash payment was recorded (change of zero).
    pub no_change_text: Option<String>,
    /// The catalogue's no-change line for the payment
    /// form's live readout (always carried).
    pub no_change_label: String,
    /// The catalogue's change label for the change
    /// block and the payment form's live readout.
    pub change_label: String,
    /// Formatted captured total.
    pub paid_text: String,
    /// Formatted remaining balance.
    pub remaining_text: String,
    /// Remaining balance in yen.
    pub remaining_yen: i64,
    /// What the counter would record right now.
    pub collect_text: String,
    /// The same, in yen.
    pub collect_yen: i64,
    /// Whether Square terminal payments are configured:
    /// the bill page then offers "Send to terminal".
    pub square_configured: bool,
    /// Pending Square payments as (payment id, amount):
    /// while any exist, the pay panel is replaced by the
    /// terminal waiting panel.
    pub square_pending: Vec<(i64, String)>,
    /// What a Square payment would collect right now:
    /// the remaining balance minus in-flight Square amounts.
    pub square_collect_yen: i64,
    /// The pay-at-the-register intent line, when set.
    pub register_text: Option<String>,
    /// The session's newest receipt job, when one exists.
    pub receipt_job_id: Option<i64>,
    /// Whether a formal receipt was already issued for
    /// this session (the form warns the next prints as a
    /// reissue).
    pub formal_issued: bool,
    /// Whether the member holds register_admin.
    pub can_refund: bool,
    /// Whether the session's bill was voided.
    pub session_voided: bool,
    /// The refund panel's payment rows.
    pub refund_payments: Vec<RefundPaymentView>,
    /// Open payment alerts of this bill (phase 5): the alert
    /// id and its staff sentence, prefixed with the payment
    /// number.
    pub payment_alerts: Vec<(i64, String)>,
    /// The refund panel's returnable lines.
    pub refund_lines: Vec<RefundLineView>,
    /// Refund history rows.
    pub refunds: Vec<(String, String, String, String)>,
    /// Whether the member may set discounts now.
    pub can_discount: bool,
    /// The current bill discount summary, when set.
    pub bill_discount_text: Option<String>,
    /// Current discount kind for the form.
    pub discount_kind: String,
    /// Current discount entered value.
    pub discount_value: String,
    /// Current discount label.
    pub discount_label: String,
    /// Served / ready orders a register admin may comp
    /// ("Remove from bill", DV-3): (order id, summary).
    /// Empty when the member lacks register_admin, the bill
    /// has a payment, or the session is closed or voided.
    pub comp_orders: Vec<(i64, String)>,
}

impl BillingBodyTemplate {
    /// Builds the body fragment's view from a built
    /// detail page.
    pub fn from_detail(t: &BillingDetailTemplate) -> Self {
        Self {
            text: t.text.clone(),
            session_id: t.session_id,
            state: t.state.clone(),
            state_label: t.state_label.clone(),
            lines: t.lines.clone(),
            phones: t.phones.clone(),
            tax_rows: t.tax_rows.clone(),
            total_text: t.total_text.clone(),
            payments: t.payments.clone(),
            tendered_text: t.tendered_text.clone(),
            change_text: t.change_text.clone(),
            no_change_text: t.no_change_text.clone(),
            no_change_label: t.no_change_label.clone(),
            change_label: t.change_label.clone(),
            paid_text: t.paid_text.clone(),
            remaining_text: t.remaining_text.clone(),
            remaining_yen: t.remaining_yen,
            collect_text: t.collect_text.clone(),
            collect_yen: t.collect_yen,
            square_configured: t.square_configured,
            square_pending: t.square_pending.clone(),
            square_collect_yen: t.square_collect_yen,
            register_text: t.register_text.clone(),
            receipt_job_id: t.receipt_job_id,
            formal_issued: t.formal_issued,
            can_refund: t.can_refund,
            session_voided: t.session_voided,
            refund_payments: t.refund_payments.clone(),
            payment_alerts: t.payment_alerts.clone(),
            refund_lines: t.refund_lines.clone(),
            refunds: t.refunds.clone(),
            can_discount: t.can_discount,
            bill_discount_text: t.bill_discount_text.clone(),
            discount_kind: t.discount_kind.clone(),
            discount_value: t.discount_value.clone(),
            discount_label: t.discount_label.clone(),
            comp_orders: t.comp_orders.clone(),
        }
    }
}

/// One payment on the billing detail's refund panel:
/// its refundable remainder, or why it cannot be
/// refunded (the online guard renders disabled with its
/// reason, design section 2.3).
#[derive(Debug, Clone)]
pub struct RefundPaymentView {
    /// Payment ID (the refund form's value).
    pub id: i64,
    /// Method label.
    pub method: String,
    /// Formatted captured amount.
    pub amount_text: String,
    /// Formatted refundable remainder.
    pub remainder_text: String,
    /// Whether a refund may be started against it.
    pub refundable: bool,
    /// Why not, when it may not.
    pub disabled_reason: Option<String>,
}

/// One returnable line on the billing detail's refund
/// panel.
#[derive(Debug, Clone)]
pub struct RefundLineView {
    /// Order line ID (the form field's suffix).
    pub order_item_id: i64,
    /// "Name ×qty — total" text.
    pub text: String,
    /// Units not yet returned.
    pub max_quantity: i32,
}

/// The billing detail for one session.
#[derive(Template)]
#[template(path = "staff/pages/billing_detail.html")]
pub struct BillingDetailTemplate {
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
    /// Table session ID.
    pub session_id: i64,
    /// Table label.
    pub table_label: String,
    /// Session status.
    pub state: String,
    /// Session status as a staff-facing label.
    pub state_label: String,
    /// Itemised lines across the session's orders:
    /// preformatted "name ×qty — total" strings with option
    /// sub-lines joined by " / ".
    pub lines: Vec<String>,
    /// The visit's phones (KR-1, the Phones panel); empty when
    /// none joined or the visit is closed.
    pub phones: Vec<BillPhoneView>,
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
    /// The catalogue's no-change line, when an exact
    /// cash payment was recorded (change of zero).
    pub no_change_text: Option<String>,
    /// The catalogue's no-change line for the payment
    /// form's live readout (always carried).
    pub no_change_label: String,
    /// The catalogue's change label for the change
    /// block and the payment form's live readout.
    pub change_label: String,
    /// Formatted captured total.
    pub paid_text: String,
    /// Formatted remaining balance.
    pub remaining_text: String,
    /// Remaining balance in yen (cash form hint).
    pub remaining_yen: i64,
    /// What the counter would record right now: the
    /// remaining balance, formatted.
    pub collect_text: String,
    /// The same, in yen (form guards).
    pub collect_yen: i64,
    /// Whether Square terminal payments are configured:
    /// the bill page then offers "Send to terminal".
    pub square_configured: bool,
    /// Pending Square payments as (payment id, amount):
    /// while any exist, the pay panel is replaced by the
    /// terminal waiting panel.
    pub square_pending: Vec<(i64, String)>,
    /// What a Square payment would collect right now:
    /// the remaining balance minus in-flight Square amounts.
    pub square_collect_yen: i64,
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
    /// Whether a formal receipt was already issued for
    /// this session.
    pub formal_issued: bool,
    /// Whether the signed-in member holds register_admin
    /// (the refund/void actions render only for them).
    pub can_refund: bool,
    /// Whether the session's bill was voided.
    pub session_voided: bool,
    /// The refund panel's payment rows.
    pub refund_payments: Vec<RefundPaymentView>,
    /// Open payment alerts of this bill (phase 5): the alert
    /// id and its staff sentence, prefixed with the payment
    /// number.
    pub payment_alerts: Vec<(i64, String)>,
    /// The refund panel's returnable lines.
    pub refund_lines: Vec<RefundLineView>,
    /// Refund history rows: (kind, amount, reason, time).
    pub refunds: Vec<(String, String, String, String)>,
    /// Whether the signed-in member may set discounts
    /// (order_update) and the session state allows it.
    pub can_discount: bool,
    /// The current bill discount summary, when one is set.
    pub bill_discount_text: Option<String>,
    /// Current discount kind for the form ("" when unset).
    pub discount_kind: String,
    /// Current discount entered value for the form.
    pub discount_value: String,
    /// Current discount label for the form.
    pub discount_label: String,
    /// Served / ready orders a register admin may comp
    /// ("Remove from bill", DV-3): (order id, summary).
    /// Empty when the member lacks register_admin, the bill
    /// has a payment, or the session is closed or voided.
    pub comp_orders: Vec<(i64, String)>,
}

/// One line on the receipt preview: the item name with
/// its option sub-line, quantity, and gross amount —
/// the paper receipt's line shape.
#[derive(Debug, Clone)]
pub struct ReceiptLine {
    /// "name ×qty".
    pub title: String,
    /// The chosen options, joined; empty when none.
    pub options_text: String,
    /// The item discount sub-line; empty when none.
    pub discount_text: String,
    /// The formatted gross line amount.
    pub amount_text: String,
}

/// The receipt preview page: the bill rendered as the
/// customer-facing document (shop profile, itemised
/// lines, per-rate tax breakdown, payments), printable
/// at 80mm or A4 from the browser.
#[derive(Template)]
#[template(path = "staff/pages/bill_receipt.html")]
pub struct BillReceiptTemplate {
    /// Fingerprint query value for first-party CSS/JS URLs.
    pub asset_version: String,
    /// The resolved staff strings (W3).
    pub text: crate::staff_text::StaffText,
    /// The signed-in staff member's display name (layout).
    pub staff_name: String,
    /// Whether the sidebar shows the Counter Entry link.
    pub can_counter_entry: bool,
    /// Whether the sidebar shows the Printers link.
    pub can_settings: bool,
    /// Which gated sections the layout shows this member.
    pub nav_access: super::NavAccess,
    /// Sidebar section key for the layout's active state.
    pub nav: &'static str,
    /// The working branch (W1).
    pub branch_id: i64,
    /// The active branches (W1).
    pub branches: Vec<crate::models::branch::BranchOption>,
    /// Back link to the billing detail.
    pub back_href: String,
    /// The shop's display name (profile).
    pub shop_name: String,
    /// The shop's address (profile); empty when unset.
    pub shop_address: String,
    /// The shop's phone (profile); empty when unset.
    pub shop_phone: String,
    /// The invoice registration number (profile);
    /// empty when the shop is not a qualified issuer.
    pub invoice_number: String,
    /// Table label for the session.
    pub table_label: String,
    /// When the bill was paid (JST); the present time while
    /// it is not.
    pub issued_text: String,
    /// Whether the bill is paid: headed as a receipt, before
    /// that as a bill slip.
    pub settled: bool,
    /// Whether the bill was voided: marked so, with no thanks
    /// and nothing to print or save.
    pub voided: bool,
    /// Whether any line is at the reduced rate (the ※ note).
    pub has_reduced: bool,
    /// Units on the bill, for the subtotal row.
    pub pieces: i64,
    /// Formatted subtotal before the bill discount.
    pub subtotal_text: String,
    /// The itemised lines.
    pub lines: Vec<ReceiptLine>,
    /// (rate, base, tax) formatted tax rows.
    pub tax_rows: Vec<(String, String, String)>,
    /// The bill discount row (name with its label, amount);
    /// None when there is none.
    pub bill_discount: Option<(String, String)>,
    /// Formatted grand total.
    pub total_text: String,
    /// (method label, amount) captured payment rows.
    pub payments: Vec<(String, String)>,
    /// Formatted tendered total (cash), when recorded.
    pub tendered_text: Option<String>,
    /// Formatted change total, when any is due back.
    pub change_text: Option<String>,
    /// Formatted captured total.
    pub paid_text: String,
    /// Formatted remaining balance.
    pub remaining_text: String,
    /// The remaining balance in yen (0 hides the row).
    pub remaining_yen: i64,
}
