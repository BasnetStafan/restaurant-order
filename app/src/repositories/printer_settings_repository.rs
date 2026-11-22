//! Printer-settings persistence: the single row the
//! admin printer setup page owns. The only layer that
//! writes printer_settings SQL.

use chrono::{DateTime, Utc};
use sqlx::PgPool;

use crate::error::AppError;
use crate::models::printer_settings::PrinterSettings;

const COLUMNS: &str = "kitchen_channel, kitchen_host, kitchen_port, kitchen_mac, \
    kitchen_format, counter_channel, counter_host, counter_port, counter_mac, \
    counter_format, cloudprnt_username, cloudprnt_credential, \
    kitchen_cloudprnt_username, kitchen_cloudprnt_credential, \
    counter_cloudprnt_username, counter_cloudprnt_credential";

/// The stored page values (an absent row reads as all
/// unset, like the shop profile's empty default).
pub async fn get_settings(pool: &PgPool) -> Result<PrinterSettings, AppError> {
    let row = sqlx::query_as::<_, PrinterSettings>(&format!(
        "SELECT {COLUMNS} FROM printer_settings WHERE id = 1"
    ))
    .fetch_optional(pool)
    .await?;
    Ok(row.unwrap_or_default())
}

/// The row's current stamp, for minting the setup
/// form's ticket.
pub async fn find_updated_at(pool: &PgPool) -> Result<Option<DateTime<Utc>>, AppError> {
    let stamp: Option<DateTime<Utc>> =
        sqlx::query_scalar("SELECT updated_at FROM printer_settings WHERE id = 1")
            .fetch_optional(pool)
            .await?;
    Ok(stamp)
}

/// Saves the page's values over the single row. The
/// caller has already validated them; the credential
/// arrives as Some only when it is being replaced —
/// None keeps the stored one (the form's write-only
/// field submits blank to keep). The row's updated_at
/// is stamped by the set_updated_at() trigger
/// (migration 20, CR-04), the house rule — this
/// statement never writes it by hand.
pub async fn save_settings(
    pool: &PgPool,
    values: &PrinterSettings,
    updated_by: i64,
    expected: Option<DateTime<Utc>>,
) -> Result<u64, AppError> {
    let rows = sqlx::query(
        "INSERT INTO printer_settings (id, kitchen_channel, kitchen_host, \
         kitchen_port, kitchen_mac, kitchen_format, counter_channel, \
         counter_host, counter_port, counter_mac, counter_format, \
         cloudprnt_username, cloudprnt_credential, \
         kitchen_cloudprnt_username, kitchen_cloudprnt_credential, \
         counter_cloudprnt_username, counter_cloudprnt_credential, updated_by) \
         VALUES (1, $1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16, $17) \
         ON CONFLICT (id) DO UPDATE SET \
         kitchen_channel = EXCLUDED.kitchen_channel, \
         kitchen_host = EXCLUDED.kitchen_host, \
         kitchen_port = EXCLUDED.kitchen_port, \
         kitchen_mac = EXCLUDED.kitchen_mac, \
         kitchen_format = EXCLUDED.kitchen_format, \
         counter_channel = EXCLUDED.counter_channel, \
         counter_host = EXCLUDED.counter_host, \
         counter_port = EXCLUDED.counter_port, \
         counter_mac = EXCLUDED.counter_mac, \
         counter_format = EXCLUDED.counter_format, \
         cloudprnt_username = EXCLUDED.cloudprnt_username, \
         cloudprnt_credential = COALESCE(EXCLUDED.cloudprnt_credential, printer_settings.cloudprnt_credential), \
         kitchen_cloudprnt_username = EXCLUDED.kitchen_cloudprnt_username, \
         kitchen_cloudprnt_credential = CASE WHEN EXCLUDED.kitchen_cloudprnt_username IS NULL \
             THEN NULL ELSE COALESCE(EXCLUDED.kitchen_cloudprnt_credential, printer_settings.kitchen_cloudprnt_credential) END, \
         counter_cloudprnt_username = EXCLUDED.counter_cloudprnt_username, \
         counter_cloudprnt_credential = CASE WHEN EXCLUDED.counter_cloudprnt_username IS NULL \
             THEN NULL ELSE COALESCE(EXCLUDED.counter_cloudprnt_credential, printer_settings.counter_cloudprnt_credential) END, \
         updated_by = EXCLUDED.updated_by \
         WHERE ($18::timestamptz IS NULL OR printer_settings.updated_at = $18)",
    )
    .bind(&values.kitchen_channel)
    .bind(&values.kitchen_host)
    .bind(values.kitchen_port)
    .bind(&values.kitchen_mac)
    .bind(&values.kitchen_format)
    .bind(&values.counter_channel)
    .bind(&values.counter_host)
    .bind(values.counter_port)
    .bind(&values.counter_mac)
    .bind(&values.counter_format)
    .bind(&values.cloudprnt_username)
    .bind(&values.cloudprnt_credential)
    .bind(&values.kitchen_cloudprnt_username)
    .bind(&values.kitchen_cloudprnt_credential)
    .bind(&values.counter_cloudprnt_username)
    .bind(&values.counter_cloudprnt_credential)
    .bind(updated_by)
    .bind(expected)
    .execute(pool)
    .await?
    .rows_affected();
    Ok(rows)
}
