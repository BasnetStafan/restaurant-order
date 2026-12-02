//! Template structs for the customer bill page (Session 5).

use askama::Template;

/// One itemised line on the bill.
pub struct BillLineView {
    /// Item name (snapshot).
    pub name: String,
    /// "Group: Value / ..." text ("" when none).
    pub options_text: String,
    /// Quantity.
    pub quantity: i32,
    /// Formatted line total (gross, before the line's
    /// item discount).
    pub line_total_text: String,
    /// The line's item discount line, when discounted.
    pub discount_text: Option<String>,
}

/// One order round on the bill.
pub struct BillOrderView {
    /// Order ID.
    pub id: i64,
    /// Localised status label.
    pub status_label: String,
    /// Its lines.
    pub lines: Vec<BillLineView>,
    /// Formatted order total.
    pub total_text: String,
}

/// One recorded payment on the bill.
pub struct PaymentView {
    /// Method label (localised).
    pub method_label: String,
    /// Formatted amount.
    pub amount_text: String,
    /// Status label (localised).
    pub status_label: String,
}

/// The bill page: states open / bill_requested / closed.
#[derive(Template)]
#[template(path = "customer/pages/bill.html")]
pub struct BillTemplate {
    /// Fingerprint query value for first-party CSS/JS URLs.
    pub asset_version: String,
    /// English mode flag.
    pub en: bool,
    /// String set for the page chrome.
    pub t: crate::customer_text::UiText,
    /// The bound table's label.
    pub table_label: String,
    /// Cart line count for the header.
    pub cart_count: i64,
    /// Footer data (shop profile + page links).
    pub chrome: crate::views::customer::CustomerChrome,
    /// Session status: open / bill_requested / closed.
    pub state: String,
    /// Itemised order rounds (cancelled excluded).
    pub orders: Vec<BillOrderView>,
    /// (rate label, subtotal text, tax text) rows.
    pub tax_rows: Vec<(String, String, String)>,
    /// Formatted grand total.
    pub total_text: String,
    /// Formatted gross subtotal, when any discount
    /// applies (the summary then shows the discount).
    pub subtotal_text: Option<String>,
    /// The bill discount line, when one applies.
    pub bill_discount_text: Option<String>,
    /// Recorded payments.
    pub payments: Vec<PaymentView>,
    /// Formatted captured total.
    pub paid_text: String,
    /// Formatted remaining balance.
    pub remaining_text: String,
    /// Remaining balance in yen (pay form default).
    pub remaining_yen: i64,
    /// Whether KOMOJU payments are configured.
    pub komoju_available: bool,
    /// A refusal/notice message.
    pub message: Option<String>,
    /// Whether the customer has chosen to pay at the
    /// register (the page then leads with that state).
    pub register_intent: bool,
}
