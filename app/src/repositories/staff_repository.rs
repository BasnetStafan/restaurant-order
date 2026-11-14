//! Staff account persistence.

use sqlx::PgPool;

use crate::error::AppError;
use crate::models::staff::{Staff, StaffIdentity, StaffSummary};

/// Counts staff accounts; the bootstrap creates the first one
/// only while this is zero.
pub async fn count_staff(pool: &PgPool) -> Result<i64, AppError> {
    let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM staff")
        .fetch_one(pool)
        .await?;
    Ok(count)
}

/// Inserts one staff account; returns its new ID. The
/// bootstrap passes no author (None); registrations from
/// the admin pass the acting staff member.
pub async fn insert_staff(
    pool: &PgPool,
    email: &str,
    password_hash: &str,
    display_name: &str,
    updated_by: Option<i64>,
) -> Result<i64, AppError> {
    let id: i64 = sqlx::query_scalar(
        "INSERT INTO staff (email, password_hash, display_name, updated_by) \
         VALUES ($1, $2, $3, $4) RETURNING id",
    )
    .bind(email)
    .bind(password_hash)
    .bind(display_name)
    .bind(updated_by)
    .fetch_one(pool)
    .await?;
    Ok(id)
}

/// Loads the full staff row for an email, hash included: the
/// login path only.
pub async fn find_staff_by_email(pool: &PgPool, email: &str) -> Result<Option<Staff>, AppError> {
    let staff = sqlx::query_as::<_, Staff>(
        "SELECT id, email, password_hash, display_name, is_active, last_login_at, \
         created_at, updated_at FROM staff WHERE email = $1",
    )
    .bind(email)
    .fetch_optional(pool)
    .await?;
    Ok(staff)
}

/// Loads the full staff row for an ID, hash included: the
/// credential-fingerprint path only.
pub async fn find_staff_auth_by_id(pool: &PgPool, id: i64) -> Result<Option<Staff>, AppError> {
    let staff = sqlx::query_as::<_, Staff>(
        "SELECT id, email, password_hash, display_name, is_active, last_login_at, \
         created_at, updated_at FROM staff WHERE id = $1",
    )
    .bind(id)
    .fetch_optional(pool)
    .await?;
    Ok(staff)
}

/// Loads a staff identity (no credential material) for an ID.
pub async fn find_identity_by_id(
    pool: &PgPool,
    id: i64,
) -> Result<Option<StaffIdentity>, AppError> {
    let identity = sqlx::query_as::<_, StaffIdentity>(
        "SELECT id, email, display_name, is_active FROM staff WHERE id = $1",
    )
    .bind(id)
    .fetch_optional(pool)
    .await?;
    Ok(identity)
}

/// Every staff account for the admin list, oldest first.
pub async fn list_staff(pool: &PgPool) -> Result<Vec<StaffSummary>, AppError> {
    let rows = sqlx::query_as::<_, StaffSummary>(
        "SELECT id, email, display_name, is_active, last_login_at, created_at, updated_at \
         FROM staff ORDER BY id",
    )
    .fetch_all(pool)
    .await?;
    Ok(rows)
}

/// Whether another account already uses an email
/// (registration uniqueness, checked on the normalised
/// address so the refusal is a field error, not a 500).
pub async fn email_taken(
    pool: &PgPool,
    email: &str,
    except_id: Option<i64>,
) -> Result<bool, AppError> {
    let count: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM staff WHERE email = $1 AND ($2::bigint IS NULL OR id <> $2)",
    )
    .bind(email)
    .bind(except_id)
    .fetch_one(pool)
    .await?;
    Ok(count > 0)
}

/// How many accounts are currently active (the
/// last-active-staff guard reads this).
pub async fn count_active_staff(pool: &PgPool) -> Result<i64, AppError> {
    let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM staff WHERE is_active")
        .fetch_one(pool)
        .await?;
    Ok(count)
}

/// Updates an account's name and email.
pub async fn update_profile(
    pool: &PgPool,
    id: i64,
    email: &str,
    display_name: &str,
    updated_by: i64,
) -> Result<(), AppError> {
    sqlx::query("UPDATE staff SET email = $1, display_name = $2, updated_by = $3 WHERE id = $4")
        .bind(email)
        .bind(display_name)
        .bind(updated_by)
        .bind(id)
        .execute(pool)
        .await?;
    Ok(())
}

/// Replaces an account's password hash (a reset). The
/// session layer's credential fingerprint changes with
/// the hash, so the account's other sessions end.
pub async fn update_password_hash(
    pool: &PgPool,
    id: i64,
    password_hash: &str,
    updated_by: i64,
) -> Result<(), AppError> {
    sqlx::query("UPDATE staff SET password_hash = $1, updated_by = $2 WHERE id = $3")
        .bind(password_hash)
        .bind(updated_by)
        .bind(id)
        .execute(pool)
        .await?;
    Ok(())
}

/// Activates or deactivates an account. Deactivation is
/// effective on the very next request (the session layer
/// re-reads the flag), with no session surgery.
pub async fn set_active(
    pool: &PgPool,
    id: i64,
    is_active: bool,
    updated_by: i64,
) -> Result<(), AppError> {
    sqlx::query("UPDATE staff SET is_active = $1, updated_by = $2 WHERE id = $3")
        .bind(is_active)
        .bind(updated_by)
        .bind(id)
        .execute(pool)
        .await?;
    Ok(())
}

/// Stamps the last-login time after a successful sign-in.
pub async fn touch_last_login(pool: &PgPool, id: i64) -> Result<(), AppError> {
    sqlx::query("UPDATE staff SET last_login_at = now() WHERE id = $1")
        .bind(id)
        .execute(pool)
        .await?;
    Ok(())
}
