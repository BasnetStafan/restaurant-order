//! Branch administration (platform programme W1): the
//! create/edit/activate writes behind the branches
//! pages. Validation mirrors the other master-data
//! services; the one hard rule is that the shop can
//! never deactivate its last active branch.

use serde::Deserialize;
use sqlx::PgPool;

use crate::error::AppError;
use crate::repositories::branch_repository::{self, BranchValues};
use crate::validation::FieldError;

/// The branch create/edit form.
#[derive(Debug, Deserialize)]
pub struct BranchForm {
    /// Japanese name (required).
    pub name: String,
    /// English name (optional).
    #[serde(default)]
    pub name_en: String,
    /// Street address (optional).
    #[serde(default)]
    pub address: String,
    /// Phone number (optional).
    #[serde(default)]
    pub phone: String,
    /// Display order text.
    #[serde(default)]
    pub display_order: String,
}

/// Trims a required text field into the error list.
fn required_text(
    errors: &mut Vec<FieldError>,
    field: &'static str,
    label: &str,
    raw: &str,
    max_chars: usize,
) -> String {
    let value = raw.trim().to_string();
    if value.is_empty() {
        errors.push(FieldError::new(field, &format!("{label} is required.")));
    } else if value.chars().count() > max_chars {
        errors.push(FieldError::new(
            field,
            &format!("{label} must be {max_chars} characters or fewer."),
        ));
    }
    value
}

/// Trims an optional text field into the error list.
fn optional_text(
    errors: &mut Vec<FieldError>,
    field: &'static str,
    label: &str,
    raw: &str,
    max_chars: usize,
) -> String {
    let value = raw.trim().to_string();
    if value.chars().count() > max_chars {
        errors.push(FieldError::new(
            field,
            &format!("{label} must be {max_chars} characters or fewer."),
        ));
    }
    value
}

/// The validated branch values.
struct BranchInput {
    /// Japanese name.
    name: String,
    /// English name.
    name_en: String,
    /// Street address.
    address: String,
    /// Phone number.
    phone: String,
    /// Display order.
    display_order: i32,
}

/// Validates the branch form.
fn branch_input(form: &BranchForm) -> Result<BranchInput, AppError> {
    let mut errors = Vec::new();
    let name = required_text(&mut errors, "name", "Branch name", &form.name, 100);
    let name_en = optional_text(&mut errors, "name_en", "English name", &form.name_en, 100);
    let address = optional_text(&mut errors, "address", "Address", &form.address, 200);
    let phone = optional_text(&mut errors, "phone", "Phone", &form.phone, 50);
    let display_order = match form.display_order.trim() {
        "" => 0,
        raw => match raw.parse::<i32>() {
            Ok(value) => value,
            Err(_) => {
                errors.push(FieldError::new(
                    "display_order",
                    "Display order must be a whole number.",
                ));
                0
            }
        },
    };
    if errors.is_empty() {
        Ok(BranchInput {
            name,
            name_en,
            address,
            phone,
            display_order,
        })
    } else {
        Err(AppError::Validation(errors))
    }
}

/// Creates one branch (active by default); returns its ID.
pub async fn create_branch(
    pool: &PgPool,
    form: &BranchForm,
    staff_id: i64,
) -> Result<i64, AppError> {
    let input = branch_input(form)?;
    let values = BranchValues {
        name: &input.name,
        name_en: &input.name_en,
        address: &input.address,
        phone: &input.phone,
        display_order: input.display_order,
    };
    let id = branch_repository::insert_branch(pool, &values, staff_id).await?;
    // A branch is born with its own shop profile (W1):
    // a copy of the default branch's, under its own
    // name.
    branch_repository::seed_profile(pool, id, &input.name, staff_id).await?;
    // …and its system "Uncategorised" category (reskin
    // build), the landing place for items whose category
    // is later deleted.
    let mut conn = pool.acquire().await?;
    crate::repositories::menu_repository::ensure_system_category(&mut conn, id, staff_id).await?;
    Ok(id)
}

/// Updates one branch's profile fields.
pub async fn update_branch(
    pool: &PgPool,
    id: i64,
    form: &BranchForm,
    staff_id: i64,
) -> Result<(), AppError> {
    if branch_repository::find_branch(pool, id).await?.is_none() {
        return Err(AppError::NotFound);
    }
    let input = branch_input(form)?;
    let values = BranchValues {
        name: &input.name,
        name_en: &input.name_en,
        address: &input.address,
        phone: &input.phone,
        display_order: input.display_order,
    };
    let rows = branch_repository::update_branch(pool, id, &values, staff_id).await?;
    if rows == 0 {
        return Err(AppError::NotFound);
    }
    Ok(())
}

/// Activates or deactivates one branch. Deactivation
/// refuses when it would leave the shop with no active
/// branch at all.
pub async fn set_branch_active(
    pool: &PgPool,
    id: i64,
    active: bool,
    staff_id: i64,
) -> Result<(), AppError> {
    let branch = branch_repository::find_branch(pool, id)
        .await?
        .ok_or(AppError::NotFound)?;
    if !active && branch.is_active && branch_repository::count_active(pool).await? <= 1 {
        return Err(AppError::Conflict(
            "The last active branch cannot be deactivated.".to_string(),
        ));
    }
    branch_repository::set_branch_active(pool, id, active, staff_id).await?;
    Ok(())
}
