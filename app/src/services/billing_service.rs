//! Billing: the table bill, bill discounts, counter payments
//! (cash and external card, split allowed) and receipt
//! rendering. Every payment is taken in the shop by staff
//! (spec M7).
//!
//! Money rules enforced here:
//! - A counter payment is re-derived from the frozen bill
//!   inside one transaction that locks the session row.
//! - A table session closes exactly when captured payments
//!   cover the bill; the receipt job is queued in the same
//!   transaction.

use crate::models::ordering::{PaymentMethod, PaymentStatus};
use std::collections::BTreeMap;

use sqlx::PgPool;

use crate::error::AppError;
use crate::models::ordering::{OrderWithItems, Payment, PrintJob};
use crate::models::tax::{TaxRounding, tax_from_inclusive};
use crate::repositories::{
    order_repository, payment_repository, print_job_repository, table_repository,
    table_session_repository,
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
    let mut conn = pool.acquire().await?;
    compute_bill_on(&mut conn, table_session_id).await
}

/// [`compute_bill`] on one connection: inside a transaction
/// the bill is the one that transaction sees (app review M1).
pub async fn compute_bill_on(
    conn: &mut sqlx::PgConnection,
    table_session_id: i64,
) -> Result<Bill, AppError> {
    let session = table_session_repository::find_by_id(&mut *conn, table_session_id)
        .await?
        .ok_or(AppError::NotFound)?;
    let orders_meta =
        order_repository::list_for_table_session(&mut *conn, table_session_id).await?;
    // D2: the items and options of every live order load in
    // two ANY(…) queries, not one round trip per order and
    // per item.
    let live_ids: Vec<i64> = orders_meta
        .iter()
        .filter(|meta| meta.status != "cancelled" && meta.status != "voided")
        .map(|meta| meta.id)
        .collect();
    let mut items_by_order =
        order_repository::list_items_for_orders_on(&mut *conn, &live_ids).await?;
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
    let payments = payment_repository::list_for_session(&mut *conn, table_session_id).await?;
    let paid: i64 = payments
        .iter()
        .filter(|p| p.status == PaymentStatus::Captured)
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
    conn: &mut sqlx::PgConnection,
    table_session_id: i64,
) -> Result<Vec<(i32, i64)>, AppError> {
    let orders_meta =
        order_repository::list_for_table_session(&mut *conn, table_session_id).await?;
    let live_ids: Vec<i64> = orders_meta
        .iter()
        .filter(|meta| meta.status != "cancelled" && meta.status != "voided")
        .map(|meta| meta.id)
        .collect();
    let items_by_order = order_repository::list_items_for_orders_on(conn, &live_ids).await?;
    let mut by_rate: BTreeMap<i32, i64> = BTreeMap::new();
    for items in items_by_order.values() {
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
/// refused — the money taken is corrected by a return or a
/// void. Returns the resolved discount in yen.
pub async fn set_session_bill_discount(
    pool: &PgPool,
    table_session_id: i64,
    input: Option<&BillDiscountInput>,
    staff_id: i64,
) -> Result<i64, AppError> {
    let session = table_session_repository::find_by_id(pool, table_session_id)
        .await?
        .ok_or(AppError::NotFound)?;
    match session.status.as_str() {
        "open" | "bill_requested" => {}
        _ => {
            return Err(AppError::Conflict(
                crate::staff_text::current()
                    .msg_this_session_is_closed_its
                    .to_string(),
            ));
        }
    }
    if let Some(input) = input {
        match input.kind.as_str() {
            "yen" if input.value > 0 => {}
            "percent" if (1..=100).contains(&input.value) => {}
            _ => {
                return Err(AppError::Conflict(
                    crate::staff_text::current()
                        .msg_enter_a_yen_amount_over
                        .to_string(),
                ));
            }
        }
    }
    // Workbook §6.3: lock the session, then write the
    // discount, its saved shares and the re-freeze together.
    let mut tx = pool.begin().await?;
    let locked_status = table_session_repository::lock_status_in_tx(&mut tx, table_session_id)
        .await?
        .ok_or(AppError::NotFound)?;
    if locked_status != session.status {
        return Err(AppError::Conflict(
            crate::staff_text::current()
                .msg_this_bill_changed_while_you
                .to_string(),
        ));
    }
    // MONEY-5: a bill counting on a Z-closed date is frozen.
    if crate::repositories::register_repository::bill_sales_date_closed_in_tx(
        &mut tx,
        Some(table_session_id),
        None,
    )
    .await?
    {
        return Err(AppError::Conflict(
            crate::staff_text::current()
                .msg_bill_date_closed
                .to_string(),
        ));
    }
    if session.status == "bill_requested" {
        let payments = payment_repository::list_for_session(&mut *tx, table_session_id).await?;
        let paid: i64 = payments
            .iter()
            .filter(|p| p.status == PaymentStatus::Captured)
            .map(|p| p.amount_yen)
            .sum();
        let has_pending = payments.iter().any(|p| p.status == PaymentStatus::Pending);
        if paid > 0 || has_pending {
            return Err(AppError::Conflict(
                crate::staff_text::current()
                    .msg_discount_after_payment
                    .to_string(),
            ));
        }
    }
    let groups = live_rate_groups(&mut tx, table_session_id).await?;
    let (_, resolved) = distribute_bill_discount(
        &groups,
        input.map(|i| i.kind.as_str()),
        input.map(|i| i.value),
    );
    table_session_repository::set_bill_discount(
        &mut tx,
        table_session_id,
        input.map(|i| i.kind.as_str()),
        input.map(|i| i.value),
        input.and_then(|i| i.label.as_deref()),
        resolved,
    )
    .await?;
    if session.status == "bill_requested" {
        refreeze_in_tx(
            &mut tx,
            table_session_id,
            input.map(|i| i.kind.as_str()),
            input.map(|i| i.value),
        )
        .await?;
    }
    // App review M3: the discount and its audit row commit
    // together.
    crate::repositories::audit_repository::record(
        &mut *tx,
        Some(staff_id),
        "billing.discount",
        Some("table_session"),
        Some(table_session_id),
        Some(&match input {
            Some(input) => format!("{} {} -> {} yen", input.kind, input.value, resolved),
            None => "discount cleared".to_string(),
        }),
    )
    .await?;
    tx.commit().await?;
    Ok(resolved)
}

/// Re-freezes a bill_requested session inside the caller's
/// transaction (which holds the session row lock), from the
/// live orders as that transaction sees them: the discount
/// is re-resolved, its shares rewritten (DV-1), the session's
/// resolved discount and the frozen total / tax rows
/// overwritten together. Used by a discount change and by a
/// comp (DV-3). Returns the resolved discount in yen.
async fn refreeze_in_tx(
    conn: &mut sqlx::PgConnection,
    table_session_id: i64,
    kind: Option<&str>,
    value: Option<i64>,
) -> Result<i64, AppError> {
    let groups: Vec<(i32, i64)> = sqlx::query_as(
        "SELECT oi.tax_rate, COALESCE(SUM(oi.line_total_yen), 0)::bigint \
         FROM orders o JOIN order_items oi ON oi.order_id = o.id \
         WHERE o.table_session_id = $1 AND o.status NOT IN ('cancelled', 'voided') \
         GROUP BY oi.tax_rate ORDER BY oi.tax_rate",
    )
    .bind(table_session_id)
    .fetch_all(&mut *conn)
    .await?;
    let (distributed, resolved) = distribute_bill_discount(&groups, kind, value);
    sqlx::query("UPDATE table_sessions SET bill_discount_yen = $2 WHERE id = $1")
        .bind(table_session_id)
        .bind(resolved)
        .execute(&mut *conn)
        .await?;
    crate::services::discount_shares::rewrite_for_session_in_tx(
        conn,
        table_session_id,
        kind,
        value,
    )
    .await?;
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
        bill_discount_kind: kind.map(str::to_string),
        bill_discount_value: value,
        bill_discount_label: None,
        payments: Vec::new(),
        paid: 0,
        remaining: total,
    };
    let affected = table_session_repository::refreeze_bill(
        conn,
        table_session_id,
        total,
        &probe.frozen_tax_json(),
    )
    .await?;
    if affected == 0 {
        return Err(AppError::Conflict(
            crate::staff_text::current()
                .msg_session_is_not_in_bill
                .to_string(),
        ));
    }
    Ok(resolved)
}

/// Why a comp was refused (DV-3); the controller words it
/// from the catalogue.
#[derive(Debug, PartialEq, Eq)]
pub enum CompRefusal {
    /// No reason was given.
    NoReason,
    /// The order is not served or ready (an earlier order
    /// is cancelled from the board instead).
    WrongStatus,
    /// The bill already has a payment: a refund is the path.
    HasPayment,
    /// The bill is closed or voided.
    Closed,
    /// Someone else moved the order first.
    Moved,
    /// The order counts on a business date that is already
    /// Z-closed (MONEY-5): a carried-over bill from before the
    /// change, frozen into a certified closing.
    ClosedDate,
}

/// Comps a served or ready order: "Remove from bill" (spec
/// §8.5, DV-3). The order moves to `cancelled` with the
/// reason (marked served, as the kitchen ticket prints it);
/// stock is not restored, since the food was made. Refused once
/// the bill has any payment (captured or pending): money taken
/// goes back through a refund. On a frozen bill the total,
/// tax rows and discount shares are re-frozen in the same
/// transaction. The caller checks register_admin and writes
/// the audit row. Returns the order's previous status.
pub async fn comp_order(
    pool: &PgPool,
    order_id: i64,
    staff_id: i64,
    reason: &str,
) -> Result<Result<String, CompRefusal>, AppError> {
    let reason = reason.trim();
    if reason.is_empty() {
        return Ok(Err(CompRefusal::NoReason));
    }
    let order = order_repository::find(pool, order_id)
        .await?
        .ok_or(AppError::NotFound)?;
    if !matches!(order.status.as_str(), "served" | "ready") {
        return Ok(Err(CompRefusal::WrongStatus));
    }
    let ticket_targets = {
        let jobs = print_job_repository::list_for_order(pool, order_id).await?;
        crate::services::print_service::cancellation_targets(&jobs)
    };
    let mut tx = pool.begin().await?;
    let mut refreeze: Option<(Option<String>, Option<i64>)> = None;
    if let Some(session_id) = order.table_session_id {
        match table_session_repository::lock_status_in_tx(&mut tx, session_id)
            .await?
            .as_deref()
        {
            Some("open") => {}
            Some("bill_requested") => {
                let session = table_session_repository::find_by_id_in_tx(&mut tx, session_id)
                    .await?
                    .ok_or(AppError::NotFound)?;
                if session.voided_at.is_some() {
                    return Ok(Err(CompRefusal::Closed));
                }
                refreeze = Some((session.bill_discount_kind, session.bill_discount_value));
            }
            _ => return Ok(Err(CompRefusal::Closed)),
        }
        let paid: bool = sqlx::query_scalar(
            "SELECT EXISTS (SELECT 1 FROM payments WHERE table_session_id = $1 \
             AND status IN ('captured', 'pending'))",
        )
        .bind(session_id)
        .fetch_one(&mut *tx)
        .await?;
        if paid {
            return Ok(Err(CompRefusal::HasPayment));
        }
    } else {
        let paid: bool = sqlx::query_scalar(
            "SELECT EXISTS (SELECT 1 FROM payments WHERE order_id = $1 \
             AND status IN ('captured', 'pending'))",
        )
        .bind(order_id)
        .fetch_one(&mut *tx)
        .await?;
        if paid {
            return Ok(Err(CompRefusal::HasPayment));
        }
    }
    if crate::repositories::register_repository::bill_sales_date_closed_in_tx(
        &mut tx,
        None,
        Some(order_id),
    )
    .await?
    {
        return Ok(Err(CompRefusal::ClosedDate));
    }
    let moved = order_repository::set_status_in_tx(
        &mut tx,
        order_id,
        &order.status,
        "cancelled",
        Some(staff_id),
    )
    .await?;
    if !moved {
        return Ok(Err(CompRefusal::Moved));
    }
    order_repository::set_cancel_reason_in_tx(&mut tx, order_id, &format!("（提供済）{reason}"))
        .await?;
    crate::services::print_service::queue_cancellation_tickets_in_tx(
        &mut tx,
        order.branch_id,
        order_id,
        &ticket_targets,
    )
    .await?;
    if let (Some(session_id), Some((kind, value))) = (order.table_session_id, refreeze) {
        refreeze_in_tx(&mut tx, session_id, kind.as_deref(), value).await?;
    }
    // App review M3: the comp and its audit row commit
    // together.
    let scope = match order.table_session_id {
        Some(session_id) => format!("session {session_id}"),
        None => "takeout".to_string(),
    };
    crate::repositories::audit_repository::record(
        &mut *tx,
        Some(staff_id),
        "order.comp",
        Some("order"),
        Some(order_id),
        Some(&format!(
            "{} -> cancelled ({scope}): {reason}",
            order.status
        )),
    )
    .await?;
    tx.commit().await?;
    Ok(Ok(order.status))
}

/// The bill request: open → bill_requested, freezing the
/// total and tax rows in the same update (M6). Ordering
/// already refuses from bill_requested; from here the
/// frozen figures are the bill, whatever happens to the
/// orders afterwards. A session with nothing to bill
/// (no live orders) cannot be frozen.
/// Why a bill request was refused (app review M7): the
/// caller words it from the staff or the customer catalogue.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BillRefusal {
    /// The bill is already in progress or finished.
    AlreadyStarted,
    /// The session has no live order to bill.
    NothingToBill,
}

pub async fn request_bill(
    pool: &PgPool,
    table_session_id: i64,
    started_by: Option<i64>,
) -> Result<Result<(), BillRefusal>, AppError> {
    let session = table_session_repository::find_by_id(pool, table_session_id)
        .await?
        .ok_or(AppError::NotFound)?;
    if session.status != "open" {
        return Ok(Err(BillRefusal::AlreadyStarted));
    }
    // Workbook §6.3: the session row is locked before the
    // bill is computed, so no order can land between the
    // figures and the freeze (placement takes the same lock).
    let mut tx = pool.begin().await?;
    if table_session_repository::lock_status_in_tx(&mut tx, table_session_id)
        .await?
        .as_deref()
        != Some("open")
    {
        return Ok(Err(BillRefusal::AlreadyStarted));
    }
    let bill = compute_bill_on(&mut tx, table_session_id).await?;
    if bill.orders.is_empty() {
        return Ok(Err(BillRefusal::NothingToBill));
    }
    if bill.bill_discount_kind.is_some() {
        table_session_repository::set_bill_discount(
            &mut tx,
            table_session_id,
            bill.bill_discount_kind.as_deref(),
            bill.bill_discount_value,
            bill.bill_discount_label.as_deref(),
            bill.discount_total,
        )
        .await?;
    }
    crate::services::discount_shares::rewrite_for_session_in_tx(
        &mut tx,
        table_session_id,
        bill.bill_discount_kind.as_deref(),
        bill.bill_discount_value,
    )
    .await?;
    let tax_json = bill.frozen_tax_json();
    let affected = table_session_repository::freeze_bill(
        &mut tx,
        table_session_id,
        bill.total,
        &tax_json,
        started_by,
    )
    .await?;
    if affected == 0 {
        return Ok(Err(BillRefusal::AlreadyStarted));
    }
    // The bill slip (お会計票) is queued with the freeze, so
    // every freeze — a refreeze after an unlock included —
    // has its own slip, and none exists without one. An
    // unconfigured counter station queues nothing.
    crate::services::print_service::queue_in_tx(
        &mut tx,
        session.branch_id,
        None,
        Some(table_session_id),
        "counter",
        "bill",
    )
    .await?;
    tx.commit().await?;
    Ok(Ok(()))
}

/// Why a staff bill-slip print was refused: the controller
/// words it from the staff catalogue.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BillSlipRefusal {
    /// The session is not awaiting payment, so it has no
    /// frozen bill to print.
    NotRequested,
    /// The counter station has no printer set up.
    NoPrinter,
}

/// Queues another bill slip for a bill_requested session
/// (the staff 伝票印刷 button: a second copy when the first
/// is lost), through the same queue rule as the request.
pub async fn queue_bill_slip(
    pool: &PgPool,
    table_session_id: i64,
) -> Result<Result<i64, BillSlipRefusal>, AppError> {
    let mut tx = pool.begin().await?;
    let session = table_session_repository::find_by_id_in_tx(&mut tx, table_session_id)
        .await?
        .ok_or(AppError::NotFound)?;
    if session.status != "bill_requested" || session.frozen_total_yen.is_none() {
        return Ok(Err(BillSlipRefusal::NotRequested));
    }
    let queued = crate::services::print_service::queue_in_tx(
        &mut tx,
        session.branch_id,
        None,
        Some(table_session_id),
        "counter",
        "bill",
    )
    .await?;
    tx.commit().await?;
    Ok(queued.ok_or(BillSlipRefusal::NoPrinter))
}

/// Staff unlock: bill_requested → open (ordering resumes);
/// the freeze snapshot, the bill discount and its saved
/// shares are cleared together, so a later request freezes
/// the then-current orders at their full price until a
/// discount is given again. A cleared discount is audited as
/// removed, in the same transaction.
/// Unlock refusal (DV-20): a part payment is already
/// recorded; the controller shows the catalogue text.
pub const UNLOCK_HAS_PAYMENT: &str = "unlock:has-payment";

pub async fn unlock_bill(
    pool: &PgPool,
    table_session_id: i64,
    staff_id: i64,
) -> Result<(), AppError> {
    let mut tx = pool.begin().await?;
    // DV-20: with split payments a bill can hold a recorded
    // part while still bill_requested. Unlocking it would let
    // the orders (and so the total) change under money already
    // taken, so it is refused once any part exists.
    let locked = table_session_repository::find_by_id_in_tx(&mut tx, table_session_id)
        .await?
        .ok_or(AppError::NotFound)?;
    let has_payment: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM payments WHERE table_session_id = $1 \
         AND status IN ('captured', 'pending'))",
    )
    .bind(table_session_id)
    .fetch_one(&mut *tx)
    .await?;
    if has_payment {
        return Err(AppError::Conflict(UNLOCK_HAS_PAYMENT.to_string()));
    }
    let affected = table_session_repository::unlock_bill_in_tx(&mut tx, table_session_id).await?;
    if affected == 0 {
        tx.rollback().await?;
        return Err(AppError::Conflict(
            crate::staff_text::current()
                .msg_session_is_not_in_bill
                .to_string(),
        ));
    }
    crate::services::discount_shares::clear_for_session_in_tx(&mut tx, table_session_id).await?;
    if locked.bill_discount_kind.is_some() {
        crate::repositories::audit_repository::record(
            &mut *tx,
            Some(staff_id),
            "billing.discount",
            Some("table_session"),
            Some(table_session_id),
            Some("discount cleared"),
        )
        .await?;
    }
    tx.commit().await?;
    Ok(())
}

/// The outcome of a settled counter attempt.
pub struct CounterOutcome {
    /// The recorded payment; None when the session closed
    /// with nothing to record (a zero-yen bill, M8).
    pub payment: Option<Payment>,
    /// Whether the session closed (the receipt job was
    /// queued in the same transaction).
    pub session_closed: bool,
}

/// Records a counter payment (cash or external card)
/// against a bill_requested session.
///
/// Everything money-shaped is re-derived inside one
/// transaction that locks the session row (M4/M5): the
/// amount recorded is the part of the frozen bill not yet
/// captured, and the session closes in the same
/// transaction. A zero-yen bill closes with no payment row
/// at all (M8).
/// A part amount the server will not record (DV-20): the
/// controller words it from the catalogue.
#[derive(Debug, PartialEq, Eq)]
pub enum PayRefusal {
    /// The amount is below 1 or over the balance still due
    /// (re-read under the session lock, so two cashiers can
    /// never over-collect).
    AmountOutOfRange {
        /// The balance due at the moment of the refusal.
        remaining: i64,
    },
    /// The balance is no longer the one the cashier's screen
    /// showed (a discount, a comp or another part since).
    BillChanged {
        /// The balance due at the moment of the refusal.
        remaining: i64,
    },
    /// The screen held a discount that was never saved.
    DiscountNotSaved,
}

/// What the cashier's screen showed when it sent a payment.
/// The payment is recorded only when the bill still says the
/// same, so a discount typed but not saved, or a bill that
/// moved meanwhile, is never paid at the wrong amount.
/// Absent parts are not checked.
#[derive(Debug, Clone, Default)]
pub struct SeenBill {
    /// The balance to collect, as shown.
    pub balance: Option<i64>,
    /// The discount form as it stood: its kind (None = no
    /// discount) and value (None = not a readable number).
    pub discount: Option<(Option<String>, Option<i64>)>,
}

impl SeenBill {
    /// Compares the screen with the locked bill: its saved
    /// discount and the balance still collectable.
    pub fn check(
        &self,
        saved_kind: Option<&str>,
        saved_value: Option<i64>,
        collectable: i64,
    ) -> Result<(), PayRefusal> {
        if let Some((kind, value)) = &self.discount
            && (kind.as_deref() != saved_kind || (kind.is_some() && *value != saved_value))
        {
            return Err(PayRefusal::DiscountNotSaved);
        }
        if self.balance.is_some_and(|seen| seen != collectable) {
            return Err(PayRefusal::BillChanged {
                remaining: collectable,
            });
        }
        Ok(())
    }
}

pub async fn record_counter_payment(
    pool: &PgPool,
    staff_id: i64,
    table_session_id: i64,
    method: &str,
    tendered_yen: Option<i64>,
    amount_yen: Option<i64>,
    seen: &SeenBill,
) -> Result<Result<CounterOutcome, PayRefusal>, AppError> {
    let session = table_session_repository::find_by_id(pool, table_session_id)
        .await?
        .ok_or(AppError::NotFound)?;
    match session.status.as_str() {
        "bill_requested" => {}
        "closed" => {
            return Err(AppError::Conflict(
                crate::staff_text::current()
                    .msg_session_is_already_closed
                    .to_string(),
            ));
        }
        _ => {
            return Err(AppError::Conflict(
                crate::staff_text::current()
                    .msg_session_is_not_awaiting_payment
                    .to_string(),
            ));
        }
    }
    match method {
        "cash" | "card_external" => {}
        _ => {
            return Err(AppError::Conflict(
                crate::staff_text::current()
                    .msg_unknown_counter_method
                    .to_string(),
            ));
        }
    }

    let mut tx = pool.begin().await?;
    let locked = table_session_repository::find_by_id_in_tx(&mut tx, table_session_id)
        .await?
        .ok_or(AppError::NotFound)?;
    if locked.status != "bill_requested" || locked.voided_at.is_some() {
        return Err(AppError::Conflict(
            crate::staff_text::current()
                .msg_session_is_not_awaiting_payment
                .to_string(),
        ));
    }
    // AR-1 (owner, 2026-12-13; app review H3): a payment
    // belongs to today's business date, so once that date
    // is Z-closed a bill left open is not paid into it, as
    // takeout Pay now and refunds already refuse (WQ-3).
    if crate::services::register_service::open_business_day_in_tx(&mut tx, locked.branch_id)
        .await?
        .is_none()
    {
        return Err(AppError::Conflict(
            crate::staff_text::current()
                .msg_day_closed_no_payment
                .to_string(),
        ));
    }
    let total = match locked.frozen_total_yen {
        Some(frozen) => frozen,
        None => order_repository::total_for_session_in_tx(&mut tx, table_session_id).await?,
    };
    let paid = payment_repository::captured_sum_in_tx(&mut tx, table_session_id).await?;
    let uncovered = (total - paid).max(0);
    // Phase 5 (MONEY-1): yen a Square checkout is collecting
    // right now cannot be collected again at the counter.
    let in_flight = payment_repository::pending_square_sum_in_tx(&mut tx, table_session_id).await?;
    let collectable = (uncovered - in_flight).max(0);
    if in_flight > 0 && collectable == 0 {
        return Ok(Err(PayRefusal::AmountOutOfRange { remaining: 0 }));
    }
    if let Err(refusal) = seen.check(
        locked.bill_discount_kind.as_deref(),
        locked.bill_discount_value,
        collectable,
    ) {
        return Ok(Err(refusal));
    }

    if uncovered == 0 {
        // M8: a zero-yen bill closes explicitly, with no
        // payment row (the receipt is the record).
        table_session_repository::set_status_in_tx(&mut tx, table_session_id, "closed").await?;
        crate::services::print_service::queue_in_tx(
            &mut tx,
            locked.branch_id,
            None,
            Some(table_session_id),
            "counter",
            "receipt",
        )
        .await?;
        // App review M3: audited inside the transaction.
        // A zero-yen bill closed with no payment row (M8):
        // the audit action names it.
        crate::repositories::audit_repository::record(
            &mut *tx,
            Some(staff_id),
            "billing.zero_close",
            Some("table_session"),
            Some(table_session_id),
            None,
        )
        .await?;
        tx.commit().await?;
        return Ok(Ok(CounterOutcome {
            payment: None,
            session_closed: true,
        }));
    }

    // DV-20: a part of the bill. No amount means the whole
    // remaining balance (today's single payment).
    let amount = amount_yen.unwrap_or(collectable);
    if amount < 1 || amount > collectable {
        return Ok(Err(PayRefusal::AmountOutOfRange {
            remaining: collectable,
        }));
    }
    let (tendered, change) = match method {
        "cash" => {
            let tendered = tendered_yen.ok_or_else(|| {
                AppError::Conflict(
                    crate::staff_text::current()
                        .msg_cash_needs_the_tendered_amount
                        .to_string(),
                )
            })?;
            if tendered < amount {
                return Err(AppError::Conflict({
                    let text = crate::staff_text::current();
                    text.fill2(
                        text.msg_tendered_is_short_of_the,
                        crate::pricing::display_price(tendered),
                        crate::pricing::display_price(amount),
                    )
                }));
            }
            (Some(tendered), Some(tendered - amount))
        }
        _ => (None, Some(0)),
    };
    let payment_id = payment_repository::insert_captured_counter(
        &mut tx,
        table_session_id,
        method,
        amount,
        tendered,
        change,
    )
    .await?;
    let closes = amount == uncovered;
    if closes {
        // The part covers the rest of the bill, so the
        // session closes with its receipt in this same
        // transaction. The receipt opens the drawer when
        // this closing part is cash.
        table_session_repository::set_status_in_tx(&mut tx, table_session_id, "closed").await?;
        crate::services::print_service::queue_in_tx(
            &mut tx,
            locked.branch_id,
            None,
            Some(table_session_id),
            "counter",
            "receipt",
        )
        .await?;
    } else if method == "cash" {
        // DQ-4-1: the drawer opens for every cash part; an
        // earlier part has no receipt yet, so it gets its
        // own drawer job. A card part opens nothing.
        crate::services::print_service::queue_in_tx(
            &mut tx,
            locked.branch_id,
            None,
            Some(table_session_id),
            "counter",
            "drawer",
        )
        .await?;
    }
    let detail = match tendered {
        Some(tendered) => format!(
            "cash {amount} tendered {tendered} change {}",
            change.unwrap_or_default()
        ),
        None => format!("card_external {amount}"),
    };
    crate::repositories::audit_repository::record(
        &mut *tx,
        Some(staff_id),
        "billing.counter_payment",
        Some("table_session"),
        Some(table_session_id),
        Some(&detail),
    )
    .await?;
    tx.commit().await?;

    let payment = payment_repository::find(pool, payment_id)
        .await?
        .ok_or(AppError::NotFound)?;
    Ok(Ok(CounterOutcome {
        payment: Some(payment),
        session_closed: closes,
    }))
}

/// Renders a receipt job (Session 3's dispatch arm): the
/// session's itemised bill, tax breakdown, captured payment
/// lines and change; the drawer kicks when the closing
/// payment was cash (DQ-4-1).
pub async fn render_receipt_job(
    pool: &PgPool,
    printers: &crate::services::printer_settings::EffectivePrinters,
    job: &PrintJob,
) -> Result<Vec<u8>, AppError> {
    let Some(session_id) = job.table_session_id else {
        // DV-19: a register Pay-now takeout order's receipt.
        return render_order_receipt_job(pool, printers, job).await;
    };
    let bill = compute_bill(pool, session_id).await?;
    let paper = session_paper(pool, session_id, &bill).await?;
    // DQ-4-1: the receipt opens the drawer when the part
    // that closed the bill was cash; an earlier cash part of
    // a split already opened it with its own drawer job.
    // For a single payment this is the old "paid in cash".
    // A copy never opens the drawer (FN-6): only the cash
    // payment's own receipt, or the audited drawer action.
    let kick = job.reprint_of.is_none()
        && bill
            .payments
            .iter()
            .filter(|p| p.status == PaymentStatus::Captured)
            .max_by_key(|p| p.id)
            .is_some_and(|p| p.method == PaymentMethod::Cash);
    // The receipt's clock is the job's queue time, not
    // the render time (CR-06): a CloudPRNT re-fetch must
    // serve byte-identical paper, and a first render and
    // a printer's second fetch can be minutes apart.
    let time = crate::views::jst_text(job.created_at);
    let mut shop = receipt_shop(pool, job.branch_id).await;
    shop.reprint = job.reprint_of.is_some();
    // The counter station's configured format picks
    // the command set; the receipt layout is shared
    // (see escpos::TicketBuilder).
    match printers.station(&job.target).format {
        crate::config::PrinterFormat::StarPrnt => Ok(crate::escpos::render_receipt_ext::<
            crate::starprnt::StarTicket,
        >(
            &shop,
            &paper.place,
            &time,
            &paper.lines,
            &bill.tax_rows,
            bill.total,
            &paper.payment_rows,
            paper.tendered,
            paper.change,
            kick,
            paper.subtotal_gross,
            paper.bill_discount(),
            crate::escpos::starprnt_columns(printers.station(&job.target).paper_mm),
        )),
        crate::config::PrinterFormat::EscPos => {
            Ok(crate::escpos::render_receipt_ext::<crate::escpos::Ticket>(
                &shop,
                &paper.place,
                &time,
                &paper.lines,
                &bill.tax_rows,
                bill.total,
                &paper.payment_rows,
                paper.tendered,
                paper.change,
                kick,
                paper.subtotal_gross,
                paper.bill_discount(),
                crate::escpos::paper_columns(printers.station(&job.target).paper_mm),
            ))
        }
    }
}

/// What a session's paper says, shared by the receipt, the
/// bill slip and the Receipt screen, so the three can never
/// differ.
pub struct SessionPaper {
    /// The place line ("テーブル 5").
    pub place: String,
    /// The lines, GROSS, each item discount under its amount
    /// (design section 3.6).
    pub lines: Vec<crate::escpos::ReceiptLine>,
    /// The subtotal before discounts; None when nothing was
    /// discounted (the total is then the subtotal).
    pub subtotal_gross: Option<i64>,
    /// The bill discount: its label ("" when none) and yen.
    pub bill_discount: Option<(String, i64)>,
    /// The captured payments: the method in words and yen.
    pub payment_rows: Vec<(String, i64)>,
    /// What the customer handed over (RP-14), all cash parts
    /// together; prints as お預かり ahead of the change.
    pub tendered: i64,
    /// The change handed back.
    pub change: i64,
    /// When the newest captured payment was taken.
    pub paid_at: Option<chrono::DateTime<chrono::Utc>>,
}

impl SessionPaper {
    fn bill_discount(&self) -> Option<(&str, i64)> {
        self.bill_discount
            .as_ref()
            .map(|(label, yen)| (label.as_str(), *yen))
    }
}

/// Builds a session's paper from its bill.
pub async fn session_paper(
    pool: &PgPool,
    session_id: i64,
    bill: &Bill,
) -> Result<SessionPaper, AppError> {
    let session = table_session_repository::find_by_id(pool, session_id)
        .await?
        .ok_or(AppError::NotFound)?;
    let table = table_repository::find_by_id(pool, session.table_id).await?;
    let place = match table {
        Some(table) => format!("テーブル {}", table.label),
        None => "店内".to_string(),
    };
    let mut lines: Vec<crate::escpos::ReceiptLine> = Vec::new();
    // Voiding a bill voids its orders, which leaves the live bill
    // without any: its paper still says what had been sold.
    let voided_items: BTreeMap<i64, _> = if session.voided_at.is_some() {
        let ids: Vec<i64> = order_repository::list_for_table_session(pool, session_id)
            .await?
            .iter()
            .filter(|order| order.status == "voided")
            .map(|order| order.id)
            .collect();
        order_repository::list_items_for_orders(pool, &ids)
            .await?
            .into_iter()
            .collect()
    } else {
        BTreeMap::new()
    };
    let sold = bill
        .orders
        .iter()
        .map(|order| &order.items)
        .chain(voided_items.values());
    for items in sold {
        for line in items {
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
    let captured: Vec<&Payment> = bill
        .payments
        .iter()
        .filter(|p| p.status == PaymentStatus::Captured)
        .collect();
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
    Ok(SessionPaper {
        place,
        lines,
        subtotal_gross: receipt_subtotal,
        bill_discount: receipt_bill_discount,
        payment_rows: captured
            .iter()
            .map(|p| (payment_label(p.method.as_str()).to_string(), p.amount_yen))
            .collect(),
        tendered: captured.iter().filter_map(|p| p.tendered_yen).sum(),
        change: captured.iter().filter_map(|p| p.change_yen).sum(),
        paid_at: captured.iter().map(|p| p.created_at).max(),
    })
}

/// Renders a bill-slip job (お会計票): the session's FROZEN
/// bill — the total, tax rows and discount frozen when the
/// bill was requested — in the receipt's layout, with no
/// payment lines and no drawer kick. A session whose freeze
/// is gone (unlocked since) has no bill to print: the job
/// fails rather than print live figures.
pub async fn render_bill_job(
    pool: &PgPool,
    printers: &crate::services::printer_settings::EffectivePrinters,
    job: &PrintJob,
) -> Result<Vec<u8>, AppError> {
    let session_id = job
        .table_session_id
        .ok_or_else(|| AppError::Conflict("bill job without a session".to_string()))?;
    let session = table_session_repository::find_by_id(pool, session_id)
        .await?
        .ok_or(AppError::NotFound)?;
    if session.frozen_total_yen.is_none() {
        return Err(AppError::Conflict(
            "bill job for a session with no frozen bill".to_string(),
        ));
    }
    let bill = compute_bill(pool, session_id).await?;
    let paper = session_paper(pool, session_id, &bill).await?;
    // The slip's clock is the job's queue time — the freeze
    // committed with it — so a re-fetch is byte-identical.
    let time = crate::views::jst_text(job.created_at);
    let mut shop = receipt_shop(pool, job.branch_id).await;
    shop.reprint = job.reprint_of.is_some();
    let station = printers.station(&job.target);
    Ok(match station.format {
        crate::config::PrinterFormat::StarPrnt => {
            crate::escpos::render_bill_slip::<crate::starprnt::StarTicket>(
                &shop,
                &paper.place,
                &time,
                &paper.lines,
                &bill.tax_rows,
                bill.total,
                paper.subtotal_gross,
                paper.bill_discount(),
                crate::escpos::starprnt_columns(station.paper_mm),
            )
        }
        crate::config::PrinterFormat::EscPos => {
            crate::escpos::render_bill_slip::<crate::escpos::Ticket>(
                &shop,
                &paper.place,
                &time,
                &paper.lines,
                &bill.tax_rows,
                bill.total,
                paper.subtotal_gross,
                paper.bill_discount(),
                crate::escpos::paper_columns(station.paper_mm),
            )
        }
    })
}

/// Why a formal receipt was refused: the controller
/// words it from the staff catalogue.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FormalReceiptRefusal {
    /// The session is not settled, so there is no paid
    /// total to receipt.
    NotSettled,
    /// The counter station has no printer set up.
    NoPrinter,
    /// The bill was voided: nothing it records was kept
    /// (FN-4).
    Voided,
    /// Everything paid was refunded, so no amount is left
    /// to receipt.
    FullyRefunded,
}

/// One issued formal receipt (migration 63): the record
/// the paper renders from.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct FormalReceipt {
    /// Surrogate ID.
    pub id: i64,
    /// The branch that issued it.
    pub branch_id: i64,
    /// The settled session it receipts.
    pub table_session_id: i64,
    /// 宛名: who the paper is made out to ("" prints 上様).
    pub recipient_name: String,
    /// 但し書き: what the payment was for.
    pub description: String,
    /// The settled bill total at issuance, whole yen.
    pub amount_yen: i64,
    /// When it was issued.
    pub created_at: chrono::DateTime<chrono::Utc>,
}

/// Queues a formal receipt (正式な領収書) for a settled
/// session: the issuance record and its counter print
/// job commit together, so paper never exists without a
/// record of who it was made out to. The amount is the
/// settled bill total; a session's second and later
/// issuances render as reissues (再発行).
pub async fn queue_formal_receipt(
    pool: &PgPool,
    table_session_id: i64,
    staff_id: i64,
    recipient_name: &str,
    description: &str,
) -> Result<Result<i64, FormalReceiptRefusal>, AppError> {
    let session = table_session_repository::find_by_id(pool, table_session_id)
        .await?
        .ok_or(AppError::NotFound)?;
    if session.status != "closed" {
        return Ok(Err(FormalReceiptRefusal::NotSettled));
    }
    if session.voided_at.is_some() {
        return Ok(Err(FormalReceiptRefusal::Voided));
    }
    let bill = compute_bill(pool, table_session_id).await?;
    if bill.total <= 0 {
        return Ok(Err(FormalReceiptRefusal::NotSettled));
    }
    // FN-4: the paper never certifies more than the shop
    // kept, captured payments less what was refunded.
    let kept: i64 = sqlx::query_scalar(
        "SELECT ((SELECT COALESCE(SUM(amount_yen), 0) FROM payments \
                   WHERE table_session_id = $1 AND status = 'captured') \
              - (SELECT COALESCE(SUM(amount_yen), 0) FROM refunds WHERE table_session_id = $1))::BIGINT",
    )
    .bind(table_session_id)
    .fetch_one(pool)
    .await?;
    let amount = bill.total.min(kept);
    if amount <= 0 {
        return Ok(Err(FormalReceiptRefusal::FullyRefunded));
    }
    let description = {
        let trimmed = description.trim();
        if trimmed.is_empty() {
            "お食事代"
        } else {
            trimmed
        }
    };
    let mut tx = pool.begin().await?;
    let formal_id: i64 = sqlx::query_scalar(
        "INSERT INTO formal_receipts (branch_id, table_session_id, recipient_name, description, amount_yen, issued_by) \
         VALUES ($1, $2, $3, $4, $5, $6) RETURNING id",
    )
    .bind(session.branch_id)
    .bind(table_session_id)
    .bind(recipient_name.trim())
    .bind(description)
    .bind(amount)
    .bind(staff_id)
    .fetch_one(&mut *tx)
    .await?;
    let queued = crate::services::print_service::queue_in_tx(
        &mut tx,
        session.branch_id,
        None,
        Some(table_session_id),
        "counter",
        "formal_receipt",
    )
    .await?;
    let Some(job_id) = queued else {
        tx.rollback().await?;
        return Ok(Err(FormalReceiptRefusal::NoPrinter));
    };
    sqlx::query("UPDATE print_jobs SET formal_receipt_id = $1 WHERE id = $2")
        .bind(formal_id)
        .bind(job_id)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(Ok(job_id))
}

/// How many formal receipts a session has had issued:
/// the bill page warns that the next one prints as a
/// reissue.
pub async fn formal_receipt_count(pool: &PgPool, table_session_id: i64) -> Result<i64, AppError> {
    let count: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM formal_receipts WHERE table_session_id = $1")
            .bind(table_session_id)
            .fetch_one(pool)
            .await?;
    Ok(count)
}

/// A session's refunds in ledger order: each one's amount and
/// what it returned at each tax rate (the refund lines are
/// already the discounted amounts the guest paid).
async fn refunds_by_rate(
    pool: &PgPool,
    table_session_id: i64,
) -> Result<Vec<(i64, BTreeMap<i32, i64>)>, AppError> {
    let rows: Vec<(i64, i64, Option<i32>, i64)> = sqlx::query_as(
        "SELECT r.id, r.amount_yen, oi.tax_rate, COALESCE(SUM(ri.amount_yen), 0)::bigint \
         FROM refunds r \
         LEFT JOIN refund_items ri ON ri.refund_id = r.id \
         LEFT JOIN order_items oi ON oi.id = ri.order_item_id \
         WHERE r.table_session_id = $1 \
         GROUP BY r.id, r.amount_yen, oi.tax_rate ORDER BY r.id",
    )
    .bind(table_session_id)
    .fetch_all(pool)
    .await?;
    let mut refunds: BTreeMap<i64, (i64, BTreeMap<i32, i64>)> = BTreeMap::new();
    for (refund_id, amount, rate, returned) in rows {
        let entry = refunds
            .entry(refund_id)
            .or_insert_with(|| (amount, BTreeMap::new()));
        if let Some(rate) = rate {
            *entry.1.entry(rate).or_default() += returned;
        }
    }
    Ok(refunds.into_values().collect())
}

/// The rate rows of a formal receipt for `amount_yen` (what
/// the shop had kept when it was issued): each rate's
/// taxable amount less what was returned at that rate, and
/// the tax contained in the net. `refunds` is in ledger
/// order; only the ones that lead from the bill's total to
/// the receipt's amount count, so a copy printed after a
/// later refund still carries the rows of its own day. The
/// rows always add up to `amount_yen`.
fn net_tax_rows(
    rows: &[(i32, i64, i64)],
    refunds: &[(i64, BTreeMap<i32, i64>)],
    amount_yen: i64,
    rounding: TaxRounding,
) -> Vec<(i32, i64, i64)> {
    let mut kept: i64 = rows.iter().map(|(_, base, _)| base).sum();
    if kept == amount_yen {
        return rows.to_vec();
    }
    let mut net: BTreeMap<i32, i64> = rows.iter().map(|(rate, base, _)| (*rate, *base)).collect();
    for (refunded, by_rate) in refunds {
        if kept <= amount_yen {
            break;
        }
        kept -= refunded;
        for (rate, returned) in by_rate {
            if let Some(base) = net.get_mut(rate) {
                *base = (*base - returned).max(0);
            }
        }
    }
    if net.values().sum::<i64>() != amount_yen {
        // Money that went back with no line of its own: the
        // amount is spread over what is left at each rate.
        if net.values().sum::<i64>() < amount_yen {
            net = rows.iter().map(|(rate, base, _)| (*rate, *base)).collect();
        }
        net = crate::services::refund_service::apportion_by_rate(amount_yen, &net);
    }
    net.into_iter()
        .filter(|(_, base)| *base > 0)
        .map(|(rate, base)| {
            let tax = rows
                .iter()
                .find(|(r, b, _)| *r == rate && *b == base)
                .map(|(_, _, tax)| *tax)
                .unwrap_or_else(|| tax_from_inclusive(base, rate, rounding));
            (rate, base, tax)
        })
        .collect()
}

/// Renders one formal-receipt job from its issuance
/// record. The date on the paper is the day the money
/// was received (the newest captured payment), not the
/// day a copy happens to print, so a reprint is
/// byte-identical to the first printing.
pub async fn render_formal_job(
    pool: &PgPool,
    printers: &crate::services::printer_settings::EffectivePrinters,
    job: &PrintJob,
) -> Result<Vec<u8>, AppError> {
    let formal_id: Option<i64> =
        sqlx::query_scalar("SELECT formal_receipt_id FROM print_jobs WHERE id = $1")
            .bind(job.id)
            .fetch_one(pool)
            .await?;
    let formal_id = formal_id.ok_or_else(|| {
        AppError::Conflict("formal receipt job without an issuance record".to_string())
    })?;
    let record = sqlx::query_as::<_, FormalReceipt>(
        "SELECT id, branch_id, table_session_id, recipient_name, description, amount_yen, created_at \
         FROM formal_receipts WHERE id = $1",
    )
    .bind(formal_id)
    .fetch_optional(pool)
    .await?
    .ok_or(AppError::NotFound)?;
    let reissue: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM formal_receipts WHERE table_session_id = $1 AND id < $2)",
    )
    .bind(record.table_session_id)
    .bind(record.id)
    .fetch_one(pool)
    .await?;
    let bill = compute_bill(pool, record.table_session_id).await?;
    let refunds = refunds_by_rate(pool, record.table_session_id).await?;
    let tax_rows = net_tax_rows(
        &bill.tax_rows,
        &refunds,
        record.amount_yen,
        TaxRounding::configured(),
    );
    let paid_at: Option<chrono::DateTime<chrono::Utc>> = sqlx::query_scalar(
        "SELECT MAX(created_at) FROM payments WHERE table_session_id = $1 AND status = 'captured'",
    )
    .bind(record.table_session_id)
    .fetch_optional(pool)
    .await?
    .flatten();
    let jst = paid_at
        .unwrap_or(record.created_at)
        .with_timezone(&chrono::FixedOffset::east_opt(9 * 3600).expect("JST offset"));
    let date_text = jst.format("%Y年%m月%d日").to_string();
    let mut shop = receipt_shop(pool, record.branch_id).await;
    shop.reprint = job.reprint_of.is_some();
    let station = printers.station(&job.target);
    Ok(match station.format {
        crate::config::PrinterFormat::StarPrnt => {
            crate::escpos::render_formal_receipt::<crate::starprnt::StarTicket>(
                &shop,
                &date_text,
                &record.recipient_name,
                &record.description,
                record.amount_yen,
                &tax_rows,
                reissue,
                crate::escpos::starprnt_columns(station.paper_mm),
            )
        }
        crate::config::PrinterFormat::EscPos => {
            crate::escpos::render_formal_receipt::<crate::escpos::Ticket>(
                &shop,
                &date_text,
                &record.recipient_name,
                &record.description,
                record.amount_yen,
                &tax_rows,
                reissue,
                crate::escpos::paper_columns(station.paper_mm),
            )
        }
    })
}

/// The receipt's paper label for a payment method.
fn payment_label(method: &str) -> &'static str {
    match method {
        "komoju" => "オンライン決済",
        "cash" => "現金",
        "card_external" => "カード",
        "square" => "カード(Square)",
        _ => "お支払い",
    }
}

/// The receipt's shop block for a branch.
pub(crate) async fn receipt_shop(pool: &PgPool, branch_id: i64) -> crate::escpos::ReceiptShop {
    let shop_name = crate::repositories::cms_repository::display_shop_name(pool, branch_id).await;
    // The receipt's shop block (RP-14): the profile's
    // address, phone and invoice registration number
    // ride along when set. A profile read failure
    // degrades to the bare name (the display name above
    // already fell back the same way) — paper must not
    // fail for a CMS read.
    let profile = crate::repositories::cms_repository::get_profile(pool, branch_id)
        .await
        .ok();
    crate::escpos::ReceiptShop {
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
        issuer_name: profile
            .as_ref()
            .map(|p| p.invoice_issuer_name.clone())
            .unwrap_or_default(),
        reprint: false,
    }
}

/// Renders the receipt of a register Pay-now takeout order
/// (DV-19): the order's lines, its per-rate tax rows (its
/// bill discount distributed as at placement, spec §8.3),
/// the captured payment and change. The drawer opens
/// through the order's own drawer job, not the receipt.
async fn render_order_receipt_job(
    pool: &PgPool,
    printers: &crate::services::printer_settings::EffectivePrinters,
    job: &PrintJob,
) -> Result<Vec<u8>, AppError> {
    let order_id = job
        .order_id
        .ok_or_else(|| AppError::Conflict("receipt job without an owner".to_string()))?;
    let order = order_repository::find_with_items(pool, order_id)
        .await?
        .ok_or(AppError::NotFound)?;
    let mut lines: Vec<crate::escpos::ReceiptLine> = Vec::new();
    let mut by_rate: BTreeMap<i32, i64> = BTreeMap::new();
    let mut item_discounts = 0i64;
    for line in &order.items {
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
        item_discounts += line.item.discount_yen;
        *by_rate.entry(line.item.tax_rate).or_default() += line.item.line_total_yen;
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
    let groups: Vec<(i32, i64)> = by_rate.into_iter().collect();
    let (distributed, discount_total) = distribute_bill_discount(
        &groups,
        order.order.bill_discount_kind.as_deref(),
        order.order.bill_discount_value,
    );
    let rounding = TaxRounding::configured();
    let tax_rows: Vec<(i32, i64, i64)> = distributed
        .iter()
        .map(|(rate, _, base)| (*rate, *base, tax_from_inclusive(*base, *rate, rounding)))
        .collect();
    let total: i64 = tax_rows.iter().map(|(_, base, _)| base).sum();
    let payments: Vec<Payment> = payment_repository::list_for_order(pool, order_id)
        .await?
        .into_iter()
        .filter(|p| p.status == PaymentStatus::Captured)
        .collect();
    let payment_rows: Vec<(String, i64)> = payments
        .iter()
        .map(|p| (payment_label(p.method.as_str()).to_string(), p.amount_yen))
        .collect();
    let tendered: i64 = payments.iter().filter_map(|p| p.tendered_yen).sum();
    let change: i64 = payments.iter().filter_map(|p| p.change_yen).sum();
    let subtotal = if discount_total > 0 || item_discounts > 0 {
        Some(total + discount_total + item_discounts)
    } else {
        None
    };
    let bill_discount = if discount_total > 0 {
        Some((
            order.order.bill_discount_label.clone().unwrap_or_default(),
            discount_total,
        ))
    } else {
        None
    };
    let place = format!(
        "お持ち帰り {}",
        order.order.pickup_number.clone().unwrap_or_default()
    );
    // The receipt's clock is the job's queue time (CR-06).
    let time = crate::views::jst_text(job.created_at);
    let mut shop = receipt_shop(pool, job.branch_id).await;
    shop.reprint = job.reprint_of.is_some();
    let discount = bill_discount
        .as_ref()
        .map(|(label, yen)| (label.as_str(), *yen));
    Ok(match printers.station(&job.target).format {
        crate::config::PrinterFormat::StarPrnt => {
            crate::escpos::render_receipt_ext::<crate::starprnt::StarTicket>(
                &shop,
                &place,
                &time,
                &lines,
                &tax_rows,
                total,
                &payment_rows,
                tendered,
                change,
                false,
                subtotal,
                discount,
                crate::escpos::starprnt_columns(printers.station(&job.target).paper_mm),
            )
        }
        crate::config::PrinterFormat::EscPos => {
            crate::escpos::render_receipt_ext::<crate::escpos::Ticket>(
                &shop,
                &place,
                &time,
                &lines,
                &tax_rows,
                total,
                &payment_rows,
                tendered,
                change,
                false,
                subtotal,
                discount,
                crate::escpos::paper_columns(printers.station(&job.target).paper_mm),
            )
        }
    })
}

#[cfg(test)]
mod tests {
    use super::{PayRefusal, SeenBill, distribute_bill_discount, net_tax_rows};
    use crate::models::tax::{TaxRounding, tax_from_inclusive};
    use std::collections::BTreeMap;

    /// CF-COUNTER-B2: everything at 10% went back, so the
    /// receipt has the 8% row alone.
    #[test]
    fn formal_rows_drop_a_returned_rate() {
        let rows = [(8, 1080, 80), (10, 2200, 200)];
        let refunds = [(2200, BTreeMap::from([(10, 2200)]))];
        assert_eq!(
            net_tax_rows(&rows, &refunds, 1080, TaxRounding::Floor),
            vec![(8, 1080, 80)]
        );
    }

    /// CF-COUNTER-B2: half of a single-rate bill returned
    /// (3,500 paid, 1,750 kept): the tax is that of the net.
    #[test]
    fn formal_rows_net_within_a_rate() {
        let rows = [(10, 3500, 318)];
        let refunds = [(1750, BTreeMap::from([(10, 1750)]))];
        assert_eq!(
            net_tax_rows(&rows, &refunds, 1750, TaxRounding::Floor),
            vec![(10, 1750, 159)]
        );
    }

    /// CF-COUNTER-B2: several refunds add up, and a receipt
    /// issued between them keeps the rows of its own day.
    #[test]
    fn formal_rows_follow_the_issue_time() {
        let rows = [(8, 1000, 74), (10, 3000, 272)];
        let refunds = [
            (700, BTreeMap::from([(8, 200), (10, 500)])),
            (300, BTreeMap::from([(8, 300)])),
        ];
        let at = |amount| net_tax_rows(&rows, &refunds, amount, TaxRounding::Floor);
        assert_eq!(at(4000), rows.to_vec());
        assert_eq!(at(3300), vec![(8, 800, 59), (10, 2500, 227)]);
        assert_eq!(at(3000), vec![(8, 500, 37), (10, 2500, 227)]);
    }

    /// CF-COUNTER-B2: a refund with no lines still leaves rows
    /// that add up to the printed amount.
    #[test]
    fn formal_rows_always_add_up() {
        let rows = [(8, 1000, 74), (10, 3000, 272)];
        let refunds = [(999, BTreeMap::new())];
        let net = net_tax_rows(&rows, &refunds, 3001, TaxRounding::Floor);
        assert_eq!(net.iter().map(|(_, base, _)| base).sum::<i64>(), 3001);
    }

    /// CF-COUNTER-B3: the payment is taken only on the bill
    /// the cashier saw.
    #[test]
    fn a_payment_needs_the_bill_the_cashier_saw() {
        let seen = |balance, discount| SeenBill { balance, discount };
        let ten = || Some("percent".to_string());
        let check = |s: SeenBill| s.check(Some("percent"), Some(10), 1980);
        assert_eq!(check(seen(None, None)), Ok(()));
        assert_eq!(check(seen(Some(1980), Some((ten(), Some(10))))), Ok(()));
        assert_eq!(
            check(seen(Some(2200), None)),
            Err(PayRefusal::BillChanged { remaining: 1980 })
        );
        for unsaved in [(ten(), Some(20)), (ten(), None), (None, None)] {
            assert_eq!(
                check(seen(Some(1980), Some(unsaved))),
                Err(PayRefusal::DiscountNotSaved)
            );
        }
        assert_eq!(
            seen(Some(2200), Some((None, None))).check(None, None, 2200),
            Ok(())
        );
    }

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

    /// SQS-14 (phase 5): a Square payment prints as a card
    /// payment through Square on the receipt.
    #[test]
    fn receipt_label_for_square() {
        assert_eq!(super::payment_label("square"), "カード(Square)");
        assert_eq!(super::payment_label("card_external"), "カード");
        assert_eq!(super::payment_label("cash"), "現金");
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
