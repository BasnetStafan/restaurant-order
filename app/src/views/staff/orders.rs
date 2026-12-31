//! Template structs for the staff orders (floor) page.

use crate::services::line_cancel::DishCancel;
use askama::Template;

use crate::views::staff::items::SelectOption;

/// One item line on an order card (Rail): quantity, the
/// name in the account's language and the chosen option
/// values, as placed.
pub struct BoardLineView {
    /// Quantity ordered.
    pub quantity: i32,
    /// Item name: English (falling back to Japanese) for an
    /// English account, Japanese for a Japanese one.
    pub name: String,
    /// The chosen option values joined with " · ", in the
    /// same language as the name; empty when none.
    pub options_text: String,
    /// Its Cancel button.
    pub cancel: Option<DishCancel>,
}

/// One refused table attempt on the board (KR-1, TA-10).
pub struct BlockedAttemptView {
    /// The table's label.
    pub table_label: String,
    /// What was refused, in the staff language.
    pub kind_text: String,
    /// The latest attempt's time, "19:05".
    pub time_text: String,
    /// "×5" when the kind repeated today; empty for one attempt.
    pub count_text: String,
}

/// What was refused and typed at one order: the message shows
/// beside that order and the entry stays in its form.
#[derive(Debug, Clone, Default)]
pub struct RefusalView {
    /// The order the action was for.
    pub order_id: i64,
    /// The form it came from: "advance", "cancel", "comp",
    /// "refund", "void" or "priority".
    pub form: &'static str,
    /// Why it was refused, in the staff language.
    pub message: String,
    /// The pickup payment method chosen.
    pub method: String,
    /// The tendered amount as typed.
    pub tendered: String,
    /// The reason as typed.
    pub reason: String,
    /// The return quantities as typed, by order line.
    pub quantities: std::collections::HashMap<i64, String>,
}

/// An order row's refusal, when its last action was refused.
#[derive(Debug, Clone, Default)]
pub struct RowRefusal(pub Option<RefusalView>);

impl RowRefusal {
    /// The message to show at the order.
    pub fn message(&self) -> Option<&str> {
        self.0.as_ref().map(|r| r.message.as_str())
    }

    /// Whether the refused action came from this form.
    pub fn came_from(&self, form: &str) -> bool {
        self.0.as_ref().is_some_and(|r| r.form == form)
    }

    /// Whether this payment method was chosen.
    pub fn method_is(&self, method: &str) -> bool {
        self.0.as_ref().is_some_and(|r| r.method == method)
    }

    /// The tendered amount as typed.
    pub fn tendered(&self) -> &str {
        self.0.as_ref().map_or("", |r| r.tendered.as_str())
    }

    /// The reason typed into this form.
    pub fn reason(&self, form: &str) -> &str {
        self.0
            .as_ref()
            .filter(|r| r.form == form)
            .map_or("", |r| r.reason.as_str())
    }

    /// The return quantity typed for an order line.
    pub fn quantity(&self, order_item_id: i64) -> &str {
        self.0
            .as_ref()
            .and_then(|r| r.quantities.get(&order_item_id))
            .map_or("0", String::as_str)
    }
}

/// One preset or tab of the board, as the address that lists it.
#[derive(Debug, Clone)]
pub struct BoardLink {
    /// The preset or tab code.
    pub key: &'static str,
    /// The button's label.
    pub label: String,
    /// The one being shown.
    pub active: bool,
    /// The board under it, the filters kept.
    pub href: String,
}

/// What the board lists beside its Kind / Status / Table
/// filters: every form of the board carries it home.
#[derive(Debug, Clone)]
pub struct BoardScope {
    /// The search text; empty when none.
    pub q: String,
    /// The list page.
    pub page: i64,
    /// The role preset: "all" / "kitchen" / "service".
    pub preset: &'static str,
    /// The preset's label.
    pub preset_label: String,
    /// The view tab: "all" / "inflight" / "print".
    pub tab: &'static str,
    /// The preset the account's role starts from (UX-K6).
    pub role_preset: &'static str,
    /// The preset buttons.
    pub presets: Vec<BoardLink>,
    /// The tab buttons, with their counts.
    pub tabs: Vec<BoardLink>,
}

/// One order row on the floor page.
pub struct StaffOrderRowView {
    /// ``Staff entry · <name>`` for counter-entered
    /// orders; None for phone orders.
    pub entered_by_label: Option<String>,
    /// Order ID.
    pub id: i64,
    /// "Dine-in" or "Takeout".
    pub kind_label: String,
    /// Raw kind (dine_in / takeout) for the board presets (UX-K6).
    pub kind: String,
    /// Who placed the round (KR-1, TQ-3): "Phone n" or "Staff
    /// entry"; None for takeout and rounds from before phones
    /// were recorded.
    pub who_label: Option<String>,
    /// Table label (dine-in) or pickup number (takeout);
    /// "-" when neither applies.
    pub place_label: String,
    /// Current status.
    pub status: String,
    /// The status as the board's chips name it (EN+JA
    /// catalogue), never the raw code.
    pub status_label: String,
    /// Badge modifier (the EC state classes).
    pub status_class: &'static str,
    /// Formatted total.
    pub total_text: String,
    /// The order total in yen (the pickup change-due
    /// readout's collect figure).
    pub total_yen: i64,
    /// Placement time as JST text.
    pub time_text: String,
    /// Placement time as JST HH:MM, the card's surface time
    /// (the full timestamp sits in the card's details).
    pub time_hm: String,
    /// The first item lines of the order, as the card shows
    /// them (Rail).
    pub lines: Vec<BoardLineView>,
    /// The further lines, listed under Details.
    pub rest: Vec<BoardLineView>,
    /// The next status this order may advance to, with its
    /// button label; None when the order is final.
    pub next: Option<(String, String)>,
    /// Whether a cancel action is offered.
    pub can_cancel: bool,
    /// Takeout payment state (RP-08): "Paid" once a payment is
    /// captured, "Pay at pickup" for a pickup order before
    /// that; None for dine-in rows, which carry no badge.
    pub payment_label: Option<String>,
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
    /// Whether the order is still being worked (not
    /// served, picked up, cancelled or voided): the
    /// board's In flight tab membership, derived from
    /// the same status the row displays.
    pub in_flight: bool,
    /// Return and void for a paid takeout order (spec
    /// §7.7, FN-8), offered to register_admin holders only.
    pub correction: Option<TakeoutCorrectionView>,
    /// The refusal of the action just tried on this order.
    pub refusal: RowRefusal,
}

/// The return and void controls of a paid takeout order.
pub struct TakeoutCorrectionView {
    /// The payment the return refunds through.
    pub payment_id: i64,
    /// The lines that can still be returned.
    pub lines: Vec<CorrectionLineView>,
}

/// One returnable line of a takeout order.
pub struct CorrectionLineView {
    /// The order line.
    pub order_item_id: i64,
    /// "name ×qty — ¥amount".
    pub text: String,
    /// Units still returnable.
    pub max_quantity: i32,
    /// The quantity in the field: what was typed before a
    /// refusal, else 0.
    pub value: String,
}

/// The staff orders page: today's orders with kind / status /
/// table filters and the status-advance actions.
#[derive(Template)]
#[template(path = "staff/pages/orders.html")]
pub struct StaffOrdersTemplate {
    /// Fingerprint query value for first-party CSS/JS URLs.
    pub asset_version: String,
    /// The catalogue's no-change line for the board's
    /// payment readouts (the board part renders inside
    /// this page's context as well as standalone).
    pub no_change_label: String,
    /// The catalogue's change label for the board's
    /// payment readouts.
    pub change_label: String,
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
    /// UX-K3: the all-day counts above the cards (All and
    /// Kitchen presets); empty hides the strip.
    pub all_day: Vec<crate::services::all_day::AllDayCount>,
    /// The preset, tab, search and page being shown.
    pub scope: BoardScope,
    /// How many orders the filters and the preset match.
    pub tab_all_count: i64,
    /// A page-level error (e.g. an illegal transition).
    pub page_error: Option<String>,
    /// The board poll URL: this view's filters and
    /// page, re-requested by the fragment poll.
    pub board_poll_url: String,
    /// Per-status counts of today's orders, respecting
    /// the kind/table/search filters but not the status
    /// filter.
    pub status_chips: Vec<StatusChip>,
    /// The Printing problems panel (DV-9, UX-K7).
    pub print_panel: PrintPanel,
    /// A confirmation carried into the board (Reprint all).
    pub page_notice: Option<String>,
    /// In-flight print jobs (pending/claimed, Batch 3b):
    /// paper the floor is still waiting on.
    pub inflight_print_jobs: Vec<InFlightPrintRow>,
    /// Open staff calls from tables (the call-staff alert),
    /// rendered in the same alert pattern as print failures.
    pub open_calls: Vec<OpenCallView>,
    /// Today's refused table attempts (KR-1, TA-10), newest first.
    pub blocked_attempts: Vec<BlockedAttemptView>,
    /// The list pager (Batch 5).
    pub pager: crate::pagination::Pager,
}

/// One open staff call on the floor screen.
#[derive(Debug, Clone)]
pub struct OpenCallView {
    /// Call ID (the resolve form target).
    pub id: i64,
    /// The calling table's label.
    pub table_label: String,
    /// When the call was placed, as JST text.
    pub time_text: String,
    /// The reason codes (UX-G3), for the icons.
    pub reasons: Vec<String>,
    /// The reasons in the staff member's language ("Water · Question"),
    /// or "Call" for a call made before reasons existed.
    pub reasons_text: String,
    /// The alert key: changes when a reason is appended, so the
    /// service view alerts again (UQ5-5).
    pub alert_key: String,
}

impl OpenCallView {
    /// The floor-screen view of one open call, in the request's
    /// staff language.
    pub fn from_call(
        call: crate::repositories::staff_call_repository::OpenCall,
        time_text: String,
    ) -> Self {
        let text = crate::staff_text::current();
        let reasons_text = if call.reasons.is_empty() {
            text.call_reason_none.to_string()
        } else {
            call.reasons
                .iter()
                .map(|code| text.call_reason_label(code))
                .collect::<Vec<_>>()
                .join(" · ")
        };
        Self {
            alert_key: format!("c{}-{}", call.id, call.reasons.len()),
            id: call.id,
            table_label: call.table_label,
            time_text,
            reasons: call.reasons,
            reasons_text,
        }
    }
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
    /// A reprint of this job is queued (UX-K7).
    pub reprint_queued: bool,
}

/// The Printing problems panel (UX-K7): today's unresolved
/// failures in the red banner, older ones under a collapsed
/// Earlier summary. Which jobs are listed is DV-9's rule.
#[derive(Default)]
pub struct PrintPanel {
    /// Today's (JST) unresolved failed jobs.
    pub today: Vec<FailedPrintRow>,
    /// Older unresolved failed jobs.
    pub earlier: Vec<FailedPrintRow>,
    /// The banner title ("⚠ 2 print jobs failed today")
    /// while today has a job awaiting a reprint; None
    /// otherwise, which also hides Reprint all.
    pub banner: Option<String>,
    /// The Earlier summary ("Earlier (3)").
    pub earlier_label: String,
}

impl PrintPanel {
    /// Whether the panel renders at all.
    pub fn is_empty(&self) -> bool {
        self.today.is_empty() && self.earlier.is_empty()
    }
}

/// One status-count chip on the orders board.
#[derive(Debug, Clone)]
pub struct StatusChip {
    /// The status group's label (staff catalogue).
    pub label: String,
    /// How many of today's orders sit in the group.
    pub count: i64,
    /// The status colour class (UX-K8); empty for the
    /// Active group, which spans several statuses.
    pub class: &'static str,
}

/// The orders board fragment (HTMX build): the alert
/// banner, the problem sections, the staff calls, the
/// rows and the pager — everything under the page's
/// heading and filter form, swapped in place on the
/// poll and after every board action.
#[derive(Template)]
#[template(path = "staff/parts/orders_board.html")]
pub struct OrdersBoardTemplate {
    /// A refusal carried into the board.
    pub page_error: Option<String>,
    /// The Printing problems panel (DV-9, UX-K7).
    pub print_panel: PrintPanel,
    /// A confirmation carried into the board (Reprint all).
    pub page_notice: Option<String>,
    /// Print jobs queued or claimed.
    pub inflight_print_jobs: Vec<InFlightPrintRow>,
    /// Open staff calls.
    pub open_calls: Vec<OpenCallView>,
    /// Today's refused table attempts (KR-1, TA-10), newest first.
    pub blocked_attempts: Vec<BlockedAttemptView>,
    /// The order rows of this page.
    pub rows: Vec<StaffOrderRowView>,
    /// UX-K3: the all-day counts above the cards (All and
    /// Kitchen presets); empty hides the strip.
    pub all_day: Vec<crate::services::all_day::AllDayCount>,
    /// The preset, tab, search and page being shown.
    pub scope: BoardScope,
    /// How many orders the filters and the preset match.
    pub tab_all_count: i64,
    /// The pager for the filtered list.
    pub pager: crate::pagination::Pager,
    /// The kind filter value the row forms carry home.
    pub kind_value: String,
    /// The status filter value the row forms carry home.
    pub status_value: String,
    /// The table filter value the row forms carry home.
    pub table_value: String,
    /// The board poll URL (this view's filters + page).
    pub board_poll_url: String,
    /// Per-status counts of today's orders.
    pub status_chips: Vec<StatusChip>,
    /// The catalogue's no-change line for the payment
    /// rows' live readout.
    pub no_change_label: String,
    /// The catalogue's change label for the payment
    /// rows' live readout.
    pub change_label: String,
    /// The resolved staff catalogue (the board's tab
    /// labels render from it).
    pub text: crate::staff_text::StaffText,
}
