//! Dining table persistence. The token hash is written
//! here and read back only as a fingerprint: lookups hash
//! the presented token and compare inside SQL (Session 2),
//! and the single read-back — the customer binding check
//! (RP-06) — compares hashes, never raw tokens.

use chrono::{DateTime, Utc};
use sqlx::PgPool;

use crate::error::AppError;
use crate::models::table::DiningTable;

/// Every dining table, by label.
pub async fn list_tables(pool: &PgPool, branch_id: i64) -> Result<Vec<DiningTable>, AppError> {
    let tables = sqlx::query_as::<_, DiningTable>(
        "SELECT id, branch_id, label, is_active, floor_order, seats, created_at, updated_at \
         FROM dining_tables WHERE branch_id = $1 AND deleted_at IS NULL \
         ORDER BY floor_order, label COLLATE natural_sort, id",
    )
    .bind(branch_id)
    .fetch_all(pool)
    .await?;
    Ok(tables)
}

/// One page of dining tables, by label (the staff
/// list's window, RP-17): the full list outgrew the
/// CSRF middleware's HTML rewrite cap, so the page
/// renders a bounded slice; the total comes from
/// `count_tables`.
pub async fn list_tables_paged(
    pool: &PgPool,
    branch_id: i64,
    limit: i64,
    offset: i64,
) -> Result<Vec<DiningTable>, AppError> {
    let tables = sqlx::query_as::<_, DiningTable>(
        "SELECT id, branch_id, label, is_active, floor_order, seats, created_at, updated_at \
         FROM dining_tables WHERE branch_id = $3 AND deleted_at IS NULL \
         ORDER BY label COLLATE natural_sort, id LIMIT $1 OFFSET $2",
    )
    .bind(limit)
    .bind(offset)
    .bind(branch_id)
    .fetch_all(pool)
    .await?;
    Ok(tables)
}

/// Counts dining tables, for the dashboard.
pub async fn count_tables(pool: &PgPool, branch_id: i64) -> Result<i64, AppError> {
    let count: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM dining_tables WHERE branch_id = $1 AND deleted_at IS NULL",
    )
    .bind(branch_id)
    .fetch_one(pool)
    .await?;
    Ok(count)
}

/// One dining table by ID, deleted ones included: a past
/// visit still names its table. The table screen's own actions
/// use [`find_listed_table`].
pub async fn find_table(pool: &PgPool, id: i64) -> Result<Option<DiningTable>, AppError> {
    let table = sqlx::query_as::<_, DiningTable>(
        "SELECT id, branch_id, label, is_active, floor_order, seats, created_at, updated_at \
         FROM dining_tables WHERE id = $1",
    )
    .bind(id)
    .fetch_optional(pool)
    .await?;
    Ok(table)
}

/// One table of a branch as the table screen knows it: a table
/// of another branch (W1) or a deleted one reads as absent.
pub async fn find_listed_table(
    pool: &PgPool,
    branch_id: i64,
    id: i64,
) -> Result<Option<DiningTable>, AppError> {
    let table = sqlx::query_as::<_, DiningTable>(
        "SELECT id, branch_id, label, is_active, floor_order, seats, created_at, updated_at \
         FROM dining_tables WHERE id = $1 AND branch_id = $2 AND deleted_at IS NULL",
    )
    .bind(id)
    .bind(branch_id)
    .fetch_optional(pool)
    .await?;
    Ok(table)
}

/// Locks one table that may be about to be deleted, so no visit
/// opens and nobody activates it meanwhile. Returns its label
/// and whether it is active; None as in [`find_listed_table`].
pub async fn lock_listed_table(
    conn: &mut sqlx::PgConnection,
    branch_id: i64,
    id: i64,
) -> Result<Option<(String, bool)>, AppError> {
    let table = sqlx::query_as::<_, (String, bool)>(
        "SELECT label, is_active FROM dining_tables \
         WHERE id = $1 AND branch_id = $2 AND deleted_at IS NULL FOR UPDATE",
    )
    .bind(id)
    .bind(branch_id)
    .fetch_optional(conn)
    .await?;
    Ok(table)
}

/// Marks one table deleted. The row stays: past visits, orders
/// and payments refer to it.
pub async fn mark_deleted(
    conn: &mut sqlx::PgConnection,
    id: i64,
    updated_by: i64,
) -> Result<(), AppError> {
    sqlx::query("UPDATE dining_tables SET deleted_at = now(), updated_by = $2 WHERE id = $1")
        .bind(id)
        .bind(updated_by)
        .execute(conn)
        .await?;
    Ok(())
}

/// Inserts one table with its token hash; returns its new ID.
pub async fn insert_table(
    pool: &PgPool,
    branch_id: i64,
    label: &str,
    seats: Option<i32>,
    token_hash: &str,
    updated_by: i64,
) -> Result<i64, AppError> {
    let id: i64 = sqlx::query_scalar(
        "INSERT INTO dining_tables (branch_id, label, token_hash, updated_by, seats) \
         VALUES ($4, $1, $2, $3, $5) RETURNING id",
    )
    .bind(label)
    .bind(token_hash)
    .bind(updated_by)
    .bind(branch_id)
    .bind(seats)
    .fetch_one(pool)
    .await?;
    Ok(id)
}

/// Renames one table and sets its seats.
pub async fn update_label(
    pool: &PgPool,
    branch_id: i64,
    id: i64,
    label: &str,
    seats: Option<i32>,
    updated_by: i64,
    expected: Option<DateTime<Utc>>,
) -> Result<u64, AppError> {
    // The form-ticket guard (docs/LOCKING_INVENTORY.md):
    // with `expected`, the stamp rides the WHERE. The
    // branch predicate keeps a cross-branch write a
    // no-row refusal.
    let rows = sqlx::query(
        "UPDATE dining_tables SET label = $2, updated_by = $3, seats = $6 \
         WHERE id = $1 AND branch_id = $5 AND deleted_at IS NULL \
         AND ($4::timestamptz IS NULL OR updated_at = $4)",
    )
    .bind(id)
    .bind(label)
    .bind(updated_by)
    .bind(expected)
    .bind(branch_id)
    .bind(seats)
    .execute(pool)
    .await?
    .rows_affected();
    Ok(rows)
}

/// Replaces one table's token hash (QR regeneration: every
/// previously printed code for the table dies here).
pub async fn update_token_hash(
    pool: &PgPool,
    branch_id: i64,
    id: i64,
    token_hash: &str,
    updated_by: i64,
) -> Result<(), AppError> {
    sqlx::query(
        "UPDATE dining_tables SET token_hash = $2, updated_by = $3 \
         WHERE id = $1 AND branch_id = $4 AND deleted_at IS NULL",
    )
    .bind(id)
    .bind(token_hash)
    .bind(updated_by)
    .bind(branch_id)
    .execute(pool)
    .await?;
    Ok(())
}

/// Activates or deactivates one table.
pub async fn set_table_active(
    pool: &PgPool,
    branch_id: i64,
    id: i64,
    is_active: bool,
    updated_by: i64,
) -> Result<(), AppError> {
    sqlx::query(
        "UPDATE dining_tables SET is_active = $2, updated_by = $3 \
         WHERE id = $1 AND branch_id = $4 AND deleted_at IS NULL",
    )
    .bind(id)
    .bind(is_active)
    .bind(updated_by)
    .bind(branch_id)
    .execute(pool)
    .await?;
    Ok(())
}

/// Finds a table by the SHA-256 hash of its QR token: the
/// dine-in entry point. The raw token is never stored, so the
/// presented token is hashed and compared in SQL.
pub async fn find_by_token_hash(
    pool: &PgPool,
    token_hash: &str,
) -> Result<Option<DiningTable>, AppError> {
    let table = sqlx::query_as::<_, DiningTable>(
        "SELECT id, branch_id, label, is_active, floor_order, seats, created_at, updated_at \
         FROM dining_tables WHERE token_hash = $1 AND deleted_at IS NULL",
    )
    .bind(token_hash)
    .fetch_optional(pool)
    .await?;
    Ok(table)
}

/// The table's current token hash, for the customer
/// binding check (RP-06): a phone's binding carries the
/// fingerprint of the token it scanned, and the binding
/// dies when the stored hash no longer matches it (the
/// token was regenerated).
pub async fn token_hash_of(pool: &PgPool, id: i64) -> Result<Option<String>, AppError> {
    let hash: Option<String> =
        sqlx::query_scalar("SELECT token_hash FROM dining_tables WHERE id = $1")
            .bind(id)
            .fetch_optional(pool)
            .await?;
    Ok(hash)
}

/// Finds one table by ID.
pub async fn find_by_id(pool: &PgPool, id: i64) -> Result<Option<DiningTable>, AppError> {
    let table = sqlx::query_as::<_, DiningTable>("SELECT * FROM dining_tables WHERE id = $1")
        .bind(id)
        .fetch_optional(pool)
        .await?;
    Ok(table)
}

/// Labels for many tables in one query (the billing list
/// shows one label per session row; Batch 5 removed its
/// per-session lookup).
pub async fn labels_by_ids(
    pool: &PgPool,
    table_ids: &[i64],
) -> Result<std::collections::HashMap<i64, String>, AppError> {
    if table_ids.is_empty() {
        return Ok(std::collections::HashMap::new());
    }
    let rows: Vec<(i64, String)> =
        sqlx::query_as("SELECT id, label FROM dining_tables WHERE id = ANY($1)")
            .bind(table_ids)
            .fetch_all(pool)
            .await?;
    Ok(rows.into_iter().collect())
}

/// Rewrites the floor order of the branch's tables:
/// the IDs in display order take positions 1..=n in
/// one transaction, so the billing floor shows the
/// same arrangement on every device. The branch
/// predicate keeps a foreign ID a no-row write (the
/// caller refuses foreign IDs before calling).
pub async fn update_floor_order(
    pool: &PgPool,
    branch_id: i64,
    ordered_ids: &[i64],
    updated_by: i64,
) -> Result<(), AppError> {
    let mut tx = pool.begin().await?;
    for (index, id) in ordered_ids.iter().enumerate() {
        sqlx::query(
            "UPDATE dining_tables SET floor_order = $2, updated_by = $3 \
             WHERE id = $1 AND branch_id = $4 AND deleted_at IS NULL",
        )
        .bind(id)
        .bind((index + 1) as i32)
        .bind(updated_by)
        .bind(branch_id)
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;
    Ok(())
}

/// Every table of a branch, active and inactive (never a
/// deleted one), in natural
/// label order, locked for the regenerate-all run (UX-M7).
pub async fn lock_branch_tables(
    conn: &mut sqlx::PgConnection,
    branch_id: i64,
) -> Result<Vec<(i64, String)>, AppError> {
    let rows = sqlx::query_as::<_, (i64, String)>(
        "SELECT id, label FROM dining_tables WHERE branch_id = $1 AND deleted_at IS NULL \
         ORDER BY label COLLATE natural_sort, id FOR UPDATE",
    )
    .bind(branch_id)
    .fetch_all(conn)
    .await?;
    Ok(rows)
}

/// Replaces one table's token hash on the caller's
/// connection (the regenerate-all transaction, UX-M7).
pub async fn set_token_hash_on(
    conn: &mut sqlx::PgConnection,
    branch_id: i64,
    id: i64,
    token_hash: &str,
    updated_by: i64,
) -> Result<(), AppError> {
    sqlx::query(
        "UPDATE dining_tables SET token_hash = $2, updated_by = $3 \
         WHERE id = $1 AND branch_id = $4 AND deleted_at IS NULL",
    )
    .bind(id)
    .bind(token_hash)
    .bind(updated_by)
    .bind(branch_id)
    .execute(conn)
    .await?;
    Ok(())
}

/// How many tables of a branch have a live session (UX-M7
/// warning, UQ5-10).
pub async fn count_tables_with_open_session(
    pool: &PgPool,
    branch_id: i64,
) -> Result<i64, AppError> {
    let count = sqlx::query_scalar::<_, i64>(
        "SELECT count(DISTINCT s.table_id) FROM table_sessions s \
         JOIN dining_tables t ON t.id = s.table_id \
         WHERE t.branch_id = $1 AND s.status IN ('open', 'bill_requested')",
    )
    .bind(branch_id)
    .fetch_one(pool)
    .await?;
    Ok(count)
}
