//! Payments: rows against a table session or an order.
//! Amount integrity lives in the billing service; this layer
//! moves rows.

use sqlx::PgPool;

use crate::error::AppError;
use crate::models::ordering::Payment;

const COLUMNS: &str = "id, branch_id, table_session_id, order_id, method, amount_yen, tendered_yen, \
    change_yen, komoju_session_id, komoju_payment_id, square_checkout_id, \
    square_payment_id, status, created_at, updated_at";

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

/// Finds one payment.
pub async fn find(pool: &PgPool, id: i64) -> Result<Option<Payment>, AppError> {
    let payment =
        sqlx::query_as::<_, Payment>(&format!("SELECT {COLUMNS} FROM payments WHERE id = $1"))
            .bind(id)
            .fetch_optional(pool)
            .await?;
    Ok(payment)
}

/// All payments of a table session, oldest first.
pub async fn list_for_session(
    db: impl sqlx::PgExecutor<'_>,
    table_session_id: i64,
) -> Result<Vec<Payment>, AppError> {
    let payments = sqlx::query_as::<_, Payment>(&format!(
        "SELECT {COLUMNS} FROM payments WHERE table_session_id = $1 ORDER BY id"
    ))
    .bind(table_session_id)
    .fetch_all(db)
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
    // MONEY-5: a takeout order is paid in one payment, so its
    // bill settles here and its sales count on this date.
    sqlx::query("UPDATE orders SET sales_at = now() WHERE id = $1 AND sales_at IS NULL")
        .bind(order_id)
        .execute(&mut *conn)
        .await?;
    Ok(id)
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

/// Of the given orders, those already paid: they carry a
/// captured payment of their own (a register Pay-now
/// takeout order, DV-19). Their hand-over collects nothing.
pub async fn paid_order_ids(
    pool: &PgPool,
    order_ids: &[i64],
) -> Result<std::collections::HashSet<i64>, AppError> {
    if order_ids.is_empty() {
        return Ok(std::collections::HashSet::new());
    }
    let ids: Vec<i64> = sqlx::query_scalar(
        "SELECT DISTINCT order_id FROM payments \
         WHERE order_id = ANY($1) AND status = 'captured'",
    )
    .bind(order_ids)
    .fetch_all(pool)
    .await?;
    Ok(ids.into_iter().collect())
}

/// Creates a pending Square payment against a session: it
/// captures only through the verified Square paths.
pub async fn insert_pending_square(
    conn: &mut sqlx::PgConnection,
    table_session_id: i64,
    amount_yen: i64,
) -> Result<i64, AppError> {
    let id: i64 = sqlx::query_scalar(
        "INSERT INTO payments (table_session_id, method, amount_yen, status, branch_id) \
         SELECT $1, 'square', $2, 'pending', \
                (SELECT branch_id FROM table_sessions WHERE id = $1) \
         RETURNING id",
    )
    .bind(table_session_id)
    .bind(amount_yen)
    .fetch_one(&mut *conn)
    .await?;
    Ok(id)
}

/// Stores Square's checkout id on a pending payment.
pub async fn attach_square_checkout(
    conn: &mut sqlx::PgConnection,
    payment_id: i64,
    checkout_id: &str,
) -> Result<(), AppError> {
    sqlx::query("UPDATE payments SET square_checkout_id = $2 WHERE id = $1")
        .bind(payment_id)
        .bind(checkout_id)
        .execute(&mut *conn)
        .await?;
    Ok(())
}

/// Finds the payment a Square checkout belongs to.
pub async fn find_by_square_checkout(
    pool: &PgPool,
    checkout_id: &str,
) -> Result<Option<Payment>, AppError> {
    let payment = sqlx::query_as::<_, Payment>(&format!(
        "SELECT {COLUMNS} FROM payments WHERE square_checkout_id = $1"
    ))
    .bind(checkout_id)
    .fetch_optional(pool)
    .await?;
    Ok(payment)
}

/// Applies a Square outcome to a payment row: the status
/// Square reported, and its payment id once known.
pub async fn apply_square_outcome_in_tx(
    conn: &mut sqlx::PgConnection,
    payment_id: i64,
    status: &str,
    square_payment_id: Option<&str>,
) -> Result<(), AppError> {
    sqlx::query(
        "UPDATE payments SET status = $2, \
         square_payment_id = COALESCE($3, square_payment_id) WHERE id = $1",
    )
    .bind(payment_id)
    .bind(status)
    .bind(square_payment_id)
    .execute(&mut *conn)
    .await?;
    Ok(())
}

/// Still-pending Square payments, oldest first: the
/// reconcile sweep's work list.
pub async fn list_pending_square(pool: &PgPool, limit: i64) -> Result<Vec<Payment>, AppError> {
    let payments = sqlx::query_as::<_, Payment>(&format!(
        "SELECT {COLUMNS} FROM payments \
         WHERE method = 'square' AND status = 'pending' \
         ORDER BY id LIMIT $1"
    ))
    .bind(limit)
    .fetch_all(pool)
    .await?;
    Ok(payments)
}

/// The total of a session's still-pending Square
/// payments: money the terminal is currently collecting,
/// which a second start must not promise again.
pub async fn pending_square_sum_in_tx(
    conn: &mut sqlx::PgConnection,
    table_session_id: i64,
) -> Result<i64, AppError> {
    let sum: i64 = sqlx::query_scalar(
        "SELECT COALESCE(SUM(amount_yen), 0)::bigint FROM payments \
         WHERE table_session_id = $1 AND method = 'square' AND status = 'pending'",
    )
    .bind(table_session_id)
    .fetch_one(&mut *conn)
    .await?;
    Ok(sum)
}

/// Raises a payment alert (the KOMOJU-era safety net): a
/// human looks; money state does not move on its own.
pub async fn insert_alert(
    conn: &mut sqlx::PgConnection,
    payment_id: i64,
    reason: &str,
    detail: &str,
) -> Result<(), AppError> {
    sqlx::query(
        "INSERT INTO payment_alerts (payment_id, reason, detail, status) \
         VALUES ($1, $2, $3, 'open') \
         ON CONFLICT (payment_id, reason) WHERE status = 'open' DO NOTHING",
    )
    .bind(payment_id)
    .bind(reason)
    .bind(detail)
    .execute(&mut *conn)
    .await?;
    Ok(())
}

/// The branch's still-pending Square payments (phase 5):
/// the Z-close waits until each has settled or ended.
pub async fn pending_square_ids_in_branch(
    conn: &mut sqlx::PgConnection,
    branch_id: i64,
) -> Result<Vec<i64>, AppError> {
    Ok(sqlx::query_scalar(
        "SELECT id FROM payments WHERE branch_id = $1 AND method = 'square' \
         AND status = 'pending' ORDER BY id",
    )
    .bind(branch_id)
    .fetch_all(&mut *conn)
    .await?)
}

/// A bill's open payment alerts (phase 5, MONEY-9):
/// (alert id, payment id, reason), oldest first.
pub async fn open_alerts_for_session(
    pool: &PgPool,
    table_session_id: i64,
) -> Result<Vec<(i64, i64, String)>, AppError> {
    Ok(sqlx::query_as(
        "SELECT a.id, a.payment_id, a.reason FROM payment_alerts a \
         JOIN payments p ON p.id = a.payment_id \
         WHERE p.table_session_id = $1 AND a.status = 'open' ORDER BY a.id",
    )
    .bind(table_session_id)
    .fetch_all(pool)
    .await?)
}

/// The branch's open payment alerts: how many, and the bill
/// of the newest one (the dashboard's attention link).
pub async fn open_alert_summary(
    pool: &PgPool,
    branch_id: i64,
) -> Result<(i64, Option<i64>), AppError> {
    let count: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM payment_alerts a JOIN payments p ON p.id = a.payment_id \
         WHERE p.branch_id = $1 AND a.status = 'open'",
    )
    .bind(branch_id)
    .fetch_one(pool)
    .await?;
    let latest: Option<i64> = sqlx::query_scalar(
        "SELECT p.table_session_id FROM payment_alerts a JOIN payments p ON p.id = a.payment_id \
         WHERE p.branch_id = $1 AND a.status = 'open' AND p.table_session_id IS NOT NULL \
         ORDER BY a.id DESC LIMIT 1",
    )
    .bind(branch_id)
    .fetch_optional(pool)
    .await?
    .flatten();
    Ok((count, latest))
}

/// Marks one open alert of a bill checked by a staff member
/// (phase 5). Returns whether an open alert of that bill was
/// found; the alert row is kept, with who and when.
pub async fn resolve_alert_in_tx(
    conn: &mut sqlx::PgConnection,
    alert_id: i64,
    table_session_id: i64,
    staff_id: i64,
) -> Result<bool, AppError> {
    let rows = sqlx::query(
        "UPDATE payment_alerts a SET status = 'resolved', resolved_at = now(), resolved_by = $3 \
         FROM payments p WHERE a.id = $1 AND p.id = a.payment_id \
         AND p.table_session_id = $2 AND a.status = 'open'",
    )
    .bind(alert_id)
    .bind(table_session_id)
    .bind(staff_id)
    .execute(&mut *conn)
    .await?
    .rows_affected();
    Ok(rows == 1)
}
