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
pub async fn get_settings(pool: &PgPool, branch_id: i64) -> Result<PrinterSettings, AppError> {
    let row = sqlx::query_as::<_, PrinterSettings>(&format!(
        "SELECT {COLUMNS} FROM printer_settings WHERE branch_id = $1"
    ))
    .bind(branch_id)
    .fetch_optional(pool)
    .await?;
    Ok(row.unwrap_or_default())
}

/// The branch's settings row read on the caller's
/// connection (inside a transaction), None when the branch
/// has no row.
pub async fn get_settings_in(
    conn: &mut sqlx::PgConnection,
    branch_id: i64,
) -> Result<Option<PrinterSettings>, AppError> {
    let row = sqlx::query_as::<_, PrinterSettings>(&format!(
        "SELECT {COLUMNS} FROM printer_settings WHERE branch_id = $1"
    ))
    .bind(branch_id)
    .fetch_optional(&mut *conn)
    .await?;
    Ok(row)
}

/// Whether the branch has a settings row at all
/// (W1): the config file's printer values belong to
/// the default branch, so a non-default branch with
/// no row is UNCONFIGURED rather than config-backed.
pub async fn has_settings(pool: &PgPool, branch_id: i64) -> Result<bool, AppError> {
    let exists: bool =
        sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM printer_settings WHERE branch_id = $1)")
            .bind(branch_id)
            .fetch_one(pool)
            .await?;
    Ok(exists)
}

/// The row's current stamp, for minting the setup
/// form's ticket.
pub async fn find_updated_at(
    pool: &PgPool,
    branch_id: i64,
) -> Result<Option<DateTime<Utc>>, AppError> {
    let stamp: Option<DateTime<Utc>> =
        sqlx::query_scalar("SELECT updated_at FROM printer_settings WHERE branch_id = $1")
            .bind(branch_id)
            .fetch_optional(pool)
            .await?;
    Ok(stamp)
}

/// One branch's stored row, for the CloudPRNT
/// receiver's cross-branch station resolution (W1): a
/// poll arrives with only a MAC, so the receiver loads
/// every branch's row and matches the MAC against each.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct BranchSettingsRow {
    /// The branch the row belongs to.
    pub branch_id: i64,
    /// The branch's stored settings.
    #[sqlx(flatten)]
    pub settings: PrinterSettings,
}

/// Every branch's stored settings rows.
pub async fn list_settings(pool: &PgPool) -> Result<Vec<BranchSettingsRow>, AppError> {
    let rows = sqlx::query_as::<_, BranchSettingsRow>(&format!(
        "SELECT branch_id, {COLUMNS} FROM printer_settings ORDER BY branch_id"
    ))
    .fetch_all(pool)
    .await?;
    Ok(rows)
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
    branch_id: i64,
    values: &PrinterSettings,
    updated_by: i64,
    expected: Option<DateTime<Utc>>,
) -> Result<u64, AppError> {
    let rows = sqlx::query(
        "INSERT INTO printer_settings (id, branch_id, kitchen_channel, kitchen_host, \
         kitchen_port, kitchen_mac, kitchen_format, counter_channel, \
         counter_host, counter_port, counter_mac, counter_format, \
         cloudprnt_username, cloudprnt_credential, \
         kitchen_cloudprnt_username, kitchen_cloudprnt_credential, \
         counter_cloudprnt_username, counter_cloudprnt_credential, updated_by) \
         SELECT (SELECT COALESCE(MAX(id), 0) + 1 FROM printer_settings), $19, \
         $1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16, $17 \
         ON CONFLICT (branch_id) DO UPDATE SET \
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
    .bind(branch_id)
    .execute(pool)
    .await?
    .rows_affected();
    Ok(rows)
}
