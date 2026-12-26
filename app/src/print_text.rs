//! Wording of the printed register and refund documents.
//!
//! Printed customer documents and the register report are
//! Japanese by design (spec table L2: receipts and refund
//! slips stay Japanese; the kitchen order slip is English and
//! keeps its own labels in `escpos`). The words live here, in
//! one catalogue, rather than inline in the services (app
//! review M7). `{}` marks a value slot.

/// Report title of a Z-close.
pub const REPORT_CLOSE_TITLE: &str = "精算レシート";
/// Report title of an X-check.
pub const REPORT_CHECK_TITLE: &str = "点検レシート";
/// "Business date {}".
pub const REPORT_BUSINESS_DATE: &str = "営業日 {}";
/// "Recorded at {}".
pub const REPORT_RECORDED_AT: &str = "記録日時 {}";
/// "Staff {}".
pub const REPORT_STAFF: &str = "担当 {}";
/// Opening float row.
pub const REPORT_FLOAT: &str = "つり銭準備金";
/// Cash sales row.
pub const REPORT_CASH_SALES: &str = "現金売上";
/// Cash-in row.
pub const REPORT_CASH_IN: &str = "入金";
/// Cash-out row.
pub const REPORT_CASH_OUT: &str = "出金";
/// Cash refunds row.
pub const REPORT_CASH_REFUNDS: &str = "現金返金";
/// Expected drawer row.
pub const REPORT_EXPECTED: &str = "想定レジ内金額";
/// Counted amount row.
pub const REPORT_COUNTED: &str = "実査金額";
/// Difference row.
pub const REPORT_DIFFERENCE: &str = "差額";
/// Gross sales row.
pub const REPORT_GROSS: &str = "総売上";
/// Refunds row.
pub const REPORT_REFUNDS: &str = "返金";
/// Net sales row.
pub const REPORT_NET: &str = "純売上";
/// Voids, printed for reference (DV-22).
pub const REPORT_VOIDS: &str = "取消(参考)";
/// Card sales row.
pub const REPORT_CARD_SALES: &str = "カード売上";
/// Online payment sales row.
pub const REPORT_ONLINE_SALES: &str = "オンライン決済売上";
/// Square Terminal sales row (phase 5).
pub const REPORT_SQUARE_SALES: &str = "カード(Square)売上";
/// "{}% taxable" rate row.
pub const REPORT_RATE_BASE: &str = "{}%対象";
/// "(tax included {})" line under a rate row.
pub const REPORT_RATE_TAX: &str = "  (内消費税 {})";
/// Denomination breakdown heading.
pub const REPORT_DENOMINATIONS: &str = "金種内訳";
/// "Note: {} open sessions".
pub const REPORT_OPEN_SESSIONS: &str = "注意: 未精算セッション {}件";
/// "Note: {}" (the closing's staff note).
pub const REPORT_NOTE: &str = "備考: {}";
/// A refunded line whose order line no longer exists.
pub const REFUND_DELETED_ITEM: &str = "(削除された商品)";
/// Refund slip line for one payment's part of a split void.
pub const REFUND_VOID_SHARE: &str = "会計取消（この支払い分）";
/// Refund slip method: cash.
pub const REFUND_METHOD_CASH: &str = "現金";
/// Refund slip method: card.
pub const REFUND_METHOD_CARD: &str = "カード";
/// Refund slip method: anything else.
pub const REFUND_METHOD_OTHER: &str = "お支払い";

/// Fills the one `{}` slot of a printed string.
pub fn fill(template: &str, value: impl std::fmt::Display) -> String {
    template.replacen("{}", &value.to_string(), 1)
}
