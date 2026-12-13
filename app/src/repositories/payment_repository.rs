//! Payments: rows against a table session or an order.
//! Amount integrity lives in the billing service; this layer
//! moves rows.

use sqlx::PgPool;

use crate::error::AppError;
use crate::models::ordering::Payment;

const COLUMNS: &str = "id, branch_id, table_session_id, order_id, method, amount_yen, tendered_yen, \
    change_yen, komoju_session_id, komoju_payment_id, status, created_at, updated_at";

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
