//! Ordering domain: table sessions, cart lines, orders with
//! snapshot lines, and print jobs.

use chrono::{DateTime, Utc};
use sqlx::FromRow;

/// One table's live sitting: opened by the first QR scan,
/// shared by every phone at the table, frozen by a bill
/// request and closed when the bill is covered.
#[derive(Debug, Clone, FromRow)]
pub struct TableSession {
    /// Surrogate session ID.
    pub id: i64,
    /// The dining table.
    pub table_id: i64,
    /// The branch this row belongs to (W1).
    pub branch_id: i64,
    /// "open", "bill_requested" or "closed".
    pub status: String,
    /// When the sitting opened.
    pub opened_at: DateTime<Utc>,
    /// When it closed, once closed.
    pub closed_at: Option<DateTime<Utc>>,
    /// Row creation time.
    pub created_at: DateTime<Utc>,
    /// Last update time, maintained by the shared trigger.
    pub updated_at: DateTime<Utc>,
    /// When the customer chose to pay at the register from
    /// the bill page (the counter-payment intent), if ever.
    pub register_pay_at: Option<DateTime<Utc>>,
    /// The remaining balance at the moment of that choice.
    pub register_pay_amount_yen: Option<i64>,
    /// The bill total frozen at bill-request time (M6);
    /// NULL while the session is open (or for sessions
    /// frozen before the freeze existed).
    pub frozen_total_yen: Option<i64>,
    /// The per-rate tax rows frozen with the total, as a
    /// JSON array of [rate, subtotal, tax] triples.
    pub frozen_tax_json: Option<String>,
    /// Bill discount kind as entered ('yen'/'percent').
    pub bill_discount_kind: Option<String>,
    /// Bill discount value as entered (yen or percent).
    pub bill_discount_value: Option<i64>,
    /// Bill discount resolved to yen (at freeze time).
    pub bill_discount_yen: i64,
    /// Bill discount label shown on the receipt.
    pub bill_discount_label: Option<String>,
    /// When this session's bill was voided (refund ledger).
    pub voided_at: Option<DateTime<Utc>>,
    /// Staff member who voided this session's bill.
    pub voided_by: Option<i64>,
    /// The staff member who started billing (DV-13); None
    /// when the guest asked for the bill.
    pub bill_started_by: Option<i64>,
}

/// One staff-visible payment alert (M7): a capture that
/// could not be applied, raised in the same transaction
/// that refused it. Staff check the payment in the online payment
/// dashboard, refund there if the provider took the money,
/// and then resolve the alert.
#[derive(Debug, Clone, FromRow)]
pub struct PaymentAlert {
    /// Surrogate alert ID.
    pub id: i64,
    /// The payment the sighting concerned.
    pub payment_id: i64,
    /// Machine reason: amount_mismatch, capture_after_cancel
    /// or capture_on_failed_payment.
    pub reason: String,
    /// Human-readable detail (amounts, order/session IDs).
    pub detail: String,
    /// "open" or "resolved".
    pub status: String,
    /// When the alert was raised.
    pub created_at: DateTime<Utc>,
    /// When staff resolved it, once resolved.
    pub resolved_at: Option<DateTime<Utc>>,
    /// The staff member who resolved it.
    pub resolved_by: Option<i64>,
}

/// One chosen option on a cart or order line (names and delta
/// snapshotted at selection time).
#[derive(Debug, Clone, FromRow)]
pub struct LineOption {
    /// The chosen value's ID (cart lines only; order lines
    /// keep 0 because the snapshot is self-contained).
    pub option_value_id: i64,
    /// Option group name snapshot.
    pub option_name: String,
    /// Chosen value name snapshot.
    pub value_name: String,
    /// Price delta snapshot, whole yen.
    pub price_delta_yen: i64,
    /// English group name snapshot (None on lines written
    /// before it was kept, or when none was registered).
    pub option_name_en: Option<String>,
    /// English value name snapshot.
    pub value_name_en: Option<String>,
}

impl LineOption {
    /// "Group: Value" in English for the order slip and the
    /// kitchen screen, each half falling back to the
    /// registered (Japanese) name when no English one is set.
    pub fn english_text(&self) -> String {
        let pick = |en: &Option<String>, ja: &str| -> String {
            en.as_deref()
                .map(str::trim)
                .filter(|name| !name.is_empty())
                .unwrap_or(ja)
                .to_string()
        };
        format!(
            "{}: {}",
            pick(&self.option_name_en, &self.option_name),
            pick(&self.value_name_en, &self.value_name)
        )
    }
}

/// One cart line with its item's current display data.
#[derive(Debug, Clone, FromRow)]
pub struct CartLine {
    /// Surrogate line ID.
    pub id: i64,
    /// The item (current master row); None for a custom
    /// (ad-hoc) register line, whose display data comes
    /// from the line's own custom columns instead.
    pub item_id: Option<i64>,
    /// Item name as registered now.
    pub item_name: String,
    /// Item English name, when registered.
    pub item_name_en: Option<String>,
    /// Current tax-inclusive item price, whole yen.
    pub item_price_yen: i64,
    /// The item's tax class ('standard' / 'reduced'); a
    /// custom register line carries its own.
    pub tax_class: String,
    /// Print routing: "kitchen" or "counter".
    pub printer_target: String,
    /// How many.
    pub quantity: i32,
    /// Free-text note (allergies etc.), when given.
    pub note: Option<String>,
    /// Item discount kind as entered ('yen'/'percent').
    pub discount_kind: Option<String>,
    /// Item discount value as entered (yen or percent).
    pub discount_value: Option<i64>,
    /// Item discount resolved to yen for this line.
    pub discount_yen: i64,
    /// The register's per-line eat-in / takeout tax toggle
    /// ('eat_in' / 'takeout'); None until a cashier sets it.
    pub tax_kind: Option<String>,
    /// Where the line will be consumed, resolved by the cart
    /// query: the toggle when set, otherwise the cart's
    /// default (a table's cart eats in; a takeout cart or a
    /// register takeout draft takes out).
    pub mode: String,
    /// When the line entered the cart (the register slip
    /// shows it beside the line, like the reference POS).
    pub created_at: DateTime<Utc>,
    /// Whether the item is sold out right now (recall flag).
    pub item_is_sold_out: bool,
    /// Whether the item is active right now (recall flag).
    pub item_is_active: bool,
}

/// A cart line plus its chosen options.
#[derive(Debug, Clone)]
pub struct CartLineWithOptions {
    /// The line.
    pub line: CartLine,
    /// Its chosen options.
    pub options: Vec<LineOption>,
}

impl CartLineWithOptions {
    /// Unit price: the item price plus every option delta.
    pub fn unit_price_yen(&self) -> i64 {
        // Floored at zero (M13): option deltas are staff
        // input and a large negative delta must never push
        // a line — and with it a bill or a payment — below
        // ¥0. This is the one computation point the cart,
        // placement and the bill all read.
        (self.line.item_price_yen + self.options.iter().map(|o| o.price_delta_yen).sum::<i64>())
            .max(0)
    }

    /// Gross line total: unit price times quantity, before
    /// the line's item discount.
    pub fn gross_line_total_yen(&self) -> i64 {
        self.unit_price_yen() * i64::from(self.line.quantity)
    }

    /// Line total: the NET total (gross minus the item
    /// discount) — the figure every sum in the system uses.
    pub fn line_total_yen(&self) -> i64 {
        (self.gross_line_total_yen() - self.line.discount_yen).max(0)
    }

    /// Whether the item can no longer be ordered (sold out
    /// or deactivated since the line was added).
    pub fn is_unavailable(&self) -> bool {
        self.line.item_is_sold_out || !self.line.item_is_active
    }

    /// Whether this is a custom (ad-hoc) register line: no
    /// menu item stands behind it.
    pub fn is_custom(&self) -> bool {
        self.line.item_id.is_none()
    }

    /// The tax rate this line is taxed at: its class in its
    /// consumption mode (spec section 5.4). Prices are
    /// tax-inclusive, so the mode never moves a total; it
    /// moves the tax breakdown the bill, the receipt and the
    /// reports read.
    pub fn effective_tax_rate(&self) -> i32 {
        crate::models::tax::effective_rate(&self.line.tax_class, &self.line.mode)
    }
}

/// One placed order.
#[derive(Debug, Clone, FromRow)]
pub struct Order {
    /// Surrogate order ID.
    pub id: i64,
    /// "dine_in" or "takeout".
    pub kind: String,
    /// The branch this row belongs to (W1).
    pub branch_id: i64,
    /// The table session (dine-in), when any.
    pub table_session_id: Option<i64>,
    /// Lifecycle status (see the migration's CHECK list).
    pub status: String,
    /// Staff-set urgency flag (W7): "normal" or "urgent";
    /// the live boards sort urgent orders first.
    pub priority: String,
    /// Snapshot total in whole yen.
    pub total_yen: i64,
    /// Daily pickup number (takeout only), e.g. T-012.
    pub pickup_number: Option<String>,
    /// Customer name (takeout only).
    pub customer_name: Option<String>,
    /// Customer phone (takeout only).
    pub customer_phone: Option<String>,
    /// How the order is paid: pickup / komoju (takeout);
    /// NULL for dine-in (billing is per table session).
    pub payment_method: Option<String>,
    /// The staff member who entered this order at the
    /// counter (the register's audit mark); NULL for
    /// phone-placed orders.
    pub entered_by_staff_id: Option<i64>,
    /// Bill discount kind as entered ('yen'/'percent').
    pub bill_discount_kind: Option<String>,
    /// Bill discount value as entered (yen or percent).
    pub bill_discount_value: Option<i64>,
    /// Bill discount resolved to yen at placement.
    pub bill_discount_yen: i64,
    /// Bill discount label shown on the receipt.
    pub bill_discount_label: Option<String>,
    /// When this order was voided (refund ledger).
    pub voided_at: Option<DateTime<Utc>>,
    /// Staff member who voided this order.
    pub voided_by: Option<i64>,
    /// The cancellation reason, when cancelled; a served
    /// order's reason carries the (served) marker prefix.
    pub cancel_reason: Option<String>,
    /// A cancelled dish's order: the order the dish came from.
    pub split_from: Option<i64>,
    /// When the order was placed.
    pub created_at: DateTime<Utc>,
    /// Last update time, maintained by the shared trigger.
    pub updated_at: DateTime<Utc>,
}

/// One snapshot line of a placed order.
#[derive(Debug, Clone, FromRow)]
pub struct OrderItem {
    /// Surrogate line ID.
    pub id: i64,
    /// The placed item's master ID, when it still exists.
    pub item_id: Option<i64>,
    /// Item name snapshot.
    pub name: String,
    /// Item English name snapshot.
    pub name_en: Option<String>,
    /// Unit price snapshot (options included), whole yen.
    pub unit_price_yen: i64,
    /// How many.
    pub quantity: i32,
    /// Tax class snapshot (percent).
    pub tax_rate: i32,
    /// Printer the line was routed to at placement time.
    pub printer_target: String,
    /// Line total snapshot, whole yen — NET of the item
    /// discount (gross = line_total_yen + discount_yen).
    pub line_total_yen: i64,
    /// Free-text note snapshot.
    pub note: Option<String>,
    /// Item discount kind as entered ('yen'/'percent').
    pub discount_kind: Option<String>,
    /// Item discount value as entered (yen or percent).
    pub discount_value: Option<i64>,
    /// Item discount resolved to yen for this line.
    pub discount_yen: i64,
    /// The item's allergens at placement (UX-G2, UQ5-2): the
    /// slip and the kitchen display read this, never the
    /// live item.
    pub allergen_tags: Vec<String>,
}

/// An order line plus its option snapshots.
#[derive(Debug, Clone)]
pub struct OrderItemWithOptions {
    /// The line.
    pub item: OrderItem,
    /// Its chosen options.
    pub options: Vec<LineOption>,
}

/// An order plus its lines.
#[derive(Debug, Clone)]
pub struct OrderWithItems {
    /// The order.
    pub order: Order,
    /// Its snapshot lines.
    pub items: Vec<OrderItemWithOptions>,
}

/// One print job. Inserted with the order (or the bill) in
/// the same transaction; claimed by the print worker.
#[derive(Debug, Clone, FromRow)]
pub struct PrintJob {
    /// Surrogate job ID.
    pub id: i64,
    /// The order the paper belongs to, when order-shaped.
    pub order_id: Option<i64>,
    /// The table session the paper belongs to (receipts).
    pub table_session_id: Option<i64>,
    /// The branch this row belongs to (W1).
    pub branch_id: i64,
    /// "kitchen" or "counter".
    pub target: String,
    /// "kitchen", "receipt" or "reprint".
    pub kind: String,
    /// "pending", "printed" or "failed".
    pub status: String,
    /// Delivery attempts so far.
    pub attempts: i32,
    /// The last failure's message, when any.
    pub last_error: Option<String>,
    /// When it printed, once printed.
    pub printed_at: Option<DateTime<Utc>>,
    /// When the worker may next try this job (backoff after a
    /// failure; placement time for a fresh job).
    pub next_attempt_at: DateTime<Utc>,
    /// Row creation time.
    pub created_at: DateTime<Utc>,
    /// Last update time, maintained by the shared trigger.
    pub updated_at: DateTime<Utc>,
    /// The job this one is a copy of, for a reprint: its
    /// paper says so and never opens the drawer.
    pub reprint_of: Option<i64>,
}

/// One payment against a table session (dine-in billing) or
/// an order (takeout prepay).
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct Payment {
    /// Surrogate ID; also the online provider's external order number.
    pub id: i64,
    /// Owning table session (dine-in).
    pub table_session_id: Option<i64>,
    /// Owning order (takeout prepay).
    pub order_id: Option<i64>,
    /// The branch this row belongs to (W1).
    pub branch_id: i64,
    /// komoju / cash / card_external.
    pub method: PaymentMethod,
    /// The amount this payment covers, whole yen.
    pub amount_yen: i64,
    /// Cash handed over (counter cash payments).
    pub tendered_yen: Option<i64>,
    /// Change returned (counter cash payments).
    pub change_yen: Option<i64>,
    /// The provider session ID (past online payments).
    pub komoju_session_id: Option<String>,
    /// The provider payment ID, once sighted.
    pub komoju_payment_id: Option<String>,
    /// Square's checkout ID (Square payments).
    pub square_checkout_id: Option<String>,
    /// Square's payment ID, once sighted.
    pub square_payment_id: Option<String>,
    /// pending / captured / failed / cancelled.
    pub status: PaymentStatus,
    /// When the payment row was created.
    pub created_at: DateTime<Utc>,
    /// Last update wall time.
    pub updated_at: DateTime<Utc>,
}

/// Declares a text-backed enum stored in a TEXT column
/// (app review M6): it decodes from and encodes to the same
/// strings the DB CHECK constraint allows, so a typo is a
/// compile error instead of a silent money-logic change.
macro_rules! text_enum {
    ($(#[$meta:meta])* $name:ident { $($(#[$vmeta:meta])* $variant:ident => $text:literal),+ $(,)? }) => {
        $(#[$meta])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
        pub enum $name {
            $($(#[$vmeta])* #[serde(rename = $text)] $variant),+
        }

        impl $name {
            /// The stored text form.
            pub fn as_str(self) -> &'static str {
                match self {
                    $(Self::$variant => $text),+
                }
            }
        }

        impl std::fmt::Display for $name {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str(self.as_str())
            }
        }

        impl std::str::FromStr for $name {
            type Err = String;
            fn from_str(text: &str) -> Result<Self, Self::Err> {
                match text {
                    $($text => Ok(Self::$variant),)+
                    other => Err(format!(concat!("unknown ", stringify!($name), " {:?}"), other)),
                }
            }
        }

        impl sqlx::Type<sqlx::Postgres> for $name {
            fn type_info() -> sqlx::postgres::PgTypeInfo {
                <String as sqlx::Type<sqlx::Postgres>>::type_info()
            }
            fn compatible(ty: &sqlx::postgres::PgTypeInfo) -> bool {
                <String as sqlx::Type<sqlx::Postgres>>::compatible(ty)
            }
        }

        impl<'r> sqlx::Decode<'r, sqlx::Postgres> for $name {
            fn decode(
                value: sqlx::postgres::PgValueRef<'r>,
            ) -> Result<Self, sqlx::error::BoxDynError> {
                let text = <&str as sqlx::Decode<sqlx::Postgres>>::decode(value)?;
                Ok(text.parse()?)
            }
        }

        impl sqlx::Encode<'_, sqlx::Postgres> for $name {
            fn encode_by_ref(
                &self,
                buf: &mut sqlx::postgres::PgArgumentBuffer,
            ) -> Result<sqlx::encode::IsNull, sqlx::error::BoxDynError> {
                <&str as sqlx::Encode<sqlx::Postgres>>::encode_by_ref(&self.as_str(), buf)
            }
        }
    };
}

text_enum! {
    /// How a payment was taken (`payments.method`).
    PaymentMethod {
        /// The online provider.
        Komoju => "komoju",
        /// Cash at the counter.
        Cash => "cash",
        /// A card on the shop's own terminal.
        CardExternal => "card_external",
        /// A card via the Square Terminal integration.
        Square => "square",
    }
}

text_enum! {
    /// Where a payment stands (`payments.status`).
    PaymentStatus {
        /// Started, not yet settled.
        Pending => "pending",
        /// Money taken.
        Captured => "captured",
        /// The provider refused it.
        Failed => "failed",
        /// Abandoned before capture.
        Cancelled => "cancelled",
    }
}

impl PaymentMethod {
    /// Whether this is a counter method (cash or card on the
    /// shop's terminal), the only ones staff record or refund.
    pub fn is_counter(self) -> bool {
        matches!(self, Self::Cash | Self::CardExternal)
    }
}

/// The order status machine's advance transitions (W7,
/// workbook KITCHEN section 1): the ONE definition the
/// floor board, the kitchen display, the service view and
/// every future API path validate against. Side paths
/// (cancel, void, the capture/sweeper moves out of
/// awaiting_payment) keep their own guarded handlers and
/// are deliberately NOT advance transitions.
///
/// The next advance status from `status` for `kind` (the
/// orders board's one button); None when no advance exists
/// from there. A cooking dine-in order may also be marked
/// ready first: see [`is_valid_transition`].
pub fn next_status(kind: &str, status: &str) -> Option<&'static str> {
    match (kind, status) {
        (_, "placed") => Some("cooking"),
        ("dine_in", "cooking") => Some("served"),
        ("dine_in", "ready") => Some("served"),
        ("takeout", "cooking") => Some("ready"),
        ("takeout", "ready") => Some("picked_up"),
        _ => None,
    }
}

/// Whether `from -> to` is a valid advance transition for
/// `kind` under the one machine definition. Ready is an
/// optional step for a dine-in order: the kitchen may mark
/// it, and service may serve from cooking without it.
pub fn is_valid_transition(kind: &str, from: &str, to: &str) -> bool {
    next_status(kind, from) == Some(to) || (kind, from, to) == ("dine_in", "cooking", "ready")
}

/// The next status of an order with nothing for the kitchen,
/// as the floor moves it: dine-in is served from any open
/// status, takeout is marked ready and then picked up. Such an
/// order never reaches the kitchen display, so no kitchen step
/// is asked for. The caller must have checked that the order
/// has no kitchen line; [`next_status`] is every other order's.
pub fn next_floor_status(kind: &str, status: &str) -> Option<&'static str> {
    match (kind, status) {
        ("dine_in", "placed" | "cooking" | "ready") => Some("served"),
        ("takeout", "placed" | "cooking") => Some("ready"),
        ("takeout", "ready") => Some("picked_up"),
        _ => None,
    }
}

/// Whether an order left open from before the business day
/// may be closed as served (UW1-73): a dine-in order in any
/// open kitchen status. It is a tidy-up, not an advance
/// transition: the caller must have checked that the order is
/// a leftover, and today's orders keep the machine above.
pub fn can_close_leftover(kind: &str, status: &str) -> bool {
    kind == "dine_in" && matches!(status, "placed" | "cooking" | "ready")
}

/// Which work area an advance transition belongs to (W7):
/// the kitchen starts and finishes cooking; service
/// serves dine-in orders and hands takeout orders over.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransitionArea {
    /// placed -> cooking, cooking -> ready.
    Kitchen,
    /// dine-in cooking or ready -> served, takeout ready ->
    /// picked_up.
    Service,
}

/// The area that owns the advance transition
/// `from -> to` for `kind`; None when the move is not an
/// advance transition at all.
pub fn transition_area(kind: &str, from: &str, to: &str) -> Option<TransitionArea> {
    if !is_valid_transition(kind, from, to) {
        return None;
    }
    match (from, to) {
        ("placed", "cooking") => Some(TransitionArea::Kitchen),
        ("cooking", "ready") => Some(TransitionArea::Kitchen),
        ("cooking" | "ready", "served") => Some(TransitionArea::Service),
        ("ready", "picked_up") => Some(TransitionArea::Service),
        _ => None,
    }
}

/// One recorded order status transition (W7): the
/// append-only history every status move writes in its
/// own transaction. `staff_id` is None for customer
/// placements and system moves (capture, sweeper).
#[derive(Debug, Clone, FromRow)]
pub struct OrderStatusEvent {
    /// Surrogate event ID.
    pub id: i64,
    /// The order that moved.
    pub order_id: i64,
    /// The order's branch (denormalised for reporting).
    pub branch_id: i64,
    /// The status before the move; None for the birth
    /// event written at placement.
    pub from_status: Option<String>,
    /// The status after the move.
    pub to_status: String,
    /// The acting staff member, when a person moved it.
    pub staff_id: Option<i64>,
    /// When the move happened.
    pub created_at: DateTime<Utc>,
}

/// Preparation durations derived from one order's status
/// events (W7, workbook KITCHEN section 3). Every field
/// is None when the events do not reach that leg — pre-W7
/// orders have no events at all and simply show nothing.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PrepDurations {
    /// Birth (placed) -> cooking started, in seconds.
    pub wait_secs: Option<i64>,
    /// Cooking started -> ready, or served when a dine-in
    /// order was never marked ready, in seconds.
    pub prep_secs: Option<i64>,
    /// Ready -> picked up (takeout), in seconds.
    pub ready_secs: Option<i64>,
}

/// Computes the durations from an order's events (any
/// order; they are sorted by time here). Pure: the same
/// events always yield the same durations.
pub fn prep_durations(events: &[OrderStatusEvent]) -> PrepDurations {
    let mut sorted: Vec<&OrderStatusEvent> = events.iter().collect();
    sorted.sort_by_key(|e| (e.created_at, e.id));
    let first_at = |to: &str| {
        sorted
            .iter()
            .find(|e| e.to_status == to)
            .map(|e| e.created_at)
    };
    let placed = first_at("placed");
    let cooking = first_at("cooking");
    let done = first_at("ready").or_else(|| first_at("served"));
    let picked_up = first_at("picked_up");
    let span = |a: Option<DateTime<Utc>>, b: Option<DateTime<Utc>>| match (a, b) {
        (Some(start), Some(end)) => Some((end - start).num_seconds()),
        _ => None,
    };
    PrepDurations {
        wait_secs: span(placed, cooking),
        prep_secs: span(cooking, done),
        ready_secs: span(first_at("ready"), picked_up),
    }
}

#[cfg(test)]
mod kitchen_machine_tests {
    use super::*;

    /// UW1-73..75: only an open dine-in order closes this
    /// way, and placed -> served stays outside the machine.
    #[test]
    fn leftover_close_is_dine_in_and_open_only() {
        for status in ["placed", "cooking", "ready"] {
            assert!(can_close_leftover("dine_in", status));
            assert!(!can_close_leftover("takeout", status));
        }
        for status in ["served", "cancelled", "voided", "awaiting_payment"] {
            assert!(!can_close_leftover("dine_in", status));
        }
        assert!(!is_valid_transition("dine_in", "placed", "served"));
    }

    fn event(id: i64, to: &str, at_secs: i64) -> OrderStatusEvent {
        OrderStatusEvent {
            id,
            order_id: 1,
            branch_id: 1,
            from_status: None,
            to_status: to.to_string(),
            staff_id: None,
            created_at: DateTime::<Utc>::from_timestamp(1_700_000_000 + at_secs, 0).unwrap(),
        }
    }

    #[test]
    fn machine_advance_paths() {
        assert_eq!(next_status("dine_in", "placed"), Some("cooking"));
        assert_eq!(next_status("takeout", "placed"), Some("cooking"));
        assert_eq!(next_status("dine_in", "cooking"), Some("served"));
        assert_eq!(next_status("takeout", "cooking"), Some("ready"));
        assert_eq!(next_status("takeout", "ready"), Some("picked_up"));
        assert_eq!(next_status("dine_in", "ready"), Some("served"));
        assert_eq!(next_status("dine_in", "served"), None);
        assert_eq!(next_status("takeout", "picked_up"), None);
        assert_eq!(next_status("takeout", "awaiting_payment"), None);
        assert_eq!(next_status("takeout", "cancelled"), None);
    }

    #[test]
    fn machine_rejects_skips() {
        assert!(!is_valid_transition("takeout", "placed", "served"));
        assert!(!is_valid_transition("takeout", "placed", "picked_up"));
        assert!(!is_valid_transition("dine_in", "placed", "ready"));
        assert!(!is_valid_transition("dine_in", "cooking", "picked_up"));
        assert!(!is_valid_transition("dine_in", "ready", "picked_up"));
        assert!(!is_valid_transition("takeout", "cooking", "served"));
        assert!(!is_valid_transition("takeout", "ready", "served"));
        assert!(is_valid_transition("takeout", "cooking", "ready"));
    }

    /// CF-D5: an order with nothing for the kitchen skips the
    /// kitchen's steps, and only those.
    #[test]
    fn counter_only_orders_are_the_floors() {
        for status in ["placed", "cooking", "ready"] {
            assert_eq!(next_floor_status("dine_in", status), Some("served"));
        }
        assert_eq!(next_floor_status("takeout", "placed"), Some("ready"));
        assert_eq!(next_floor_status("takeout", "cooking"), Some("ready"));
        assert_eq!(next_floor_status("takeout", "ready"), Some("picked_up"));
        for status in ["served", "picked_up", "cancelled", "awaiting_payment"] {
            assert_eq!(next_floor_status("dine_in", status), None);
            assert_eq!(next_floor_status("takeout", status), None);
        }
    }

    #[test]
    fn dine_in_ready_is_an_optional_step() {
        assert!(is_valid_transition("dine_in", "cooking", "ready"));
        assert!(is_valid_transition("dine_in", "ready", "served"));
        assert!(is_valid_transition("dine_in", "cooking", "served"));
        assert_eq!(
            transition_area("dine_in", "cooking", "ready"),
            Some(TransitionArea::Kitchen)
        );
        assert_eq!(
            transition_area("dine_in", "ready", "served"),
            Some(TransitionArea::Service)
        );
    }

    #[test]
    fn areas_split_kitchen_and_service() {
        assert_eq!(
            transition_area("dine_in", "placed", "cooking"),
            Some(TransitionArea::Kitchen)
        );
        assert_eq!(
            transition_area("takeout", "cooking", "ready"),
            Some(TransitionArea::Kitchen)
        );
        assert_eq!(
            transition_area("dine_in", "cooking", "served"),
            Some(TransitionArea::Service)
        );
        assert_eq!(
            transition_area("takeout", "ready", "picked_up"),
            Some(TransitionArea::Service)
        );
        assert_eq!(transition_area("takeout", "placed", "served"), None);
        assert_eq!(transition_area("takeout", "cooking", "cancelled"), None);
    }

    #[test]
    fn durations_from_events() {
        let events = vec![
            event(1, "placed", 0),
            event(2, "cooking", 120),
            event(3, "ready", 720),
            event(4, "picked_up", 900),
        ];
        let d = prep_durations(&events);
        assert_eq!(d.wait_secs, Some(120));
        assert_eq!(d.prep_secs, Some(600));
        assert_eq!(d.ready_secs, Some(180));
    }

    #[test]
    fn durations_absent_without_events() {
        let d = prep_durations(&[]);
        assert_eq!(d, PrepDurations::default());
        let partial = vec![event(1, "placed", 0)];
        assert_eq!(prep_durations(&partial).prep_secs, None);
    }

    #[test]
    fn durations_dine_in_served_leg() {
        let events = vec![
            event(1, "placed", 0),
            event(2, "cooking", 60),
            event(3, "served", 660),
        ];
        let d = prep_durations(&events);
        assert_eq!(d.prep_secs, Some(600));
        assert_eq!(d.ready_secs, None);
    }
}
