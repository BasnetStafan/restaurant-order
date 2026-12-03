//! Menu CSV import batches (W5, workbook section 4): the
//! validated upload payload + report, stored between the
//! preview and the confirm (the EC csv_import_batches
//! pattern). A batch applies at most once and only under
//! the branch it was uploaded in.

use chrono::{DateTime, Utc};
use sqlx::{FromRow, PgConnection, PgPool};

use crate::error::AppError;

/// One stored import batch.
#[derive(Debug, Clone, FromRow)]
pub struct MenuImportBatch {
    /// Surrogate batch ID.
    pub id: i64,
    /// The branch the upload belongs to.
    pub branch_id: i64,
    /// The staff member who uploaded it.
    pub staff_id: i64,
    /// "items" or "categories".
    pub kind: String,
    /// The decoded CSV text, as uploaded.
    pub payload: String,
    /// The validation report JSON (the import service's
    /// report shape).
    pub report: String,
    /// Upload time.
    pub created_at: DateTime<Utc>,
    /// Apply time; None until the batch is applied.
    pub applied_at: Option<DateTime<Utc>>,
}

/// Stores one validated batch; returns its ID.
pub async fn insert_batch(
    pool: &PgPool,
    branch_id: i64,
    staff_id: i64,
    kind: &str,
    payload: &str,
    report: &str,
) -> Result<i64, AppError> {
    let id: i64 = sqlx::query_scalar(
        "INSERT INTO menu_import_batches (branch_id, staff_id, kind, payload, report) \
         VALUES ($1, $2, $3, $4, $5) RETURNING id",
    )
    .bind(branch_id)
    .bind(staff_id)
    .bind(kind)
    .bind(payload)
    .bind(report)
    .fetch_one(pool)
    .await?;
    Ok(id)
}

/// One batch by ID.
pub async fn find_batch(pool: &PgPool, id: i64) -> Result<Option<MenuImportBatch>, AppError> {
    let batch = sqlx::query_as::<_, MenuImportBatch>(
        "SELECT id, branch_id, staff_id, kind, payload, report, created_at, applied_at \
         FROM menu_import_batches WHERE id = $1",
    )
    .bind(id)
    .fetch_optional(pool)
    .await?;
    Ok(batch)
}

/// Stamps a batch applied inside the caller's transaction;
/// the WHERE refuses a second apply (rows affected 0).
pub async fn mark_applied(conn: &mut PgConnection, id: i64) -> Result<u64, AppError> {
    let rows = sqlx::query(
        "UPDATE menu_import_batches SET applied_at = now() WHERE id = $1 AND applied_at IS NULL",
    )
    .bind(id)
    .execute(&mut *conn)
    .await?
    .rows_affected();
    Ok(rows)
}
