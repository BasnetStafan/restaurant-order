//! Staff bootstrap and authentication.
//!
//! The first staff account comes from the STAFF_EMAIL /
//! STAFF_PASSWORD environment pair, created at boot only while
//! the staff table is empty — the operator's way in before any
//! staff-management screen exists. Later accounts (a Session 6
//! concern) never touch this path.

use sqlx::PgPool;

use crate::config::CONFIG;
use crate::error::AppError;
use crate::messages::{STAFF_LOGIN_FAILED_MESSAGE, STAFF_PASSWORD_TOO_SHORT_MESSAGE};
use crate::models::staff::StaffIdentity;
use crate::repositories::staff_repository;
use crate::services::password;

/// The bootstrap password floor: length only, the operator's
/// own choice of characters. (Interactive password changes get
/// their own rule when a change screen exists.)
const BOOTSTRAP_MIN_PASSWORD_CHARS: usize = 12;

/// Creates the bootstrap staff account when the staff table is
/// empty and the environment pair is set. A missing pair on an
/// empty table is not an error — the server starts, and no one
/// can sign in until the operator sets the pair and restarts.
///
/// # Errors
///
/// Returns [`AppError::Conflict`] when the configured password
/// is under the floor, so a weak first credential fails the
/// boot loudly instead of quietly protecting the back office.
pub async fn bootstrap_staff(pool: &PgPool) -> Result<(), AppError> {
    if staff_repository::count_staff(pool).await? > 0 {
        return Ok(());
    }
    let (Some(email), Some(pass)) = (CONFIG.staff_email(), CONFIG.staff_password()) else {
        tracing::info!(
            "staff table is empty and STAFF_EMAIL/STAFF_PASSWORD are unset; \
             no staff account created"
        );
        return Ok(());
    };
    if pass.chars().count() < BOOTSTRAP_MIN_PASSWORD_CHARS {
        return Err(AppError::Conflict(
            STAFF_PASSWORD_TOO_SHORT_MESSAGE.to_string(),
        ));
    }
    let email = email.trim().to_lowercase();
    let hash = password::hash_password_async(pass).await?;
    // The first account is the owner's way in, so it is
    // born holding EVERY permission (RP-02): account
    // management is itself gated behind `settings`, and a
    // bootstrap account with an empty set could never
    // grant the first permissions — a fresh deployment
    // would lock itself out of its own back office.
    let permissions: Vec<String> = crate::models::staff::ALL_PERMISSIONS
        .iter()
        .map(|(key, _)| *key)
        .chain(
            crate::models::staff::PRESET_ONLY_PERMISSIONS
                .iter()
                .copied(),
        )
        .map(str::to_string)
        .collect();
    let id = staff_repository::insert_staff(
        pool,
        &email,
        &hash,
        &CONFIG.staff_display_name(),
        None,
        &permissions,
        1,
        Some(crate::models::staff::ROLE_SUPER_ADMIN),
    )
    .await?;
    tracing::info!(staff_id = id, "bootstrap staff account created");
    Ok(())
}

/// Verifies one login attempt and returns the identity on
/// success.
///
/// Unknown emails verify against a dummy hash, so unknown and
/// known accounts cost the same time to refuse and the response
/// time never reveals that an account is missing. A disabled
/// account fails with the same generic message as a wrong
/// password.
pub async fn authenticate(
    pool: &PgPool,
    email: &str,
    password: &str,
) -> Result<StaffIdentity, AppError> {
    let email = email.trim().to_lowercase();
    let staff = staff_repository::find_staff_by_email(pool, &email).await?;
    let stored_hash = staff
        .as_ref()
        .map(|s| s.password_hash.clone())
        .unwrap_or_else(|| password::dummy_hash().to_string());
    let verified = password::verify_password_async(password.to_string(), stored_hash).await;
    let Some(staff) = staff.filter(|s| verified && s.is_active) else {
        return Err(AppError::Conflict(STAFF_LOGIN_FAILED_MESSAGE.to_string()));
    };
    staff_repository::touch_last_login(pool, staff.id).await?;
    let permissions = match staff_repository::find_permissions(pool, staff.id).await {
        Ok(permissions) => permissions,
        Err(e) => {
            // Fail closed and say so (CR-22): a silently
            // empty set would be indistinguishable from a
            // revocation.
            tracing::error!(staff_id = staff.id, "permission read failed at login: {e}");
            Vec::new()
        }
    };
    Ok(StaffIdentity {
        id: staff.id,
        email: staff.email,
        display_name: staff.display_name,
        is_active: staff.is_active,
        home_branch_id: staff.home_branch_id,
        role: staff.role.clone(),
        lang: staff.lang.clone(),
        permissions,
    })
}

/// Whether an account currently holds one permission,
/// for the per-request gates (the counter register, the
/// printer setup page). The gates call this service
/// rather than the repository directly (CR-25): the
/// check is an authentication question, and it stays
/// one if the rule ever grows past a single row read.
/// The read itself stays per-request and uncached — a
/// grant or revocation bites on the very next request.
pub async fn has_permission(
    pool: &PgPool,
    staff_id: i64,
    permission: &str,
) -> Result<bool, AppError> {
    staff_repository::has_permission(pool, staff_id, permission).await
}

/// Whether an account currently holds ANY of the given
/// permissions, for the multi-key gates (W2: the orders
/// board, which the orders, service and kitchen keys all
/// open). Same service boundary and freshness contract
/// as [`has_permission`].
pub async fn has_any_permission(
    pool: &PgPool,
    staff_id: i64,
    permissions: &[&str],
) -> Result<bool, AppError> {
    staff_repository::has_any_permission(pool, staff_id, permissions).await
}
