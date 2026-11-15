//! Staff-visible payment alerts (M7): a capture that
//! cannot be applied (amount mismatch, or a sighting
//! against a failed payment / cancelled order) raises an
//! alert row in the same transaction that refuses it, so
//! the webhook only ever acks once the alert exists. Staff
//! work the open list from the orders board: check the
//! payment in the KOMOJU dashboard, refund there if the
//! provider took the money, then resolve the alert here.

use sqlx::{PgConnection, PgPool};

use crate::error::AppError;
use crate::models::ordering::PaymentAlert;

const COLUMNS: &str =
    "id, payment_id, reason, detail, status, created_at, resolved_at, resolved_by";

/// Raises an alert for a payment unless an open alert with
/// the same reason already exists (redeliveries of the same
/// sighting must not pile up duplicates).
pub async fn insert_alert_in_tx(
    tx: &mut PgConnection,
    payment_id: i64,
    reason: &str,
    detail: &str,
) -> Result<(), AppError> {
    sqlx::query(
        "INSERT INTO payment_alerts (payment_id, reason, detail)
         SELECT $1, $2, $3
          WHERE NOT EXISTS (
              SELECT 1 FROM payment_alerts
               WHERE payment_id = $1 AND reason = $2 AND status = 'open')",
    )
    .bind(payment_id)
    .bind(reason)
    .bind(detail)
    .execute(&mut *tx)
    .await?;
    Ok(())
}

/// The open alerts, oldest first (the order staff work
/// them in).
pub async fn list_open(pool: &PgPool, limit: i64) -> Result<Vec<PaymentAlert>, AppError> {
    let alerts = sqlx::query_as::<_, PaymentAlert>(&format!(
        "SELECT {COLUMNS} FROM payment_alerts
          WHERE status = 'open' ORDER BY id ASC LIMIT $1"
    ))
    .bind(limit)
    .fetch_all(pool)
    .await?;
    Ok(alerts)
}

/// Marks one alert resolved by a staff member.
pub async fn resolve(pool: &PgPool, id: i64, staff_id: i64) -> Result<(), AppError> {
    sqlx::query(
        "UPDATE payment_alerts
            SET status = 'resolved', resolved_at = now(), resolved_by = $2
          WHERE id = $1 AND status = 'open'",
    )
    .bind(id)
    .bind(staff_id)
    .execute(pool)
    .await?;
    Ok(())
}
