//! Template structs for the sales report pages (register
//! programme Phase 6, design section 6).

use askama::Template;

use crate::pricing::display_price;
use crate::repositories::report_repository as repo;

/// Formats a yen amount for the report tables.
fn yen(amount: i64) -> String {
    display_price(amount)
}

/// One payment-method row on the day view.
pub struct MethodRow {
    /// Display label ('Cash' / 'Card (external)' / 'Online payment').
    pub label: String,
    /// Captured amount, formatted.
    pub amount_text: String,
    /// Captured payment rows.
    pub count: i64,
}

impl MethodRow {
    /// Builds the row from a repository method total.
    pub fn from_total(total: &repo::MethodTotal) -> Self {
        Self {
            label: method_label(&total.method),
            amount_text: yen(total.amount_yen),
            count: total.payment_count,
        }
    }

    /// Builds a row from a closing row's frozen per-method
    /// figure (count unknown on the closing row: shown as 0
    /// and hidden by the template's source note).
    pub fn from_closing(label: &str, amount_yen: i64) -> Self {
        Self {
            label: label.to_string(),
            amount_text: yen(amount_yen),
            count: 0,
        }
    }
}

/// The staff-facing label for a payment method code.
pub fn method_label(method: &str) -> String {
    match method {
        "cash" => crate::staff_text::current().msg_cash.to_string(),
        "card_external" => crate::staff_text::current().msg_card_external.to_string(),
        "komoju" => crate::staff_text::current().msg_online_payment.to_string(),
        other => other.to_string(),
    }
}

/// One tax-rate row on the day view.
pub struct TaxRow {
    /// e.g. "10%".
    pub rate_text: String,
    /// Post-discount base, formatted.
    pub base_text: String,
    /// Tax inside the base, formatted.
    pub tax_text: String,
}

impl TaxRow {
    /// Builds the row from a repository tax base.
    pub fn from_base(base: &repo::TaxRateBase) -> Self {
        Self {
            rate_text: format!("{}%", base.rate_percent),
            base_text: yen(base.base_yen),
            tax_text: yen(base.tax_yen),
        }
    }
}

/// One closing/check row on the day view.
pub struct ClosingRowView {
    /// 'Close (Z)' or 'Check (X)'.
    pub kind_text: String,
    /// When it was recorded, JST.
    pub time_text: String,
    /// Who recorded it.
    pub staff_name: String,
    /// Counted drawer amount, formatted.
    pub counted_text: String,
    /// Expected drawer amount, formatted.
    pub expected_text: String,
    /// counted - expected, formatted.
    pub difference_text: String,
}

impl ClosingRowView {
    /// Builds the row from a register_closings record.
    pub fn from_closing(row: &repo::ClosingRow) -> Self {
        Self {
            kind_text: if row.kind == "close" {
                crate::staff_text::current().msg_close_z.to_string()
            } else {
                crate::staff_text::current().msg_check_x.to_string()
            },
            time_text: crate::views::staff::jst_text(row.created_at),
            staff_name: row.staff_name.clone().unwrap_or_else(|| "-".to_string()),
            counted_text: yen(row.counted_yen),
            expected_text: yen(row.expected_yen),
            difference_text: yen(row.difference_yen),
        }
    }
}

/// The day view: one business date's sales, both from the
/// orders ledger and from the payments ledger (design 6.2).
#[derive(Template)]
#[template(path = "staff/pages/reports_day.html")]
pub struct ReportsDayTemplate {
    /// Fingerprint query value for first-party CSS/JS URLs.
    pub asset_version: String,
    /// The resolved staff strings (W3): the shared layout
    /// renders its chrome from the catalogue.
    pub text: crate::staff_text::StaffText,
    /// The signed-in staff member's display name (layout).
    pub staff_name: String,
    /// Whether the sidebar shows the Counter Entry link.
    pub can_counter_entry: bool,
    /// Whether the sidebar shows the Printers link.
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
    /// The shown date, `YYYY-MM-DD` (date input + links).
    pub date_value: String,
    /// The shown date, long English form.
    pub date_text: String,
    /// Previous business date, `YYYY-MM-DD`.
    pub prev_date: String,
    /// Next business date, `YYYY-MM-DD`.
    pub next_date: String,
    /// True when the date has a Z-close row: the headline
    /// figures are the closing row's frozen values.
    pub is_closed: bool,
    /// Headline gross sales, formatted.
    pub gross_text: String,
    /// Headline refunds, formatted.
    pub refunds_text: String,
    /// Headline net sales, formatted.
    pub net_text: String,
    /// Orders-ledger total (post-discount), formatted.
    pub orders_total_text: String,
    /// Payments-ledger total (captured), formatted.
    pub payments_total_text: String,
    /// Item + order bill discounts of the day, formatted.
    pub discounts_text: String,
    /// Sales by payment method.
    pub method_rows: Vec<MethodRow>,
    /// Per-rate tax rows.
    pub tax_rows: Vec<TaxRow>,
    /// Orders placed that day.
    pub order_count: i64,
    /// Dine-in orders.
    pub dine_in_count: i64,
    /// Takeout orders.
    pub takeout_count: i64,
    /// Counter-entered orders.
    pub counter_entered_count: i64,
    /// Refund rows that day.
    pub refund_count: i64,
    /// The Voids line, when shown.
    pub voids: Option<VoidsLine>,
    /// Average spend per order (orders ledger), formatted.
    pub average_spend_text: String,
    /// The closed date's comparison with a live recount
    /// (UX-M9); `None` on a date with no close.
    pub closing_check: Option<ClosingCheck>,
    /// Closing/check rows of the day, newest first.
    pub closing_rows: Vec<ClosingRowView>,
    /// The report tab hrefs (HTMX build).
    pub tab_day_href: String,
    /// Items tab href.
    pub tab_items_href: String,
    /// Categories tab href.
    pub tab_categories_href: String,
    /// Daily-list tab href.
    pub tab_range_href: String,
}

/// One item-sales row (items view).
pub struct ItemSalesRowView {
    /// Item name snapshot.
    pub name: String,
    /// Units sold.
    pub qty_sold: i64,
    /// Units returned.
    pub qty_returned: i64,
    /// Gross, formatted.
    pub gross_text: String,
    /// Item discounts, formatted.
    pub discounts_text: String,
    /// Returns amount, formatted.
    pub returns_text: String,
    /// Net, formatted.
    pub net_text: String,
}

impl ItemSalesRowView {
    /// Builds the row from a repository item-sales row.
    pub fn from_row(row: &repo::ItemSalesRow) -> Self {
        Self {
            name: row.name.clone(),
            qty_sold: row.qty_sold,
            qty_returned: row.qty_returned,
            gross_text: yen(row.gross_yen),
            discounts_text: yen(row.item_discounts_yen),
            returns_text: yen(row.returns_yen),
            net_text: yen(row.net_yen),
        }
    }
}

/// The items view: per-item sales over a date range.
#[derive(Template)]
#[template(path = "staff/pages/reports_items.html")]
pub struct ReportsItemsTemplate {
    /// Fingerprint query value for first-party CSS/JS URLs.
    pub asset_version: String,
    /// The resolved staff strings (W3): the shared layout
    /// renders its chrome from the catalogue.
    pub text: crate::staff_text::StaffText,
    /// The signed-in staff member's display name (layout).
    pub staff_name: String,
    /// Whether the sidebar shows the Counter Entry link.
    pub can_counter_entry: bool,
    /// Whether the sidebar shows the Printers link.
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
    /// Range start, `YYYY-MM-DD`.
    pub from_value: String,
    /// Range end, `YYYY-MM-DD`.
    pub to_value: String,
    /// Item rows, net desc.
    pub rows: Vec<ItemSalesRowView>,
    /// Totals across the rows.
    pub total_qty: i64,
    /// Total gross, formatted.
    pub total_gross_text: String,
    /// Total net, formatted.
    pub total_net_text: String,
    /// The range's bill discounts, formatted as a deduction
    /// (PD-31): bill discounts are saved per order, not per
    /// line, so they sit below the line totals.
    pub bill_discount_text: String,
    /// Net after bill discounts (Σ net − bill discounts): the
    /// range report's Net for the same dates (returns are
    /// itemised; voids leave gross, DV-22). None while a name
    /// filter narrows the rows, when the sum would not tie.
    pub net_after_text: Option<String>,
    /// Footer label: bill discounts.
    pub bill_discount_label: &'static str,
    /// Footer label: net after bill discounts.
    pub net_after_label: &'static str,
    /// The sort echo: "best" (gross desc) or "worst".
    pub sort_value: String,
    /// The name filter echo.
    pub search_value: String,
    /// The report tab hrefs (HTMX build).
    pub tab_day_href: String,
    /// Items tab href.
    pub tab_items_href: String,
    /// Categories tab href.
    pub tab_categories_href: String,
    /// Daily-list tab href.
    pub tab_range_href: String,
}

/// One category-sales row (categories view).
pub struct CategorySalesRowView {
    /// Category name.
    pub name: String,
    /// Units sold.
    pub qty_sold: i64,
    /// Units returned.
    pub qty_returned: i64,
    /// Gross, formatted.
    pub gross_text: String,
    /// Item discounts, formatted.
    pub discounts_text: String,
    /// Returns amount, formatted.
    pub returns_text: String,
    /// Net, formatted.
    pub net_text: String,
}

impl CategorySalesRowView {
    /// Builds the row from a repository category-sales row.
    pub fn from_row(row: &repo::CategorySalesRow) -> Self {
        Self {
            name: if row.category_name == repo::UNCATEGORISED {
                crate::staff_text::current()
                    .report_uncategorised
                    .to_string()
            } else {
                row.category_name.clone()
            },
            qty_sold: row.qty_sold,
            qty_returned: row.qty_returned,
            gross_text: yen(row.gross_yen),
            discounts_text: yen(row.item_discounts_yen),
            returns_text: yen(row.returns_yen),
            net_text: yen(row.net_yen),
        }
    }
}

/// The categories view: per-category sales over a range.
#[derive(Template)]
#[template(path = "staff/pages/reports_categories.html")]
pub struct ReportsCategoriesTemplate {
    /// Fingerprint query value for first-party CSS/JS URLs.
    pub asset_version: String,
    /// The resolved staff strings (W3): the shared layout
    /// renders its chrome from the catalogue.
    pub text: crate::staff_text::StaffText,
    /// The signed-in staff member's display name (layout).
    pub staff_name: String,
    /// Whether the sidebar shows the Counter Entry link.
    pub can_counter_entry: bool,
    /// Whether the sidebar shows the Printers link.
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
    /// Range start, `YYYY-MM-DD`.
    pub from_value: String,
    /// Range end, `YYYY-MM-DD`.
    pub to_value: String,
    /// Category rows, net desc.
    pub rows: Vec<CategorySalesRowView>,
    /// Totals across the rows.
    pub total_qty: i64,
    /// Total gross, formatted.
    pub total_gross_text: String,
    /// Total net, formatted.
    pub total_net_text: String,
    /// The range's bill discounts, formatted as a deduction
    /// (PD-31): bill discounts are saved per order, not per
    /// line, so they sit below the line totals.
    pub bill_discount_text: String,
    /// Net after bill discounts (Σ net − bill discounts): the
    /// range report's Net for the same dates (returns are
    /// itemised; voids leave gross, DV-22). None while a name
    /// filter narrows the rows, when the sum would not tie.
    pub net_after_text: Option<String>,
    /// Footer label: bill discounts.
    pub bill_discount_label: &'static str,
    /// Footer label: net after bill discounts.
    pub net_after_label: &'static str,
    /// The sort echo: "best" (gross desc) or "worst".
    pub sort_value: String,
    /// The name filter echo.
    pub search_value: String,
    /// The report tab hrefs (HTMX build).
    pub tab_day_href: String,
    /// Items tab href.
    pub tab_items_href: String,
    /// Categories tab href.
    pub tab_categories_href: String,
    /// Daily-list tab href.
    pub tab_range_href: String,
}

/// One day row of the range (daily sales) view.
pub struct RangeDayRowView {
    /// The business date, `YYYY-MM-DD` (day-view link).
    pub date_value: String,
    /// The business date, `YYYY/MM/DD`.
    pub date_text: String,
    /// Orders placed that day.
    pub order_count: i64,
    /// Gross sales, formatted.
    pub gross_text: String,
    /// Refunds, formatted.
    pub refunds_text: String,
    /// Net sales, formatted.
    pub net_text: String,
}

impl RangeDayRowView {
    /// Builds the row from a repository range-day row.
    pub fn from_row(row: &repo::RangeDayRow) -> Self {
        Self {
            date_value: row.business_date.format("%Y-%m-%d").to_string(),
            date_text: row.business_date.format("%Y/%m/%d").to_string(),
            order_count: row.order_count,
            gross_text: yen(row.gross_yen),
            refunds_text: yen(row.refunds_yen),
            net_text: yen(row.net_yen),
        }
    }
}

/// The range view: per-day net sales for a period.
#[derive(Template)]
#[template(path = "staff/pages/reports_range.html")]
pub struct ReportsRangeTemplate {
    /// Fingerprint query value for first-party CSS/JS URLs.
    pub asset_version: String,
    /// The resolved staff strings (W3): the shared layout
    /// renders its chrome from the catalogue.
    pub text: crate::staff_text::StaffText,
    /// The signed-in staff member's display name (layout).
    pub staff_name: String,
    /// Whether the sidebar shows the Counter Entry link.
    pub can_counter_entry: bool,
    /// Whether the sidebar shows the Printers link.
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
    /// Range start, `YYYY-MM-DD`.
    pub from_value: String,
    /// Range end, `YYYY-MM-DD`.
    pub to_value: String,
    /// Day rows, oldest first.
    pub rows: Vec<RangeDayRowView>,
    /// Total orders across the period.
    pub total_orders: i64,
    /// Total gross, formatted.
    pub total_gross_text: String,
    /// Total refunds, formatted.
    pub total_refunds_text: String,
    /// Total net, formatted.
    pub total_net_text: String,
    /// The report tab hrefs (HTMX build).
    pub tab_day_href: String,
    /// Items tab href.
    pub tab_items_href: String,
    /// Categories tab href.
    pub tab_categories_href: String,
    /// Daily-list tab href.
    pub tab_range_href: String,
}

/// The Voids line of the Day report and the register
/// closing (DV-22): void refunds shown for reference, never
/// subtracted from net sales. Absent on a date closed before
/// the change, whose certified refunds already include them.
#[derive(Debug, Clone)]
pub struct VoidsLine {
    /// Line label ("Voids").
    pub label: String,
    /// Count label ("Voids recorded").
    pub count_label: String,
    /// The explanatory note.
    pub note: String,
    /// Void refunds of the date, formatted.
    pub amount_text: String,
    /// Void refund rows of the date.
    pub count: i64,
}

/// Builds the Voids line from the catalogue, or none when
/// `shown` is false.
pub fn voids_line(
    text: &crate::staff_text::StaffText,
    voids_yen: i64,
    void_count: i64,
    shown: bool,
) -> Option<VoidsLine> {
    shown.then(|| VoidsLine {
        label: text.report_voids_label.to_string(),
        count_label: text.report_voids_count_label.to_string(),
        note: text.report_voids_note.to_string(),
        amount_text: display_price(voids_yen),
        count: void_count,
    })
}

/// One figure that moved after the close (UX-M9).
#[derive(Clone)]
pub struct ClosingDiffRow {
    /// The figure's name.
    pub label: String,
    /// The value the close certified, formatted.
    pub certified_text: String,
    /// The live recount, formatted.
    pub live_text: String,
    /// Live minus certified, formatted with its sign.
    pub difference_text: String,
}

/// How a closed date compares with a live recount (UX-M9,
/// UQ3-6): no rows means it still matches the close.
#[derive(Clone)]
pub struct ClosingCheck {
    /// The figures that differ; empty when all match.
    pub rows: Vec<ClosingDiffRow>,
    /// The audit log filtered to the date.
    pub audit_href: String,
}

/// The day report's body (HTMX build): tab bar, date
/// form and every section below the page head.
#[derive(Template)]
#[template(path = "staff/parts/report_day_body.html")]
pub struct ReportsDayBodyTemplate {
    /// The staff text catalogue (UX-X7 empty states).
    pub text: crate::staff_text::StaffText,
    /// Viewed date, `YYYY-MM-DD`.
    pub date_value: String,
    /// Viewed date, long form.
    pub date_text: String,
    /// Previous business date.
    pub prev_date: String,
    /// Next business date.
    pub next_date: String,
    /// Whether the date is closed (Z).
    pub is_closed: bool,
    /// Gross sales, formatted.
    pub gross_text: String,
    /// Refunds, formatted.
    pub refunds_text: String,
    /// Net sales, formatted.
    pub net_text: String,
    /// Orders-ledger total, formatted.
    pub orders_total_text: String,
    /// Payments-ledger total, formatted.
    pub payments_total_text: String,
    /// Discounts given, formatted.
    pub discounts_text: String,
    /// Per-method rows.
    pub method_rows: Vec<MethodRow>,
    /// Per-rate tax rows.
    pub tax_rows: Vec<TaxRow>,
    /// Orders on the date.
    pub order_count: i64,
    /// Dine-in orders.
    pub dine_in_count: i64,
    /// Takeout orders.
    pub takeout_count: i64,
    /// Counter-entered orders.
    pub counter_entered_count: i64,
    /// Refunds on the date.
    pub refund_count: i64,
    /// The Voids line, when shown.
    pub voids: Option<VoidsLine>,
    /// Average spend, formatted.
    pub average_spend_text: String,
    /// The closed date's comparison with a live recount
    /// (UX-M9); `None` on a date with no close.
    pub closing_check: Option<ClosingCheck>,
    /// The date's closing records.
    pub closing_rows: Vec<ClosingRowView>,
    /// Tab hrefs.
    pub tab_day_href: String,
    /// Items tab href.
    pub tab_items_href: String,
    /// Categories tab href.
    pub tab_categories_href: String,
    /// Daily-list tab href.
    pub tab_range_href: String,
}

/// The items report's body (HTMX build).
#[derive(Template)]
#[template(path = "staff/parts/report_items_body.html")]
pub struct ReportsItemsBodyTemplate {
    /// The staff text catalogue (UX-X7 empty states).
    pub text: crate::staff_text::StaffText,
    /// Range start, `YYYY-MM-DD`.
    pub from_value: String,
    /// Range end, `YYYY-MM-DD`.
    pub to_value: String,
    /// Item rows.
    pub rows: Vec<ItemSalesRowView>,
    /// Totals across the shown rows.
    pub total_qty: i64,
    /// Total gross, formatted.
    pub total_gross_text: String,
    /// Total net, formatted.
    pub total_net_text: String,
    /// The range's bill discounts, formatted as a deduction
    /// (PD-31): bill discounts are saved per order, not per
    /// line, so they sit below the line totals.
    pub bill_discount_text: String,
    /// Net after bill discounts (Σ net − bill discounts): the
    /// range report's Net for the same dates (returns are
    /// itemised; voids leave gross, DV-22). None while a name
    /// filter narrows the rows, when the sum would not tie.
    pub net_after_text: Option<String>,
    /// Footer label: bill discounts.
    pub bill_discount_label: &'static str,
    /// Footer label: net after bill discounts.
    pub net_after_label: &'static str,
    /// The sort echo.
    pub sort_value: String,
    /// The name filter echo.
    pub search_value: String,
    /// Tab hrefs.
    pub tab_day_href: String,
    /// Items tab href.
    pub tab_items_href: String,
    /// Categories tab href.
    pub tab_categories_href: String,
    /// Daily-list tab href.
    pub tab_range_href: String,
}

/// The categories report's body (HTMX build).
#[derive(Template)]
#[template(path = "staff/parts/report_categories_body.html")]
pub struct ReportsCategoriesBodyTemplate {
    /// The staff text catalogue (UX-X7 empty states).
    pub text: crate::staff_text::StaffText,
    /// Range start, `YYYY-MM-DD`.
    pub from_value: String,
    /// Range end, `YYYY-MM-DD`.
    pub to_value: String,
    /// Category rows.
    pub rows: Vec<CategorySalesRowView>,
    /// Totals across the shown rows.
    pub total_qty: i64,
    /// Total gross, formatted.
    pub total_gross_text: String,
    /// Total net, formatted.
    pub total_net_text: String,
    /// The range's bill discounts, formatted as a deduction
    /// (PD-31): bill discounts are saved per order, not per
    /// line, so they sit below the line totals.
    pub bill_discount_text: String,
    /// Net after bill discounts (Σ net − bill discounts): the
    /// range report's Net for the same dates (returns are
    /// itemised; voids leave gross, DV-22). None while a name
    /// filter narrows the rows, when the sum would not tie.
    pub net_after_text: Option<String>,
    /// Footer label: bill discounts.
    pub bill_discount_label: &'static str,
    /// Footer label: net after bill discounts.
    pub net_after_label: &'static str,
    /// The sort echo.
    pub sort_value: String,
    /// The name filter echo.
    pub search_value: String,
    /// Tab hrefs.
    pub tab_day_href: String,
    /// Items tab href.
    pub tab_items_href: String,
    /// Categories tab href.
    pub tab_categories_href: String,
    /// Daily-list tab href.
    pub tab_range_href: String,
}

/// The daily-list report's body (HTMX build).
#[derive(Template)]
#[template(path = "staff/parts/report_range_body.html")]
pub struct ReportsRangeBodyTemplate {
    /// The staff text catalogue (UX-X7 empty states).
    pub text: crate::staff_text::StaffText,
    /// Range start, `YYYY-MM-DD`.
    pub from_value: String,
    /// Range end, `YYYY-MM-DD`.
    pub to_value: String,
    /// Totals across the rows.
    pub total_orders: i64,
    /// Total gross, formatted.
    pub total_gross_text: String,
    /// Total refunds, formatted.
    pub total_refunds_text: String,
    /// Total net, formatted.
    pub total_net_text: String,
    /// Day rows.
    pub rows: Vec<RangeDayRowView>,
    /// Tab hrefs.
    pub tab_day_href: String,
    /// Items tab href.
    pub tab_items_href: String,
    /// Categories tab href.
    pub tab_categories_href: String,
    /// Daily-list tab href.
    pub tab_range_href: String,
}
