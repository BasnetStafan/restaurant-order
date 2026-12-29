//! Product stock persistence (W6, workbook STOCK):
//! the conditional stock writes and the append-only
//! `stock_movements` ledger. Every function here runs on
//! the caller's connection, inside the caller's
//! transaction — stock rides the order transaction on
//! placement and the status transaction on restore, so a
//! stock change can never commit without the event that
//! caused it (or survive its rollback).

use chrono::{DateTime, Utc};
use sqlx::PgConnection;

use crate::error::AppError;

/// One ledger write. `kind` is one of the migration's
/// checked values: 'sale', 'adjust', 'waste', 'restore'.
#[allow(clippy::too_many_arguments)]
pub async fn insert_movement(
    conn: &mut PgConnection,
    item_id: i64,
    branch_id: i64,
    delta: i64,
    kind: &str,
    note: Option<&str>,
    order_id: Option<i64>,
    staff_id: Option<i64>,
) -> Result<(), AppError> {
    sqlx::query(
        "INSERT INTO stock_movements \
         (item_id, branch_id, delta, kind, note, order_id, staff_id) \
         VALUES ($1, $2, $3, $4, $5, $6, $7)",
    )
    .bind(item_id)
    .bind(branch_id)
    .bind(delta)
    .bind(kind)
    .bind(note)
    .bind(order_id)
    .bind(staff_id)
    .execute(&mut *conn)
    .await?;
    Ok(())
}

/// The placement decrement (workbook STOCK section 3):
/// one conditional update per line. Returns false when
/// the tracked stock cannot cover `quantity` — the
/// caller refuses the placement and its transaction
/// rolls every earlier decrement back with it. Under
/// concurrency the row's write lock serialises racers:
/// the loser re-evaluates the predicate against the
/// winner's committed value, so exactly one placement
/// takes the last unit and the count never goes
/// negative.
pub async fn try_decrement(
    conn: &mut PgConnection,
    item_id: i64,
    quantity: i32,
) -> Result<bool, AppError> {
    let rows = sqlx::query(
        "UPDATE menu_items SET stock_quantity = stock_quantity - $2 \
         WHERE id = $1 AND stock_quantity >= $2",
    )
    .bind(item_id)
    .bind(i64::from(quantity))
    .execute(&mut *conn)
    .await?
    .rows_affected();
    Ok(rows == 1)
}

/// Returns `quantity` units of one order line to the
/// shelf (workbook STOCK section 4): a no-op for an
/// item staff stopped tracking after placement (the
/// IS NOT NULL guard — a stopped count never
/// resurrects). Returns whether a count was restored.
pub async fn restore_line(
    conn: &mut PgConnection,
    item_id: i64,
    quantity: i32,
) -> Result<bool, AppError> {
    let rows = sqlx::query(
        "UPDATE menu_items SET stock_quantity = stock_quantity + $2 \
         WHERE id = $1 AND stock_quantity IS NOT NULL",
    )
    .bind(item_id)
    .bind(i64::from(quantity))
    .execute(&mut *conn)
    .await?;
    Ok(rows.rows_affected() == 1)
}

/// The (item, quantity) pairs of one order that carry
/// stock meaning: snapshot lines with a master item.
/// Custom register lines (item_id NULL) never appear.
pub async fn order_stock_lines(
    conn: &mut PgConnection,
    order_id: i64,
) -> Result<Vec<(i64, i32)>, AppError> {
    let rows = sqlx::query_as::<_, (i64, i32)>(
        "SELECT item_id, quantity FROM order_items \
         WHERE order_id = $1 AND item_id IS NOT NULL ORDER BY item_id",
    )
    .bind(order_id)
    .fetch_all(&mut *conn)
    .await?;
    Ok(rows)
}

/// Restores every line of one order inside the caller's
/// transaction, writing one 'restore' movement per
/// restored line (workbook STOCK section 4). The
/// caller decides WHETHER the order's transition
/// restores (the state table); this performs it.
/// Returns how many lines were restored.
pub async fn restore_order_in_tx(
    conn: &mut PgConnection,
    branch_id: i64,
    order_id: i64,
    staff_id: Option<i64>,
) -> Result<u64, AppError> {
    let lines = order_stock_lines(conn, order_id).await?;
    let mut restored = 0_u64;
    for (item_id, quantity) in lines {
        if restore_line(conn, item_id, quantity).await? {
            insert_movement(
                conn,
                item_id,
                branch_id,
                i64::from(quantity),
                "restore",
                None,
                Some(order_id),
                staff_id,
            )
            .await?;
            restored += 1;
        }
    }
    Ok(restored)
}

/// Reads one item's stock state on a bare connection,
/// FOR UPDATE: the adjustment flow's serialisation
/// point (placements take the same row lock through
/// their conditional updates, so an adjustment can
/// never interleave with a decrement). Returns
/// (branch_id, stock_quantity, updated_at) or None when
/// the item does not exist.
pub async fn lock_item_stock(
    conn: &mut PgConnection,
    item_id: i64,
) -> Result<Option<(i64, Option<i64>, DateTime<Utc>)>, AppError> {
    let row = sqlx::query_as::<_, (i64, Option<i64>, DateTime<Utc>)>(
        "SELECT branch_id, stock_quantity, updated_at FROM menu_items WHERE id = $1 FOR UPDATE",
    )
    .bind(item_id)
    .fetch_optional(&mut *conn)
    .await?;
    Ok(row)
}

/// Writes one item's stock level directly (the manual
/// adjustment's write; placements never use this — they
/// decrement conditionally). None stops tracking. Returns
/// the row's new stamp.
pub async fn write_stock_level(
    conn: &mut PgConnection,
    item_id: i64,
    level: Option<i64>,
) -> Result<DateTime<Utc>, AppError> {
    let stamp = sqlx::query_scalar::<_, DateTime<Utc>>(
        "UPDATE menu_items SET stock_quantity = $2 WHERE id = $1 RETURNING updated_at",
    )
    .bind(item_id)
    .bind(level)
    .fetch_one(&mut *conn)
    .await?;
    Ok(stamp)
}
