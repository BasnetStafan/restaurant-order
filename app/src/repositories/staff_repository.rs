//! Staff account persistence.

use chrono::{DateTime, Utc};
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
#[allow(clippy::too_many_arguments)]
pub async fn insert_staff<'e, E: sqlx::PgExecutor<'e>>(
    executor: E,
    email: &str,
    password_hash: &str,
    display_name: &str,
    updated_by: Option<i64>,
    permissions: &[String],
    home_branch_id: i64,
    role: Option<&str>,
) -> Result<i64, AppError> {
    let id: i64 = sqlx::query_scalar(
        "INSERT INTO staff (email, password_hash, display_name, updated_by, permissions, \
         home_branch_id, role) VALUES ($1, $2, $3, $4, $5, $6, $7) RETURNING id",
    )
    .bind(email)
    .bind(password_hash)
    .bind(display_name)
    .bind(updated_by)
    .bind(permissions)
    .bind(home_branch_id)
    .bind(role)
    .fetch_one(executor)
    .await?;
    Ok(id)
}

/// Loads the full staff row for an email, hash included: the
/// login path only.
pub async fn find_staff_by_email(pool: &PgPool, email: &str) -> Result<Option<Staff>, AppError> {
    let staff = sqlx::query_as::<_, Staff>(
        "SELECT id, email, password_hash, display_name, is_active, home_branch_id, role, lang, \
         last_login_at, created_at, updated_at FROM staff WHERE email = $1",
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
        "SELECT id, email, password_hash, display_name, is_active, home_branch_id, role, lang, \
         last_login_at, created_at, updated_at FROM staff WHERE id = $1",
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
        "SELECT id, email, display_name, is_active, permissions, home_branch_id, role, lang FROM staff WHERE id = $1",
    )
    .bind(id)
    .fetch_optional(pool)
    .await?;
    Ok(identity)
}

/// Every staff account for the admin list, oldest first.
pub async fn list_staff(pool: &PgPool) -> Result<Vec<StaffSummary>, AppError> {
    let rows = sqlx::query_as::<_, StaffSummary>(
        "SELECT id, email, display_name, is_active, permissions, home_branch_id, role, \
         last_login_at, created_at, updated_at FROM staff ORDER BY id",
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

/// Updates an account's name and email. Takes the
/// caller's connection: the account save runs its whole
/// write set inside one transaction (CR-03), with this
/// update as the gate.
pub async fn update_profile(
    conn: &mut sqlx::PgConnection,
    id: i64,
    email: &str,
    display_name: &str,
    updated_by: i64,
    expected: Option<DateTime<Utc>>,
) -> Result<u64, AppError> {
    // The form-ticket guard (docs/LOCKING_INVENTORY.md):
    // with `expected`, the stamp rides the WHERE. This
    // update is the account save's gate — it always runs
    // and runs first, so a stale form is refused before
    // any other account write happens.
    let rows = sqlx::query(
        "UPDATE staff SET email = $1, display_name = $2, updated_by = $3 \
         WHERE id = $4 AND ($5::timestamptz IS NULL OR updated_at = $5)",
    )
    .bind(email)
    .bind(display_name)
    .bind(updated_by)
    .bind(id)
    .bind(expected)
    .execute(&mut *conn)
    .await?
    .rows_affected();
    Ok(rows)
}

/// One account's current stamp, for minting its edit
/// form's ticket.
pub async fn find_updated_at(pool: &PgPool, id: i64) -> Result<Option<DateTime<Utc>>, AppError> {
    let stamp: Option<DateTime<Utc>> =
        sqlx::query_scalar("SELECT updated_at FROM staff WHERE id = $1")
            .bind(id)
            .fetch_optional(pool)
            .await?;
    Ok(stamp)
}

/// Replaces an account's password hash (a reset). The
/// session layer's credential fingerprint changes with
/// the hash, so the account's other sessions end. Takes
/// the caller's connection (CR-03): the account save's
/// write set is one transaction.
pub async fn update_password_hash(
    conn: &mut sqlx::PgConnection,
    id: i64,
    password_hash: &str,
    updated_by: i64,
) -> Result<(), AppError> {
    sqlx::query("UPDATE staff SET password_hash = $1, updated_by = $2 WHERE id = $3")
        .bind(password_hash)
        .bind(updated_by)
        .bind(id)
        .execute(&mut *conn)
        .await?;
    Ok(())
}

/// Activates or deactivates an account. Deactivation is
/// effective on the very next request (the session layer
/// re-reads the flag), with no session surgery. Takes
/// the caller's connection (CR-03).
pub async fn set_active(
    conn: &mut sqlx::PgConnection,
    id: i64,
    is_active: bool,
    updated_by: i64,
) -> Result<(), AppError> {
    sqlx::query("UPDATE staff SET is_active = $1, updated_by = $2 WHERE id = $3")
        .bind(is_active)
        .bind(updated_by)
        .bind(id)
        .execute(&mut *conn)
        .await?;
    Ok(())
}

/// Replaces an account's granted permission keys. Like
/// deactivation, a revocation is effective on the very
/// next request: the register's gate re-reads the row
/// every time (see `has_permission`). Takes the caller's
/// connection (CR-03).
pub async fn update_permissions(
    conn: &mut sqlx::PgConnection,
    id: i64,
    permissions: &[String],
    updated_by: i64,
) -> Result<(), AppError> {
    sqlx::query("UPDATE staff SET permissions = $1, updated_by = $2 WHERE id = $3")
        .bind(permissions)
        .bind(updated_by)
        .bind(id)
        .execute(&mut *conn)
        .await?;
    Ok(())
}

/// Sets an account's home branch (W1). Takes the
/// caller's connection (CR-03): the account save's write
/// set is one transaction.
pub async fn update_home_branch(
    conn: &mut sqlx::PgConnection,
    id: i64,
    home_branch_id: i64,
    updated_by: i64,
) -> Result<(), AppError> {
    sqlx::query("UPDATE staff SET home_branch_id = $1, updated_by = $2 WHERE id = $3")
        .bind(home_branch_id)
        .bind(updated_by)
        .bind(id)
        .execute(&mut *conn)
        .await?;
    Ok(())
}

/// Sets an account's admin-UI language from the account form
/// (PD-33), inside the save's transaction. The caller passes
/// 'en' or 'ja' only.
pub async fn set_lang_in_tx(
    conn: &mut sqlx::PgConnection,
    id: i64,
    lang: &str,
) -> Result<(), AppError> {
    sqlx::query("UPDATE staff SET lang = $1 WHERE id = $2")
        .bind(lang)
        .bind(id)
        .execute(&mut *conn)
        .await?;
    Ok(())
}

/// Sets an account's named role (W2): the role a save
/// last applied, or NULL for Custom. Takes the caller's
/// connection (CR-03): the account save's write set is
/// one transaction.
pub async fn update_role(
    conn: &mut sqlx::PgConnection,
    id: i64,
    role: Option<&str>,
    updated_by: i64,
) -> Result<(), AppError> {
    sqlx::query("UPDATE staff SET role = $1, updated_by = $2 WHERE id = $3")
        .bind(role)
        .bind(updated_by)
        .bind(id)
        .execute(&mut *conn)
        .await?;
    Ok(())
}

/// How many ACTIVE accounts other than `except_id` hold
/// the settings permission (W2): the last-settings guard
/// reads this before a save may strip or deactivate the
/// final holder.
pub async fn count_active_settings_holders_except(
    pool: &PgPool,
    except_id: i64,
) -> Result<i64, AppError> {
    let count: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM staff \
         WHERE is_active AND id <> $1 AND 'settings' = ANY(permissions)",
    )
    .bind(except_id)
    .fetch_one(pool)
    .await?;
    Ok(count)
}

/// Active accounts that hold a permission and may work in the
/// branch (HTMX build): the in-shell refusal names who CAN do
/// the thing instead of dead-ending the operator. The branch
/// rule is `StaffIdentity::branch_reach`'s, in SQL: owners
/// reach every branch, an Administrator the assigned ones too,
/// everyone else the home branch. The branch's own accounts
/// come first.
pub async fn list_active_permission_holders(
    pool: &PgPool,
    permission: &str,
    branch_id: i64,
) -> Result<Vec<(String, String)>, AppError> {
    let every_branch: &[&str] = &[
        crate::models::staff::ROLE_OWNER,
        crate::models::staff::ROLE_SUPER_ADMIN,
    ];
    let rows: Vec<(String, String)> = sqlx::query_as(
        "SELECT s.display_name, s.email FROM staff s \
         WHERE s.is_active AND $1 = ANY(s.permissions) \
           AND (s.home_branch_id = $2 OR s.role = ANY($3) \
                OR (s.role = $4 AND EXISTS (SELECT 1 FROM staff_branches b \
                                            WHERE b.staff_id = s.id AND b.branch_id = $2))) \
         ORDER BY (s.home_branch_id = $2) DESC, s.display_name LIMIT 3",
    )
    .bind(permission)
    .bind(branch_id)
    .bind(every_branch)
    .bind(crate::models::staff::ROLE_ADMINISTRATOR)
    .fetch_all(pool)
    .await?;
    Ok(rows)
}

/// How many active accounts hold a permission: the
/// dashboard's no-holder alert reads this.
pub async fn count_active_permission_holders(
    pool: &PgPool,
    permission: &str,
) -> Result<i64, AppError> {
    let count: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM staff WHERE is_active AND $1 = ANY(permissions)")
            .bind(permission)
            .fetch_one(pool)
            .await?;
    Ok(count)
}

/// The IDs of every unexpired session record (W2): the
/// admin session view enumerates these and decodes each
/// record through the session store — a record is a
/// STAFF session only when its data carries a staff ID,
/// which the store's own codec decides, never raw bytes
/// read here. The store's table is schema
/// `tower_sessions`, table `session` (the sqlx store's
/// default naming) — not the legacy public-schema table
/// that shares the schema's name.
pub async fn list_unexpired_session_ids(pool: &PgPool) -> Result<Vec<String>, AppError> {
    let ids: Vec<String> = sqlx::query_scalar(
        "SELECT id FROM tower_sessions.session WHERE expiry_date > now() ORDER BY expiry_date",
    )
    .fetch_all(pool)
    .await?;
    Ok(ids)
}

/// One account's granted permission keys.
pub async fn find_permissions(pool: &PgPool, id: i64) -> Result<Vec<String>, AppError> {
    let permissions: Vec<String> =
        sqlx::query_scalar("SELECT permissions FROM staff WHERE id = $1")
            .bind(id)
            .fetch_one(pool)
            .await?;
    Ok(permissions)
}

/// Whether an account currently holds one permission.
/// Read fresh from the row on every call — the session
/// never caches grants, so grant and revocation both
/// take effect on the very next request. A disabled
/// account holds nothing.
pub async fn has_permission(pool: &PgPool, id: i64, permission: &str) -> Result<bool, AppError> {
    let held: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM staff \
          WHERE id = $1 AND is_active AND $2 = ANY(permissions))",
    )
    .bind(id)
    .bind(permission)
    .fetch_one(pool)
    .await?;
    Ok(held)
}

/// Whether an account currently holds ANY of the given
/// permissions (W2): the orders board's gate, which the
/// orders, service and kitchen keys all open. Same
/// freshness contract as [`has_permission`].
pub async fn has_any_permission(
    pool: &PgPool,
    id: i64,
    permissions: &[&str],
) -> Result<bool, AppError> {
    let held: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM staff \
          WHERE id = $1 AND is_active AND permissions && $2)",
    )
    .bind(id)
    .bind(permissions)
    .fetch_one(pool)
    .await?;
    Ok(held)
}

/// Stamps the last-login time after a successful sign-in.
pub async fn touch_last_login(pool: &PgPool, id: i64) -> Result<(), AppError> {
    sqlx::query("UPDATE staff SET last_login_at = now() WHERE id = $1")
        .bind(id)
        .execute(pool)
        .await?;
    Ok(())
}

/// Stores the account's admin-UI language preference
/// (W3). The caller passes the locale's stored string
/// ('en' / 'ja' from staff_text::Locale::as_str) — the
/// value is validated before it reaches this writer.
pub async fn set_lang(pool: &PgPool, id: i64, lang: &str) -> Result<(), AppError> {
    sqlx::query("UPDATE staff SET lang = $2 WHERE id = $1")
        .bind(id)
        .bind(lang)
        .execute(pool)
        .await?;
    Ok(())
}

/// The branches assigned to one account beyond its home
/// branch (DV-4, `staff_branches`), in ID order.
pub async fn assigned_branches(pool: &PgPool, staff_id: i64) -> Result<Vec<i64>, AppError> {
    let ids: Vec<i64> = sqlx::query_scalar(
        "SELECT branch_id FROM staff_branches WHERE staff_id = $1 ORDER BY branch_id",
    )
    .bind(staff_id)
    .fetch_all(pool)
    .await?;
    Ok(ids)
}

/// Replaces one account's assigned branches wholesale inside
/// the account save's transaction (DV-4). Returns whether the
/// stored set changed.
pub async fn replace_assigned_branches_in_tx(
    conn: &mut sqlx::PgConnection,
    staff_id: i64,
    branch_ids: &[i64],
) -> Result<bool, AppError> {
    let before: Vec<i64> = sqlx::query_scalar(
        "SELECT branch_id FROM staff_branches WHERE staff_id = $1 ORDER BY branch_id",
    )
    .bind(staff_id)
    .fetch_all(&mut *conn)
    .await?;
    let mut after = branch_ids.to_vec();
    after.sort_unstable();
    after.dedup();
    if before == after {
        return Ok(false);
    }
    sqlx::query("DELETE FROM staff_branches WHERE staff_id = $1")
        .bind(staff_id)
        .execute(&mut *conn)
        .await?;
    sqlx::query(
        "INSERT INTO staff_branches (staff_id, branch_id) \
         SELECT $1, b.id FROM branches b WHERE b.id = ANY($2)",
    )
    .bind(staff_id)
    .bind(&after)
    .execute(&mut *conn)
    .await?;
    Ok(true)
}
