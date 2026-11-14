//! Staff account administration (Phase E): register,
//! edit, reset passwords, activate/deactivate — the EC
//! admin-account pattern at restaurant scope: a single
//! role, an active flag, and lockout guards so the shop
//! can never sign itself out of its own admin.

use serde::Deserialize;
use sqlx::PgPool;

use crate::error::AppError;
use crate::repositories::staff_repository;
use crate::services::password::hash_password_async;
use crate::validation::FieldError;

/// The shortest password a staff account may carry — the
/// same floor the bootstrap owner was created under.
const MIN_PASSWORD_CHARS: usize = 12;

/// The register form.
#[derive(Debug, Deserialize)]
pub struct StaffCreateForm {
    /// Display name.
    pub display_name: String,
    /// Login email.
    pub email: String,
    /// Initial password (12+ characters).
    pub password: String,
}

/// The edit form: profile fields, an optional new
/// password (blank keeps the current one) and the active
/// flag.
#[derive(Debug, Deserialize)]
pub struct StaffEditForm {
    /// Display name.
    pub display_name: String,
    /// Login email.
    pub email: String,
    /// New password; blank keeps the current one.
    pub password: String,
    /// Active checkbox ("1" when ticked).
    pub is_active: Option<String>,
}

/// The validated, storable account values.
struct AccountValues {
    /// Display name, trimmed.
    display_name: String,
    /// Email, trimmed and lowercased (the stored form).
    email: String,
}

/// Validates the shared profile fields, including email
/// uniqueness against every OTHER account.
async fn account_values(
    pool: &PgPool,
    display_name: &str,
    email: &str,
    editing_id: Option<i64>,
) -> Result<AccountValues, AppError> {
    let mut errors = Vec::new();
    let display_name = display_name.trim().to_string();
    if display_name.is_empty() {
        errors.push(FieldError::new("display_name", "Display name is required."));
    } else if display_name.chars().count() > 100 {
        errors.push(FieldError::new(
            "display_name",
            "Display name must be 100 characters or fewer.",
        ));
    }
    let email = email.trim().to_lowercase();
    if email.is_empty() {
        errors.push(FieldError::new("email", "Email is required."));
    } else if email.chars().count() > 200 || !email.contains('@') || !email.contains('.') {
        errors.push(FieldError::new("email", "Enter a valid email address."));
    }
    if errors.is_empty() && staff_repository::email_taken(pool, &email, editing_id).await? {
        errors.push(FieldError::new(
            "email",
            "Another staff account already uses this email.",
        ));
    }
    if !errors.is_empty() {
        return Err(AppError::Validation(errors));
    }
    Ok(AccountValues {
        display_name,
        email,
    })
}

/// Validates a password field into a fresh hash.
async fn password_hash(raw: &str) -> Result<String, AppError> {
    if raw.chars().count() < MIN_PASSWORD_CHARS {
        return Err(AppError::Validation(vec![FieldError::new(
            "password",
            "Password must be at least 12 characters.",
        )]));
    }
    hash_password_async(raw.to_string()).await
}

/// Registers one staff account (active by default);
/// returns its new ID.
pub async fn create_staff(
    pool: &PgPool,
    form: &StaffCreateForm,
    acting_staff_id: i64,
) -> Result<i64, AppError> {
    let values = account_values(pool, &form.display_name, &form.email, None).await?;
    let hash = password_hash(&form.password).await?;
    staff_repository::insert_staff(
        pool,
        &values.email,
        &hash,
        &values.display_name,
        Some(acting_staff_id),
    )
    .await
}

/// What an edit did, for the audit trail.
pub struct EditOutcome {
    /// The password was reset.
    pub password_reset: bool,
    /// The active flag flipped on.
    pub activated: bool,
    /// The active flag flipped off.
    pub deactivated: bool,
}

/// Applies one edit form to an account, enforcing the
/// lockout guards: nobody deactivates their OWN account,
/// and the LAST active account cannot be deactivated.
/// There is deliberately no delete path — accounts are
/// retired by deactivation, so the bootstrap owner can
/// never be removed outright either.
pub async fn update_staff(
    pool: &PgPool,
    target_id: i64,
    form: &StaffEditForm,
    acting_staff_id: i64,
) -> Result<EditOutcome, AppError> {
    let target = staff_repository::find_identity_by_id(pool, target_id)
        .await?
        .ok_or(AppError::NotFound)?;
    let values = account_values(pool, &form.display_name, &form.email, Some(target_id)).await?;
    let want_active = form.is_active.is_some();
    let mut outcome = EditOutcome {
        password_reset: false,
        activated: want_active && !target.is_active,
        deactivated: !want_active && target.is_active,
    };
    if outcome.deactivated {
        if target_id == acting_staff_id {
            return Err(AppError::Conflict(
                "You cannot deactivate your own account. Ask another staff member to do it."
                    .to_string(),
            ));
        }
        if staff_repository::count_active_staff(pool).await? <= 1 {
            return Err(AppError::Conflict(
                "The last active staff account cannot be deactivated.".to_string(),
            ));
        }
    }
    staff_repository::update_profile(
        pool,
        target_id,
        &values.email,
        &values.display_name,
        acting_staff_id,
    )
    .await?;
    if !form.password.is_empty() {
        let hash = password_hash(&form.password).await?;
        staff_repository::update_password_hash(pool, target_id, &hash, acting_staff_id).await?;
        outcome.password_reset = true;
    }
    if want_active != target.is_active {
        staff_repository::set_active(pool, target_id, want_active, acting_staff_id).await?;
    }
    Ok(outcome)
}
