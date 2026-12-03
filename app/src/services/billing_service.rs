//! Billing (Session 5): the table bill, split payments,
//! counter payments, KOMOJU capture application, receipt
//! rendering, and the prepay sweeper.
//!
//! Money rules enforced here:
//! - A capture is applied only from a verified sighting (the
//!   webhook's signed payment object or the server-side
//!   session fetch on the return page), never from the
//!   redirect itself.
//! - The sighted total must equal the payment row's amount;
//!   a mismatch fails the payment loudly instead of closing
//!   anything.
//! - Applying a capture is idempotent: webhooks redeliver
//!   and customers refresh return pages.
//! - A table session closes exactly when captured payments
//!   cover the bill; the receipt job is queued in the same
//!   transaction.

use std::collections::BTreeMap;

use sqlx::PgPool;

use crate::error::AppError;
use crate::komoju::ProviderPayment;
use crate::models::ordering::{OrderWithItems, Payment, PrintJob};
use crate::models::tax::{TaxRounding, tax_from_inclusive};
use crate::repositories::{
    order_repository, payment_alert_repository, payment_repository, print_job_repository,
    table_repository, table_session_repository,
};

/// One tax-rate row of a bill, post-discount (design
/// section 3.4): the group's gross (post-item-discount)
/// subtotal, the bill discount distributed onto it, the
/// discounted base the tax is computed from, and the tax.
#[derive(Debug, Clone)]
pub struct TaxRowDetail {
    /// Tax rate percent.
    pub rate: i32,
    /// Group subtotal after item discounts, before the
    /// bill discount (S_r).
    pub gross: i64,
    /// Bill discount distributed onto this group (D_r).
    pub discount: i64,
    /// Discounted base (B_r = S_r - D_r).
    pub base: i64,
    /// Tax contained in the base, once per group.
    pub tax: i64,
}

/// A bill discount as entered by staff (design section
/// 3.2): kind plus the entered value; the yen resolution
/// happens against the bill's rate groups.
#[derive(Debug, Clone)]
pub struct BillDiscountInput {
    /// 'yen' or 'percent'.
    pub kind: String,
    /// Yen amount or whole percent, as entered.
    pub value: i64,
    /// Receipt label (coupon name etc.), when given.
    pub label: Option<String>,
}

/// Distributes a bill discount across tax-rate groups
/// (design section 3.4, NTA invoice Q&A Q69). `groups` is
/// (rate, post-item-discount subtotal S_r). Returns
/// (rate, discount D_r, base B_r) rows in input order and
/// the total discount. Percent: each group floors
/// independently. Fixed yen: largest-remainder
/// apportionment, residual yen going to the largest
/// fractional parts, ties broken by higher rate first.
pub fn distribute_bill_discount(
    groups: &[(i32, i64)],
    kind: Option<&str>,
    value: Option<i64>,
) -> (Vec<(i32, i64, i64)>, i64) {
    let zero: Vec<(i32, i64, i64)> = groups.iter().map(|(rate, s)| (*rate, 0, *s)).collect();
    let (Some(kind), Some(value)) = (kind, value) else {
        return (zero, 0);
    };
    let total_gross: i64 = groups.iter().map(|(_, s)| s).sum();
    if total_gross <= 0 || value <= 0 {
        return (zero, 0);
    }
    match kind {
        "percent" => {
            let p = value.min(100);
            let mut total = 0i64;
            let rows = groups
                .iter()
                .map(|(rate, s)| {
                    let d = s * p / 100;
                    total += d;
                    (*rate, d, s - d)
                })
                .collect();
            (rows, total)
        }
        "yen" => {
            let d_total = value.min(total_gross);
            let mut floors: Vec<i64> = Vec::new();
            let mut fracs: Vec<i64> = Vec::new();
            let mut floor_sum = 0i64;
            for (_, s) in groups {
                let numer = d_total * s;
                floors.push(numer / total_gross);
                fracs.push(numer % total_gross);
                floor_sum += numer / total_gross;
            }
            let mut residual = d_total - floor_sum;
            let mut order: Vec<usize> = (0..groups.len()).collect();
            order.sort_by(|&a, &b| {
                fracs[b]
                    .cmp(&fracs[a])
                    .then_with(|| groups[b].0.cmp(&groups[a].0))
            });
            for idx in order {
                if residual <= 0 {
                    break;
                }
                if floors[idx] < groups[idx].1 {
                    floors[idx] += 1;
                    residual -= 1;
                }
            }
            let rows = groups
                .iter()
                .enumerate()
                .map(|(i, (rate, s))| (*rate, floors[i], s - floors[i]))
                .collect();
            (rows, d_total)
        }
        _ => (zero, 0),
    }
}

/// A computed bill for one table session.
pub struct Bill {
    /// The session's non-cancelled orders, with items.
    pub orders: Vec<OrderWithItems>,
    /// (rate, discounted base, tax included) per tax class,
    /// the tax rounded once per class per bill.
    pub tax_rows: Vec<(i32, i64, i64)>,
    /// The full per-rate detail (gross / discount / base /
    /// tax) behind `tax_rows`.
    pub tax_detail: Vec<TaxRowDetail>,
    /// Grand total in yen (post-discount).
    pub total: i64,
    /// Total before the bill discount (sum of gross line
    /// totals, item discounts included in the lines).
    pub gross_total: i64,
    /// The bill discount resolved to yen.
    pub discount_total: i64,
    /// The sum of the lines' item discounts.
    pub item_discount_total: i64,
    /// The session's bill discount kind, when one is set.
    pub bill_discount_kind: Option<String>,
    /// The session's bill discount entered value.
    pub bill_discount_value: Option<i64>,
    /// The session's bill discount label.
    pub bill_discount_label: Option<String>,
    /// All payments recorded against the session.
    pub payments: Vec<Payment>,
    /// Captured total in yen.
    pub paid: i64,
    /// What is still owed.
    pub remaining: i64,
}

impl Bill {
    /// The frozen tax snapshot in the v2 shape (design
    /// section 3.6): per-rate gross/discount/base/tax rows
    /// plus the discount total.
    pub fn frozen_tax_json(&self) -> String {
        let rows: Vec<serde_json::Value> = self
            .tax_detail
            .iter()
            .map(|row| {
                serde_json::json!({
                    "rate": row.rate, "gross": row.gross,
                    "discount": row.discount, "base": row.base, "tax": row.tax,
                })
            })
            .collect();
        serde_json::json!({
            "v": 2, "rows": rows, "discount_total": self.discount_total,
        })
        .to_string()
    }
}

/// The v2 frozen-tax shape (design section 3.6).
#[derive(serde::Deserialize)]
struct FrozenTaxV2 {
    rows: Vec<FrozenTaxRow>,
    #[serde(default)]
    discount_total: i64,
}

/// One row of the v2 frozen-tax shape.
#[derive(serde::Deserialize)]
struct FrozenTaxRow {
    rate: i32,
    gross: i64,
    discount: i64,
    base: i64,
    tax: i64,
}

/// Computes the bill for a table session. Once the bill
/// has been requested, the totals come from the freeze
/// snapshot written at request time (M6): later events
/// (a cancel attempt, a status change, a menu edit) cannot
/// move a bill the customer has already been shown.
/// Sessions still open (or frozen before the snapshot
/// existed) compute live from their orders.
pub async fn compute_bill(pool: &PgPool, table_session_id: i64) -> Result<Bill, AppError> {
    let session = table_session_repository::find_by_id(pool, table_session_id)
        .await?
        .ok_or(AppError::NotFound)?;
    let orders_meta = order_repository::list_for_table_session(pool, table_session_id).await?;
    // D2: the items and options of every live order load in
    // two ANY(…) queries, not one round trip per order and
    // per item.
    let live_ids: Vec<i64> = orders_meta
        .iter()
        .filter(|meta| meta.status != "cancelled" && meta.status != "voided")
        .map(|meta| meta.id)
        .collect();
    let mut items_by_order = order_repository::list_items_for_orders(pool, &live_ids).await?;
    let mut orders: Vec<OrderWithItems> = Vec::new();
    let mut by_rate: BTreeMap<i32, i64> = BTreeMap::new();
    let mut item_discount_total: i64 = 0;
    for meta in orders_meta {
        if meta.status == "cancelled" || meta.status == "voided" {
            continue;
        }
        let with_items = OrderWithItems {
            items: items_by_order.remove(&meta.id).unwrap_or_default(),
            order: meta,
        };
        for line in &with_items.items {
            *by_rate.entry(line.item.tax_rate).or_default() += line.item.line_total_yen;
            item_discount_total += line.item.discount_yen;
        }
        orders.push(with_items);
    }
    let rounding = TaxRounding::configured();
    // Live detail: the session's bill discount distributed
    // over the rate groups (design section 3.4).
    let groups: Vec<(i32, i64)> = by_rate.into_iter().collect();
    let (distributed, live_discount_total) = distribute_bill_discount(
        &groups,
        session.bill_discount_kind.as_deref(),
        session.bill_discount_value,
    );
    let live_detail: Vec<TaxRowDetail> = groups
        .iter()
        .zip(distributed.iter())
        .map(|((rate, gross), (_, discount, base))| TaxRowDetail {
            rate: *rate,
            gross: *gross,
            discount: *discount,
            base: *base,
            tax: tax_from_inclusive(*base, *rate, rounding),
        })
        .collect();
    let live_total: i64 = live_detail.iter().map(|row| row.base).sum();
    let live_tax_rows: Vec<(i32, i64, i64)> = live_detail
        .iter()
        .map(|row| (row.rate, row.base, row.tax))
        .collect();
    let (total, tax_rows, tax_detail, discount_total) = match session.frozen_total_yen {
        Some(frozen_total) => {
            // v2 snapshot first; a v1 bare array of
            // (rate, subtotal, tax) triples parses with
            // discount = 0 (design section 3.6).
            let parsed_v2 = session
                .frozen_tax_json
                .as_deref()
                .and_then(|json| serde_json::from_str::<FrozenTaxV2>(json).ok());
            match parsed_v2 {
                Some(v2) => {
                    let detail: Vec<TaxRowDetail> = v2
                        .rows
                        .iter()
                        .map(|row| TaxRowDetail {
                            rate: row.rate,
                            gross: row.gross,
                            discount: row.discount,
                            base: row.base,
                            tax: row.tax,
                        })
                        .collect();
                    let rows: Vec<(i32, i64, i64)> = detail
                        .iter()
                        .map(|row| (row.rate, row.base, row.tax))
                        .collect();
                    (frozen_total, rows, detail, v2.discount_total)
                }
                None => {
                    let frozen_rows: Vec<(i32, i64, i64)> = session
                        .frozen_tax_json
                        .as_deref()
                        .and_then(|json| serde_json::from_str(json).ok())
                        .unwrap_or_else(|| live_tax_rows.clone());
                    let detail: Vec<TaxRowDetail> = frozen_rows
                        .iter()
                        .map(|(rate, subtotal, tax)| TaxRowDetail {
                            rate: *rate,
                            gross: *subtotal,
                            discount: 0,
                            base: *subtotal,
                            tax: *tax,
                        })
                        .collect();
                    (frozen_total, frozen_rows, detail, 0)
                }
            }
        }
        None => (live_total, live_tax_rows, live_detail, live_discount_total),
    };
    let payments = payment_repository::list_for_session(pool, table_session_id).await?;
    let paid: i64 = payments
        .iter()
        .filter(|p| p.status == "captured")
        .map(|p| p.amount_yen)
        .sum();
    Ok(Bill {
        orders,
        tax_rows,
        tax_detail,
        total,
        gross_total: total + discount_total + item_discount_total,
        discount_total,
        item_discount_total,
        bill_discount_kind: session.bill_discount_kind.clone(),
        bill_discount_value: session.bill_discount_value,
        bill_discount_label: session.bill_discount_label.clone(),
        payments,
        paid,
        remaining: total - paid,
    })
}

/// The session's live rate groups: (rate, post-item-discount
/// subtotal) over its non-cancelled, non-voided orders —
/// the input of the discount distribution, shared by the
/// bill computation's callers that must work from live
/// figures even while a freeze stands (the re-freeze).
async fn live_rate_groups(
    pool: &PgPool,
    table_session_id: i64,
) -> Result<Vec<(i32, i64)>, AppError> {
    let orders_meta = order_repository::list_for_table_session(pool, table_session_id).await?;
    let live_ids: Vec<i64> = orders_meta
        .iter()
        .filter(|meta| meta.status != "cancelled" && meta.status != "voided")
        .map(|meta| meta.id)
        .collect();
    let items_by_order = order_repository::list_items_for_orders(pool, &live_ids).await?;
    let mut by_rate: BTreeMap<i32, i64> = BTreeMap::new();
    for (order_id, items) in &items_by_order {
        let _ = order_id;
        for line in items {
            *by_rate.entry(line.item.tax_rate).or_default() += line.item.line_total_yen;
        }
    }
    Ok(by_rate.into_iter().collect())
}

/// Sets (or clears) a session's bill discount (design
/// sections 3.2 and 3.5). On an open session the discount
/// is stored and applies at the freeze. On a bill_requested
/// session with nothing paid and no pending payment, the
/// freeze is recomputed and overwritten atomically
/// (refreeze); once any payment exists the change is
/// refused — the only path then is unlock, adjust,
/// re-request. Returns the resolved discount in yen.
pub async fn set_session_bill_discount(
    pool: &PgPool,
    table_session_id: i64,
    input: Option<&BillDiscountInput>,
    _staff_id: i64,
) -> Result<i64, AppError> {
    let session = table_session_repository::find_by_id(pool, table_session_id)
        .await?
        .ok_or(AppError::NotFound)?;
    match session.status.as_str() {
        "open" | "bill_requested" => {}
        _ => {
            return Err(AppError::Conflict(
                "This session is closed; its bill can no longer be discounted.".to_string(),
            ));
        }
    }
    if let Some(input) = input {
        match input.kind.as_str() {
            "yen" if input.value > 0 => {}
            "percent" if (1..=100).contains(&input.value) => {}
            _ => {
                return Err(AppError::Conflict(
                    "Enter a yen amount over 0, or a percent between 1 and 100.".to_string(),
                ));
            }
        }
    }
    if session.status == "bill_requested" {
        let payments = payment_repository::list_for_session(pool, table_session_id).await?;
        let paid: i64 = payments
            .iter()
            .filter(|p| p.status == "captured")
            .map(|p| p.amount_yen)
            .sum();
        let has_pending = payments.iter().any(|p| p.status == "pending");
        if paid > 0 || has_pending {
            return Err(AppError::Conflict(
                "A discount cannot be applied or changed after a payment has been                  made or started. Unlock the bill first, adjust the discount,                  then request the bill again."
                    .to_string(),
            ));
        }
    }
    let groups = live_rate_groups(pool, table_session_id).await?;
    let (distributed, resolved) = distribute_bill_discount(
        &groups,
        input.map(|i| i.kind.as_str()),
        input.map(|i| i.value),
    );
    table_session_repository::set_bill_discount(
        pool,
        table_session_id,
        input.map(|i| i.kind.as_str()),
        input.map(|i| i.value),
        input.and_then(|i| i.label.as_deref()),
        resolved,
    )
    .await?;
    if session.status == "bill_requested" {
        let rounding = TaxRounding::configured();
        let detail: Vec<TaxRowDetail> = groups
            .iter()
            .zip(distributed.iter())
            .map(|((rate, gross), (_, discount, base))| TaxRowDetail {
                rate: *rate,
                gross: *gross,
                discount: *discount,
                base: *base,
                tax: tax_from_inclusive(*base, *rate, rounding),
            })
            .collect();
        let total: i64 = detail.iter().map(|row| row.base).sum();
        let probe = Bill {
            orders: Vec::new(),
            tax_rows: Vec::new(),
            tax_detail: detail,
            total,
            gross_total: total + resolved,
            discount_total: resolved,
            item_discount_total: 0,
            bill_discount_kind: input.map(|i| i.kind.clone()),
            bill_discount_value: input.map(|i| i.value),
            bill_discount_label: input.and_then(|i| i.label.clone()),
            payments: Vec::new(),
            paid: 0,
            remaining: total,
        };
        let affected = table_session_repository::refreeze_bill(
            pool,
            table_session_id,
            total,
            &probe.frozen_tax_json(),
        )
        .await?;
        if affected == 0 {
            return Err(AppError::Conflict(
                "Session is not in bill_requested state.".to_string(),
            ));
        }
    }
    Ok(resolved)
}

/// The bill request: open → bill_requested, freezing the
/// total and tax rows in the same update (M6). Ordering
/// already refuses from bill_requested; from here the
/// frozen figures are the bill, whatever happens to the
/// orders afterwards. A session with nothing to bill
/// (no live orders) cannot be frozen.
pub async fn request_bill(pool: &PgPool, table_session_id: i64) -> Result<(), AppError> {
    let session = table_session_repository::find_by_id(pool, table_session_id)
        .await?
        .ok_or(AppError::NotFound)?;
    if session.status != "open" {
        return Err(AppError::Conflict(
            "このお会計はすでに進行中か、終了しています。".to_string(),
        ));
    }
    let bill = compute_bill(pool, table_session_id).await?;
    if bill.orders.is_empty() {
        return Err(AppError::Conflict(
            "お会計できる注文がありません。".to_string(),
        ));
    }
    if bill.bill_discount_kind.is_some() {
        table_session_repository::set_bill_discount(
            pool,
            table_session_id,
            bill.bill_discount_kind.as_deref(),
            bill.bill_discount_value,
            bill.bill_discount_label.as_deref(),
            bill.discount_total,
        )
        .await?;
    }
    let tax_json = bill.frozen_tax_json();
    let affected =
        table_session_repository::freeze_bill(pool, table_session_id, bill.total, &tax_json)
            .await?;
    if affected == 0 {
        return Err(AppError::Conflict(
            "このお会計はすでに進行中か、終了しています。".to_string(),
        ));
    }
    Ok(())
}

/// Staff unlock: bill_requested → open (ordering resumes);
/// the freeze snapshot is cleared, so a later request
/// re-freezes from the then-current orders.
pub async fn unlock_bill(pool: &PgPool, table_session_id: i64) -> Result<(), AppError> {
    // Design section 3.5 guard: a pending KOMOJU payment is
    // marked cancelled in the same transaction as the
    // unlock — a stale pending row against the old frozen
    // total is exactly the capture-mismatch case the freeze
    // rule exists to prevent.
    let mut tx = pool.begin().await?;
    payment_repository::cancel_pending_komoju_for_session_in_tx(&mut tx, table_session_id).await?;
    let affected = table_session_repository::unlock_bill_in_tx(&mut tx, table_session_id).await?;
    if affected == 0 {
        tx.rollback().await?;
        return Err(AppError::Conflict(
            "Session is not in bill_requested state.".to_string(),
        ));
    }
    tx.commit().await?;
    Ok(())
}

/// What applying a capture did.
#[derive(Debug, PartialEq)]
pub enum CaptureOutcome {
    /// The payment is captured now (and its owner advanced).
    Captured,
    /// It was already captured — an idempotent no-op.
    AlreadyCaptured,
    /// The sighting is not a capture (still pending/failed at
    /// the provider); nothing changed.
    NotCaptured,
}

/// Applies one verified capture sighting to a payment.
///
/// The sighting must be a captured payment whose total
/// equals the payment row's amount. On the owner's side:
/// a takeout order flips awaiting_payment → placed and its
/// tickets queue; a table session closes (with its receipt
/// job) when the captured sum covers the bill.
pub async fn apply_capture(
    pool: &PgPool,
    payment_id: i64,
    sighting: &ProviderPayment,
) -> Result<CaptureOutcome, AppError> {
    if sighting.status != "captured" {
        return Ok(CaptureOutcome::NotCaptured);
    }
    let mut tx = pool.begin().await?;
    let payment: Option<Payment> = sqlx::query_as::<_, Payment>(
        "SELECT id, branch_id, table_session_id, order_id, method, amount_yen, tendered_yen,
                change_yen, komoju_session_id, komoju_payment_id, status,
                created_at, updated_at
           FROM payments WHERE id = $1 FOR UPDATE",
    )
    .bind(payment_id)
    .fetch_optional(&mut *tx)
    .await?;
    let Some(payment) = payment else {
        return Err(AppError::NotFound);
    };
    // Bind the sighting to this payment before applying
    // anything (M14): the provider must echo OUR payment id
    // as its external order number, and when both sides
    // name a session they must agree. A mis-routed sighting
    // (provider anomaly, replay against the wrong row) is
    // refused and alerted, never applied blind. The payment
    // itself is NOT failed — the money, if any, belongs to
    // a different payment. The alert commits with this
    // transaction before the refusal returns, following the
    // M7 pattern below.
    let bound = sighting.external_order_num.as_deref() == Some(payment.id.to_string().as_str())
        && match (&sighting.session_id, &payment.komoju_session_id) {
            (Some(reported), Some(known)) => reported == known,
            _ => true,
        };
    if !bound {
        tracing::error!(
            payment_id,
            sighting_id = %sighting.id,
            "capture sighting does not belong to this payment; refusing"
        );
        payment_alert_repository::insert_alert_in_tx(
            &mut tx,
            payment.id,
            "binding_mismatch",
            &format!(
                "Provider payment {} arrived for payment #{}, but its external order number or session does not match.",
                sighting.id, payment.id
            ),
        )
        .await?;
        tx.commit().await?;
        return Err(AppError::Conflict(
            "capture sighting does not belong to this payment".to_string(),
        ));
    }
    if payment.status == "captured" {
        tx.commit().await?;
        return Ok(CaptureOutcome::AlreadyCaptured);
    }
    if payment.status == "failed" {
        // M1: a capture sighting against a payment the
        // system already closed (staff cancel and the prepay
        // sweeper both fail pendings). The provider may hold
        // the customer's money, but applying the capture
        // here would resurrect a dead payment and take money
        // for an order that will never be fulfilled. Refuse
        // loudly: the row stays failed where staff can see
        // it, and the M7 alert (written and committed BEFORE
        // this refusal returns, so the webhook only acks
        // once the alert exists) puts the manual refund on
        // the orders board.
        payment_alert_repository::insert_alert_in_tx(
            &mut tx,
            payment_id,
            "capture_on_failed_payment",
            &format!(
                "Capture of {} yen (provider payment {}) sighted for failed payment #{payment_id};                  if the provider took the money, refund it in the KOMOJU dashboard.",
                sighting.total_yen, sighting.id
            ),
        )
        .await?;
        tx.commit().await?;
        tracing::error!(
            payment_id,
            sighted_payment = sighting.id.as_str(),
            "KOMOJU capture sighted for a failed payment; refusing to apply it"
        );
        return Err(AppError::Conflict(format!(
            "capture sighted for failed payment {payment_id}; refused"
        )));
    }
    if sighting.total_yen != payment.amount_yen {
        // Amount integrity: never close anything on a
        // mismatched sighting. The payment fails loudly so
        // staff see it; the log carries both figures.
        tracing::error!(
            payment_id,
            expected = payment.amount_yen,
            sighted = sighting.total_yen,
            "KOMOJU capture amount mismatch; failing the payment"
        );
        payment_repository::set_status_in_tx(&mut tx, payment_id, "failed", Some(&sighting.id))
            .await?;
        payment_alert_repository::insert_alert_in_tx(
            &mut tx,
            payment_id,
            "amount_mismatch",
            &format!(
                "Capture amount mismatch on payment #{payment_id}: expected {} yen,                  the provider sighted {} yen (provider payment {}). The payment was failed;                  check it in the KOMOJU dashboard.",
                payment.amount_yen, sighting.total_yen, sighting.id
            ),
        )
        .await?;
        tx.commit().await?;
        return Err(AppError::Conflict(format!(
            "payment amount mismatch: expected {}, sighted {}",
            payment.amount_yen, sighting.total_yen
        )));
    }
    payment_repository::set_status_in_tx(&mut tx, payment_id, "captured", Some(&sighting.id))
        .await?;

    if let Some(order_id) = payment.order_id {
        // Takeout prepay: flip the order to placed and queue
        // its tickets in this transaction (they print only
        // now, never before capture).
        let status: Option<String> =
            sqlx::query_scalar("SELECT status FROM orders WHERE id = $1 FOR UPDATE")
                .bind(order_id)
                .fetch_optional(&mut *tx)
                .await?;
        if status.as_deref() == Some("cancelled") {
            // M1: never take money for a cancelled order.
            // Staff cancel fails the order's pendings in the
            // same transaction, so this guard is the belt to
            // that braces: a capture racing the cancel is
            // refused here too. The capture mark above is
            // rolled back; the payment is then failed and the
            // M7 alert raised in a fresh transaction, so the
            // refusal is durable before the webhook acks it.
            tx.rollback().await?;
            let mut tx = pool.begin().await?;
            payment_repository::set_status_in_tx(&mut tx, payment_id, "failed", Some(&sighting.id))
                .await?;
            payment_alert_repository::insert_alert_in_tx(
                &mut tx,
                payment_id,
                "capture_after_cancel",
                &format!(
                    "Capture of {} yen (provider payment {}) sighted for cancelled order                      #{order_id} (payment #{payment_id}); if the provider took the money,                      refund it in the KOMOJU dashboard.",
                    sighting.total_yen, sighting.id
                ),
            )
            .await?;
            tx.commit().await?;
            tracing::error!(
                payment_id,
                order_id,
                "KOMOJU capture sighted for a cancelled order; refusing to apply it"
            );
            return Err(AppError::Conflict(format!(
                "capture sighted for cancelled order {order_id}; refused"
            )));
        }
        if status.as_deref() == Some("awaiting_payment") {
            sqlx::query("UPDATE orders SET status = 'placed' WHERE id = $1")
                .bind(order_id)
                .execute(&mut *tx)
                .await?;
            // W7: the capture move joins the status
            // history (system actor — no staff member).
            order_repository::record_status_event_in_tx(
                &mut tx,
                order_id,
                Some("awaiting_payment"),
                "placed",
                None,
            )
            .await?;
            let targets: Vec<String> = sqlx::query_scalar(
                "SELECT DISTINCT printer_target FROM order_items WHERE order_id = $1",
            )
            .bind(order_id)
            .fetch_all(&mut *tx)
            .await?;
            for target in targets {
                print_job_repository::insert_in_tx(
                    &mut tx,
                    payment.branch_id,
                    Some(order_id),
                    None,
                    &target,
                    "kitchen",
                )
                .await?;
            }
        }
    }

    if let Some(session_id) = payment.table_session_id {
        // M4/M5: the session row is locked for the rest of
        // the transaction, and the closure decision reads
        // the FROZEN total (M6) — a capture and a counter
        // payment can no longer interleave into an over- or
        // under-close.
        let locked = table_session_repository::find_by_id_in_tx(&mut tx, session_id).await?;
        let bill_total: i64 = match locked.as_ref().and_then(|s| s.frozen_total_yen) {
            Some(frozen) => frozen,
            None => order_repository::total_for_session_in_tx(&mut tx, session_id).await?,
        };
        let paid = payment_repository::captured_sum_in_tx(&mut tx, session_id).await?;
        let session_status: Option<String> = locked.map(|s| s.status);
        if bill_total > 0 && paid >= bill_total && session_status.as_deref() != Some("closed") {
            sqlx::query(
                "UPDATE table_sessions SET status = 'closed', closed_at = now() WHERE id = $1",
            )
            .bind(session_id)
            .execute(&mut *tx)
            .await?;
            print_job_repository::insert_in_tx(
                &mut tx,
                payment.branch_id,
                None,
                Some(session_id),
                "counter",
                "receipt",
            )
            .await?;
        }
    }

    tx.commit().await?;
    Ok(CaptureOutcome::Captured)
}

/// The outcome of a settled counter attempt.
pub struct CounterOutcome {
    /// The recorded payment; None when the session closed
    /// with nothing to record (a zero-yen bill, M8).
    pub payment: Option<Payment>,
    /// Whether the session closed (the receipt job was
    /// queued in the same transaction). False while a phone
    /// payment still reserves part of the bill (M3).
    pub session_closed: bool,
}

/// Records a counter payment (cash or external card)
/// against a bill_requested session.
///
/// Everything money-shaped is re-derived inside one
/// transaction that locks the session row (M4/M5): the
/// amount recorded is the part of the frozen bill that is
/// neither captured nor reserved by a live phone payment
/// (M3) — the counter can never collect money a pending
/// payment already covers. The session closes in the same
/// transaction when (and only when) nothing is left
/// uncovered or reserved; a zero-yen bill closes with no
/// payment row at all (M8).
pub async fn record_counter_payment(
    pool: &PgPool,
    table_session_id: i64,
    method: &str,
    tendered_yen: Option<i64>,
) -> Result<CounterOutcome, AppError> {
    let session = table_session_repository::find_by_id(pool, table_session_id)
        .await?
        .ok_or(AppError::NotFound)?;
    match session.status.as_str() {
        "bill_requested" => {}
        "closed" => {
            return Err(AppError::Conflict("Session is already closed.".to_string()));
        }
        _ => {
            return Err(AppError::Conflict(
                "Session is not awaiting payment.".to_string(),
            ));
        }
    }
    match method {
        "cash" | "card_external" => {}
        _ => return Err(AppError::Conflict("Unknown counter method.".to_string())),
    }

    let mut tx = pool.begin().await?;
    let locked = table_session_repository::find_by_id_in_tx(&mut tx, table_session_id)
        .await?
        .ok_or(AppError::NotFound)?;
    if locked.status != "bill_requested" {
        return Err(AppError::Conflict(
            "Session is not awaiting payment.".to_string(),
        ));
    }
    let total = match locked.frozen_total_yen {
        Some(frozen) => frozen,
        None => order_repository::total_for_session_in_tx(&mut tx, table_session_id).await?,
    };
    let paid = payment_repository::captured_sum_in_tx(&mut tx, table_session_id).await?;
    let reserved = payment_repository::pending_sum_in_tx(&mut tx, table_session_id).await?;
    let uncovered = (total - paid - reserved).max(0);

    if uncovered == 0 {
        if reserved > 0 {
            return Err(AppError::Conflict(
                "The rest of this bill is already being paid by phone; \
                 wait for it to finish before taking money at the counter."
                    .to_string(),
            ));
        }
        // M8: a zero-yen bill closes explicitly, with no
        // payment row (the receipt is the record).
        table_session_repository::set_status_in_tx(&mut tx, table_session_id, "closed").await?;
        print_job_repository::insert_in_tx(
            &mut tx,
            locked.branch_id,
            None,
            Some(table_session_id),
            "counter",
            "receipt",
        )
        .await?;
        tx.commit().await?;
        return Ok(CounterOutcome {
            payment: None,
            session_closed: true,
        });
    }

    let (tendered, change) = match method {
        "cash" => {
            let tendered = tendered_yen
                .ok_or_else(|| AppError::Conflict("Cash needs the tendered amount.".to_string()))?;
            if tendered < uncovered {
                return Err(AppError::Conflict(format!(
                    "Tendered {tendered} is short of the {} due.",
                    uncovered
                )));
            }
            (Some(tendered), Some(tendered - uncovered))
        }
        _ => (None, Some(0)),
    };
    let payment_id = payment_repository::insert_captured_counter(
        &mut tx,
        table_session_id,
        method,
        uncovered,
        tendered,
        change,
    )
    .await?;
    // Close only when nothing is reserved any more: with a
    // phone payment still in flight the session stays
    // bill_requested and the capture closes it when it
    // lands (or staff settle the rest if it never does).
    let session_closed = reserved == 0;
    if session_closed {
        table_session_repository::set_status_in_tx(&mut tx, table_session_id, "closed").await?;
        print_job_repository::insert_in_tx(
            &mut tx,
            locked.branch_id,
            None,
            Some(table_session_id),
            "counter",
            "receipt",
        )
        .await?;
    }
    tx.commit().await?;

    let payment = payment_repository::find(pool, payment_id)
        .await?
        .ok_or(AppError::NotFound)?;
    Ok(CounterOutcome {
        payment: Some(payment),
        session_closed,
    })
}

/// Renders a receipt job (Session 3's dispatch arm): the
/// session's itemised bill, tax breakdown, captured payment
/// lines and change; the drawer kicks when cash was among
/// the payments.
pub async fn render_receipt_job(
    pool: &PgPool,
    printers: &crate::services::printer_settings::EffectivePrinters,
    job: &PrintJob,
) -> Result<Vec<u8>, AppError> {
    let session_id = job
        .table_session_id
        .ok_or_else(|| AppError::Conflict("receipt job without a table session".to_string()))?;
    let bill = compute_bill(pool, session_id).await?;
    let session = table_session_repository::find_by_id(pool, session_id)
        .await?
        .ok_or(AppError::NotFound)?;
    let table = table_repository::find_by_id(pool, session.table_id).await?;
    let place = match table {
        Some(table) => format!("テーブル {}", table.label),
        None => "店内".to_string(),
    };
    let mut lines: Vec<crate::escpos::ReceiptLine> = Vec::new();
    for order in &bill.orders {
        for line in &order.items {
            // Receipt lines print GROSS (design section
            // 3.6); the item discount prints as its own
            // line under the amount.
            let discount_text = if line.item.discount_yen > 0 {
                Some(match line.item.discount_kind.as_deref() {
                    Some("percent") => format!(
                        "\u{3000}割引({}%) −{}",
                        line.item.discount_value.unwrap_or_default(),
                        crate::pricing::display_price(line.item.discount_yen)
                    ),
                    _ => format!(
                        "\u{3000}値引き −{}",
                        crate::pricing::display_price(line.item.discount_yen)
                    ),
                })
            } else {
                None
            };
            lines.push(crate::escpos::ReceiptLine {
                name: line.item.name.clone(),
                quantity: line.item.quantity,
                line_total_yen: line.item.line_total_yen + line.item.discount_yen,
                tax_rate: line.item.tax_rate,
                options: line
                    .options
                    .iter()
                    .map(|o| (o.option_name.clone(), o.value_name.clone()))
                    .collect(),
                discount_text,
            });
        }
    }
    let has_discount = bill.discount_total > 0 || bill.item_discount_total > 0;
    let receipt_subtotal = if has_discount {
        Some(bill.gross_total)
    } else {
        None
    };
    let receipt_bill_discount = if bill.discount_total > 0 {
        Some((
            bill.bill_discount_label.clone().unwrap_or_default(),
            bill.discount_total,
        ))
    } else {
        None
    };
    let payment_rows: Vec<(String, i64)> = bill
        .payments
        .iter()
        .filter(|p| p.status == "captured")
        .map(|p| {
            let label = match p.method.as_str() {
                "komoju" => "オンライン決済",
                "cash" => "現金",
                "card_external" => "カード",
                _ => "お支払い",
            };
            (label.to_string(), p.amount_yen)
        })
        .collect();
    let change: i64 = bill
        .payments
        .iter()
        .filter(|p| p.status == "captured")
        .filter_map(|p| p.change_yen)
        .sum();
    // What the customer handed over (RP-14): the sum of
    // the captured payments' tendered amounts; the
    // receipt prints it as お預かり ahead of the change.
    let tendered: i64 = bill
        .payments
        .iter()
        .filter(|p| p.status == "captured")
        .filter_map(|p| p.tendered_yen)
        .sum();
    let kick = bill
        .payments
        .iter()
        .any(|p| p.status == "captured" && p.method == "cash");
    // The receipt's clock is the job's queue time, not
    // the render time (CR-06): a CloudPRNT re-fetch must
    // serve byte-identical paper, and a first render and
    // a printer's second fetch can be minutes apart.
    let time = crate::views::jst_text(job.created_at);
    let shop_name =
        crate::repositories::cms_repository::display_shop_name(pool, job.branch_id).await;
    // The receipt's shop block (RP-14): the profile's
    // address, phone and invoice registration number
    // ride along when set. A profile read failure
    // degrades to the bare name (the display name above
    // already fell back the same way) — paper must not
    // fail for a CMS read.
    let profile = crate::repositories::cms_repository::get_profile(pool, job.branch_id)
        .await
        .ok();
    let shop = crate::escpos::ReceiptShop {
        name: shop_name,
        address: profile
            .as_ref()
            .map(|p| p.address.clone())
            .unwrap_or_default(),
        phone: profile
            .as_ref()
            .map(|p| p.phone.clone())
            .unwrap_or_default(),
        invoice_number: profile
            .as_ref()
            .map(|p| p.invoice_registration_number.clone())
            .unwrap_or_default(),
    };
    // The counter station's configured format picks
    // the command set; the receipt layout is shared
    // (see escpos::TicketBuilder).
    match printers.station(&job.target).format {
        crate::config::PrinterFormat::StarPrnt => Ok(crate::escpos::render_receipt_ext::<
            crate::starprnt::StarTicket,
        >(
            &shop,
            &place,
            &time,
            &lines,
            &bill.tax_rows,
            bill.total,
            &payment_rows,
            tendered,
            change,
            kick,
            receipt_subtotal,
            receipt_bill_discount
                .as_ref()
                .map(|(label, yen)| (label.as_str(), *yen)),
        )),
        crate::config::PrinterFormat::EscPos => {
            Ok(crate::escpos::render_receipt_ext::<crate::escpos::Ticket>(
                &shop,
                &place,
                &time,
                &lines,
                &bill.tax_rows,
                bill.total,
                &payment_rows,
                tendered,
                change,
                kick,
                receipt_subtotal,
                receipt_bill_discount
                    .as_ref()
                    .map(|(label, yen)| (label.as_str(), *yen)),
            ))
        }
    }
}

/// Re-checks stale pending payments against KOMOJU
/// before the fail passes run (S3-07). The webhook
/// handler ledgers an event BEFORE processing it, so a
/// crash between the ledger write and the capture's
/// commit leaves money the provider took but this app
/// never applied — and the provider's redelivery is then
/// acked as a duplicate of the ledgered event, so the
/// capture would never land. A pending payment old
/// enough to be swept is re-fetched once here: if the
/// money was in fact captured, the capture is applied
/// (and the fail passes below then skip the row, their
/// status predicates no longer matching); if it was not,
/// the sweep proceeds exactly as before. The population
/// mirrors the two fail passes': dine-in pendings on
/// non-closed sessions, and pendings of takeout orders
/// still awaiting payment.
pub async fn recheck_stale_pendings(pool: &PgPool) -> Result<u64, AppError> {
    let stale: Vec<i64> = sqlx::query_scalar(
        "SELECT p.id FROM payments p
          WHERE p.status = 'pending'
            AND p.komoju_session_id IS NOT NULL
            AND p.created_at < now() - interval '30 minutes'
            AND (
              EXISTS (SELECT 1 FROM table_sessions s
                       WHERE s.id = p.table_session_id AND s.status <> 'closed')
              OR EXISTS (SELECT 1 FROM orders o
                          WHERE o.id = p.order_id AND o.kind = 'takeout'
                            AND o.status = 'awaiting_payment')
            )",
    )
    .fetch_all(pool)
    .await?;
    let mut applied = 0u64;
    for payment_id in stale {
        match recheck_payment(pool, payment_id).await {
            Ok(CaptureOutcome::Captured) => applied += 1,
            Ok(_) => {}
            Err(e) => {
                tracing::warn!("stale pending re-check failed for payment {payment_id}: {e}");
            }
        }
    }
    Ok(applied)
}

/// Cancels takeout prepay orders abandoned for over 30
/// minutes (their pending payments fail with them). KOMOJU
/// expires the hosted session itself; this closes our side.
pub async fn cancel_stale_prepay(pool: &PgPool) -> Result<u64, AppError> {
    let stale: Vec<i64> = sqlx::query_scalar(
        "SELECT id FROM orders
          WHERE kind = 'takeout' AND status = 'awaiting_payment'
            AND created_at < now() - interval '30 minutes'",
    )
    .fetch_all(pool)
    .await?;
    let mut cancelled = 0u64;
    for order_id in stale {
        let mut tx = pool.begin().await?;
        // Payments first, then the order: the same lock
        // order the capture path takes (payment row, then
        // order row), so the two can never deadlock.
        sqlx::query(
            "UPDATE payments SET status = 'failed'
              WHERE order_id = $1 AND status = 'pending'",
        )
        .bind(order_id)
        .execute(&mut *tx)
        .await?;
        let affected = sqlx::query(
            "UPDATE orders SET status = 'cancelled'
              WHERE id = $1 AND status = 'awaiting_payment'",
        )
        .bind(order_id)
        .execute(&mut *tx)
        .await?
        .rows_affected();
        if affected == 1 {
            // W6: the abandoned prepay order was never
            // served; the stock its placement reserved
            // returns in the same transaction (workbook
            // STOCK section 4).
            let branch_id: i64 = sqlx::query_scalar("SELECT branch_id FROM orders WHERE id = $1")
                .bind(order_id)
                .fetch_one(&mut *tx)
                .await?;
            crate::repositories::stock_repository::restore_order_in_tx(
                &mut tx, branch_id, order_id, None,
            )
            .await?;
            // W7: the sweeper's cancel joins the status
            // history (system actor — no staff member).
            order_repository::record_status_event_in_tx(
                &mut tx,
                order_id,
                Some("awaiting_payment"),
                "cancelled",
                None,
            )
            .await?;
            cancelled += 1;
            tx.commit().await?;
        } else {
            // The order moved on (captured / cancelled by
            // staff) while its payments were being failed;
            // roll the fail back with everything else.
            tx.rollback().await?;
        }
    }
    Ok(cancelled)
}

/// Fails dine-in phone payments abandoned for over 30
/// minutes (RP-05, deciding billing OPEN-2): the same
/// lifetime and failure shape as the takeout prepay
/// sweep. A pending dine-in payment reserves its amount
/// against the frozen bill (M3), so an abandoned hosted
/// page would otherwise block the counter from ever
/// settling that table; failing the row releases the
/// reservation. The session itself is untouched — the
/// bill stays frozen and collectable. A capture in
/// flight holds the payment row's lock, and the status
/// predicate is re-evaluated against the locked row, so
/// a payment captured in the same moment is never
/// failed underneath its capture.
pub async fn fail_stale_dine_in_pendings(pool: &PgPool) -> Result<u64, AppError> {
    let affected = sqlx::query(
        "UPDATE payments p SET status = 'failed'
          FROM table_sessions s
         WHERE p.table_session_id = s.id
           AND p.status = 'pending'
           AND s.status <> 'closed'
           AND p.created_at < now() - interval '30 minutes'",
    )
    .execute(pool)
    .await?
    .rows_affected();
    Ok(affected)
}

/// The sweeper loop: every five minutes, stale pendings
/// are first re-checked against KOMOJU (S3-07), then
/// abandoned prepay orders are cancelled and stale
/// dine-in pending payments are failed. The shutdown watch ends the loop
/// after the pass in flight (RP-12), the same way the
/// server's other supervised tasks consume it, so a stop
/// no longer pays the supervisor's drain-abort timeout.
pub async fn run_sweeper(pool: PgPool, mut shutdown: tokio::sync::watch::Receiver<bool>) {
    loop {
        match recheck_stale_pendings(&pool).await {
            Ok(0) => {}
            Ok(n) => tracing::info!("sweeper applied {n} ledgered capture(s) on re-check"),
            Err(e) => tracing::error!("stale pending re-check pass failed: {e}"),
        }
        match cancel_stale_prepay(&pool).await {
            Ok(0) => {}
            Ok(n) => tracing::info!("prepay sweeper cancelled {n} abandoned order(s)"),
            Err(e) => tracing::error!("prepay sweeper pass failed: {e}"),
        }
        match fail_stale_dine_in_pendings(&pool).await {
            Ok(0) => {}
            Ok(n) => tracing::info!("sweeper failed {n} stale dine-in pending payment(s)"),
            Err(e) => tracing::error!("dine-in pending sweep failed: {e}"),
        }
        tokio::select! {
            () = tokio::time::sleep(std::time::Duration::from_secs(300)) => {}
            _ = shutdown.changed() => break,
        }
    }
    tracing::info!("prepay sweeper stopped");
}

/// True when the error is a Postgres unique violation
/// (SQLSTATE 23505) — the signal that a payment start lost
/// the race against the one-pending-per-order index.
fn is_unique_violation(error: &AppError) -> bool {
    match error {
        AppError::Db(sqlx::Error::Database(db)) => db.code().is_some_and(|code| code == "23505"),
        _ => false,
    }
}

/// Starts one KOMOJU hosted payment: records the pending
/// payment, creates the session with the payment ID as the
/// external order number, and returns the hosted page URL to
/// redirect the customer to. Return/cancel URLs are built on
/// the configured public base URL.
/// Whether a fetched KOMOJU session can still take the
/// customer's payment (S3-08): it carries a hosted URL
/// and its status is not a known-closed spelling.
fn session_reusable(state: &crate::komoju::SessionState) -> bool {
    state.session_url.is_some()
        && !matches!(
            state.status.as_str(),
            "expired" | "cancelled" | "canceled" | "failed"
        )
}

pub async fn start_komoju_payment(
    pool: &PgPool,
    table_session_id: Option<i64>,
    order_id: Option<i64>,
    amount_yen: i64,
    return_path: &str,
    cancel_path: &str,
) -> Result<String, AppError> {
    let client = crate::komoju::client().ok_or_else(|| {
        AppError::Conflict("オンライン決済は現在ご利用いただけません。".to_string())
    })?;
    // M2: one order gets ONE live pending payment. A repeated
    // start (double-tap, back-button, second tab) reuses the
    // existing row and only refreshes its hosted session
    // below, so the customer can never hold two payable
    // sessions for one order. The partial unique index
    // (migration 20261114000013) is the backstop when two
    // starts race this lookup.
    let existing = match order_id {
        Some(oid) => payment_repository::find_pending_for_order(pool, oid).await?,
        None => match table_session_id {
            // M3, the session side: a live pending payment
            // reserves its amount. A repeated start for the
            // SAME amount reuses the pending row (only its
            // hosted session is refreshed below); a start
            // that would push reserved + new past the
            // remaining balance is refused, so two live
            // pendings can never cover the same yen twice.
            Some(sid) => {
                let pendings = payment_repository::live_pendings_for_session(pool, sid).await?;
                match pendings.iter().find(|p| p.amount_yen == amount_yen) {
                    Some(same) => Some(same.clone()),
                    None => {
                        let reserved: i64 = pendings.iter().map(|p| p.amount_yen).sum();
                        if reserved > 0 {
                            let bill = compute_bill(pool, sid).await?;
                            if reserved + amount_yen > bill.remaining {
                                return Err(AppError::Conflict(
                                    "このお会計では、すでに別の支払いが進行中です。".to_string(),
                                ));
                            }
                        }
                        None
                    }
                }
            }
            None => None,
        },
    };
    // S3-08: when the reused pending already has a hosted
    // session that is still live at KOMOJU, the customer
    // goes back to THAT session (its URL is returned
    // below) instead of a second live session being minted
    // for the same payment — two live sessions for one
    // payment invite a double payment the reconciliation
    // then has to unwind. A session that has closed
    // (expired/cancelled/failed), one without a URL, or a
    // fetch that fails falls through to minting a fresh
    // session, exactly as before.
    let mut reused_session_url: Option<String> = None;
    let payment_id = match existing {
        Some(payment) => {
            tracing::info!(
                payment_id = payment.id,
                order_id,
                "reusing the live pending payment for a repeated payment start"
            );
            if let Some(session_id) = payment.komoju_session_id.as_deref() {
                match client.fetch_session(session_id).await {
                    Ok(state) if session_reusable(&state) => {
                        reused_session_url = state.session_url;
                    }
                    Ok(state) => {
                        tracing::info!(
                            payment_id = payment.id,
                            status = %state.status,
                            "the pending payment's hosted session is not reusable; minting a fresh one"
                        );
                    }
                    Err(message) => {
                        tracing::warn!(
                            "KOMOJU session fetch failed for payment {}: {message}; minting a fresh session",
                            payment.id
                        );
                    }
                }
            }
            payment.id
        }
        None => {
            let mut conn = pool.acquire().await?;
            let inserted = payment_repository::insert_pending_komoju(
                &mut conn,
                table_session_id,
                order_id,
                amount_yen,
            )
            .await;
            drop(conn);
            match inserted {
                Ok(id) => id,
                Err(e) => {
                    // Lost a start race against the unique
                    // index: the winner's pending row exists
                    // now, so reuse it instead of failing.
                    let raced = match order_id {
                        Some(oid) if is_unique_violation(&e) => {
                            payment_repository::find_pending_for_order(pool, oid).await?
                        }
                        _ => None,
                    };
                    match raced {
                        Some(payment) => payment.id,
                        None => return Err(e),
                    }
                }
            }
        }
    };
    if let Some(url) = reused_session_url {
        return Ok(url);
    }
    let base = crate::config::CONFIG.public_base_url.trim_end_matches('/');
    let return_url = format!("{base}{return_path}?payment={payment_id}");
    let cancel_url = format!("{base}{cancel_path}");
    match client
        .create_session(
            amount_yen,
            &return_url,
            &cancel_url,
            &payment_id.to_string(),
        )
        .await
    {
        Ok(created) => {
            payment_repository::set_komoju_session(pool, payment_id, &created.session_id).await?;
            Ok(created.session_url)
        }
        Err(message) => {
            tracing::error!("KOMOJU session creation failed for payment {payment_id}: {message}");
            let _ = payment_repository::set_status(pool, payment_id, "failed").await;
            Err(AppError::Conflict(
                "決済の開始に失敗しました。もう一度お試しください。".to_string(),
            ))
        }
    }
}

/// The return-page re-check for one payment: fetches its
/// KOMOJU session server-side and applies the sighting.
/// Returns the outcome; a payment with no session yet, or a
/// provider hiccup, maps to NotCaptured (the webhook remains
/// the backstop, and the customer can retry).
pub async fn recheck_payment(pool: &PgPool, payment_id: i64) -> Result<CaptureOutcome, AppError> {
    let Some(payment) = payment_repository::find(pool, payment_id).await? else {
        return Err(AppError::NotFound);
    };
    if payment.status == "captured" {
        return Ok(CaptureOutcome::AlreadyCaptured);
    }
    let (Some(client), Some(session_id)) = (crate::komoju::client(), &payment.komoju_session_id)
    else {
        return Ok(CaptureOutcome::NotCaptured);
    };
    match client.fetch_session(session_id).await {
        Ok(state) => match state.payment {
            Some(sighting) => apply_capture(pool, payment_id, &sighting).await,
            None => Ok(CaptureOutcome::NotCaptured),
        },
        Err(message) => {
            tracing::warn!("KOMOJU session re-check failed for payment {payment_id}: {message}");
            Ok(CaptureOutcome::NotCaptured)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::distribute_bill_discount;
    use crate::models::tax::{TaxRounding, tax_from_inclusive};

    /// The pinned NTA invoice Q&A Q69 example (design
    /// section 3.4): goods 3300 at 10% and 2160 at 8%, a
    /// 1000-yen discount off the total apportions 604/396,
    /// leaving bases 2696/1764 and tax 245/130.
    #[test]
    fn nta_q69_bill_discount_distribution() {
        let groups = [(10, 3300), (8, 2160)];
        let (rows, total) = distribute_bill_discount(&groups, Some("yen"), Some(1000));
        assert_eq!(total, 1000);
        assert_eq!(rows, vec![(10, 604, 2696), (8, 396, 1764)]);
        assert_eq!(tax_from_inclusive(2696, 10, TaxRounding::Floor), 245);
        assert_eq!(tax_from_inclusive(1764, 8, TaxRounding::Floor), 130);
    }

    /// Percent discounts floor per group independently.
    #[test]
    fn percent_discount_floors_per_group() {
        let groups = [(10, 999), (8, 555)];
        let (rows, total) = distribute_bill_discount(&groups, Some("percent"), Some(10));
        assert_eq!(rows, vec![(10, 99, 900), (8, 55, 500)]);
        assert_eq!(total, 154);
    }

    /// A 100% discount zeroes every base; a yen discount
    /// is capped at the bill gross.
    #[test]
    fn full_and_capped_discounts() {
        let groups = [(10, 500), (8, 300)];
        let (rows, total) = distribute_bill_discount(&groups, Some("percent"), Some(100));
        assert_eq!(total, 800);
        assert!(rows.iter().all(|(_, _, base)| *base == 0));
        let (_, total) = distribute_bill_discount(&groups, Some("yen"), Some(9999));
        assert_eq!(total, 800);
    }
}
