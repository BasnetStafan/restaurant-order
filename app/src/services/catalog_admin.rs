//! Staff menu administration: form validation and persistence
//! for categories and items. Controllers render; this layer
//! decides what may be saved and returns one error per failing
//! field (English: the staff surface).

use chrono::{NaiveDate, NaiveTime};
use serde::Deserialize;
use sqlx::PgPool;

use crate::error::AppError;
use crate::models::menu::AvailabilityWindow;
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
    /// Parent category ID (W5 subcategories), from the
    /// select; blank is top level.
    #[serde(default)]
    pub parent_id: String,
    /// Availability window start date (W5), YYYY-MM-DD or
    /// blank for no restriction.
    #[serde(default)]
    pub available_from: String,
    /// Availability window end date (W5).
    #[serde(default)]
    pub available_to: String,
    /// Availability window start time (W5), HH:MM or blank.
    #[serde(default)]
    pub available_start_time: String,
    /// Availability window end time (W5).
    #[serde(default)]
    pub available_end_time: String,
    /// Weekday checkbox Monday (W5); present when ticked.
    pub avail_wd_0: Option<String>,
    /// Weekday checkbox Tuesday (W5).
    pub avail_wd_1: Option<String>,
    /// Weekday checkbox Wednesday (W5).
    pub avail_wd_2: Option<String>,
    /// Weekday checkbox Thursday (W5).
    pub avail_wd_3: Option<String>,
    /// Weekday checkbox Friday (W5).
    pub avail_wd_4: Option<String>,
    /// Weekday checkbox Saturday (W5).
    pub avail_wd_5: Option<String>,
    /// Weekday checkbox Sunday (W5).
    pub avail_wd_6: Option<String>,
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
    /// Availability window start date (W5), YYYY-MM-DD or
    /// blank for no restriction.
    #[serde(default)]
    pub available_from: String,
    /// Availability window end date (W5).
    #[serde(default)]
    pub available_to: String,
    /// Availability window start time (W5), HH:MM or blank.
    #[serde(default)]
    pub available_start_time: String,
    /// Availability window end time (W5).
    #[serde(default)]
    pub available_end_time: String,
    /// Weekday checkbox Monday (W5); present when ticked.
    pub avail_wd_0: Option<String>,
    /// Weekday checkbox Tuesday (W5).
    pub avail_wd_1: Option<String>,
    /// Weekday checkbox Wednesday (W5).
    pub avail_wd_2: Option<String>,
    /// Weekday checkbox Thursday (W5).
    pub avail_wd_3: Option<String>,
    /// Weekday checkbox Friday (W5).
    pub avail_wd_4: Option<String>,
    /// Weekday checkbox Saturday (W5).
    pub avail_wd_5: Option<String>,
    /// Weekday checkbox Sunday (W5).
    pub avail_wd_6: Option<String>,
    /// Low-stock threshold (W6): blank = no warning.
    #[serde(default)]
    pub low_stock_threshold: String,
    /// Initial stock quantity (W6, create only): blank
    /// = untracked. The update path ignores it — stock
    /// moves only through the adjustment action.
    #[serde(default)]
    pub initial_stock: String,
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

/// Parses one optional date field (YYYY-MM-DD).
fn parse_window_date(
    errors: &mut Vec<FieldError>,
    field: &'static str,
    label: &str,
    raw: &str,
) -> Option<NaiveDate> {
    let raw = raw.trim();
    if raw.is_empty() {
        return None;
    }
    match NaiveDate::parse_from_str(raw, "%Y-%m-%d") {
        Ok(date) => Some(date),
        Err(_) => {
            errors.push(FieldError::new(
                field,
                &format!("{label} must be a date (YYYY-MM-DD)."),
            ));
            None
        }
    }
}

/// Parses one optional time field (HH:MM).
fn parse_window_time(
    errors: &mut Vec<FieldError>,
    field: &'static str,
    label: &str,
    raw: &str,
) -> Option<NaiveTime> {
    let raw = raw.trim();
    if raw.is_empty() {
        return None;
    }
    match NaiveTime::parse_from_str(raw, "%H:%M") {
        Ok(time) => Some(time),
        Err(_) => {
            errors.push(FieldError::new(
                field,
                &format!("{label} must be a time (HH:MM)."),
            ));
            None
        }
    }
}

/// Validates the availability-window fields both menu
/// forms carry (W5, workbook section 3): blank means no
/// restriction on that axis; a start after its end (dates)
/// or equal to it (times) is a field error.
#[allow(clippy::too_many_arguments)]
fn parse_window(
    errors: &mut Vec<FieldError>,
    from: &str,
    to: &str,
    start: &str,
    end: &str,
    weekday_checked: [bool; 7],
) -> AvailabilityWindow {
    let from_date = parse_window_date(errors, "available_from", "Available from", from);
    let to_date = parse_window_date(errors, "available_to", "Available to", to);
    if let (Some(from), Some(to)) = (from_date, to_date)
        && from > to
    {
        errors.push(FieldError::new(
            "available_to",
            "Available to must not be before available from.",
        ));
    }
    let start_time = parse_window_time(errors, "available_start_time", "Start time", start);
    let end_time = parse_window_time(errors, "available_end_time", "End time", end);
    if let (Some(start), Some(end)) = (start_time, end_time)
        && start == end
    {
        errors.push(FieldError::new(
            "available_end_time",
            "Start and end times must differ; leave both blank for all day.",
        ));
    }
    let weekdays = if weekday_checked.iter().all(|checked| !checked) {
        None
    } else {
        let mut mask: i16 = 0;
        for (bit, checked) in weekday_checked.iter().enumerate() {
            if *checked {
                mask |= 1_i16 << bit;
            }
        }
        Some(mask)
    };
    AvailabilityWindow {
        from: from_date,
        to: to_date,
        weekdays,
        start: start_time,
        end: end_time,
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
    /// Validated parent category (W5); None is top level.
    parent_id: Option<i64>,
    /// Validated availability window (W5).
    window: AvailabilityWindow,
}

/// Validates the category form, including the W5 parent
/// rules (workbook section 1): the parent must be a
/// top-level category of the same branch, a category
/// cannot be its own parent, and a category that has
/// subcategories cannot become one.
async fn category_input(
    pool: &PgPool,
    branch_id: i64,
    form: &CategoryForm,
    self_id: Option<i64>,
) -> Result<CategoryInput, AppError> {
    let mut errors = Vec::new();
    let parent_id = parse_parent(&mut errors, pool, branch_id, form, self_id).await?;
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
        parent_id,
        window: parse_window(
            &mut errors,
            &form.available_from,
            &form.available_to,
            &form.available_start_time,
            &form.available_end_time,
            [
                form.avail_wd_0.is_some(),
                form.avail_wd_1.is_some(),
                form.avail_wd_2.is_some(),
                form.avail_wd_3.is_some(),
                form.avail_wd_4.is_some(),
                form.avail_wd_5.is_some(),
                form.avail_wd_6.is_some(),
            ],
        ),
    };
    if errors.is_empty() {
        Ok(input)
    } else {
        Err(AppError::Validation(errors))
    }
}

/// The parent-category field's validation, split out of
/// [`category_input`] for readability.
async fn parse_parent(
    errors: &mut Vec<FieldError>,
    pool: &PgPool,
    branch_id: i64,
    form: &CategoryForm,
    self_id: Option<i64>,
) -> Result<Option<i64>, AppError> {
    let raw = form.parent_id.trim();
    if raw.is_empty() {
        return Ok(None);
    }
    let fail = |errors: &mut Vec<FieldError>, message: &str| {
        errors.push(FieldError::new("parent_id", message));
        None
    };
    let Some(parent_id) = raw.parse::<i64>().ok().filter(|id| *id > 0) else {
        return Ok(fail(errors, "Choose an existing parent category."));
    };
    if self_id == Some(parent_id) {
        return Ok(fail(errors, "A category cannot be its own parent."));
    }
    let parent = menu_repository::find_category_in_branch(pool, branch_id, parent_id).await?;
    let Some(parent) = parent else {
        return Ok(fail(errors, "Choose an existing parent category."));
    };
    if parent.parent_id.is_some() {
        return Ok(fail(
            errors,
            "Subcategories nest one level only: choose a top-level category.",
        ));
    }
    if let Some(self_id) = self_id
        && menu_repository::has_children(pool, self_id).await?
    {
        return Ok(fail(
            errors,
            "This category has subcategories and cannot become one.",
        ));
    }
    Ok(Some(parent_id))
}

/// Creates one category; returns its new ID.
pub async fn create_category(
    pool: &PgPool,
    branch_id: i64,
    form: &CategoryForm,
    staff_id: i64,
) -> Result<i64, AppError> {
    let input = category_input(pool, branch_id, form, None).await?;
    let values = CategoryValues {
        name: &input.name,
        name_en: input.name_en.as_deref(),
        display_order: input.display_order,
        is_active: input.is_active,
        parent_id: input.parent_id,
        window: input.window,
    };
    let mut conn = pool.acquire().await?;
    menu_repository::insert_category(&mut conn, branch_id, &values, staff_id).await
}

/// Updates one category in place. With `expected`
/// (the form ticket's stamp), a record that moved
/// after the form was rendered refuses as stale
/// (docs/LOCKING_INVENTORY.md).
pub async fn update_category(
    pool: &PgPool,
    branch_id: i64,
    id: i64,
    form: &CategoryForm,
    staff_id: i64,
    expected: Option<i64>,
) -> Result<(), AppError> {
    // A category of another branch reads as absent (W1).
    if menu_repository::find_category_in_branch(pool, branch_id, id)
        .await?
        .is_none()
    {
        return Err(AppError::NotFound);
    }
    let input = category_input(pool, branch_id, form, Some(id)).await?;
    let values = CategoryValues {
        name: &input.name,
        name_en: input.name_en.as_deref(),
        display_order: input.display_order,
        is_active: input.is_active,
        parent_id: input.parent_id,
        window: input.window,
    };
    let stamp = crate::services::form_ticket_service::expected_stamp(expected)?;
    let mut conn = pool.acquire().await?;
    let rows = menu_repository::update_category(&mut conn, branch_id, id, &values, staff_id, stamp)
        .await?;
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
    /// Validated availability window (W5).
    window: AvailabilityWindow,
    /// Low-stock threshold (W6); None = no warning.
    low_stock_threshold: Option<i64>,
    /// Initial stock on create (W6); None = untracked.
    initial_stock: Option<i64>,
}

/// Parses an optional stock figure (W6): blank is None
/// (untracked / no threshold); anything else must be a
/// whole number of 0 or more.
fn parse_optional_stock(
    errors: &mut Vec<FieldError>,
    field: &'static str,
    label: &str,
    raw: &str,
) -> Option<i64> {
    let raw = raw.trim();
    if raw.is_empty() {
        return None;
    }
    match raw.parse::<i64>() {
        Ok(value) if value >= 0 => Some(value),
        _ => {
            errors.push(FieldError::new(
                field,
                &format!("{label} must be a whole number (0 or more), or blank."),
            ));
            None
        }
    }
}

/// Validates the item form, including that the chosen
/// category exists.
async fn item_input(pool: &PgPool, branch_id: i64, form: &ItemForm) -> Result<ItemInput, AppError> {
    let mut errors = Vec::new();
    let category_id = match form.category_id.trim().parse::<i64>() {
        Ok(id)
            if menu_repository::find_category_in_branch(pool, branch_id, id)
                .await?
                .is_some() =>
        {
            id
        }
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
        low_stock_threshold: parse_optional_stock(
            &mut errors,
            "low_stock_threshold",
            "Low-stock threshold",
            &form.low_stock_threshold,
        ),
        initial_stock: parse_optional_stock(
            &mut errors,
            "initial_stock",
            "Initial stock",
            &form.initial_stock,
        ),
        window: parse_window(
            &mut errors,
            &form.available_from,
            &form.available_to,
            &form.available_start_time,
            &form.available_end_time,
            [
                form.avail_wd_0.is_some(),
                form.avail_wd_1.is_some(),
                form.avail_wd_2.is_some(),
                form.avail_wd_3.is_some(),
                form.avail_wd_4.is_some(),
                form.avail_wd_5.is_some(),
                form.avail_wd_6.is_some(),
            ],
        ),
    };
    if errors.is_empty() {
        Ok(input)
    } else {
        Err(AppError::Validation(errors))
    }
}

/// Creates one item; returns its new ID.
pub async fn create_item(
    pool: &PgPool,
    branch_id: i64,
    form: &ItemForm,
    staff_id: i64,
) -> Result<i64, AppError> {
    let input = item_input(pool, branch_id, form).await?;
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
        window: input.window,
        low_stock_threshold: input.low_stock_threshold,
        initial_stock: input.initial_stock,
    };
    // One transaction: the item and its initial-stock
    // movement land together or not at all (W6).
    let mut tx = pool.begin().await?;
    let id = menu_repository::insert_item(&mut tx, branch_id, &values, staff_id).await?;
    if let Some(initial) = input.initial_stock {
        crate::repositories::stock_repository::insert_movement(
            &mut tx,
            id,
            branch_id,
            initial,
            "adjust",
            Some("Initial stock"),
            None,
            Some(staff_id),
        )
        .await?;
    }
    tx.commit().await?;
    Ok(id)
}

/// Updates one item in place.
pub async fn update_item(
    pool: &PgPool,
    branch_id: i64,
    id: i64,
    form: &ItemForm,
    staff_id: i64,
    expected: Option<i64>,
) -> Result<(), AppError> {
    // An item of another branch reads as absent (W1).
    if menu_repository::find_item_in_branch(pool, branch_id, id)
        .await?
        .is_none()
    {
        return Err(AppError::NotFound);
    }
    let input = item_input(pool, branch_id, form).await?;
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
        window: input.window,
        low_stock_threshold: input.low_stock_threshold,
        initial_stock: None,
    };
    let stamp = crate::services::form_ticket_service::expected_stamp(expected)?;
    let mut conn = pool.acquire().await?;
    let rows =
        menu_repository::update_item(&mut conn, branch_id, id, &values, staff_id, stamp).await?;
    if rows == 0 && expected.is_some() {
        return Err(crate::services::form_ticket_service::stale_conflict());
    }
    Ok(())
}
