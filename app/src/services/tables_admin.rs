//! Staff dining-table administration: label validation and
//! the QR token lifecycle.
//!
//! A table's raw token exists exactly twice in its life: in
//! the stored hash's preimage at creation/regeneration, and on
//! the result handed back to the staff member so it can be
//! printed onto the QR stand. It is never stored or logged.

use serde::Deserialize;
use sha2::{Digest, Sha256};
use sqlx::PgPool;

use crate::error::AppError;
use crate::hmac_util::hex_encode;
use crate::repositories::{table_repository, table_session_repository};
use crate::session::generate_token;
use crate::validation::FieldError;

/// Longest table label, in characters.
const MAX_LABEL_CHARS: usize = 50;

/// The create-table form.
#[derive(Debug, Deserialize)]
pub struct TableForm {
    /// Human label printed on the QR stand (for example "T1").
    pub label: String,
    /// Seats, as typed (optional, Part B).
    #[serde(default)]
    pub seats: Option<String>,
}

/// The rename form.
#[derive(Debug, Deserialize)]
pub struct LabelForm {
    /// The one-time form ticket
    /// (docs/LOCKING_INVENTORY.md).
    #[serde(default)]
    pub form_ticket: String,
    /// New label for the table.
    pub label: String,
    /// Seats, as typed (optional, Part B). Blank clears
    /// them; an absent field keeps them.
    #[serde(default)]
    pub seats: Option<String>,
    /// The list page the row was on, so the redirect
    /// returns there (RP-17).
    pub page: Option<i64>,
}

/// What a successful creation hands back: the new table's ID
/// and the one-time ordering URL to print.
pub struct CreatedTable {
    /// The new table's ID.
    pub id: i64,
    /// The one-time ordering URL (path) carrying the raw token.
    pub order_url: String,
}

/// Hashes a raw table token for storage and lookup.
pub fn token_hash(raw_token: &str) -> String {
    hex_encode(&Sha256::digest(raw_token.as_bytes()))
}

/// The ordering URL a raw token unlocks.
fn order_url(raw_token: &str) -> String {
    format!("/t/{raw_token}")
}

/// Whether an error is a uniqueness violation (duplicate label
/// or token hash).
fn is_unique_violation(err: &AppError) -> bool {
    match err {
        AppError::Db(sqlx::Error::Database(db)) => {
            db.kind() == sqlx::error::ErrorKind::UniqueViolation
        }
        _ => false,
    }
}

/// Validates a label: required, within the cap.
fn validate_label(raw: &str) -> Result<String, AppError> {
    let label = raw.trim().to_string();
    if label.is_empty() {
        return Err(AppError::Validation(vec![FieldError::new(
            "label",
            crate::staff_text::current().msg_label_is_required,
        )]));
    }
    if label.chars().count() > MAX_LABEL_CHARS {
        return Err(AppError::Validation(vec![FieldError::new(
            "label",
            crate::staff_text::current().msg_label_must_be_50_characters,
        )]));
    }
    Ok(label)
}

/// Validates the optional seats: blank means not recorded;
/// otherwise a whole number from 1 to 99. The controller
/// words the "seats" error from the catalogue.
fn validate_seats(raw: Option<&str>) -> Result<Option<i32>, AppError> {
    match raw.map(str::trim) {
        None | Some("") => Ok(None),
        Some(value) => match crate::validation::whole_number(value)
            .and_then(|seats| i32::try_from(seats).ok())
        {
            Some(seats) if (1..=99).contains(&seats) => Ok(Some(seats)),
            _ => Err(AppError::Validation(vec![FieldError::new(
                "seats",
                crate::staff_text::current().msg_seats_must_be_a_whole,
            )])),
        },
    }
}

/// The validation error a duplicate label maps to.
fn duplicate_label_error() -> AppError {
    AppError::Validation(vec![FieldError::new(
        "label",
        crate::staff_text::current().msg_a_table_with_this_label,
    )])
}

/// Creates one table with a fresh token.
pub async fn create_table(
    pool: &PgPool,
    branch_id: i64,
    form: &TableForm,
    staff_id: i64,
) -> Result<CreatedTable, AppError> {
    let label = validate_label(&form.label)?;
    let seats = validate_seats(form.seats.as_deref())?;
    let raw_token = generate_token();
    let id = table_repository::insert_table(
        pool,
        branch_id,
        &label,
        seats,
        &token_hash(&raw_token),
        staff_id,
    )
    .await
    .map_err(|e| {
        if is_unique_violation(&e) {
            duplicate_label_error()
        } else {
            e
        }
    })?;
    Ok(CreatedTable {
        id,
        order_url: order_url(&raw_token),
    })
}

/// Renames one table.
pub async fn rename_table(
    pool: &PgPool,
    branch_id: i64,
    id: i64,
    form: &LabelForm,
    staff_id: i64,
    expected: Option<i64>,
) -> Result<(), AppError> {
    // A table of another branch reads as absent (W1).
    let current = table_repository::find_listed_table(pool, branch_id, id)
        .await?
        .ok_or(AppError::NotFound)?;
    let label = validate_label(&form.label)?;
    // A post without the seats field (an older form) keeps
    // the table's seats; a blank field clears them.
    let seats = match form.seats.as_deref() {
        None => current.seats,
        typed => validate_seats(typed)?,
    };
    let stamp = crate::services::form_ticket_service::expected_stamp(expected)?;
    let rows = table_repository::update_label(pool, branch_id, id, &label, seats, staff_id, stamp)
        .await
        .map_err(|e| {
            if is_unique_violation(&e) {
                duplicate_label_error()
            } else {
                e
            }
        })?;
    if rows == 0 && expected.is_some() {
        return Err(crate::services::form_ticket_service::stale_conflict());
    }
    Ok(())
}

/// Regenerates one table's token: every previously printed QR
/// for the table stops working. Phones already bound under
/// the old token are evicted at their next request (RP-06 —
/// their stored fingerprint no longer matches); the table's
/// open session, its orders and its bill are untouched, and
/// a scan of the new QR rejoins the same sitting. Returns
/// the one-time ordering URL for the new token.
/// Regenerates the token of every table of a branch, active
/// and inactive, in one transaction (UX-M7, UQ5-10): either
/// every hash changes or none does. Returns each table's
/// label and new ordering URL in natural label order, for
/// the one-time all-tables sheet; only the hashes are stored.
pub async fn regenerate_all(
    pool: &PgPool,
    branch_id: i64,
    staff_id: i64,
) -> Result<Vec<(String, String)>, AppError> {
    let mut tx = pool.begin().await?;
    let tables = table_repository::lock_branch_tables(&mut tx, branch_id).await?;
    let mut urls = Vec::with_capacity(tables.len());
    for (id, label) in tables {
        let raw_token = generate_token();
        table_repository::set_token_hash_on(
            &mut tx,
            branch_id,
            id,
            &token_hash(&raw_token),
            staff_id,
        )
        .await?;
        urls.push((label, order_url(&raw_token)));
    }
    tx.commit().await?;
    Ok(urls)
}

pub async fn regenerate_token(
    pool: &PgPool,
    branch_id: i64,
    id: i64,
    staff_id: i64,
) -> Result<String, AppError> {
    table_repository::find_listed_table(pool, branch_id, id)
        .await?
        .ok_or(AppError::NotFound)?;
    let raw_token = generate_token();
    table_repository::update_token_hash(pool, branch_id, id, &token_hash(&raw_token), staff_id)
        .await?;
    Ok(order_url(&raw_token))
}

/// What a request to delete a table came to.
pub enum DeleteOutcome {
    /// Deleted; the label it had.
    Deleted(String),
    /// Refused: the table is active.
    Active,
    /// Refused: its visit has orders or a payment in progress.
    VisitOpen,
}

/// Deletes one inactive table (WORKBOOK_TABLE_DELETE): it leaves
/// every list and its QR code stops for good, while the row stays
/// for the visits, orders and payments that refer to it. A visit
/// still to be settled refuses it; one nobody ordered on is
/// closed with the table.
pub async fn delete_table(
    pool: &PgPool,
    branch_id: i64,
    id: i64,
    staff_id: i64,
) -> Result<DeleteOutcome, AppError> {
    let mut tx = pool.begin().await?;
    let (label, is_active) = table_repository::lock_listed_table(&mut tx, branch_id, id)
        .await?
        .ok_or(AppError::NotFound)?;
    if is_active {
        return Ok(DeleteOutcome::Active);
    }
    if let Some(visit) = table_session_repository::find_live_by_table(&mut *tx, id).await? {
        // The visit's lock comes before its bill is read: an
        // order or a payment under way is then either counted
        // or finds the visit closed.
        let status = table_session_repository::lock_status_in_tx(&mut tx, visit.id).await?;
        if status.is_some_and(|status| status != "closed") {
            let bill = super::billing_service::compute_bill_on(&mut tx, visit.id).await?;
            if !bill.orders.is_empty()
                || table_session_repository::has_pending_payment(&mut tx, visit.id).await?
            {
                return Ok(DeleteOutcome::VisitOpen);
            }
            table_session_repository::set_status_in_tx(&mut tx, visit.id, "closed").await?;
        }
    }
    table_repository::mark_deleted(&mut tx, id, staff_id).await?;
    tx.commit().await?;
    Ok(DeleteOutcome::Deleted(label))
}
