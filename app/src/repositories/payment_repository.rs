//! Payments: rows against a table session or an order.
//! Amount integrity lives in the billing service; this layer
//! moves rows.

use sqlx::PgPool;

use crate::error::AppError;
use crate::models::ordering::Payment;

const COLUMNS: &str = "id, branch_id, table_session_id, order_id, method, amount_yen, tendered_yen, \
    change_yen, komoju_session_id, komoju_payment_id, status, created_at, updated_at";

/// Creates a pending KOMOJU payment; returns its ID (which is
/// also sent to KOMOJU as the external_order_num).
pub async fn insert_pending_komoju(
    conn: &mut sqlx::PgConnection,
    table_session_id: Option<i64>,
    order_id: Option<i64>,
    amount_yen: i64,
) -> Result<i64, AppError> {
    // The branch is derived from the owning row in SQL
    // (W1): a payment can never disagree with its
    // session or order about the branch.
    let id: i64 = sqlx::query_scalar(
        "INSERT INTO payments (table_session_id, order_id, method, amount_yen, status, branch_id)
         SELECT $1, $2, 'komoju', $3, 'pending',
                COALESCE((SELECT branch_id FROM table_sessions WHERE id = $1),
                         (SELECT branch_id FROM orders WHERE id = $2))
         RETURNING id",
    )
    .bind(table_session_id)
    .bind(order_id)
    .bind(amount_yen)
    .fetch_one(&mut *conn)
    .await?;
    Ok(id)
}

/// Creates an already-captured counter payment (staff-recorded
/// cash / external card).
pub async fn insert_captured_counter(
    conn: &mut sqlx::PgConnection,
    table_session_id: i64,
    method: &str,
    amount_yen: i64,
    tendered_yen: Option<i64>,
    change_yen: Option<i64>,
) -> Result<i64, AppError> {
    let id: i64 = sqlx::query_scalar(
        "INSERT INTO payments (table_session_id, method, amount_yen, tendered_yen, \
         change_yen, status, branch_id)
         SELECT $1, $2, $3, $4, $5, 'captured',
                (SELECT branch_id FROM table_sessions WHERE id = $1)
         RETURNING id",
    )
    .bind(table_session_id)
    .bind(method)
    .bind(amount_yen)
    .bind(tendered_yen)
    .bind(change_yen)
    .fetch_one(&mut *conn)
    .await?;
    Ok(id)
}

/// The session's live pending payments, oldest first: the
/// amounts a new payment start must treat as reserved (M3).
pub async fn live_pendings_for_session(
    pool: &PgPool,
    table_session_id: i64,
) -> Result<Vec<Payment>, AppError> {
    let payments = sqlx::query_as::<_, Payment>(&format!(
        "SELECT {COLUMNS} FROM payments
          WHERE table_session_id = $1 AND status = 'pending' ORDER BY id"
    ))
    .bind(table_session_id)
    .fetch_all(pool)
    .await?;
    Ok(payments)
}

/// The session's pending (reserved) total inside a
/// transaction (M3: a live pending reserves its amount
/// against the remaining balance however it is settled).
pub async fn pending_sum_in_tx(
    tx: &mut sqlx::PgConnection,
    table_session_id: i64,
) -> Result<i64, AppError> {
    let sum: i64 = sqlx::query_scalar(
        "SELECT COALESCE(SUM(amount_yen)::BIGINT, 0) FROM payments
          WHERE table_session_id = $1 AND status = 'pending'",
    )
    .bind(table_session_id)
    .fetch_one(&mut *tx)
    .await?;
    Ok(sum)
}

/// Finds one payment.
pub async fn find(pool: &PgPool, id: i64) -> Result<Option<Payment>, AppError> {
    let payment =
        sqlx::query_as::<_, Payment>(&format!("SELECT {COLUMNS} FROM payments WHERE id = $1"))
            .bind(id)
            .fetch_optional(pool)
            .await?;
    Ok(payment)
}

/// The live pending payment for an order, when one exists.
/// Takeout prepay allows at most one (the partial unique
/// index of migration 20261114000013 is the backstop); a
/// repeated payment start reuses this row (M2).
pub async fn find_pending_for_order(
    pool: &PgPool,
    order_id: i64,
) -> Result<Option<Payment>, AppError> {
    let payment = sqlx::query_as::<_, Payment>(&format!(
        "SELECT {COLUMNS} FROM payments
          WHERE order_id = $1 AND status = 'pending'
          ORDER BY id DESC LIMIT 1"
    ))
    .bind(order_id)
    .fetch_optional(pool)
    .await?;
    Ok(payment)
}

/// Fails every pending payment of an order inside the
/// caller's transaction. Staff cancel runs this alongside
/// the order's own status write, so the order and its
/// payments die together (M1) — the same pairing the prepay
/// sweeper performs when it cancels a stale order.
pub async fn fail_pending_for_order_in_tx(
    conn: &mut sqlx::PgConnection,
    order_id: i64,
) -> Result<(), AppError> {
    sqlx::query(
        "UPDATE payments SET status = 'failed'
          WHERE order_id = $1 AND status = 'pending'",
    )
    .bind(order_id)
    .execute(&mut *conn)
    .await?;
    Ok(())
}

/// Finds one payment by its KOMOJU session id.
pub async fn find_by_komoju_session(
    pool: &PgPool,
    session_id: &str,
) -> Result<Option<Payment>, AppError> {
    let payment = sqlx::query_as::<_, Payment>(&format!(
        "SELECT {COLUMNS} FROM payments WHERE komoju_session_id = $1"
    ))
    .bind(session_id)
    .fetch_optional(pool)
    .await?;
    Ok(payment)
}

/// Attaches the KOMOJU session id after session creation.
pub async fn set_komoju_session(
    pool: &PgPool,
    id: i64,
    komoju_session_id: &str,
) -> Result<(), AppError> {
    sqlx::query("UPDATE payments SET komoju_session_id = $2 WHERE id = $1")
        .bind(id)
        .bind(komoju_session_id)
        .execute(pool)
        .await?;
    Ok(())
}

/// Marks a payment with a new status (and the KOMOJU payment
/// id when sighted). The billing service guards transitions;
/// this is the raw write used inside its transactions — the
/// caller holds the row lock there.
pub async fn set_status_in_tx(
    conn: &mut sqlx::PgConnection,
    id: i64,
    status: &str,
    komoju_payment_id: Option<&str>,
) -> Result<(), AppError> {
    sqlx::query(
        "UPDATE payments SET status = $2,
                komoju_payment_id = COALESCE($3, komoju_payment_id)
          WHERE id = $1",
    )
    .bind(id)
    .bind(status)
    .bind(komoju_payment_id)
    .execute(&mut *conn)
    .await?;
    Ok(())
}

/// Marks a payment failed/cancelled outside a billing
/// transaction (session creation failed, sweeper).
pub async fn set_status(pool: &PgPool, id: i64, status: &str) -> Result<(), AppError> {
    sqlx::query("UPDATE payments SET status = $2 WHERE id = $1")
        .bind(id)
        .bind(status)
        .execute(pool)
        .await?;
    Ok(())
}

/// All payments of a table session, oldest first.
pub async fn list_for_session(
    pool: &PgPool,
    table_session_id: i64,
) -> Result<Vec<Payment>, AppError> {
    let payments = sqlx::query_as::<_, Payment>(&format!(
        "SELECT {COLUMNS} FROM payments WHERE table_session_id = $1 ORDER BY id"
    ))
    .bind(table_session_id)
    .fetch_all(pool)
    .await?;
    Ok(payments)
}

/// All payments of an order, oldest first.
pub async fn list_for_order(pool: &PgPool, order_id: i64) -> Result<Vec<Payment>, AppError> {
    let payments = sqlx::query_as::<_, Payment>(&format!(
        "SELECT {COLUMNS} FROM payments WHERE order_id = $1 ORDER BY id"
    ))
    .bind(order_id)
    .fetch_all(pool)
    .await?;
    Ok(payments)
}

/// Sum of captured payments for a session (inside a tx).
pub async fn captured_sum_in_tx(
    conn: &mut sqlx::PgConnection,
    table_session_id: i64,
) -> Result<i64, AppError> {
    let sum: i64 = sqlx::query_scalar(
        "SELECT COALESCE(SUM(amount_yen)::BIGINT, 0) FROM payments
          WHERE table_session_id = $1 AND status = 'captured'",
    )
    .bind(table_session_id)
    .fetch_one(&mut *conn)
    .await?;
    Ok(sum)
}

/// Records a webhook event id; returns false when it was
/// already recorded (a redelivery to ack without re-applying).
pub async fn record_webhook_event(
    pool: &PgPool,
    event_id: &str,
    event_type: &str,
) -> Result<bool, AppError> {
    let inserted: Option<String> = sqlx::query_scalar(
        "INSERT INTO webhook_events (event_id, event_type) VALUES ($1, $2)
         ON CONFLICT (event_id) DO NOTHING RETURNING event_id",
    )
    .bind(event_id)
    .bind(event_type)
    .fetch_optional(pool)
    .await?;
    Ok(inserted.is_some())
}

/// Removes a recorded webhook event (the transient-failure
/// path: the delivery is answered 500 so KOMOJU redelivers,
/// and the redelivery must be free to apply the event then).
pub async fn forget_webhook_event(pool: &PgPool, event_id: &str) -> Result<(), AppError> {
    sqlx::query("DELETE FROM webhook_events WHERE event_id = $1")
        .bind(event_id)
        .execute(pool)
        .await?;
    Ok(())
}

/// Creates an already-captured counter payment against an
/// ORDER (takeout pay-at-pickup, design section 5.4): the
/// order-owner sibling of [`insert_captured_counter`].
pub async fn insert_captured_counter_for_order(
    conn: &mut sqlx::PgConnection,
    order_id: i64,
    method: &str,
    amount_yen: i64,
    tendered_yen: Option<i64>,
    change_yen: Option<i64>,
) -> Result<i64, AppError> {
    let id: i64 = sqlx::query_scalar(
        "INSERT INTO payments (order_id, method, amount_yen, tendered_yen, change_yen, \
         status, branch_id)
         SELECT $1, $2, $3, $4, $5, 'captured',
                (SELECT branch_id FROM orders WHERE id = $1)
         RETURNING id",
    )
    .bind(order_id)
    .bind(method)
    .bind(amount_yen)
    .bind(tendered_yen)
    .bind(change_yen)
    .fetch_one(&mut *conn)
    .await?;
    Ok(id)
}

/// Marks a session's pending KOMOJU payments cancelled
/// inside the caller's transaction (the unlock guard of
/// design section 3.5: a stale pending row against the old
/// frozen total must never capture after an unlock).
pub async fn cancel_pending_komoju_for_session_in_tx(
    conn: &mut sqlx::PgConnection,
    table_session_id: i64,
) -> Result<u64, AppError> {
    let done = sqlx::query(
        "UPDATE payments SET status = 'cancelled'
          WHERE table_session_id = $1 AND status = 'pending' AND method = 'komoju'",
    )
    .bind(table_session_id)
    .execute(&mut *conn)
    .await?;
    Ok(done.rows_affected())
}

/// All payments of an order inside a transaction, locked
/// FOR UPDATE (the refund paths serialise on these rows).
pub async fn list_for_order_in_tx(
    conn: &mut sqlx::PgConnection,
    order_id: i64,
) -> Result<Vec<Payment>, AppError> {
    let payments = sqlx::query_as::<_, Payment>(&format!(
        "SELECT {COLUMNS} FROM payments WHERE order_id = $1 ORDER BY id FOR UPDATE"
    ))
    .bind(order_id)
    .fetch_all(&mut *conn)
    .await?;
    Ok(payments)
}

/// All payments of a session inside a transaction, locked
/// FOR UPDATE (the refund paths serialise on these rows).
pub async fn list_for_session_in_tx(
    conn: &mut sqlx::PgConnection,
    table_session_id: i64,
) -> Result<Vec<Payment>, AppError> {
    let payments = sqlx::query_as::<_, Payment>(&format!(
        "SELECT {COLUMNS} FROM payments WHERE table_session_id = $1 ORDER BY id FOR UPDATE"
    ))
    .bind(table_session_id)
    .fetch_all(&mut *conn)
    .await?;
    Ok(payments)
}

/// One payment inside a transaction, locked FOR UPDATE.
pub async fn find_in_tx(
    conn: &mut sqlx::PgConnection,
    id: i64,
) -> Result<Option<Payment>, AppError> {
    let payment = sqlx::query_as::<_, Payment>(&format!(
        "SELECT {COLUMNS} FROM payments WHERE id = $1 FOR UPDATE"
    ))
    .bind(id)
    .fetch_optional(&mut *conn)
    .await?;
    Ok(payment)
}
