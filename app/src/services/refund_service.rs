//! Refund ledger service (register programme Phase 2,
//! design sections 2.3 and 2.4): after-payment voids and
//! item returns.
//!
//! Rules enforced here, for every caller:
//! - Refunds are per payment. A payment is refundable iff
//!   method is cash or card_external and status is
//!   captured; the refundable remainder is validated
//!   inside the transaction, under the payment row's lock.
//! - An online payment is hard-refused with the guard
//!   message below — provider refunds live in the online payment
//!   dashboard, never in this app.
//! - A refund whose business date (the shop's
//!   changeover-aware business date) is already Z-closed is
//!   refused, under the per-branch register lock.
//! - Item returns follow section 2.4 on the line's
//!   discounted amount L' (the line net minus its part of
//!   the order's saved bill-discount share, owner ruling
//!   2026-12-25): floor(L'*q/Q) per line, except returning
//!   all remaining units refunds the line's remaining
//!   amount exactly, and cumulative refunds per line never
//!   exceed L'.
//! - Every refund queues its counter slip in the same
//!   transaction; the drawer kick rides the slip when the
//!   refund is against cash.

use std::collections::BTreeMap;

use sqlx::PgPool;

use crate::error::AppError;
use crate::models::ordering::{Payment, PaymentMethod, PaymentStatus, PrintJob};
use crate::models::tax::{TaxRounding, tax_from_inclusive};
use crate::repositories::{order_repository, payment_repository, refund_repository};

/// Who a refund belongs to: the mirror of its payment's
/// owner (exactly one of the two, as on the refunds row).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum RefundOwner {
    /// A takeout order.
    Order(i64),
    /// A dine-in table session.
    Session(i64),
}

impl RefundOwner {
    /// The (order_id, table_session_id) pair for the row.
    fn ids(&self) -> (Option<i64>, Option<i64>) {
        match self {
            RefundOwner::Order(id) => (Some(*id), None),
            RefundOwner::Session(id) => (None, Some(*id)),
        }
    }
}

/// Whether a payment can be refunded at all (method and
/// status), ignoring the remainder.
pub fn payment_is_refundable(payment: &Payment) -> bool {
    payment.status == PaymentStatus::Captured && payment.method.is_counter()
}

/// The refundable remainder of one payment: its captured
/// amount minus everything already refunded against it.
pub async fn refundable_remainder(pool: &PgPool, payment_id: i64) -> Result<i64, AppError> {
    let payment = payment_repository::find(pool, payment_id)
        .await?
        .ok_or(AppError::NotFound)?;
    // Square payments refund through Square, not the
    // drawer, but they are refundable (create_item_return
    // routes them); the counter-only predicate would
    // hide them from the refund panel.
    let refundable = payment_is_refundable(&payment)
        || (payment.status == PaymentStatus::Captured && payment.method == PaymentMethod::Square);
    if !refundable {
        return Ok(0);
    }
    let refunded = refund_repository::sum_for_payment(pool, payment_id).await?
        + refund_repository::reserved_for_payment(pool, payment_id).await?;
    Ok((payment.amount_yen - refunded).max(0))
}

/// One line of an item return: which order line, how many
/// units come back.
#[derive(Debug, Clone)]
pub struct ReturnLine {
    /// The order line being returned.
    pub order_item_id: i64,
    /// Units returned in this refund.
    pub quantity: i32,
}

/// The section 2.4 refund amount for returning `q` of a
/// line's remaining units: floor(L * q / Q) over the
/// line's full quantity, except returning ALL remaining
/// units refunds the line's remaining amount exactly.
pub fn return_amount(
    line_total_yen: i64,
    line_quantity: i32,
    already_refunded_qty: i64,
    already_refunded_yen: i64,
    quantity: i32,
) -> i64 {
    let remaining_qty = i64::from(line_quantity) - already_refunded_qty;
    if i64::from(quantity) >= remaining_qty {
        (line_total_yen - already_refunded_yen).max(0)
    } else if line_quantity > 0 {
        line_total_yen * i64::from(quantity) / i64::from(line_quantity)
    } else {
        0
    }
}

/// Reads a return form's `qty_<order line id>` fields. An
/// empty or zero quantity means the line stays. One quantity
/// that cannot be read (or is negative) refuses the whole
/// form: refunding only the readable lines would return less
/// than the person asked for without saying so.
pub fn return_lines_from_form(
    form: &std::collections::HashMap<String, String>,
) -> Result<Vec<ReturnLine>, AppError> {
    let mut lines = Vec::new();
    for (key, value) in form {
        let Some(rest) = key.strip_prefix("qty_") else {
            continue;
        };
        if value.trim().is_empty() {
            continue;
        }
        let line = rest.parse::<i64>().ok().zip(
            crate::validation::whole_number(value)
                .filter(|quantity| *quantity >= 0)
                .and_then(|quantity| i32::try_from(quantity).ok()),
        );
        let Some((order_item_id, quantity)) = line else {
            return Err(AppError::Conflict(
                crate::staff_text::current()
                    .msg_return_quantity_unreadable
                    .to_string(),
            ));
        };
        if quantity > 0 {
            lines.push(ReturnLine {
                order_item_id,
                quantity,
            });
        }
    }
    Ok(lines)
}

/// Each line's discounted amount `L'`: its net total minus
/// its part of the order's saved bill-discount share at
/// its tax rate (spec §8.3 shares, owner ruling
/// 2026-12-25). The order's share of a rate is split
/// across that order's lines at the rate by the same
/// largest-remainder rule that cut the shares from the
/// bill ([`crate::services::discount_shares::split`]), so
/// the lines' `L'` sum to what the order was charged.
/// `lines` is (line id, tax rate, line net); `shares` is
/// (tax rate, the order's share). Lines missing from the
/// answer have no discount (`L' = L`).
pub fn discounted_line_amounts(
    lines: &[(i64, i32, i64)],
    shares: &[(i32, i64)],
) -> BTreeMap<i64, i64> {
    let cut = crate::services::discount_shares::split(shares, lines);
    let mut out: BTreeMap<i64, i64> = lines.iter().map(|(id, _, total)| (*id, *total)).collect();
    for share in cut {
        if let Some(amount) = out.get_mut(&share.order_id) {
            *amount -= share.discount_yen;
        }
    }
    out
}

/// `L'` for every line of the given orders, read inside
/// the caller's transaction.
async fn discounted_amounts_for_orders_in_tx(
    conn: &mut sqlx::PgConnection,
    order_ids: &[i64],
) -> Result<BTreeMap<i64, i64>, AppError> {
    let lines: Vec<(i64, i64, i32, i64)> = sqlx::query_as(
        "SELECT oi.order_id, oi.id, oi.tax_rate, oi.line_total_yen FROM order_items oi \
         WHERE oi.order_id = ANY($1) ORDER BY oi.order_id, oi.id",
    )
    .bind(order_ids)
    .fetch_all(&mut *conn)
    .await?;
    let shares: Vec<(i64, i32, i64)> = sqlx::query_as(
        "SELECT order_id, tax_rate, discount_yen FROM order_discount_shares \
         WHERE order_id = ANY($1) ORDER BY order_id, tax_rate",
    )
    .bind(order_ids)
    .fetch_all(&mut *conn)
    .await?;
    let mut out = BTreeMap::new();
    for order_id in order_ids {
        let order_lines: Vec<(i64, i32, i64)> = lines
            .iter()
            .filter(|(o, ..)| o == order_id)
            .map(|(_, id, rate, total)| (*id, *rate, *total))
            .collect();
        let order_shares: Vec<(i32, i64)> = shares
            .iter()
            .filter(|(o, ..)| o == order_id)
            .map(|(_, rate, yen)| (*rate, *yen))
            .collect();
        out.extend(discounted_line_amounts(&order_lines, &order_shares));
    }
    Ok(out)
}

/// Spreads `amount` over the rates in proportion to
/// `bases`, by largest remainder (ties to the lower rate),
/// so the parts sum to `amount` exactly.
pub fn apportion_by_rate(amount: i64, bases: &BTreeMap<i32, i64>) -> BTreeMap<i32, i64> {
    let groups: Vec<(i64, i32, i64)> = bases
        .iter()
        .map(|(rate, base)| (i64::from(*rate), 0, *base))
        .collect();
    crate::services::discount_shares::split(&[(0, amount)], &groups)
        .into_iter()
        .filter_map(|share| {
            i32::try_from(share.order_id)
                .ok()
                .map(|rate| (rate, share.discount_yen))
        })
        .collect()
}

/// Creates one item-return refund against a chosen payment
/// (design sections 2.3/2.4). Returns the refund ID. The
/// caller (a controller) has already checked the
/// register_admin permission and that `expected` (the bill
/// or order in its URL) is in the staff member's branch;
/// every money rule is re-validated here inside the
/// transaction, and the audit row commits with the refund.
pub async fn create_item_return(
    pool: &PgPool,
    staff_id: i64,
    expected: RefundOwner,
    payment_id: i64,
    reason: &str,
    lines: &[ReturnLine],
) -> Result<i64, AppError> {
    let reason = reason.trim();
    if reason.is_empty() {
        return Err(AppError::Conflict(
            crate::staff_text::current()
                .msg_a_refund_needs_a_reason
                .to_string(),
        ));
    }
    if lines.is_empty() || lines.iter().any(|line| line.quantity <= 0) {
        return Err(AppError::Conflict(
            crate::staff_text::current()
                .msg_choose_at_least_one_line
                .to_string(),
        ));
    }
    // App review H1: one entry per order line. Form keys
    // such as qty_7, qty_07 and qty_+7 all name line 7; each
    // would otherwise pass the remaining-quantity guard on
    // its own, against the same refunded totals.
    let mut merged: BTreeMap<i64, i64> = BTreeMap::new();
    for line in lines {
        *merged.entry(line.order_item_id).or_default() += i64::from(line.quantity);
    }
    let mut tx = pool.begin().await?;
    let payment = payment_repository::find_in_tx(&mut tx, payment_id)
        .await?
        .ok_or(AppError::NotFound)?;
    let owner = match (payment.order_id, payment.table_session_id) {
        (Some(order_id), None) => RefundOwner::Order(order_id),
        (None, Some(session_id)) => RefundOwner::Session(session_id),
        _ => {
            return Err(AppError::Conflict(
                crate::staff_text::current()
                    .msg_the_payment_has_no_bill
                    .to_string(),
            ));
        }
    };
    // App review H2: the payment must be the URL's bill's
    // (and so the working branch's). Any other reads as
    // absent, so no other bill's payment leaks.
    if owner != expected {
        return Err(AppError::NotFound);
    }
    // Refunds belong to the shop's business day (the
    // changeover-aware date the closing totals and the
    // closed-day guard key on), taken under the register
    // lock (H3) of the payment's branch (W1).
    let Some(business_date) =
        crate::services::register_service::open_business_day_in_tx(&mut tx, payment.branch_id)
            .await?
    else {
        return Err(AppError::Conflict(
            crate::staff_text::current()
                .msg_that_business_day_is_already
                .to_string(),
        ));
    };
    if payment.method == PaymentMethod::Komoju {
        return Err(AppError::Conflict(
            crate::staff_text::current()
                .msg_paid_online_refunds_for_online
                .to_string(),
        ));
    }
    // Square payments refund through Square (asked
    // inside this transaction, before the insert): the money never
    // touched the drawer, so the counter rule does not
    // apply — but the payment must be captured and carry
    // Square's payment id.
    let is_square = payment.method == PaymentMethod::Square;
    let square_payment_id = if is_square {
        if payment.status != PaymentStatus::Captured {
            return Err(AppError::Conflict(
                crate::staff_text::current()
                    .msg_only_a_captured_cash_or
                    .to_string(),
            ));
        }
        match payment.square_payment_id.clone() {
            Some(id) => Some(id),
            None => {
                return Err(AppError::Conflict(
                    crate::staff_text::current()
                        .msg_square_refund_unconfirmed
                        .to_string(),
                ));
            }
        }
    } else {
        None
    };
    if !is_square && !payment_is_refundable(&payment) {
        return Err(AppError::Conflict(
            crate::staff_text::current()
                .msg_only_a_captured_cash_or
                .to_string(),
        ));
    }
    // Phase 5: yen a Square refund request is still asking
    // for are held back, as if refunded.
    let remainder = payment.amount_yen
        - refund_repository::sum_for_payment_in_tx(&mut tx, payment_id).await?
        - refund_repository::reserved_for_payment(&mut *tx, payment_id).await?;

    // App review H1: lock the returned lines (id order, so
    // two returns never deadlock) before reading what was
    // already refunded against them. A second return of the
    // same line through another payment of a split bill
    // waits here and then sees this one's rows.
    let line_ids: Vec<i64> = merged.keys().copied().collect();
    let locked: Vec<(i64, i64, Option<i64>, i32, i64)> = sqlx::query_as(
        "SELECT oi.id, o.id, o.table_session_id, oi.quantity, oi.line_total_yen \
         FROM order_items oi JOIN orders o ON o.id = oi.order_id \
         WHERE oi.id = ANY($1) ORDER BY oi.id FOR UPDATE OF oi",
    )
    .bind(&line_ids)
    .fetch_all(&mut *tx)
    .await?;
    if locked.len() != line_ids.len() {
        return Err(AppError::Conflict(
            crate::staff_text::current()
                .msg_one_of_the_returned_lines
                .to_string(),
        ));
    }

    // Each line's discounted amount L' (owner ruling
    // 2026-12-25): the return refunds what the guest paid
    // for the line, not its undiscounted price.
    let mut order_ids: Vec<i64> = locked.iter().map(|row| row.1).collect();
    order_ids.sort_unstable();
    order_ids.dedup();
    let discounted = discounted_amounts_for_orders_in_tx(&mut tx, &order_ids).await?;

    // Validate every line against its order and the
    // cumulative guards, computing section 2.4 amounts.
    let mut computed: Vec<(i64, i32, i64)> = Vec::new();
    let mut total: i64 = 0;
    for (order_item_id, order_id, session_of, line_qty, line_total) in locked {
        let line_total = discounted
            .get(&order_item_id)
            .copied()
            .unwrap_or(line_total);
        let belongs = match owner {
            RefundOwner::Order(id) => order_id == id,
            RefundOwner::Session(id) => session_of == Some(id),
        };
        if !belongs {
            return Err(AppError::Conflict(
                crate::staff_text::current()
                    .msg_one_of_the_returned_lines_2
                    .to_string(),
            ));
        }
        let quantity = merged[&order_item_id];
        // Phase 5: units and yen a SENDING Square request
        // returns are held back, as if returned.
        let (reserved_qty, reserved_yen) =
            refund_repository::reserved_for_line_in_tx(&mut tx, order_item_id).await?;
        let refunded_qty = refund_repository::refunded_quantity_in_tx(&mut tx, order_item_id)
            .await?
            + reserved_qty;
        let refunded_yen =
            refund_repository::refunded_amount_in_tx(&mut tx, order_item_id).await? + reserved_yen;
        let Ok(quantity) = i32::try_from(quantity) else {
            return Err(AppError::Conflict(
                crate::staff_text::current()
                    .msg_a_return_quantity_exceeds_what
                    .to_string(),
            ));
        };
        if i64::from(quantity) > i64::from(line_qty) - refunded_qty {
            return Err(AppError::Conflict(
                crate::staff_text::current()
                    .msg_a_return_quantity_exceeds_what
                    .to_string(),
            ));
        }
        // Never past L' in total, whatever earlier returns
        // refunded.
        let amount = return_amount(line_total, line_qty, refunded_qty, refunded_yen, quantity)
            .min((line_total - refunded_yen).max(0));
        total += amount;
        computed.push((order_item_id, quantity, amount));
    }
    if total <= 0 {
        return Err(AppError::Conflict(
            crate::staff_text::current()
                .msg_the_return_totals_zero_yen
                .to_string(),
        ));
    }
    if total > remainder {
        return Err(AppError::Conflict(crate::staff_text::current().fill2(
            crate::staff_text::current().msg_the_return_of_yen_exceeds,
            total,
            remainder,
        )));
    }
    let (order_id, session_id) = owner.ids();
    let (target_type, target_id) = match owner {
        RefundOwner::Order(id) => ("order", id),
        RefundOwner::Session(id) => ("table_session", id),
    };
    // Square (phase 5, CR-2/CR-3/MONEY-10): the request is
    // recorded FIRST, with its lines and its own key, and
    // committed under every guard above; Square is asked
    // only after the commit, with no lock held. The ledger
    // row is written once Square accepts (see
    // `send_square_refund`): refunds stay append-only.
    if square_payment_id.is_some() {
        let request_id = refund_repository::insert_square_request_in_tx(
            &mut tx,
            payment_id,
            order_id,
            session_id,
            total,
            reason,
            business_date,
            staff_id,
        )
        .await?;
        for (order_item_id, quantity, amount) in &computed {
            refund_repository::insert_square_request_item_in_tx(
                &mut tx,
                request_id,
                *order_item_id,
                *quantity,
                *amount,
            )
            .await?;
        }
        crate::repositories::audit_repository::record(
            &mut *tx,
            Some(staff_id),
            "refund.square_requested",
            Some(target_type),
            Some(target_id),
            Some(&format!(
                "square refund request #{request_id} ({total} yen): {reason}"
            )),
        )
        .await?;
        tx.commit().await?;
        return match send_square_refund(pool, request_id, Some(staff_id)).await? {
            SquareRefundSend::Accepted(refund_id) => Ok(refund_id),
            SquareRefundSend::Refused => Err(AppError::Conflict(
                crate::staff_text::current()
                    .msg_square_refund_failed
                    .to_string(),
            )),
            SquareRefundSend::Unconfirmed => Err(AppError::Conflict(
                crate::staff_text::current()
                    .msg_square_refund_confirming
                    .to_string(),
            )),
        };
    }
    let refund_id = refund_repository::insert_refund_in_tx(
        &mut tx,
        payment_id,
        order_id,
        session_id,
        "return",
        total,
        reason,
        business_date,
        staff_id,
    )
    .await?;
    for (order_item_id, quantity, amount) in &computed {
        refund_repository::insert_refund_item_in_tx(
            &mut tx,
            refund_id,
            *order_item_id,
            *quantity,
            *amount,
        )
        .await?;
    }
    // Backstop (section 2.4): cumulative refunds per line
    // never exceed the line's net total L. Should any path
    // above ever let one through, nothing is committed.
    let over: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM order_items oi \
         WHERE oi.id = ANY($1) AND oi.line_total_yen < \
         (SELECT COALESCE(SUM(ri.amount_yen), 0) FROM refund_items ri \
          WHERE ri.order_item_id = oi.id))",
    )
    .bind(&line_ids)
    .fetch_one(&mut *tx)
    .await?;
    if over {
        return Err(AppError::Conflict(
            crate::staff_text::current()
                .msg_a_return_quantity_exceeds_what
                .to_string(),
        ));
    }
    if refund_slip_station_ready(&mut tx, refund_id).await? {
        refund_repository::insert_refund_print_job_in_tx(&mut tx, order_id, session_id, refund_id)
            .await?;
    }
    crate::repositories::audit_repository::record(
        &mut *tx,
        Some(staff_id),
        "refund.return",
        Some(target_type),
        Some(target_id),
        Some(&format!("refund #{refund_id}: {reason}")),
    )
    .await?;
    tx.commit().await?;
    Ok(refund_id)
}

/// How sending one Square refund request ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SquareRefundSend {
    /// Square accepted it: the ledger refund row (this id)
    /// is written and its slip queued.
    Accepted(i64),
    /// Square refused it: the request is marked REFUSED and
    /// audited; nothing reaches the ledger, no money moved.
    Refused,
    /// No answer: the request stays SENDING for the sweep.
    Unconfirmed,
}

/// Sends one SENDING Square refund request with its own key
/// (`sq-ref-<id>`, phase 5) and records the answer. No lock
/// is held during the call. Safe to repeat: Square answers a
/// repeated key with the original refund, and a request no
/// longer SENDING is left alone.
pub async fn send_square_refund(
    pool: &PgPool,
    request_id: i64,
    staff_id: Option<i64>,
) -> Result<SquareRefundSend, AppError> {
    let settled = |request: &refund_repository::SquareRefundRequest| match request.status.as_str() {
        "ACCEPTED" => Some(SquareRefundSend::Accepted(
            request.refund_id.unwrap_or_default(),
        )),
        "REFUSED" => Some(SquareRefundSend::Refused),
        _ => None,
    };
    let Some(client) = crate::services::square_service::SquareClient::from_config() else {
        return Ok(SquareRefundSend::Unconfirmed);
    };
    let request = {
        let mut tx = pool.begin().await?;
        let request = refund_repository::find_square_request_in_tx(&mut tx, request_id).await?;
        tx.commit().await?;
        request.ok_or(AppError::NotFound)?
    };
    if let Some(done) = settled(&request) {
        return Ok(done);
    }
    let Some(square_payment_id) = request.square_payment_id.clone() else {
        return Ok(SquareRefundSend::Unconfirmed);
    };
    let answer = client
        .create_refund(
            &request.idempotency_key(),
            &square_payment_id,
            request.amount_yen,
        )
        .await;
    let mut tx = pool.begin().await?;
    let request = refund_repository::find_square_request_in_tx(&mut tx, request_id)
        .await?
        .ok_or(AppError::NotFound)?;
    if let Some(done) = settled(&request) {
        // Another sender (the sweep, a retry) got there first.
        return Ok(done);
    }
    match answer {
        Ok((square_refund_id, status)) => {
            let status = if status.is_empty() {
                "PENDING".to_string()
            } else {
                status
            };
            let items = refund_repository::square_request_items_in_tx(&mut tx, request_id).await?;
            let refund_id = refund_repository::insert_square_refund_in_tx(
                &mut tx,
                request.payment_id,
                request.order_id,
                request.table_session_id,
                "return",
                request.amount_yen,
                &request.reason,
                request.business_date,
                request.staff_id,
                &square_refund_id,
                &status,
            )
            .await?;
            for (order_item_id, quantity, amount) in &items {
                refund_repository::insert_refund_item_in_tx(
                    &mut tx,
                    refund_id,
                    *order_item_id,
                    *quantity,
                    *amount,
                )
                .await?;
            }
            refund_repository::mark_square_request_accepted_in_tx(
                &mut tx,
                request_id,
                refund_id,
                &square_refund_id,
                &status,
            )
            .await?;
            if refund_slip_station_ready(&mut tx, refund_id).await? {
                refund_repository::insert_refund_print_job_in_tx(
                    &mut tx,
                    request.order_id,
                    request.table_session_id,
                    refund_id,
                )
                .await?;
            }
            let (target_type, target_id) = match (request.order_id, request.table_session_id) {
                (Some(id), _) => ("order", id),
                (None, Some(id)) => ("table_session", id),
                (None, None) => ("payment", request.payment_id),
            };
            crate::repositories::audit_repository::record(
                &mut *tx,
                staff_id.or(Some(request.staff_id)),
                "refund.return",
                Some(target_type),
                Some(target_id),
                Some(&format!(
                    "refund #{refund_id} (square {square_refund_id} {status}, request #{request_id}): {}",
                    request.reason
                )),
            )
            .await?;
            tx.commit().await?;
            Ok(SquareRefundSend::Accepted(refund_id))
        }
        Err(crate::services::square_service::CallError::Refused) => {
            refund_repository::mark_square_request_refused_in_tx(&mut tx, request_id).await?;
            crate::repositories::audit_repository::record(
                &mut *tx,
                staff_id.or(Some(request.staff_id)),
                "refund.square_failed",
                Some("payment"),
                Some(request.payment_id),
                Some(&format!(
                    "square refund request #{request_id} of payment #{} ({} yen) was not accepted; nothing refunded",
                    request.payment_id, request.amount_yen
                )),
            )
            .await?;
            tx.commit().await?;
            Ok(SquareRefundSend::Refused)
        }
        Err(crate::services::square_service::CallError::Unknown) => {
            tx.commit().await?;
            Ok(SquareRefundSend::Unconfirmed)
        }
    }
}

/// Re-reads one accepted Square refund's status and records
/// a change on its request (phase 5, CR-9); FAILED or
/// REJECTED raises a `refund_failed` alert on the payment.
/// Used by the `refund.updated` webhook and the sweep.
pub async fn follow_square_refund(pool: &PgPool, request_id: i64) -> Result<(), AppError> {
    let Some(client) = crate::services::square_service::SquareClient::from_config() else {
        return Ok(());
    };
    let request = {
        let mut tx = pool.begin().await?;
        let request = refund_repository::find_square_request_in_tx(&mut tx, request_id).await?;
        tx.commit().await?;
        request
    };
    let Some(request) = request else {
        return Ok(());
    };
    let Some(square_refund_id) = request.square_refund_id.clone() else {
        return Ok(());
    };
    let Ok(status) = client.get_refund_status(&square_refund_id).await else {
        return Ok(());
    };
    if status.is_empty() || request.square_status.as_deref() == Some(status.as_str()) {
        return Ok(());
    }
    let mut tx = pool.begin().await?;
    refund_repository::set_square_request_status_in_tx(&mut tx, request_id, &status).await?;
    if status == "FAILED" || status == "REJECTED" {
        payment_repository::insert_alert(
            &mut tx,
            request.payment_id,
            "refund_failed",
            &format!("square refund {square_refund_id} ended {status}"),
        )
        .await?;
    }
    tx.commit().await?;
    Ok(())
}

/// The refund half of the reconcile sweep: re-send SENDING
/// requests, follow accepted ones still PENDING. Returns how
/// many it handled.
pub async fn sweep_square_refunds(pool: &PgPool) -> Result<usize, AppError> {
    if crate::services::square_service::SquareClient::from_config().is_none() {
        return Ok(0);
    }
    let requests = refund_repository::list_open_square_requests(pool, 200).await?;
    let mut touched = 0;
    for request in requests {
        let result = if request.status == "SENDING" {
            send_square_refund(pool, request.id, None).await.map(|_| ())
        } else {
            follow_square_refund(pool, request.id).await
        };
        match result {
            Ok(()) => touched += 1,
            Err(e) => tracing::error!(
                "square refund sweep failed for request {}: {e:?}",
                request.id
            ),
        }
    }
    Ok(touched)
}

/// Voids a whole bill (design section 2.3): every
/// refundable payment of the owner gets a full-remainder
/// kind='void' refund in one transaction, the owner is
/// stamped voided, and a dine-in session's orders (or the
/// takeout order itself) move to status 'voided'. Online
/// payments are never refunded (the guard); a bill whose
/// only payments are online still stamps voided with no
/// refund rows, and the caller surfaces that. Returns the
/// refund IDs created.
pub async fn void_bill(
    pool: &PgPool,
    staff_id: i64,
    owner: RefundOwner,
    reason: &str,
) -> Result<Vec<i64>, AppError> {
    let reason = reason.trim();
    if reason.is_empty() {
        return Err(AppError::Conflict(
            crate::staff_text::current()
                .msg_a_void_needs_a_reason
                .to_string(),
        ));
    }
    // The void's branch is the owner's (W1); its business
    // date and closed-day guard are taken under that
    // branch's register lock (app review H3).
    let branch_id = match owner {
        RefundOwner::Order(id) => {
            crate::repositories::order_repository::find(pool, id)
                .await?
                .ok_or(AppError::NotFound)?
                .branch_id
        }
        RefundOwner::Session(id) => {
            crate::repositories::table_session_repository::find_by_id(pool, id)
                .await?
                .ok_or(AppError::NotFound)?
                .branch_id
        }
    };
    let mut tx = pool.begin().await?;
    let Some(business_date) =
        crate::services::register_service::open_business_day_in_tx(&mut tx, branch_id).await?
    else {
        return Err(AppError::Conflict(
            crate::staff_text::current()
                .msg_that_business_day_is_already
                .to_string(),
        ));
    };
    // Audit B3: a bill void is a correction of a settled
    // bill. The session row is locked first so no payment,
    // unlock or order can slip in, and an open or
    // bill-requested session is refused: it is corrected
    // with item cancel or comp instead (owner ruling
    // 2026-12-25).
    // A table order belongs to its bill: it is voided only
    // with that bill, never on its own from the board.
    if let RefundOwner::Order(id) = owner {
        let session: Option<Option<i64>> =
            sqlx::query_scalar("SELECT table_session_id FROM orders WHERE id = $1 FOR UPDATE")
                .bind(id)
                .fetch_optional(&mut *tx)
                .await?;
        if session.ok_or(AppError::NotFound)?.is_some() {
            return Err(AppError::Conflict(
                crate::staff_text::current()
                    .msg_table_orders_void_with_the_bill
                    .to_string(),
            ));
        }
    }
    if let RefundOwner::Session(id) = owner {
        let status = crate::repositories::table_session_repository::lock_status_in_tx(&mut tx, id)
            .await?
            .ok_or(AppError::NotFound)?;
        if status != "closed" {
            return Err(AppError::Conflict(
                crate::staff_text::current()
                    .msg_void_only_settled_bills
                    .to_string(),
            ));
        }
    }
    // MONEY-5: a bill counting on a Z-closed business date is
    // frozen into that closing; it is corrected with an item
    // return, dated today, instead of a void.
    let (guard_session, guard_order) = match owner {
        RefundOwner::Session(id) => (Some(id), None),
        RefundOwner::Order(id) => (None, Some(id)),
    };
    if crate::repositories::register_repository::bill_sales_date_closed_in_tx(
        &mut tx,
        guard_session,
        guard_order,
    )
    .await?
    {
        return Err(AppError::Conflict(
            crate::staff_text::current()
                .msg_bill_date_closed
                .to_string(),
        ));
    }
    let payments = match owner {
        RefundOwner::Order(id) => payment_repository::list_for_order_in_tx(&mut tx, id).await?,
        RefundOwner::Session(id) => payment_repository::list_for_session_in_tx(&mut tx, id).await?,
    };
    // Already voided owners refuse a second void.
    let already_voided: bool = match owner {
        RefundOwner::Order(id) => {
            sqlx::query_scalar("SELECT voided_at IS NOT NULL FROM orders WHERE id = $1")
                .bind(id)
                .fetch_optional(&mut *tx)
                .await?
                .unwrap_or(false)
        }
        RefundOwner::Session(id) => {
            sqlx::query_scalar("SELECT voided_at IS NOT NULL FROM table_sessions WHERE id = $1")
                .bind(id)
                .fetch_optional(&mut *tx)
                .await?
                .unwrap_or(false)
        }
    };
    if already_voided {
        return Err(AppError::Conflict(
            crate::staff_text::current()
                .msg_this_bill_has_already_been
                .to_string(),
        ));
    }
    // Phase 5 (MONEY-2): Square money is never voided by a
    // ledger row alone. A pending checkout, or a captured
    // Square payment with any unrefunded remainder, refuses
    // the void: staff cancel the checkout or refund the card
    // through Returns first.
    for payment in &payments {
        if payment.method != PaymentMethod::Square {
            continue;
        }
        let outstanding = match payment.status {
            PaymentStatus::Pending => true,
            PaymentStatus::Captured => {
                payment.amount_yen
                    - refund_repository::sum_for_payment_in_tx(&mut tx, payment.id).await?
                    > 0
            }
            _ => false,
        };
        if outstanding {
            return Err(AppError::Conflict(
                crate::staff_text::current()
                    .msg_void_square_outstanding
                    .to_string(),
            ));
        }
    }
    let (order_id, session_id) = owner.ids();
    let mut refund_ids: Vec<i64> = Vec::new();
    for payment in &payments {
        if payment.method == PaymentMethod::Komoju || !payment_is_refundable(payment) {
            continue;
        }
        let remainder = payment.amount_yen
            - refund_repository::sum_for_payment_in_tx(&mut tx, payment.id).await?;
        if remainder <= 0 {
            continue;
        }
        let refund_id = refund_repository::insert_refund_in_tx(
            &mut tx,
            payment.id,
            order_id,
            session_id,
            "void",
            remainder,
            reason,
            business_date,
            staff_id,
        )
        .await?;
        if refund_slip_station_ready(&mut tx, refund_id).await? {
            refund_repository::insert_refund_print_job_in_tx(
                &mut tx, order_id, session_id, refund_id,
            )
            .await?;
        }
        refund_ids.push(refund_id);
    }
    // W6: voiding restores the stock of orders that
    // were never served (workbook STOCK section 4);
    // served, ready and picked-up orders keep their
    // decrement — the food was made. Statuses are read
    // here, inside the transaction, before the void
    // moves them; orders already cancelled or voided
    // are not the void's to restore (their own cancel
    // already answered for them).
    match owner {
        RefundOwner::Order(id) => {
            let status: Option<String> =
                sqlx::query_scalar("SELECT status FROM orders WHERE id = $1")
                    .bind(id)
                    .fetch_optional(&mut *tx)
                    .await?;
            if matches!(
                status.as_deref(),
                Some("placed" | "cooking" | "awaiting_payment")
            ) {
                crate::repositories::stock_repository::restore_order_in_tx(
                    &mut tx,
                    branch_id,
                    id,
                    Some(staff_id),
                )
                .await?;
            }
        }
        RefundOwner::Session(id) => {
            // An order the payment itself marked served (its
            // event carries the closing instant) never left
            // the kitchen: it counts as not served.
            let unserved: Vec<i64> = sqlx::query_scalar(
                "SELECT o.id FROM orders o JOIN table_sessions s ON s.id = o.table_session_id \
                 WHERE s.id = $1 AND (o.status IN ('placed', 'cooking', 'awaiting_payment') \
                    OR (o.status = 'served' AND EXISTS ( \
                        SELECT 1 FROM order_status_events e \
                         WHERE e.order_id = o.id AND e.to_status = 'served' \
                           AND e.from_status IN ('placed', 'cooking') \
                           AND e.created_at = s.closed_at))) \
                 ORDER BY o.id",
            )
            .bind(id)
            .fetch_all(&mut *tx)
            .await?;
            for order_id in unserved {
                crate::repositories::stock_repository::restore_order_in_tx(
                    &mut tx,
                    branch_id,
                    order_id,
                    Some(staff_id),
                )
                .await?;
            }
        }
    }
    match owner {
        RefundOwner::Order(id) => {
            refund_repository::mark_order_voided_in_tx(&mut tx, id, staff_id, true).await?;
        }
        RefundOwner::Session(id) => {
            refund_repository::void_session_orders_in_tx(&mut tx, id, staff_id).await?;
            refund_repository::mark_session_voided_in_tx(&mut tx, id, staff_id).await?;
        }
    }
    // App review M3: the void and its audit row commit
    // together.
    let (target_type, target_id) = match owner {
        RefundOwner::Order(id) => ("order", id),
        RefundOwner::Session(id) => ("table_session", id),
    };
    crate::repositories::audit_repository::record(
        &mut *tx,
        Some(staff_id),
        "refund.void",
        Some(target_type),
        Some(target_id),
        Some(&format!("{reason} ({} refund(s))", refund_ids.len())),
    )
    .await?;
    tx.commit().await?;
    Ok(refund_ids)
}

/// The units a void takes back from a line: what was sold
/// less what was already returned.
fn quantity_left(sold: i32, returned: i64) -> i32 {
    sold - i32::try_from(returned).unwrap_or(sold).clamp(0, sold)
}

/// Renders a refund print job (the print service's
/// 'refund' dispatch arm): the Japanese refund slip of
/// design section 2.3, in the same signature shape as
/// billing's render_receipt_job.
pub async fn render_refund_job(
    pool: &PgPool,
    printers: &crate::services::printer_settings::EffectivePrinters,
    job: &PrintJob,
) -> Result<Vec<u8>, AppError> {
    let refund_id = refund_repository::refund_id_for_job(pool, job.id)
        .await?
        .ok_or_else(|| AppError::Conflict("refund job without a refund".to_string()))?;
    let refund = refund_repository::find(pool, refund_id)
        .await?
        .ok_or(AppError::NotFound)?;
    let payment = payment_repository::find(pool, refund.payment_id)
        .await?
        .ok_or(AppError::NotFound)?;
    let items = refund_repository::list_items(pool, refund_id).await?;
    let mut slip_lines: Vec<crate::escpos::RefundSlipLine> = Vec::new();
    let mut by_rate: BTreeMap<i32, i64> = BTreeMap::new();
    if items.is_empty() {
        // A whole-bill void carries no refund_items. What it
        // unwinds is what was still paid for: each live
        // line's discounted amount L' less its earlier
        // returns (MONEY-12). A void refund that covers all
        // of it prints those lines; one payment's part of a
        // split bill prints its share, spread over the
        // rates by largest remainder, so every slip's rows
        // add up to its own total.
        let mut owner_orders: Vec<i64> = match (refund.order_id, refund.table_session_id) {
            (Some(order_id), _) => vec![order_id],
            (_, Some(session_id)) => order_repository::list_for_table_session(pool, session_id)
                .await?
                .iter()
                .filter(|order| order.status != "cancelled")
                .map(|order| order.id)
                .collect(),
            _ => Vec::new(),
        };
        owner_orders.sort_unstable();
        let mut conn = pool.acquire().await?;
        let discounted = discounted_amounts_for_orders_in_tx(&mut conn, &owner_orders).await?;
        // Units and yen already returned, per line.
        let returned: BTreeMap<i64, (i64, i64)> = sqlx::query_as::<_, (i64, i64, i64)>(
            "SELECT ri.order_item_id, COALESCE(SUM(ri.quantity), 0)::bigint, \
                    COALESCE(SUM(ri.amount_yen), 0)::bigint \
             FROM refund_items ri JOIN order_items oi ON oi.id = ri.order_item_id \
             WHERE oi.order_id = ANY($1) GROUP BY ri.order_item_id",
        )
        .bind(&owner_orders)
        .fetch_all(&mut *conn)
        .await?
        .into_iter()
        .map(|(line_id, quantity, yen)| (line_id, (quantity, yen)))
        .collect();
        drop(conn);
        let items_by_order = order_repository::list_items_for_orders(pool, &owner_orders).await?;
        let mut rows: Vec<(i64, i64, String, i32, i32, i64)> = Vec::new();
        for (order_id, order_items) in items_by_order {
            for line in order_items {
                let (returned_quantity, returned_yen) =
                    returned.get(&line.item.id).copied().unwrap_or((0, 0));
                let left = discounted
                    .get(&line.item.id)
                    .copied()
                    .unwrap_or(line.item.line_total_yen)
                    - returned_yen;
                if left > 0 {
                    rows.push((
                        order_id,
                        line.item.id,
                        line.item.name.clone(),
                        quantity_left(line.item.quantity, returned_quantity),
                        line.item.tax_rate,
                        left,
                    ));
                }
            }
        }
        rows.sort_by_key(|row| (row.0, row.1));
        let mut remaining_by_rate: BTreeMap<i32, i64> = BTreeMap::new();
        for row in &rows {
            *remaining_by_rate.entry(row.4).or_default() += row.5;
        }
        let remaining: i64 = remaining_by_rate.values().sum();
        if refund.amount_yen >= remaining {
            for (_, _, name, quantity, _, amount_yen) in rows {
                slip_lines.push(crate::escpos::RefundSlipLine {
                    name,
                    quantity,
                    amount_yen,
                });
            }
            by_rate = remaining_by_rate;
        } else {
            slip_lines.push(crate::escpos::RefundSlipLine {
                name: crate::print_text::REFUND_VOID_SHARE.to_string(),
                quantity: 1,
                amount_yen: refund.amount_yen,
            });
            by_rate = apportion_by_rate(refund.amount_yen, &remaining_by_rate);
        }
    } else {
        for item in &items {
            let row: Option<(String, i32)> =
                sqlx::query_as("SELECT name, tax_rate FROM order_items WHERE id = $1")
                    .bind(item.order_item_id)
                    .fetch_optional(pool)
                    .await?;
            let (name, rate) =
                row.unwrap_or_else(|| (crate::print_text::REFUND_DELETED_ITEM.to_string(), 0));
            slip_lines.push(crate::escpos::RefundSlipLine {
                name,
                quantity: item.quantity,
                amount_yen: item.amount_yen,
            });
            *by_rate.entry(rate).or_default() += item.amount_yen;
        }
    }
    let rounding = TaxRounding::configured();
    let tax_rows: Vec<(i32, i64, i64)> = by_rate
        .into_iter()
        .map(|(rate, base)| (rate, base, tax_from_inclusive(base, rate, rounding)))
        .collect();
    let staff_name: Option<String> =
        sqlx::query_scalar("SELECT display_name FROM staff WHERE id = $1")
            .bind(refund.staff_id)
            .fetch_optional(pool)
            .await?;
    // The refund slip carries the same issuer details as the
    // formal receipt (RS-13), read from the branch's shop
    // settings; empty fields print nothing.
    let shop = crate::services::billing_service::receipt_shop(pool, job.branch_id).await;
    let time = crate::views::jst_text(refund.created_at);
    let method_label = match payment.method {
        PaymentMethod::Cash => crate::print_text::REFUND_METHOD_CASH,
        PaymentMethod::CardExternal => crate::print_text::REFUND_METHOD_CARD,
        PaymentMethod::Square => crate::print_text::REFUND_METHOD_CARD,
        PaymentMethod::Komoju => crate::print_text::REFUND_METHOD_OTHER,
    };
    // A copy never opens the drawer (FN-6).
    let kick = payment.method == PaymentMethod::Cash && job.reprint_of.is_none();
    match printers.station(&job.target).format {
        crate::config::PrinterFormat::StarPrnt => Ok(crate::escpos::render_refund_slip::<
            crate::starprnt::StarTicket,
        >(
            &shop,
            &time,
            refund.id,
            &slip_lines,
            &tax_rows,
            refund.amount_yen,
            &refund.reason,
            staff_name.as_deref().unwrap_or(""),
            method_label,
            kick,
            job.reprint_of.is_some(),
            crate::escpos::starprnt_columns(printers.station(&job.target).paper_mm),
        )),
        crate::config::PrinterFormat::EscPos => {
            Ok(crate::escpos::render_refund_slip::<crate::escpos::Ticket>(
                &shop,
                &time,
                refund.id,
                &slip_lines,
                &tax_rows,
                refund.amount_yen,
                &refund.reason,
                staff_name.as_deref().unwrap_or(""),
                method_label,
                kick,
                job.reprint_of.is_some(),
                crate::escpos::paper_columns(printers.station(&job.target).paper_mm),
            ))
        }
    }
}

/// Whether the refund's branch has a counter printer set up
/// (print cluster D): the refund slip is queued only then.
async fn refund_slip_station_ready(
    conn: &mut sqlx::PgConnection,
    refund_id: i64,
) -> Result<bool, AppError> {
    let branch_id: i64 = sqlx::query_scalar("SELECT branch_id FROM refunds WHERE id = $1")
        .bind(refund_id)
        .fetch_one(&mut *conn)
        .await?;
    Ok(crate::services::print_service::station_configured_in(conn, branch_id, "counter").await)
}

#[cfg(test)]
mod tests {
    use super::{apportion_by_rate, discounted_line_amounts, quantity_left, return_amount};

    /// CF-COUNTER-B5: one unreadable quantity refuses the
    /// whole form; full-width digits and stray spaces read.
    #[test]
    fn a_return_form_is_read_whole_or_not_at_all() {
        let form = |pairs: &[(&str, &str)]| {
            let form: std::collections::HashMap<String, String> = pairs
                .iter()
                .map(|(key, value)| (key.to_string(), value.to_string()))
                .collect();
            super::return_lines_from_form(&form).map(|mut lines| {
                lines.sort_by_key(|line| line.order_item_id);
                lines
                    .iter()
                    .map(|line| (line.order_item_id, line.quantity))
                    .collect::<Vec<_>>()
            })
        };
        assert_eq!(
            form(&[
                ("qty_7", "１"),
                ("qty_8", "2 "),
                ("qty_9", "0"),
                ("reason", "x")
            ])
            .unwrap(),
            vec![(7, 1), (8, 2)]
        );
        for bad in ["x", "-1", "1.5"] {
            assert!(form(&[("qty_7", "1"), ("qty_8", bad)]).is_err(), "{bad}");
        }
    }

    /// CF-COUNTER-B11: 12 sold, 5 returned, then a void: the
    /// slip lists the 7 that were left.
    #[test]
    fn void_slip_lists_the_units_left() {
        assert_eq!(quantity_left(12, 5), 7);
        assert_eq!(quantity_left(3, 0), 3);
        assert_eq!(quantity_left(2, 9), 0);
    }

    /// MONEY-12: one payment's part of a split void spreads
    /// over the rates and sums exactly to the refund.
    #[test]
    fn split_void_apportions_over_rates() {
        let bases = std::collections::BTreeMap::from([(8, 3000), (10, 6070)]);
        let parts = apportion_by_rate(4000, &bases);
        assert_eq!(parts.values().sum::<i64>(), 4000);
        assert_eq!(parts[&8], 1323);
        assert_eq!(parts[&10], 2677);
    }

    /// Owner ruling 2026-12-25 (WORKBOOK_SAFETY_FIXES SF-08):
    /// a 50% bill discount on 2 x ¥1,000 leaves L' = ¥1,000,
    /// so one returned unit refunds ¥500 and both ¥1,000.
    #[test]
    fn return_on_a_discounted_line() {
        let lines = [(7, 10, 2000)];
        let amounts = discounted_line_amounts(&lines, &[(10, 1000)]);
        assert_eq!(amounts[&7], 1000);
        assert_eq!(return_amount(amounts[&7], 2, 0, 0, 1), 500);
        assert_eq!(return_amount(amounts[&7], 2, 1, 500, 1), 500);
    }

    /// An order's share splits across its lines at that rate
    /// by largest remainder and sums back exactly; lines at
    /// another rate and undiscounted orders keep L.
    #[test]
    fn order_share_splits_across_lines() {
        let lines = [(1, 10, 1000), (2, 10, 500), (3, 8, 700)];
        let amounts = discounted_line_amounts(&lines, &[(10, 100)]);
        assert_eq!(amounts[&1] + amounts[&2], 1400);
        assert_eq!(amounts[&1], 933);
        assert_eq!(amounts[&2], 467);
        assert_eq!(amounts[&3], 700);
        let plain = discounted_line_amounts(&lines, &[]);
        assert_eq!(plain[&1], 1000);
    }

    /// Section 2.4: partial returns floor; returning all
    /// remaining units refunds the exact remainder.
    #[test]
    fn return_amount_math() {
        // L=1000, Q=3: one unit floors to 333.
        assert_eq!(return_amount(1000, 3, 0, 0, 1), 333);
        // After 333 refunded for 1 unit, the last 2 units
        // refund the exact remaining 667.
        assert_eq!(return_amount(1000, 3, 1, 333, 2), 667);
        // A middle partial still floors on the full line.
        assert_eq!(return_amount(1000, 3, 1, 333, 1), 333);
    }
}
