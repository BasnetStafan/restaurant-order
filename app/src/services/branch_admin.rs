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
    /// Takeout code (DV-5). Blank on create means `b<id>`;
    /// absent on edit (a form from before the field) keeps
    /// the stored code.
    pub public_code: Option<String>,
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
        let text = crate::staff_text::current();
        errors.push(FieldError::new(
            field,
            &text.fill1(text.err_required, label),
        ));
    } else if value.chars().count() > max_chars {
        let text = crate::staff_text::current();
        errors.push(FieldError::new(
            field,
            &text.fill2(text.err_too_long, label, max_chars),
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
        let text = crate::staff_text::current();
        errors.push(FieldError::new(
            field,
            &text.fill2(text.err_too_long, label, max_chars),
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
    /// Takeout code, lowercased; None when left blank.
    public_code: Option<String>,
}

/// Whether a takeout code has the allowed shape (DV-5):
/// lowercase letters, digits and `-`, 1–32 characters, not
/// starting with `-`. Matches the database CHECK.
pub fn valid_public_code(code: &str) -> bool {
    let mut chars = code.chars();
    let first_ok = chars
        .next()
        .is_some_and(|c| c.is_ascii_lowercase() || c.is_ascii_digit());
    first_ok
        && code.chars().count() <= 32
        && code
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

/// Validates the takeout code (DV-5): blank is allowed only
/// on create (the insert makes it `b<id>`); otherwise the
/// lowercased code must have the allowed shape and belong to
/// no other branch.
async fn public_code_input(
    pool: &PgPool,
    errors: &mut Vec<FieldError>,
    raw: &str,
    editing_id: Option<i64>,
    text: &crate::staff_text::StaffText,
) -> Result<Option<String>, AppError> {
    let code = raw.trim().to_lowercase();
    if code.is_empty() {
        if editing_id.is_some() {
            errors.push(FieldError::new("public_code", text.branch_code_required));
        }
        return Ok(None);
    }
    if !valid_public_code(&code) {
        errors.push(FieldError::new("public_code", text.branch_code_invalid));
    } else if branch_repository::public_code_taken(pool, &code, editing_id).await? {
        errors.push(FieldError::new("public_code", text.branch_code_taken));
    }
    Ok(Some(code))
}

/// Validates the branch form.
async fn branch_input(
    pool: &PgPool,
    form: &BranchForm,
    editing_id: Option<i64>,
    text: &crate::staff_text::StaffText,
) -> Result<BranchInput, AppError> {
    let mut errors = Vec::new();
    let name = required_text(
        &mut errors,
        "name",
        crate::staff_text::current().msg_branch_name,
        &form.name,
        100,
    );
    let name_en = optional_text(
        &mut errors,
        "name_en",
        crate::staff_text::current().msg_english_name,
        &form.name_en,
        100,
    );
    let address = optional_text(
        &mut errors,
        "address",
        crate::staff_text::current().msg_address,
        &form.address,
        200,
    );
    let phone = optional_text(
        &mut errors,
        "phone",
        crate::staff_text::current().msg_phone,
        &form.phone,
        50,
    );
    let display_order = match form.display_order.trim() {
        "" => 0,
        raw => {
            match crate::validation::whole_number(raw).and_then(|value| i32::try_from(value).ok()) {
                Some(value) => value,
                None => {
                    errors.push(FieldError::new(
                        "display_order",
                        crate::staff_text::current().msg_display_order_must_be_a,
                    ));
                    0
                }
            }
        }
    };
    let public_code = match &form.public_code {
        Some(raw) => public_code_input(pool, &mut errors, raw, editing_id, text).await?,
        None => None,
    };
    if errors.is_empty() {
        Ok(BranchInput {
            name,
            name_en,
            address,
            phone,
            display_order,
            public_code,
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
    text: &crate::staff_text::StaffText,
) -> Result<i64, AppError> {
    let input = branch_input(pool, form, None, text).await?;
    let values = BranchValues {
        name: &input.name,
        name_en: &input.name_en,
        address: &input.address,
        phone: &input.phone,
        display_order: input.display_order,
        public_code: input.public_code.as_deref(),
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
    text: &crate::staff_text::StaffText,
) -> Result<(), AppError> {
    if branch_repository::find_branch(pool, id).await?.is_none() {
        return Err(AppError::NotFound);
    }
    let input = branch_input(pool, form, Some(id), text).await?;
    let values = BranchValues {
        name: &input.name,
        name_en: &input.name_en,
        address: &input.address,
        phone: &input.phone,
        display_order: input.display_order,
        public_code: input.public_code.as_deref(),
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
            crate::staff_text::current()
                .msg_the_last_active_branch_cannot
                .to_string(),
        ));
    }
    branch_repository::set_branch_active(pool, id, active, staff_id).await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::valid_public_code;

    /// DV-5: the takeout code shape, as the database CHECK.
    #[test]
    fn public_code_shape() {
        for good in [
            "b1",
            "main",
            "shibuya-2",
            "0",
            "a23456789012345678901234567890bc",
        ] {
            assert!(valid_public_code(good), "{good}");
        }
        for bad in [
            "",
            "-main",
            "Main",
            "main_2",
            "main 2",
            "店舗",
            "a234567890123456789012345678901bc",
        ] {
            assert!(!valid_public_code(bad), "{bad}");
        }
    }
}
