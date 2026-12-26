//! Branch persistence (platform programme W1).
//!
//! The branch is the scoping root of the whole system:
//! the working-branch resolution lives here so every
//! surface resolves it the same way — the staff
//! session's selection first, then the staff member's
//! home branch, then the shop's default branch (the
//! lowest-ID active branch). A branch ID from a request
//! is never trusted on its own: the switch endpoint
//! stores it only after this module confirms the branch
//! is active, and every scoped query carries the
//! resolved branch as a predicate.

use sqlx::PgPool;

use crate::error::AppError;
use crate::models::branch::Branch;

const COLUMNS: &str = "id, name, name_en, address, phone, is_active, display_order, \
    public_code, created_at, updated_at";

/// Every branch, active or not, in display order.
pub async fn list_branches(pool: &PgPool) -> Result<Vec<Branch>, AppError> {
    let branches = sqlx::query_as::<_, Branch>(&format!(
        "SELECT {COLUMNS} FROM branches ORDER BY display_order, id"
    ))
    .fetch_all(pool)
    .await?;
    Ok(branches)
}

/// The active branches, in display order: the switcher
/// and the account form's choices.
pub async fn list_active_branches(pool: &PgPool) -> Result<Vec<Branch>, AppError> {
    let branches = sqlx::query_as::<_, Branch>(&format!(
        "SELECT {COLUMNS} FROM branches WHERE is_active ORDER BY display_order, id"
    ))
    .fetch_all(pool)
    .await?;
    Ok(branches)
}

/// One branch by ID.
pub async fn find_branch(pool: &PgPool, id: i64) -> Result<Option<Branch>, AppError> {
    let branch =
        sqlx::query_as::<_, Branch>(&format!("SELECT {COLUMNS} FROM branches WHERE id = $1"))
            .bind(id)
            .fetch_optional(pool)
            .await?;
    Ok(branch)
}

/// Whether a branch exists and is active.
pub async fn is_active(pool: &PgPool, id: i64) -> Result<bool, AppError> {
    let active: bool =
        sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM branches WHERE id = $1 AND is_active)")
            .bind(id)
            .fetch_one(pool)
            .await?;
    Ok(active)
}

/// How many branches are active (the deactivation
/// guard: the last active branch cannot be closed).
pub async fn count_active(pool: &PgPool) -> Result<i64, AppError> {
    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM branches WHERE is_active")
        .fetch_one(pool)
        .await?;
    Ok(count)
}

/// The shop's default branch: the lowest-ID active
/// branch. The public (no-staff) surfaces — the takeout
/// page, the home page, the shop info pages — belong
/// to it. Falls back to 1 when somehow nothing is
/// active (the deactivation guard prevents that).
pub async fn default_branch_id(pool: &PgPool) -> Result<i64, AppError> {
    let id: Option<i64> =
        sqlx::query_scalar("SELECT id FROM branches WHERE is_active ORDER BY id LIMIT 1")
            .fetch_optional(pool)
            .await?;
    Ok(id.unwrap_or(1))
}

/// Resolves the working branch of one staff request:
/// the session's selected branch when it names an
/// active branch, else the staff member's home branch
/// when active, else the default branch.
pub async fn resolve_working_branch(
    pool: &PgPool,
    selected: Option<i64>,
    home_branch_id: i64,
) -> Result<i64, AppError> {
    let id: Option<i64> = sqlx::query_scalar(
        "SELECT id FROM branches WHERE is_active \
         ORDER BY CASE WHEN id = $1 THEN 0 WHEN id = $2 THEN 1 ELSE 2 END, id LIMIT 1",
    )
    .bind(selected.unwrap_or(-1))
    .bind(home_branch_id)
    .fetch_optional(pool)
    .await?;
    Ok(id.unwrap_or(home_branch_id))
}

/// The validated values of a branch create/edit form.
pub struct BranchValues<'a> {
    /// Japanese name.
    pub name: &'a str,
    /// English name.
    pub name_en: &'a str,
    /// Street address.
    pub address: &'a str,
    /// Phone number.
    pub phone: &'a str,
    /// Sort key.
    pub display_order: i32,
    /// Takeout code (DV-5); None on create means `b<id>`.
    pub public_code: Option<&'a str>,
}

/// Inserts one branch (active by default); returns its ID.
/// Seeds a new branch's shop profile (W1): a copy of
/// the default branch's profile under the new branch's
/// own name, so the branch has a working business-day
/// cutoff, receipt header and footer from its first
/// day. Falls back to a minimal row when the shop has
/// no profile yet.
pub async fn seed_profile(
    pool: &PgPool,
    branch_id: i64,
    shop_name: &str,
    staff_id: i64,
) -> Result<(), AppError> {
    let default_id = default_branch_id(pool).await?;
    let copied = sqlx::query(
        "INSERT INTO shop_profile (id, branch_id, shop_name, phone, address, \
         opening_hours, invoice_registration_number, invoice_issuer_name, \
         business_day_start, updated_by) \
         SELECT (SELECT COALESCE(MAX(id), 0) + 1 FROM shop_profile), $1, $2, \
         phone, address, opening_hours, invoice_registration_number, \
         invoice_issuer_name, business_day_start, $3 \
         FROM shop_profile WHERE branch_id = $4",
    )
    .bind(branch_id)
    .bind(shop_name)
    .bind(staff_id)
    .bind(default_id)
    .execute(pool)
    .await?
    .rows_affected();
    if copied == 0 {
        sqlx::query(
            "INSERT INTO shop_profile (id, branch_id, shop_name, updated_by) \
             SELECT (SELECT COALESCE(MAX(id), 0) + 1 FROM shop_profile), $1, $2, $3",
        )
        .bind(branch_id)
        .bind(shop_name)
        .bind(staff_id)
        .execute(pool)
        .await?;
    }
    Ok(())
}

pub async fn insert_branch(
    pool: &PgPool,
    values: &BranchValues<'_>,
    updated_by: i64,
) -> Result<i64, AppError> {
    // A blank code becomes b<id> (DV-5). The row is written
    // with a unique placeholder first, because the ID is only
    // known after the insert; if b<id> is already someone's
    // custom code, a short random suffix keeps it unique.
    let mut tx = pool.begin().await?;
    let id: i64 = sqlx::query_scalar(
        "INSERT INTO branches (name, name_en, address, phone, display_order, updated_by, \
         public_code) \
         VALUES ($1, $2, $3, $4, $5, $6, \
                 COALESCE($7, 'new-' || substr(md5(random()::text), 1, 12))) RETURNING id",
    )
    .bind(values.name)
    .bind(values.name_en)
    .bind(values.address)
    .bind(values.phone)
    .bind(values.display_order)
    .bind(updated_by)
    .bind(values.public_code)
    .fetch_one(&mut *tx)
    .await?;
    if values.public_code.is_none() {
        sqlx::query(
            "UPDATE branches SET public_code = CASE \
                 WHEN EXISTS (SELECT 1 FROM branches o WHERE o.public_code = 'b' || $1::text) \
                 THEN 'b' || $1::text || '-' || substr(md5(random()::text), 1, 4) \
                 ELSE 'b' || $1::text END \
             WHERE id = $1",
        )
        .bind(id)
        .execute(&mut *tx)
        .await?;
    }
    // FN-1: the branch is born with its printer settings
    // row (both stations unset, so it prints through the
    // configured defaults until someone saves the form).
    sqlx::query(
        "INSERT INTO printer_settings (id, branch_id, updated_by) \
         SELECT COALESCE(MAX(id), 0) + 1, $1, $2 FROM printer_settings \
         ON CONFLICT DO NOTHING",
    )
    .bind(id)
    .bind(updated_by)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(id)
}

/// Updates one branch's profile fields; returns the
/// rows changed.
pub async fn update_branch(
    pool: &PgPool,
    id: i64,
    values: &BranchValues<'_>,
    updated_by: i64,
) -> Result<u64, AppError> {
    let rows = sqlx::query(
        "UPDATE branches SET name = $2, name_en = $3, address = $4, phone = $5, \
         display_order = $6, updated_by = $7, public_code = COALESCE($8, public_code), \
         updated_at = now() WHERE id = $1",
    )
    .bind(id)
    .bind(values.name)
    .bind(values.name_en)
    .bind(values.address)
    .bind(values.phone)
    .bind(values.display_order)
    .bind(updated_by)
    .bind(values.public_code)
    .execute(pool)
    .await?
    .rows_affected();
    Ok(rows)
}

/// Activates or deactivates one branch; returns the
/// rows changed.
pub async fn set_branch_active(
    pool: &PgPool,
    id: i64,
    active: bool,
    updated_by: i64,
) -> Result<u64, AppError> {
    let rows = sqlx::query(
        "UPDATE branches SET is_active = $2, updated_by = $3, updated_at = now() WHERE id = $1",
    )
    .bind(id)
    .bind(active)
    .bind(updated_by)
    .execute(pool)
    .await?
    .rows_affected();
    Ok(rows)
}

/// Whether another branch already uses a takeout code (DV-5).
pub async fn public_code_taken(
    pool: &PgPool,
    code: &str,
    except_id: Option<i64>,
) -> Result<bool, AppError> {
    let taken: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM branches WHERE public_code = $1 AND id <> $2)",
    )
    .bind(code)
    .bind(except_id.unwrap_or(-1))
    .fetch_one(pool)
    .await?;
    Ok(taken)
}

/// The branch a takeout code names, active or not (DV-5).
pub async fn find_by_public_code(pool: &PgPool, code: &str) -> Result<Option<Branch>, AppError> {
    let branch = sqlx::query_as::<_, Branch>(&format!(
        "SELECT {COLUMNS} FROM branches WHERE public_code = $1"
    ))
    .bind(code)
    .fetch_optional(pool)
    .await?;
    Ok(branch)
}
