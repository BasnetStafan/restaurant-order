//! Staff account persistence.

use sqlx::PgPool;

use crate::error::AppError;
use crate::models::staff::{Staff, StaffIdentity};

/// Counts staff accounts; the bootstrap creates the first one
/// only while this is zero.
pub async fn count_staff(pool: &PgPool) -> Result<i64, AppError> {
    let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM staff")
        .fetch_one(pool)
        .await?;
    Ok(count)
}

/// Inserts one staff account; returns its new ID.
pub async fn insert_staff(
    pool: &PgPool,
    email: &str,
    password_hash: &str,
    display_name: &str,
) -> Result<i64, AppError> {
    let id: i64 = sqlx::query_scalar(
        "INSERT INTO staff (email, password_hash, display_name) VALUES ($1, $2, $3) RETURNING id",
    )
    .bind(email)
    .bind(password_hash)
    .bind(display_name)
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

/// Stamps the last-login time after a successful sign-in.
pub async fn touch_last_login(pool: &PgPool, id: i64) -> Result<(), AppError> {
    sqlx::query("UPDATE staff SET last_login_at = now() WHERE id = $1")
        .bind(id)
        .execute(pool)
        .await?;
    Ok(())
}
