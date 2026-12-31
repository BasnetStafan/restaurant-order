//! Template structs for the register cash/closing pages
//! (register programme Phases 4-5).

use askama::Template;

/// One cash movement row on the register cash page.
#[derive(Debug, Clone)]
pub struct CashMovementRow {
    /// Movement ID.
    pub id: i64,
    /// "Float", "Cash in" or "Cash out".
    pub kind_label: String,
    /// Signed amount as displayed (out is negative).
    pub amount_text: String,
    /// The stated reason, or "—".
    pub reason_text: String,
    /// The acting staff member's name.
    pub staff_name: String,
    /// Recorded time, as JST wall-clock text.
    pub time_text: String,
}

/// The register cash page (/admin/register/cash): today's
/// float, the in/out forms, today's movements and the live
/// expected-drawer figure.
#[derive(Template)]
#[template(path = "staff/pages/register_cash.html")]
pub struct RegisterCashTemplate {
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
    /// The current business date, as a display label.
    pub business_date_text: String,
    /// Whether the business day is already closed (the
    /// forms render disabled; the service refuses too).
    pub is_closed: bool,
    /// A notice from a refused or completed action.
    pub notice: Option<String>,
    /// Today's float as displayed; "Not set" when none.
    pub float_text: String,
    /// Whether a float row exists for today.
    pub float_set: bool,
    /// Cash sales so far today.
    pub cash_sales_text: String,
    /// Cash in so far today.
    pub cash_in_text: String,
    /// Cash out so far today.
    pub cash_out_text: String,
    /// Cash refunds so far today.
    pub cash_refunds_text: String,
    /// The live expected drawer amount (section 5.3).
    pub expected_text: String,
    /// Today's movements, oldest first.
    pub movements: Vec<CashMovementRow>,
}

/// The cash page's expected-drawer figures (HTMX build):
/// swapped out-of-band after a movement lands.
#[derive(Template)]
#[template(path = "staff/parts/cash_figures.html")]
pub struct CashFiguresTemplate {
    /// The resolved staff strings (UX-X1).
    pub text: crate::staff_text::StaffText,
    /// Today's float as displayed; "Not set" when none.
    pub float_text: String,
    /// Cash sales so far today.
    pub cash_sales_text: String,
    /// Cash in so far today.
    pub cash_in_text: String,
    /// Cash out so far today.
    pub cash_out_text: String,
    /// Cash refunds so far today.
    pub cash_refunds_text: String,
    /// The live expected drawer amount.
    pub expected_text: String,
}

/// The cash page's movements list (HTMX build): the
/// fragment the movement forms swap.
#[derive(Template)]
#[template(path = "staff/parts/cash_movements.html")]
pub struct CashMovementsTemplate {
    /// The staff text catalogue (UX-X7 empty states).
    pub text: crate::staff_text::StaffText,
    /// Today's movements, oldest first.
    pub movements: Vec<CashMovementRow>,
}

/// One stored check/close row on the closing page.
#[derive(Debug, Clone)]
pub struct ClosingRow {
    /// Closing row ID (the report print's target).
    pub id: i64,
    /// "Check (X)" or "Close (Z)".
    pub kind_label: String,
    /// Recorded time, as JST wall-clock text.
    pub time_text: String,
    /// The recording staff member's name.
    pub staff_name: String,
    /// Expected drawer amount as recorded.
    pub expected_text: String,
    /// Counted amount as recorded.
    pub counted_text: String,
    /// Difference as recorded.
    pub difference_text: String,
    /// Denomination counts as recorded, in words; empty
    /// when the count was a single total.
    pub denominations_text: String,
    /// The recorded note, or "—".
    pub note_text: String,
}

/// One denomination input row of the closing count form.
pub struct DenominationRow {
    /// The denomination in yen (the field name's suffix).
    pub denom: i64,
    /// Its label, as displayed.
    pub label: String,
}

/// The day-closing page (/admin/register/closing): the
/// day's summary, the denomination count entry, the
/// open-session warnings and the date's checks/closes.
#[derive(Template)]
#[template(path = "staff/pages/register_closing.html")]
pub struct RegisterClosingTemplate {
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
    /// The viewed business date (the date input's value).
    pub business_date: String,
    /// The viewed business date with its day of the week.
    pub business_date_text: String,
    /// The close's question, naming the date.
    pub close_confirm_text: String,
    /// Between midnight and the day start: which date this is.
    pub after_midnight_text: Option<String>,
    /// Whether the viewed date is the current business
    /// date (only it accepts a check or a close).
    pub is_current: bool,
    /// Whether the viewed date already has its Z-close.
    pub is_closed: bool,
    /// A notice from a refused or completed action.
    pub notice: Option<String>,
    /// Whether no float was set for the viewed date.
    pub float_missing: bool,
    /// Opening float term.
    pub float_text: String,
    /// Cash sales term.
    pub cash_sales_text: String,
    /// Cash-in term.
    pub cash_in_text: String,
    /// Cash-out term.
    pub cash_out_text: String,
    /// Cash refunds term.
    pub cash_refunds_text: String,
    /// Card sales (reported only).
    pub card_sales_text: String,
    /// Online-payment sales, shown only for a date that has
    /// them (payments taken before online payment was
    /// removed); reported only, never drawer money.
    pub komoju_sales_text: Option<String>,
    /// Square Terminal sales, shown only for a date that has
    /// them (phase 5); reported only, never drawer money.
    pub square_sales_text: Option<String>,
    /// Gross sales.
    pub gross_text: String,
    /// Returns, all methods (voids are on their own line).
    pub refunds_text: String,
    /// The Voids line, when shown (DV-22).
    pub voids: Option<crate::views::staff::reports::VoidsLine>,
    /// Net sales.
    pub net_text: String,
    /// Expected drawer amount.
    pub expected_text: String,
    /// The expected drawer amount in yen (the closing
    /// form's live difference readout reads it).
    pub expected_yen: i64,
    /// Order counts line, in words.
    pub orders_text: String,
    /// Per-rate rows: (rate label, base text, tax text).
    pub tax_rows: Vec<(String, String, String)>,
    /// Live sessions without a live order (DV-6).
    pub open_empty_sessions: i64,
    /// That count in words.
    pub open_empty_text: String,
    /// The open bills (DV-6): live sessions with orders.
    pub open_bills: Vec<OpenBillRowView>,
    /// Held register drafts still open right now.
    pub open_drafts: i64,
    /// That count in words.
    pub open_drafts_text: String,
    /// The denomination count inputs.
    pub denominations: Vec<DenominationRow>,
    /// The viewed date's checks and close, oldest first.
    pub closings: Vec<ClosingRow>,
    /// UX-M4: an X-check is on record for the date (step 2).
    pub has_check: bool,
}

/// UX-M4: the guided day-end's progress row, alone, for the
/// check's htmx answer (out of band).
#[derive(Template)]
#[template(path = "staff/parts/closing_steps.html")]
pub struct ClosingStepsTemplate {
    /// The resolved staff strings.
    pub text: crate::staff_text::StaffText,
    /// Whether the steps show (today, not yet closed).
    pub is_current: bool,
    /// The date is closed.
    pub is_closed: bool,
    /// Open bills to settle (step 1).
    pub open_bills: Vec<OpenBillRowView>,
    /// An X-check is on record (step 2).
    pub has_check: bool,
}

impl ClosingStepsTemplate {
    /// The progress row of a built page.
    pub fn from_page(page: &RegisterClosingTemplate) -> Self {
        Self {
            text: page.text.clone(),
            is_current: page.is_current,
            is_closed: page.is_closed,
            open_bills: page.open_bills.clone(),
            has_check: page.has_check,
        }
    }
}

/// The closing page's day-summary section (postback
/// conversion): swapped in place after a check is
/// recorded, so the operator keeps the count form and
/// their place on the page.
#[derive(Template)]
#[template(path = "staff/parts/closing_summary.html")]
pub struct ClosingSummaryTemplate {
    /// The resolved staff strings (UX-X1).
    pub text: crate::staff_text::StaffText,
    /// Whether no float was set for the viewed date.
    pub float_missing: bool,
    /// Opening float term.
    pub float_text: String,
    /// Cash sales term.
    pub cash_sales_text: String,
    /// Cash-in term.
    pub cash_in_text: String,
    /// Cash-out term.
    pub cash_out_text: String,
    /// Cash refunds term.
    pub cash_refunds_text: String,
    /// Card sales (reported only).
    pub card_sales_text: String,
    /// Online-payment sales, shown only for a date that has
    /// them (payments taken before online payment was
    /// removed); reported only, never drawer money.
    pub komoju_sales_text: Option<String>,
    /// Square Terminal sales, shown only for a date that has
    /// them (phase 5); reported only, never drawer money.
    pub square_sales_text: Option<String>,
    /// Gross sales.
    pub gross_text: String,
    /// Returns, all methods (voids are on their own line).
    pub refunds_text: String,
    /// The Voids line, when shown (DV-22).
    pub voids: Option<crate::views::staff::reports::VoidsLine>,
    /// Net sales.
    pub net_text: String,
    /// Expected drawer amount.
    pub expected_text: String,
    /// Order counts line, in words.
    pub orders_text: String,
    /// Per-rate rows: (rate label, base text, tax text).
    pub tax_rows: Vec<(String, String, String)>,
}

impl ClosingSummaryTemplate {
    /// Builds the summary fragment's view from a built
    /// closing page.
    pub fn from_page(t: &RegisterClosingTemplate) -> Self {
        Self {
            text: crate::staff_text::current(),
            float_missing: t.float_missing,
            float_text: t.float_text.clone(),
            cash_sales_text: t.cash_sales_text.clone(),
            cash_in_text: t.cash_in_text.clone(),
            cash_out_text: t.cash_out_text.clone(),
            cash_refunds_text: t.cash_refunds_text.clone(),
            card_sales_text: t.card_sales_text.clone(),
            komoju_sales_text: t.komoju_sales_text.clone(),
            square_sales_text: t.square_sales_text.clone(),
            gross_text: t.gross_text.clone(),
            refunds_text: t.refunds_text.clone(),
            voids: t.voids.clone(),
            net_text: t.net_text.clone(),
            expected_text: t.expected_text.clone(),
            orders_text: t.orders_text.clone(),
            tax_rows: t.tax_rows.clone(),
        }
    }
}

/// The closing page's checks-and-closes history section
/// (postback conversion): swapped out-of-band after a
/// check is recorded.
#[derive(Template)]
#[template(path = "staff/parts/closing_history.html")]
pub struct ClosingHistoryTemplate {
    /// The staff text catalogue (UX-X7 empty states).
    pub text: crate::staff_text::StaffText,
    /// The viewed date's checks and close, oldest first.
    pub closings: Vec<ClosingRow>,
}

impl ClosingHistoryTemplate {
    /// Builds the history fragment's view from a built
    /// closing page.
    pub fn from_page(t: &RegisterClosingTemplate) -> Self {
        Self {
            text: t.text.clone(),
            closings: t.closings.clone(),
        }
    }
}

/// One open bill row on the closing page (DV-6).
#[derive(Clone)]
pub struct OpenBillRowView {
    /// The table session (links to its bill).
    pub session_id: i64,
    /// The table's label.
    pub table_label: String,
    /// When the session opened, JST.
    pub opened_text: String,
    /// The bill total.
    pub total_text: String,
    /// What is still owed.
    pub remaining_text: String,
}
