//! Refund ledger persistence (register programme Phase 2,
//! design section 2.3). Append-only: a refund never edits
//! the original order, payment or frozen snapshot; reports
//! net the two ledgers.

use chrono::{DateTime, NaiveDate, Utc};
use sqlx::PgPool;

use crate::error::AppError;

/// One refund row: money returned against one payment.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct Refund {
    /// Surrogate refund ID.
    pub id: i64,
    /// The payment the money goes back through.
    pub payment_id: i64,
    /// The branch this row belongs to (W1).
    pub branch_id: i64,
    /// Takeout owner, when the payment's owner is an order.
    pub order_id: Option<i64>,
    /// Dine-in owner, when the payment's owner is a session.
    pub table_session_id: Option<i64>,
    /// 'void' (whole-bill) or 'return' (item return).
    pub kind: String,
    /// Refunded amount in yen.
    pub amount_yen: i64,
    /// Why (required by the forms).
    pub reason: String,
    /// Accounting date of the refund itself.
    pub business_date: NaiveDate,
    /// The staff member who recorded the refund.
    pub staff_id: i64,
    /// When the refund was recorded.
    pub created_at: DateTime<Utc>,
    /// Square refunds only: Square's status when it
    /// accepted the refund (later changes live on the
    /// refund's request). None for cash/card.
    pub provider_status: Option<String>,
}

/// One returned line of a refund.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct RefundItem {
    /// Surrogate row ID.
    pub id: i64,
    /// The refund this line belongs to.
    pub refund_id: i64,
    /// The order line returned.
    pub order_item_id: i64,
    /// Units returned in this refund.
    pub quantity: i32,
    /// Net amount refunded for these units.
    pub amount_yen: i64,
}

const REFUND_COLUMNS: &str = "id, branch_id, payment_id, order_id, table_session_id, kind, amount_yen, \
    reason, business_date, staff_id, created_at, provider_status";

/// Inserts one refund row inside the caller's transaction.
#[allow(clippy::too_many_arguments)]
pub async fn insert_refund_in_tx(
    conn: &mut sqlx::PgConnection,
    payment_id: i64,
    order_id: Option<i64>,
    table_session_id: Option<i64>,
    kind: &str,
    amount_yen: i64,
    reason: &str,
    business_date: NaiveDate,
    staff_id: i64,
) -> Result<i64, AppError> {
    // The branch is derived from the payment in SQL
    // (W1): a refund can never disagree with the
    // payment it returns money through.
    let id: i64 = sqlx::query_scalar(
        "INSERT INTO refunds (payment_id, order_id, table_session_id, kind, amount_yen, \
         reason, business_date, staff_id, branch_id) \
         SELECT $1, $2, $3, $4, $5, $6, $7, $8, \
                (SELECT branch_id FROM payments WHERE id = $1) RETURNING id",
    )
    .bind(payment_id)
    .bind(order_id)
    .bind(table_session_id)
    .bind(kind)
    .bind(amount_yen)
    .bind(reason)
    .bind(business_date)
    .bind(staff_id)
    .fetch_one(&mut *conn)
    .await?;
    Ok(id)
}

/// Inserts one returned-line row inside the transaction.
pub async fn insert_refund_item_in_tx(
    conn: &mut sqlx::PgConnection,
    refund_id: i64,
    order_item_id: i64,
    quantity: i32,
    amount_yen: i64,
) -> Result<(), AppError> {
    sqlx::query(
        "INSERT INTO refund_items (refund_id, order_item_id, quantity, amount_yen) \
         VALUES ($1, $2, $3, $4)",
    )
    .bind(refund_id)
    .bind(order_item_id)
    .bind(quantity)
    .bind(amount_yen)
    .execute(&mut *conn)
    .await?;
    Ok(())
}

/// One refund by ID.
pub async fn find(pool: &PgPool, id: i64) -> Result<Option<Refund>, AppError> {
    let refund = sqlx::query_as::<_, Refund>(&format!(
        "SELECT {REFUND_COLUMNS} FROM refunds WHERE id = $1"
    ))
    .bind(id)
    .fetch_optional(pool)
    .await?;
    Ok(refund)
}

/// The lines of one refund, oldest first.
pub async fn list_items(pool: &PgPool, refund_id: i64) -> Result<Vec<RefundItem>, AppError> {
    let items = sqlx::query_as::<_, RefundItem>(
        "SELECT id, refund_id, order_item_id, quantity, amount_yen \
         FROM refund_items WHERE refund_id = $1 ORDER BY id",
    )
    .bind(refund_id)
    .fetch_all(pool)
    .await?;
    Ok(items)
}

/// Total already refunded against one payment (the
/// refundable remainder's subtrahend).
pub async fn sum_for_payment(pool: &PgPool, payment_id: i64) -> Result<i64, AppError> {
    let sum: i64 = sqlx::query_scalar(
        "SELECT COALESCE(SUM(amount_yen)::BIGINT, 0) FROM refunds WHERE payment_id = $1",
    )
    .bind(payment_id)
    .fetch_one(pool)
    .await?;
    Ok(sum)
}

/// The same sum inside a transaction (the refund write
/// validates against it under the payment row's lock).
pub async fn sum_for_payment_in_tx(
    conn: &mut sqlx::PgConnection,
    payment_id: i64,
) -> Result<i64, AppError> {
    let sum: i64 = sqlx::query_scalar(
        "SELECT COALESCE(SUM(amount_yen)::BIGINT, 0) FROM refunds WHERE payment_id = $1",
    )
    .bind(payment_id)
    .fetch_one(&mut *conn)
    .await?;
    Ok(sum)
}

/// Units of one order line already returned (the cumulative
/// quantity guard of design section 2.4).
pub async fn refunded_quantity_in_tx(
    conn: &mut sqlx::PgConnection,
    order_item_id: i64,
) -> Result<i64, AppError> {
    let qty: i64 = sqlx::query_scalar(
        "SELECT COALESCE(SUM(quantity)::BIGINT, 0) FROM refund_items WHERE order_item_id = $1",
    )
    .bind(order_item_id)
    .fetch_one(&mut *conn)
    .await?;
    Ok(qty)
}

/// Yen of one order line already refunded (the cumulative
/// amount cap of design section 2.4).
pub async fn refunded_amount_in_tx(
    conn: &mut sqlx::PgConnection,
    order_item_id: i64,
) -> Result<i64, AppError> {
    let sum: i64 = sqlx::query_scalar(
        "SELECT COALESCE(SUM(amount_yen)::BIGINT, 0) FROM refund_items WHERE order_item_id = $1",
    )
    .bind(order_item_id)
    .fetch_one(&mut *conn)
    .await?;
    Ok(sum)
}

/// All refunds against one payment, oldest first.
pub async fn list_for_payment(pool: &PgPool, payment_id: i64) -> Result<Vec<Refund>, AppError> {
    let refunds = sqlx::query_as::<_, Refund>(&format!(
        "SELECT {REFUND_COLUMNS} FROM refunds WHERE payment_id = $1 ORDER BY id"
    ))
    .bind(payment_id)
    .fetch_all(pool)
    .await?;
    Ok(refunds)
}

/// All refunds of one order owner, oldest first.
pub async fn list_for_order(pool: &PgPool, order_id: i64) -> Result<Vec<Refund>, AppError> {
    let refunds = sqlx::query_as::<_, Refund>(&format!(
        "SELECT {REFUND_COLUMNS} FROM refunds WHERE order_id = $1 ORDER BY id"
    ))
    .bind(order_id)
    .fetch_all(pool)
    .await?;
    Ok(refunds)
}

/// All refunds of one session owner, oldest first.
pub async fn list_for_session(pool: &PgPool, session_id: i64) -> Result<Vec<Refund>, AppError> {
    let refunds = sqlx::query_as::<_, Refund>(&format!(
        "SELECT {REFUND_COLUMNS} FROM refunds WHERE table_session_id = $1 ORDER BY id"
    ))
    .bind(session_id)
    .fetch_all(pool)
    .await?;
    Ok(refunds)
}

/// Whether a business date already has a Z-close row
/// (migration 20261114000028's register_closings): a closed
/// date takes no refunds (design sections 4.2/5.5).
pub async fn date_is_closed(
    pool: &PgPool,
    branch_id: i64,
    business_date: NaiveDate,
) -> Result<bool, AppError> {
    let closed: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM register_closings \
         WHERE branch_id = $2 AND business_date = $1 AND kind = 'close')",
    )
    .bind(business_date)
    .bind(branch_id)
    .fetch_one(pool)
    .await?;
    Ok(closed)
}

/// The closed-date check inside a transaction.
pub async fn date_is_closed_in_tx(
    conn: &mut sqlx::PgConnection,
    branch_id: i64,
    business_date: NaiveDate,
) -> Result<bool, AppError> {
    let closed: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM register_closings \
         WHERE branch_id = $2 AND business_date = $1 AND kind = 'close')",
    )
    .bind(business_date)
    .bind(branch_id)
    .fetch_one(&mut *conn)
    .await?;
    Ok(closed)
}

/// Queues the counter refund slip inside the refund
/// transaction: kind 'refund', the refund_id set, the owner
/// mirrored like a receipt's (design section 2.3).
pub async fn insert_refund_print_job_in_tx(
    conn: &mut sqlx::PgConnection,
    order_id: Option<i64>,
    table_session_id: Option<i64>,
    refund_id: i64,
) -> Result<i64, AppError> {
    let id: i64 = sqlx::query_scalar(
        "INSERT INTO print_jobs (branch_id, order_id, table_session_id, target, kind, refund_id) \
         SELECT (SELECT branch_id FROM refunds WHERE id = $3), $1, $2, 'counter', 'refund', $3 \
         RETURNING id",
    )
    .bind(order_id)
    .bind(table_session_id)
    .bind(refund_id)
    .fetch_one(&mut *conn)
    .await?;
    Ok(id)
}

/// The refund a print job renders (the job's refund_id).
pub async fn refund_id_for_job(pool: &PgPool, job_id: i64) -> Result<Option<i64>, AppError> {
    let id: Option<i64> = sqlx::query_scalar("SELECT refund_id FROM print_jobs WHERE id = $1")
        .bind(job_id)
        .fetch_optional(pool)
        .await?
        .flatten();
    Ok(id)
}

/// Stamps an order voided inside the transaction and moves
/// a takeout order to status 'voided'.
pub async fn mark_order_voided_in_tx(
    conn: &mut sqlx::PgConnection,
    order_id: i64,
    staff_id: i64,
    move_status: bool,
) -> Result<(), AppError> {
    if move_status {
        // W7: record the transition from the status the
        // row still carries, before the update overwrites
        // it — the void joins the order's status history.
        let current: Option<String> = sqlx::query_scalar("SELECT status FROM orders WHERE id = $1")
            .bind(order_id)
            .fetch_optional(&mut *conn)
            .await?
            .flatten();
        if let Some(from) = current {
            crate::repositories::order_repository::record_status_event_in_tx(
                conn,
                order_id,
                Some(&from),
                "voided",
                Some(staff_id),
            )
            .await?;
        }
        sqlx::query(
            "UPDATE orders SET voided_at = now(), voided_by = $2, status = 'voided' WHERE id = $1",
        )
        .bind(order_id)
        .bind(staff_id)
        .execute(&mut *conn)
        .await?;
    } else {
        sqlx::query("UPDATE orders SET voided_at = now(), voided_by = $2 WHERE id = $1")
            .bind(order_id)
            .bind(staff_id)
            .execute(&mut *conn)
            .await?;
    }
    Ok(())
}

/// Stamps a session voided inside the transaction (the
/// session itself stays closed — it did happen).
pub async fn mark_session_voided_in_tx(
    conn: &mut sqlx::PgConnection,
    session_id: i64,
    staff_id: i64,
) -> Result<(), AppError> {
    sqlx::query("UPDATE table_sessions SET voided_at = now(), voided_by = $2 WHERE id = $1")
        .bind(session_id)
        .bind(staff_id)
        .execute(&mut *conn)
        .await?;
    Ok(())
}

/// Moves every live order of a session to 'voided' inside
/// the transaction (the whole-bill void's order side).
pub async fn void_session_orders_in_tx(
    conn: &mut sqlx::PgConnection,
    session_id: i64,
    staff_id: i64,
) -> Result<(), AppError> {
    // W7: one history row per order about to be voided,
    // read from the rows' current statuses before the
    // bulk update below overwrites them.
    sqlx::query(
        "INSERT INTO order_status_events \
             (order_id, branch_id, from_status, to_status, staff_id) \
         SELECT id, branch_id, status, 'voided', $2 FROM orders \
         WHERE table_session_id = $1 AND status NOT IN ('cancelled', 'voided')",
    )
    .bind(session_id)
    .bind(staff_id)
    .execute(&mut *conn)
    .await?;
    sqlx::query(
        "UPDATE orders SET status = 'voided', voided_at = now(), voided_by = $2 \
         WHERE table_session_id = $1 AND status NOT IN ('cancelled', 'voided')",
    )
    .bind(session_id)
    .bind(staff_id)
    .execute(&mut *conn)
    .await?;
    Ok(())
}

/// Inserts a Square refund row, born complete: Square has
/// already accepted, so its refund id and status are part
/// of the row from the start (refunds stay append-only —
/// the runtime role never updates or deletes them).
#[allow(clippy::too_many_arguments)]
pub async fn insert_square_refund_in_tx(
    conn: &mut sqlx::PgConnection,
    payment_id: i64,
    order_id: Option<i64>,
    table_session_id: Option<i64>,
    kind: &str,
    amount_yen: i64,
    reason: &str,
    business_date: NaiveDate,
    staff_id: i64,
    square_refund_id: &str,
    provider_status: &str,
) -> Result<i64, AppError> {
    let id: i64 = sqlx::query_scalar(
        "INSERT INTO refunds (payment_id, order_id, table_session_id, kind, amount_yen, \
         reason, business_date, staff_id, branch_id, square_refund_id, provider_status) \
         SELECT $1, $2, $3, $4, $5, $6, $7, $8, \
                (SELECT branch_id FROM payments WHERE id = $1), $9, $10 RETURNING id",
    )
    .bind(payment_id)
    .bind(order_id)
    .bind(table_session_id)
    .bind(kind)
    .bind(amount_yen)
    .bind(reason)
    .bind(business_date)
    .bind(staff_id)
    .bind(square_refund_id)
    .bind(provider_status)
    .fetch_one(&mut *conn)
    .await?;
    Ok(id)
}

// --- Square refund requests (phase 5, migration 0068) ---
//
// The ledger above is append-only, so a Square refund is first
// recorded as a request; the ledger row is inserted once Square
// accepts. A SENDING request holds its amount and lines back
// from every other return.

/// One Square refund request, with the refunded payment's
/// Square id.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct SquareRefundRequest {
    /// The request; its Square key is `sq-ref-<id>`.
    pub id: i64,
    /// The branch.
    pub branch_id: i64,
    /// The refunded payment.
    pub payment_id: i64,
    /// Takeout owner.
    pub order_id: Option<i64>,
    /// Dine-in owner.
    pub table_session_id: Option<i64>,
    /// The refund amount.
    pub amount_yen: i64,
    /// Staff reason.
    pub reason: String,
    /// The business day it belongs to.
    pub business_date: NaiveDate,
    /// The staff member who asked.
    pub staff_id: i64,
    /// SENDING, ACCEPTED or REFUSED.
    pub status: String,
    /// Square's refund id, once accepted.
    pub square_refund_id: Option<String>,
    /// Square's latest refund status, once accepted.
    pub square_status: Option<String>,
    /// The ledger refund row, once accepted.
    pub refund_id: Option<i64>,
    /// When it was asked.
    pub created_at: DateTime<Utc>,
    /// Square's payment id of the refunded payment.
    pub square_payment_id: Option<String>,
}

impl SquareRefundRequest {
    /// The idempotency key sent to Square for this request.
    #[must_use]
    pub fn idempotency_key(&self) -> String {
        format!("sq-ref-{}", self.id)
    }
}

const REQUEST_COLUMNS: &str = "r.id, r.branch_id, r.payment_id, r.order_id, r.table_session_id, \
    r.amount_yen, r.reason, r.business_date, r.staff_id, r.status, r.square_refund_id, \
    r.square_status, r.refund_id, r.created_at, p.square_payment_id";

/// Records a Square refund request (status SENDING).
#[allow(clippy::too_many_arguments)]
pub async fn insert_square_request_in_tx(
    conn: &mut sqlx::PgConnection,
    payment_id: i64,
    order_id: Option<i64>,
    table_session_id: Option<i64>,
    amount_yen: i64,
    reason: &str,
    business_date: NaiveDate,
    staff_id: i64,
) -> Result<i64, AppError> {
    Ok(sqlx::query_scalar(
        "INSERT INTO square_refund_requests (branch_id, payment_id, order_id, table_session_id, \
         amount_yen, reason, business_date, staff_id) \
         SELECT (SELECT branch_id FROM payments WHERE id = $1), $1, $2, $3, $4, $5, $6, $7 \
         RETURNING id",
    )
    .bind(payment_id)
    .bind(order_id)
    .bind(table_session_id)
    .bind(amount_yen)
    .bind(reason)
    .bind(business_date)
    .bind(staff_id)
    .fetch_one(&mut *conn)
    .await?)
}

/// Records one returned line of a request.
pub async fn insert_square_request_item_in_tx(
    conn: &mut sqlx::PgConnection,
    request_id: i64,
    order_item_id: i64,
    quantity: i32,
    amount_yen: i64,
) -> Result<(), AppError> {
    sqlx::query(
        "INSERT INTO square_refund_request_items (request_id, order_item_id, quantity, amount_yen) \
         VALUES ($1, $2, $3, $4)",
    )
    .bind(request_id)
    .bind(order_item_id)
    .bind(quantity)
    .bind(amount_yen)
    .execute(&mut *conn)
    .await?;
    Ok(())
}

/// One request, locked for its follow-up write.
pub async fn find_square_request_in_tx(
    conn: &mut sqlx::PgConnection,
    request_id: i64,
) -> Result<Option<SquareRefundRequest>, AppError> {
    Ok(sqlx::query_as::<_, SquareRefundRequest>(&format!(
        "SELECT {REQUEST_COLUMNS} FROM square_refund_requests r \
         JOIN payments p ON p.id = r.payment_id WHERE r.id = $1 FOR UPDATE OF r"
    ))
    .bind(request_id)
    .fetch_optional(&mut *conn)
    .await?)
}

/// A request's lines: (order line, quantity, yen).
pub async fn square_request_items_in_tx(
    conn: &mut sqlx::PgConnection,
    request_id: i64,
) -> Result<Vec<(i64, i32, i64)>, AppError> {
    Ok(sqlx::query_as(
        "SELECT order_item_id, quantity, amount_yen FROM square_refund_request_items \
         WHERE request_id = $1 ORDER BY order_item_id",
    )
    .bind(request_id)
    .fetch_all(&mut *conn)
    .await?)
}

/// Requests the sweep acts on: SENDING ones to re-send, and
/// accepted ones Square still reports PENDING.
pub async fn list_open_square_requests(
    pool: &PgPool,
    limit: i64,
) -> Result<Vec<SquareRefundRequest>, AppError> {
    Ok(sqlx::query_as::<_, SquareRefundRequest>(&format!(
        "SELECT {REQUEST_COLUMNS} FROM square_refund_requests r \
         JOIN payments p ON p.id = r.payment_id \
         WHERE r.status = 'SENDING' OR (r.status = 'ACCEPTED' AND r.square_status = 'PENDING') \
         ORDER BY r.id LIMIT $1"
    ))
    .bind(limit)
    .fetch_all(pool)
    .await?)
}

/// A bill's requests, oldest first (the bill page shows
/// waiting ones and tags failed ones).
pub async fn square_requests_for_owner(
    pool: &PgPool,
    order_id: Option<i64>,
    table_session_id: Option<i64>,
) -> Result<Vec<SquareRefundRequest>, AppError> {
    Ok(sqlx::query_as::<_, SquareRefundRequest>(&format!(
        "SELECT {REQUEST_COLUMNS} FROM square_refund_requests r \
         JOIN payments p ON p.id = r.payment_id \
         WHERE r.order_id IS NOT DISTINCT FROM $1 AND r.table_session_id IS NOT DISTINCT FROM $2 \
         ORDER BY r.id"
    ))
    .bind(order_id)
    .bind(table_session_id)
    .fetch_all(pool)
    .await?)
}

/// The request carrying a Square refund id.
pub async fn find_square_request_by_refund_id(
    pool: &PgPool,
    square_refund_id: &str,
) -> Result<Option<i64>, AppError> {
    Ok(
        sqlx::query_scalar("SELECT id FROM square_refund_requests WHERE square_refund_id = $1")
            .bind(square_refund_id)
            .fetch_optional(pool)
            .await?,
    )
}

/// Marks a request accepted, linking its ledger row.
pub async fn mark_square_request_accepted_in_tx(
    conn: &mut sqlx::PgConnection,
    request_id: i64,
    refund_id: i64,
    square_refund_id: &str,
    square_status: &str,
) -> Result<(), AppError> {
    sqlx::query(
        "UPDATE square_refund_requests SET status = 'ACCEPTED', refund_id = $2, \
         square_refund_id = $3, square_status = $4, updated_at = now() WHERE id = $1",
    )
    .bind(request_id)
    .bind(refund_id)
    .bind(square_refund_id)
    .bind(square_status)
    .execute(&mut *conn)
    .await?;
    Ok(())
}

/// Marks a request refused by Square (no money moved).
pub async fn mark_square_request_refused_in_tx(
    conn: &mut sqlx::PgConnection,
    request_id: i64,
) -> Result<(), AppError> {
    sqlx::query(
        "UPDATE square_refund_requests SET status = 'REFUSED', updated_at = now() WHERE id = $1",
    )
    .bind(request_id)
    .execute(&mut *conn)
    .await?;
    Ok(())
}

/// Records Square's latest status of an accepted refund.
pub async fn set_square_request_status_in_tx(
    conn: &mut sqlx::PgConnection,
    request_id: i64,
    square_status: &str,
) -> Result<(), AppError> {
    sqlx::query(
        "UPDATE square_refund_requests SET square_status = $2, updated_at = now() WHERE id = $1",
    )
    .bind(request_id)
    .bind(square_status)
    .execute(&mut *conn)
    .await?;
    Ok(())
}

/// Yen of a payment held back by SENDING requests.
pub async fn reserved_for_payment(
    db: impl sqlx::PgExecutor<'_>,
    payment_id: i64,
) -> Result<i64, AppError> {
    Ok(sqlx::query_scalar(
        "SELECT COALESCE(SUM(amount_yen), 0)::BIGINT FROM square_refund_requests \
         WHERE payment_id = $1 AND status = 'SENDING'",
    )
    .bind(payment_id)
    .fetch_one(db)
    .await?)
}

/// Units and yen of one order line held back by SENDING
/// requests: (quantity, yen).
pub async fn reserved_for_line_in_tx(
    conn: &mut sqlx::PgConnection,
    order_item_id: i64,
) -> Result<(i64, i64), AppError> {
    Ok(sqlx::query_as(
        "SELECT COALESCE(SUM(i.quantity), 0)::BIGINT, COALESCE(SUM(i.amount_yen), 0)::BIGINT \
         FROM square_refund_request_items i \
         JOIN square_refund_requests r ON r.id = i.request_id \
         WHERE i.order_item_id = $1 AND r.status = 'SENDING'",
    )
    .bind(order_item_id)
    .fetch_one(&mut *conn)
    .await?)
}

/// Whether the branch has a Square refund request still
/// SENDING (the Z-close waits for Square's answer).
pub async fn has_sending_square_refund(
    conn: &mut sqlx::PgConnection,
    branch_id: i64,
) -> Result<bool, AppError> {
    Ok(sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM square_refund_requests \
         WHERE branch_id = $1 AND status = 'SENDING')",
    )
    .bind(branch_id)
    .fetch_one(&mut *conn)
    .await?)
}
