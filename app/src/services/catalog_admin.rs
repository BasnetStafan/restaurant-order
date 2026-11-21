//! Staff menu administration: form validation and persistence
//! for categories and items. Controllers render; this layer
//! decides what may be saved and returns one error per failing
//! field (English: the staff surface).

use serde::Deserialize;
use sqlx::PgPool;

use crate::error::AppError;
use crate::repositories::menu_repository::{self, CategoryValues, ItemValues};
use crate::validation::FieldError;

/// Longest category or item name, in characters.
const MAX_NAME_CHARS: usize = 100;
/// Longest item description, in characters.
const MAX_DESCRIPTION_CHARS: usize = 1000;

/// The category edit form. Text inputs always submit (possibly
/// empty); the checkbox arrives only when checked.
#[derive(Debug, Deserialize)]
pub struct CategoryForm {
    /// The one-time form ticket (edit form only; empty
    /// on create — docs/LOCKING_INVENTORY.md).
    #[serde(default)]
    pub form_ticket: String,
    /// Category name as registered (Japanese).
    pub name: String,
    /// Optional English name.
    pub name_en: String,
    /// Display order, typed as text and parsed here.
    pub display_order: String,
    /// Checkbox: present when the category is active.
    pub is_active: Option<String>,
}

/// The item edit form. Same submission contract as
/// [`CategoryForm`]; the selects always submit their value.
#[derive(Debug, Deserialize)]
pub struct ItemForm {
    /// The one-time form ticket (edit form only; empty
    /// on create — docs/LOCKING_INVENTORY.md).
    #[serde(default)]
    pub form_ticket: String,
    /// Owning category ID, from the select.
    pub category_id: String,
    /// Item name as registered (Japanese).
    pub name: String,
    /// Optional English name.
    pub name_en: String,
    /// Optional description as registered (Japanese).
    pub description: String,
    /// Optional English description.
    pub description_en: String,
    /// Tax-inclusive price in whole yen, typed as text.
    pub price_yen: String,
    /// Tax class from the select: "8" or "10".
    pub tax_rate: String,
    /// Print routing from the select: "kitchen" or "counter".
    pub printer_target: String,
    /// Display order, typed as text and parsed here.
    pub display_order: String,
    /// Checkbox: present when the item is sold out.
    pub is_sold_out: Option<String>,
    /// Checkbox: present when the item is active.
    pub is_active: Option<String>,
    /// Card highlight from the select: "", "popular" or
    /// "recommended".
    #[serde(default)]
    pub highlight: String,
}

/// Trims a required text field and records its error, if any.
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

/// Trims an optional text field to None when blank, recording
/// a length error when over the cap.
fn optional_text(
    errors: &mut Vec<FieldError>,
    field: &'static str,
    label: &str,
    raw: &str,
    max_chars: usize,
) -> Option<String> {
    let value = raw.trim();
    if value.is_empty() {
        return None;
    }
    if value.chars().count() > max_chars {
        errors.push(FieldError::new(
            field,
            &format!("{label} must be {max_chars} characters or fewer."),
        ));
    }
    Some(value.to_string())
}

/// Parses a display-order field: blank means 0.
fn parse_display_order(errors: &mut Vec<FieldError>, raw: &str) -> i32 {
    let raw = raw.trim();
    if raw.is_empty() {
        return 0;
    }
    match raw.parse::<i32>() {
        Ok(value) => value,
        Err(_) => {
            errors.push(FieldError::new(
                "display_order",
                "Display order must be a whole number.",
            ));
            0
        }
    }
}

/// A category form after validation: owned values the
/// repository's borrowing view is built from.
struct CategoryInput {
    /// Trimmed category name.
    name: String,
    /// Trimmed English name, when given.
    name_en: Option<String>,
    /// Parsed display order.
    display_order: i32,
    /// Whether the category is active.
    is_active: bool,
}

/// Validates the category form.
fn category_input(form: &CategoryForm) -> Result<CategoryInput, AppError> {
    let mut errors = Vec::new();
    let input = CategoryInput {
        name: required_text(&mut errors, "name", "Name", &form.name, MAX_NAME_CHARS),
        name_en: optional_text(
            &mut errors,
            "name_en",
            "English name",
            &form.name_en,
            MAX_NAME_CHARS,
        ),
        display_order: parse_display_order(&mut errors, &form.display_order),
        is_active: form.is_active.is_some(),
    };
    if errors.is_empty() {
        Ok(input)
    } else {
        Err(AppError::Validation(errors))
    }
}

/// Creates one category; returns its new ID.
pub async fn create_category(
    pool: &PgPool,
    form: &CategoryForm,
    staff_id: i64,
) -> Result<i64, AppError> {
    let input = category_input(form)?;
    let values = CategoryValues {
        name: &input.name,
        name_en: input.name_en.as_deref(),
        display_order: input.display_order,
        is_active: input.is_active,
    };
    menu_repository::insert_category(pool, &values, staff_id).await
}

/// Updates one category in place. With `expected`
/// (the form ticket's stamp), a record that moved
/// after the form was rendered refuses as stale
/// (docs/LOCKING_INVENTORY.md).
pub async fn update_category(
    pool: &PgPool,
    id: i64,
    form: &CategoryForm,
    staff_id: i64,
    expected: Option<i64>,
) -> Result<(), AppError> {
    if menu_repository::find_category(pool, id).await?.is_none() {
        return Err(AppError::NotFound);
    }
    let input = category_input(form)?;
    let values = CategoryValues {
        name: &input.name,
        name_en: input.name_en.as_deref(),
        display_order: input.display_order,
        is_active: input.is_active,
    };
    let stamp = crate::services::form_ticket_service::expected_stamp(expected)?;
    let rows = menu_repository::update_category(pool, id, &values, staff_id, stamp).await?;
    if rows == 0 && expected.is_some() {
        return Err(crate::services::form_ticket_service::stale_conflict());
    }
    Ok(())
}

/// An item form after validation: owned values the
/// repository's borrowing view is built from.
struct ItemInput {
    /// Owning category ID (existence checked).
    category_id: i64,
    /// Trimmed item name.
    name: String,
    /// Trimmed English name, when given.
    name_en: Option<String>,
    /// Trimmed description, when given.
    description: Option<String>,
    /// Trimmed English description, when given.
    description_en: Option<String>,
    /// Parsed price in whole yen.
    price_yen: i64,
    /// Tax class: 8 or 10.
    tax_rate: i32,
    /// Print routing: "kitchen" or "counter".
    printer_target: &'static str,
    /// Whether the item is sold out.
    is_sold_out: bool,
    /// Whether the item is active.
    is_active: bool,
    /// Parsed display order.
    display_order: i32,
    /// Card highlight flag, validated.
    highlight: &'static str,
}

/// Validates the item form, including that the chosen
/// category exists.
async fn item_input(pool: &PgPool, form: &ItemForm) -> Result<ItemInput, AppError> {
    let mut errors = Vec::new();
    let category_id = match form.category_id.trim().parse::<i64>() {
        Ok(id) if menu_repository::find_category(pool, id).await?.is_some() => id,
        _ => {
            errors.push(FieldError::new(
                "category_id",
                "Choose an existing category.",
            ));
            0
        }
    };
    let input = ItemInput {
        category_id,
        name: required_text(&mut errors, "name", "Name", &form.name, MAX_NAME_CHARS),
        name_en: optional_text(
            &mut errors,
            "name_en",
            "English name",
            &form.name_en,
            MAX_NAME_CHARS,
        ),
        description: optional_text(
            &mut errors,
            "description",
            "Description",
            &form.description,
            MAX_DESCRIPTION_CHARS,
        ),
        description_en: optional_text(
            &mut errors,
            "description_en",
            "English description",
            &form.description_en,
            MAX_DESCRIPTION_CHARS,
        ),
        price_yen: match form.price_yen.trim().parse::<i64>() {
            Ok(value) if value >= 0 => value,
            _ => {
                errors.push(FieldError::new(
                    "price_yen",
                    "Price must be a whole number of yen (0 or more).",
                ));
                0
            }
        },
        tax_rate: match form.tax_rate.trim() {
            "8" => 8,
            "10" => 10,
            _ => {
                errors.push(FieldError::new("tax_rate", "Choose a tax rate."));
                10
            }
        },
        printer_target: match form.printer_target.trim() {
            "kitchen" => "kitchen",
            "counter" => "counter",
            _ => {
                errors.push(FieldError::new(
                    "printer_target",
                    "Choose a printer target.",
                ));
                "kitchen"
            }
        },
        is_sold_out: form.is_sold_out.is_some(),
        is_active: form.is_active.is_some(),
        display_order: parse_display_order(&mut errors, &form.display_order),
        highlight: match form.highlight.trim() {
            "" => "",
            "popular" => "popular",
            "recommended" => "recommended",
            _ => {
                errors.push(FieldError::new("highlight", "Choose a highlight."));
                ""
            }
        },
    };
    if errors.is_empty() {
        Ok(input)
    } else {
        Err(AppError::Validation(errors))
    }
}

/// Creates one item; returns its new ID.
pub async fn create_item(pool: &PgPool, form: &ItemForm, staff_id: i64) -> Result<i64, AppError> {
    let input = item_input(pool, form).await?;
    let values = ItemValues {
        category_id: input.category_id,
        name: &input.name,
        name_en: input.name_en.as_deref(),
        description: input.description.as_deref(),
        description_en: input.description_en.as_deref(),
        price_yen: input.price_yen,
        tax_rate: input.tax_rate,
        printer_target: input.printer_target,
        is_sold_out: input.is_sold_out,
        is_active: input.is_active,
        display_order: input.display_order,
        highlight: input.highlight,
    };
    menu_repository::insert_item(pool, &values, staff_id).await
}

/// Updates one item in place.
pub async fn update_item(
    pool: &PgPool,
    id: i64,
    form: &ItemForm,
    staff_id: i64,
    expected: Option<i64>,
) -> Result<(), AppError> {
    if menu_repository::find_item(pool, id).await?.is_none() {
        return Err(AppError::NotFound);
    }
    let input = item_input(pool, form).await?;
    let values = ItemValues {
        category_id: input.category_id,
        name: &input.name,
        name_en: input.name_en.as_deref(),
        description: input.description.as_deref(),
        description_en: input.description_en.as_deref(),
        price_yen: input.price_yen,
        tax_rate: input.tax_rate,
        printer_target: input.printer_target,
        is_sold_out: input.is_sold_out,
        is_active: input.is_active,
        display_order: input.display_order,
        highlight: input.highlight,
    };
    let stamp = crate::services::form_ticket_service::expected_stamp(expected)?;
    let rows = menu_repository::update_item(pool, id, &values, staff_id, stamp).await?;
    if rows == 0 && expected.is_some() {
        return Err(crate::services::form_ticket_service::stale_conflict());
    }
    Ok(())
}
