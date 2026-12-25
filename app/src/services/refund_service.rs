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
//! - Item returns follow section 2.4 exactly: floor(L*q/Q)
//!   per line, except returning all remaining units
//!   refunds the line's remaining amount exactly, and
//!   cumulative refunds per line never exceed the line's
//!   net total L.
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
    let refunded = refund_repository::sum_for_payment(pool, payment_id).await?;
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
    let remainder =
        payment.amount_yen - refund_repository::sum_for_payment_in_tx(&mut tx, payment_id).await?;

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

    // Validate every line against its order and the
    // cumulative guards, computing section 2.4 amounts.
    let mut computed: Vec<(i64, i32, i64)> = Vec::new();
    let mut total: i64 = 0;
    for (order_item_id, order_id, session_of, line_qty, line_total) in locked {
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
        let refunded_qty =
            refund_repository::refunded_quantity_in_tx(&mut tx, order_item_id).await?;
        let refunded_yen = refund_repository::refunded_amount_in_tx(&mut tx, order_item_id).await?;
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
        let amount = return_amount(line_total, line_qty, refunded_qty, refunded_yen, quantity);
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
    // Square (WORKBOOK_SQUARE_PAYMENTS 3.4): ask Square
    // BEFORE anything is written. This transaction holds
    // the payment row's lock, so no second refund on this
    // payment can interleave while Square answers; a
    // refusal (or Square being unconfigured/unreachable)
    // returns Err and the rollback leaves the ledgers
    // untouched — the refund row below is born with
    // Square's answer attached, so refunds stay
    // append-only. The idempotency key names the payment,
    // the amount and the returned lines, so a retry of
    // the same refund after a crash mid-call returns
    // Square's original refund instead of a second one.
    let square_refund = match (is_square, &square_payment_id) {
        (true, Some(spid)) => {
            let mut key = format!("sq-ref-{payment_id}-{total}-");
            for (item_id, qty, _) in &computed {
                key.push_str(&format!("{item_id}x{qty},"));
            }
            match crate::services::square_service::SquareClient::from_config() {
                Some(client) => client.create_refund(&key, spid, total).await.ok(),
                None => None,
            }
        }
        _ => None,
    };
    if is_square && square_refund.is_none() {
        // The refusal itself is audited on its own
        // transaction: this refund's transaction is about
        // to roll back, and a refused money movement
        // should still leave a trace.
        let (target_type, target_id) = match &owner {
            RefundOwner::Order(id) => ("order", *id),
            RefundOwner::Session(id) => ("table_session", *id),
        };
        let mut audit_tx = pool.begin().await?;
        crate::repositories::audit_repository::record(
            &mut *audit_tx,
            Some(staff_id),
            "refund.square_failed",
            Some(target_type),
            Some(target_id),
            Some(&format!(
                "square refund of payment #{payment_id} ({total} yen) was not accepted; nothing recorded"
            )),
        )
        .await?;
        audit_tx.commit().await?;
        return Err(AppError::Conflict(
            crate::staff_text::current()
                .msg_square_refund_failed
                .to_string(),
        ));
    }
    let (order_id, session_id) = owner.ids();
    let refund_id = match &square_refund {
        Some((sq_refund_id, sq_status)) => {
            refund_repository::insert_square_refund_in_tx(
                &mut tx,
                payment_id,
                order_id,
                session_id,
                "return",
                total,
                reason,
                business_date,
                staff_id,
                sq_refund_id,
                sq_status,
            )
            .await?
        }
        None => {
            refund_repository::insert_refund_in_tx(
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
            .await?
        }
    };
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
    let (target_type, target_id) = match owner {
        RefundOwner::Order(id) => ("order", id),
        RefundOwner::Session(id) => ("table_session", id),
    };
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
            let orders: Vec<(i64, String)> = sqlx::query_as(
                "SELECT id, status FROM orders \
                 WHERE table_session_id = $1 AND status NOT IN ('cancelled', 'voided')",
            )
            .bind(id)
            .fetch_all(&mut *tx)
            .await?;
            for (order_id, status) in orders {
                if matches!(status.as_str(), "placed" | "cooking" | "awaiting_payment") {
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
        // A whole-bill void carries no refund_items: its
        // tax rows come from the owner's lines grouped by
        // rate (the full bill is what was unwound).
        let owner_orders: Vec<i64> = match (refund.order_id, refund.table_session_id) {
            (Some(order_id), _) => vec![order_id],
            (_, Some(session_id)) => order_repository::list_for_table_session(pool, session_id)
                .await?
                .iter()
                .map(|order| order.id)
                .collect(),
            _ => Vec::new(),
        };
        let items_by_order = order_repository::list_items_for_orders(pool, &owner_orders).await?;
        for (_, order_items) in items_by_order {
            for line in order_items {
                slip_lines.push(crate::escpos::RefundSlipLine {
                    name: line.item.name.clone(),
                    quantity: line.item.quantity,
                    amount_yen: line.item.line_total_yen,
                });
                *by_rate.entry(line.item.tax_rate).or_default() += line.item.line_total_yen;
            }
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
    let shop_name =
        crate::repositories::cms_repository::display_shop_name(pool, job.branch_id).await;
    let time = crate::views::jst_text(refund.created_at);
    let method_label = match payment.method {
        PaymentMethod::Cash => crate::print_text::REFUND_METHOD_CASH,
        PaymentMethod::CardExternal => crate::print_text::REFUND_METHOD_CARD,
        PaymentMethod::Square => crate::print_text::REFUND_METHOD_CARD,
        PaymentMethod::Komoju => crate::print_text::REFUND_METHOD_OTHER,
    };
    let kick = payment.method == PaymentMethod::Cash;
    match printers.station(&job.target).format {
        crate::config::PrinterFormat::StarPrnt => Ok(crate::escpos::render_refund_slip::<
            crate::starprnt::StarTicket,
        >(
            &shop_name,
            &time,
            refund.id,
            &slip_lines,
            &tax_rows,
            refund.amount_yen,
            &refund.reason,
            staff_name.as_deref().unwrap_or(""),
            method_label,
            kick,
            crate::escpos::paper_columns(printers.station(&job.target).paper_mm),
        )),
        crate::config::PrinterFormat::EscPos => {
            Ok(crate::escpos::render_refund_slip::<crate::escpos::Ticket>(
                &shop_name,
                &time,
                refund.id,
                &slip_lines,
                &tax_rows,
                refund.amount_yen,
                &refund.reason,
                staff_name.as_deref().unwrap_or(""),
                method_label,
                kick,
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
    use super::return_amount;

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
