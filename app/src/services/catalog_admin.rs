//! Staff menu administration: form validation and persistence
//! for categories and items. Controllers render; this layer
//! decides what may be saved and returns one error per failing
//! field (English: the staff surface).

use std::collections::HashMap;

use chrono::{NaiveDate, NaiveTime};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use sqlx::PgPool;

use crate::error::AppError;
use crate::models::menu::AvailabilityWindow;
use crate::repositories::menu_repository::{self, CategoryValues, ItemValues};
use crate::validation::{FieldError, whole_number};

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
    /// Short name (reskin build); blank shows the full
    /// name on order-entry surfaces.
    #[serde(default)]
    pub short_name: String,
    /// Optional category code (reskin build).
    #[serde(default)]
    pub code: String,
    /// Tile colour (reskin build): blank = rotation,
    /// else a palette index 0..=11 as text.
    #[serde(default)]
    pub color_index: String,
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
    /// Tax class from the select: "standard" or "reduced".
    /// Missing reads as empty and is refused; a posted rate
    /// is never read (the server resolves the rate).
    #[serde(default)]
    pub tax_class: String,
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
    /// Product code (reskin build); blank = none.
    #[serde(default)]
    pub code: String,
    /// Barcode (reskin build); blank = none.
    #[serde(default)]
    pub barcode: String,
    /// Cost price in yen (reskin build); blank = none.
    #[serde(default)]
    pub cost_price_yen: String,
    /// Tag checkboxes (UX-G2), one per fixed tag; present when ticked.
    #[serde(default)]
    pub tag_egg: Option<String>,
    /// Tag: milk.
    #[serde(default)]
    pub tag_milk: Option<String>,
    /// Tag: wheat.
    #[serde(default)]
    pub tag_wheat: Option<String>,
    /// Tag: buckwheat.
    #[serde(default)]
    pub tag_buckwheat: Option<String>,
    /// Tag: peanut.
    #[serde(default)]
    pub tag_peanut: Option<String>,
    /// Tag: shrimp.
    #[serde(default)]
    pub tag_shrimp: Option<String>,
    /// Tag: crab.
    #[serde(default)]
    pub tag_crab: Option<String>,
    /// Tag: walnut.
    #[serde(default)]
    pub tag_walnut: Option<String>,
    /// Tag: vegetarian.
    #[serde(default)]
    pub tag_vegetarian: Option<String>,
    /// Tag: spicy.
    #[serde(default)]
    pub tag_spicy: Option<String>,
    /// "I have checked this item's allergens" (UQ5-6).
    #[serde(default)]
    pub allergens_checked: Option<String>,
}

impl ItemForm {
    /// The ticked tags, in the fixed display order (UX-G2).
    pub fn tags(&self) -> Vec<String> {
        let ticked = [
            ("egg", &self.tag_egg),
            ("milk", &self.tag_milk),
            ("wheat", &self.tag_wheat),
            ("buckwheat", &self.tag_buckwheat),
            ("peanut", &self.tag_peanut),
            ("shrimp", &self.tag_shrimp),
            ("crab", &self.tag_crab),
            ("walnut", &self.tag_walnut),
            ("vegetarian", &self.tag_vegetarian),
            ("spicy", &self.tag_spicy),
        ];
        ticked
            .iter()
            .filter(|(_, value)| value.is_some())
            .map(|(code, _)| (*code).to_string())
            .collect()
    }

    /// Whether the "allergens checked" box is ticked.
    pub fn allergens_checked(&self) -> bool {
        self.allergens_checked.is_some()
    }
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
        errors.push(FieldError::new(
            field,
            &crate::staff_text::current().fill1(crate::staff_text::current().err_required, label),
        ));
    } else if value.chars().count() > max_chars {
        errors.push(FieldError::new(
            field,
            &crate::staff_text::current().fill2(
                crate::staff_text::current().err_too_long,
                label,
                max_chars,
            ),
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
            &crate::staff_text::current().fill2(
                crate::staff_text::current().err_too_long,
                label,
                max_chars,
            ),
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
    match whole_number(raw).and_then(|value| i32::try_from(value).ok()) {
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
                &crate::staff_text::current()
                    .fill1(crate::staff_text::current().err_bad_date, label),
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
                &crate::staff_text::current()
                    .fill1(crate::staff_text::current().err_bad_time, label),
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
    let from_date = parse_window_date(
        errors,
        "available_from",
        crate::staff_text::current().msg_available_from,
        from,
    );
    let to_date = parse_window_date(
        errors,
        "available_to",
        crate::staff_text::current().msg_available_to,
        to,
    );
    if let (Some(from), Some(to)) = (from_date, to_date)
        && from > to
    {
        errors.push(FieldError::new(
            "available_to",
            crate::staff_text::current().msg_available_to_must_not_be,
        ));
    }
    let start_time = parse_window_time(
        errors,
        "available_start_time",
        crate::staff_text::current().msg_start_time,
        start,
    );
    let end_time = parse_window_time(
        errors,
        "available_end_time",
        crate::staff_text::current().msg_end_time,
        end,
    );
    if let (Some(start), Some(end)) = (start_time, end_time)
        && start == end
    {
        errors.push(FieldError::new(
            "available_end_time",
            crate::staff_text::current().msg_start_and_end_times_must,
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
    /// Short name (reskin build); None shows the full name.
    short_name: Option<String>,
    /// Category code (reskin build); None = unregistered.
    code: Option<String>,
    /// Tile colour (reskin build); None = rotation.
    color_index: Option<i32>,
}

/// Parses the tile-colour field (reskin build): blank is
/// None (the rotation colour); anything else must be a
/// palette index.
fn parse_color_index(errors: &mut Vec<FieldError>, raw: &str) -> Option<i32> {
    let raw = raw.trim();
    if raw.is_empty() {
        return None;
    }
    match raw.parse::<i32>() {
        Ok(value) if (0..12).contains(&value) => Some(value),
        _ => {
            errors.push(FieldError::new(
                "color_index",
                crate::staff_text::current().msg_choose_a_colour_from_the,
            ));
            None
        }
    }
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
        name: required_text(
            &mut errors,
            "name",
            crate::staff_text::current().msg_name,
            &form.name,
            MAX_NAME_CHARS,
        ),
        name_en: optional_text(
            &mut errors,
            "name_en",
            crate::staff_text::current().msg_english_name,
            &form.name_en,
            MAX_NAME_CHARS,
        ),
        display_order: parse_display_order(&mut errors, &form.display_order),
        is_active: form.is_active.is_some(),
        parent_id,
        short_name: optional_text(
            &mut errors,
            "short_name",
            crate::staff_text::current().msg_short_name,
            &form.short_name,
            50,
        ),
        code: optional_text(
            &mut errors,
            "code",
            crate::staff_text::current().msg_category_code,
            &form.code,
            50,
        ),
        color_index: parse_color_index(&mut errors, &form.color_index),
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
        return Ok(fail(
            errors,
            crate::staff_text::current().msg_choose_an_existing_parent_category,
        ));
    };
    if self_id == Some(parent_id) {
        return Ok(fail(
            errors,
            crate::staff_text::current().msg_a_category_cannot_be_its,
        ));
    }
    let parent = menu_repository::find_category_in_branch(pool, branch_id, parent_id).await?;
    let Some(parent) = parent else {
        return Ok(fail(
            errors,
            crate::staff_text::current().msg_choose_an_existing_parent_category,
        ));
    };
    if parent.parent_id.is_some() {
        return Ok(fail(
            errors,
            crate::staff_text::current().msg_subcategories_nest_one_level_only,
        ));
    }
    if let Some(self_id) = self_id
        && menu_repository::has_children(pool, self_id).await?
    {
        return Ok(fail(
            errors,
            crate::staff_text::current().msg_this_category_has_subcategories_and,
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
        short_name: input.short_name.as_deref(),
        code: input.code.as_deref(),
        color_index: input.color_index,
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
    let existing = menu_repository::find_category_in_branch(pool, branch_id, id)
        .await?
        .ok_or(AppError::NotFound)?;
    if existing.is_system {
        return Err(AppError::Conflict(
            crate::staff_text::current()
                .msg_the_uncategorised_category_cannot_be
                .to_string(),
        ));
    }
    let input = category_input(pool, branch_id, form, Some(id)).await?;
    let values = CategoryValues {
        name: &input.name,
        name_en: input.name_en.as_deref(),
        display_order: input.display_order,
        is_active: input.is_active,
        parent_id: input.parent_id,
        window: input.window,
        short_name: input.short_name.as_deref(),
        code: input.code.as_deref(),
        color_index: input.color_index,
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
    /// Tax class: 'standard' or 'reduced'.
    tax_class: &'static str,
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
    /// Product code (reskin build); None = unregistered.
    code: Option<String>,
    /// Barcode (reskin build); None = unregistered.
    barcode: Option<String>,
    /// Cost price in yen (reskin build); None = unset.
    cost_price_yen: Option<i64>,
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
    match whole_number(raw) {
        Some(value) if value >= 0 => Some(value),
        _ => {
            errors.push(FieldError::new(
                field,
                &crate::staff_text::current()
                    .fill1(crate::staff_text::current().err_count_or_blank, label),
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
                crate::staff_text::current().msg_choose_an_existing_category,
            ));
            0
        }
    };
    let input = ItemInput {
        category_id,
        name: required_text(
            &mut errors,
            "name",
            crate::staff_text::current().msg_name,
            &form.name,
            MAX_NAME_CHARS,
        ),
        name_en: optional_text(
            &mut errors,
            "name_en",
            crate::staff_text::current().msg_english_name,
            &form.name_en,
            MAX_NAME_CHARS,
        ),
        description: optional_text(
            &mut errors,
            "description",
            crate::staff_text::current().msg_description,
            &form.description,
            MAX_DESCRIPTION_CHARS,
        ),
        description_en: optional_text(
            &mut errors,
            "description_en",
            crate::staff_text::current().msg_english_description,
            &form.description_en,
            MAX_DESCRIPTION_CHARS,
        ),
        price_yen: match whole_number(&form.price_yen) {
            Some(value) if value >= 0 => value,
            _ => {
                errors.push(FieldError::new(
                    "price_yen",
                    crate::staff_text::current().msg_price_must_be_a_whole,
                ));
                0
            }
        },
        tax_class: match crate::models::tax::parse_class(&form.tax_class) {
            Some(class) => class,
            None => {
                errors.push(FieldError::new(
                    "tax_class",
                    crate::staff_text::current().msg_choose_a_tax_class,
                ));
                crate::models::tax::CLASS_STANDARD
            }
        },
        printer_target: match form.printer_target.trim() {
            "kitchen" => "kitchen",
            "counter" => "counter",
            _ => {
                errors.push(FieldError::new(
                    "printer_target",
                    crate::staff_text::current().msg_choose_a_printer_target,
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
                errors.push(FieldError::new(
                    "highlight",
                    crate::staff_text::current().msg_choose_a_highlight,
                ));
                ""
            }
        },
        low_stock_threshold: parse_optional_stock(
            &mut errors,
            "low_stock_threshold",
            crate::staff_text::current().msg_low_stock_threshold,
            &form.low_stock_threshold,
        ),
        initial_stock: parse_optional_stock(
            &mut errors,
            "initial_stock",
            crate::staff_text::current().msg_initial_stock,
            &form.initial_stock,
        ),
        code: optional_text(
            &mut errors,
            "code",
            crate::staff_text::current().msg_product_code,
            &form.code,
            50,
        ),
        barcode: optional_text(
            &mut errors,
            "barcode",
            crate::staff_text::current().msg_barcode,
            &form.barcode,
            100,
        ),
        cost_price_yen: parse_optional_stock(
            &mut errors,
            "cost_price_yen",
            crate::staff_text::current().msg_cost_price,
            &form.cost_price_yen,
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
    // UQ5-6: allergens are saved only as checked information.
    if !form.allergens_checked()
        && form
            .tags()
            .iter()
            .any(|tag| crate::models::menu::is_allergen(tag))
    {
        errors.push(FieldError::new(
            "allergens_checked",
            crate::staff_text::current().item_tags_need_check,
        ));
    }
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
        tax_class: input.tax_class,
        printer_target: input.printer_target,
        is_sold_out: input.is_sold_out,
        is_active: input.is_active,
        display_order: input.display_order,
        highlight: input.highlight,
        window: input.window,
        low_stock_threshold: input.low_stock_threshold,
        initial_stock: input.initial_stock,
        code: input.code.as_deref(),
        barcode: input.barcode.as_deref(),
        cost_price_yen: input.cost_price_yen,
    };
    // One transaction: the item and its initial-stock
    // movement land together or not at all (W6).
    let mut tx = pool.begin().await?;
    let id = menu_repository::insert_item(&mut tx, branch_id, &values, staff_id).await?;
    menu_repository::set_item_tags(
        &mut tx,
        branch_id,
        id,
        &form.tags(),
        form.allergens_checked(),
    )
    .await?;
    if let Some(initial) = input.initial_stock {
        crate::repositories::stock_repository::insert_movement(
            &mut tx,
            id,
            branch_id,
            initial,
            "adjust",
            Some(crate::staff_text::current().msg_initial_stock),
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
        tax_class: input.tax_class,
        printer_target: input.printer_target,
        is_sold_out: input.is_sold_out,
        is_active: input.is_active,
        display_order: input.display_order,
        highlight: input.highlight,
        window: input.window,
        low_stock_threshold: input.low_stock_threshold,
        initial_stock: None,
        code: input.code.as_deref(),
        barcode: input.barcode.as_deref(),
        cost_price_yen: input.cost_price_yen,
    };
    let stamp = crate::services::form_ticket_service::expected_stamp(expected)?;
    let mut conn = pool.acquire().await?;
    let rows =
        menu_repository::update_item(&mut conn, branch_id, id, &values, staff_id, stamp).await?;
    if rows == 0 && expected.is_some() {
        return Err(crate::services::form_ticket_service::stale_conflict());
    }
    menu_repository::set_item_tags(
        &mut conn,
        branch_id,
        id,
        &form.tags(),
        form.allergens_checked(),
    )
    .await?;
    Ok(())
}

/// A checkbox value as the forms submit it: the boxes
/// carry value="1" (the house form pattern); "on" (a
/// bare checkbox) and "true" count as checked too.
fn bulk_checked(value: &str) -> bool {
    matches!(value.trim(), "1" | "on" | "true")
}

/// Reads one field of a multi-row form submission (the
/// category registration screen and the item quick
/// register post indexed fields, `row_3_name` style);
/// a missing key reads as blank.
fn bulk_field<'a>(fields: &'a HashMap<String, String>, key: &str) -> &'a str {
    fields.get(key).map(String::as_str).unwrap_or("")
}

/// What the category bulk save did (reskin build), for
/// the controller's audit entries: (id, name) per change.
pub struct CategoryBulkOutcome {
    /// Newly created categories.
    pub created: Vec<(i64, String)>,
    /// Updated categories.
    pub updated: Vec<(i64, String)>,
    /// Deleted categories.
    pub deleted: Vec<(i64, String)>,
}

/// One row of the category sheet as it was posted: the text
/// exactly as typed, so a refused save can show it again.
#[derive(Debug, Clone, Default)]
pub struct CategorySheetRow {
    /// The category's ID; `None` for an added row.
    pub id: Option<i64>,
    /// Name, as typed.
    pub name: String,
    /// English name, as typed.
    pub name_en: String,
    /// Short name, as typed.
    pub short_name: String,
    /// Category code, as typed.
    pub code: String,
    /// Colour select value ("" = rotation).
    pub color: String,
    /// Display order, as typed.
    pub order: String,
    /// The visible box.
    pub active: bool,
    /// Marked for deletion on this save.
    pub delete: bool,
    /// The version of the row the sheet was opened with
    /// (its field digest); "" for an added row.
    pub was: String,
}

impl CategorySheetRow {
    /// A stored category as a sheet row nobody has touched.
    pub fn stored(category: &crate::models::menu::MenuCategory) -> Self {
        let mut row = Self {
            id: Some(category.id),
            name: category.name.clone(),
            name_en: category.name_en.clone().unwrap_or_default(),
            short_name: category.short_name.clone().unwrap_or_default(),
            code: category.code.clone().unwrap_or_default(),
            color: category
                .color_index
                .map(|color| color.to_string())
                .unwrap_or_default(),
            order: category.display_order.to_string(),
            active: category.is_active,
            delete: false,
            was: String::new(),
        };
        row.was = row.version();
        row
    }

    /// Whether the person changed anything on this row.
    pub fn touched(&self) -> bool {
        self.delete || self.id.is_none() || self.version() != self.was
    }

    /// A digest of the row's own fields. It is the sheet's
    /// loaded version: equal to the posted `was` means the
    /// person left the row alone, and a stored row whose digest
    /// differs from `was` was changed by someone else meanwhile.
    /// Only fields this sheet edits count, so a change made
    /// elsewhere (a parent, a window) never refuses it.
    fn version(&self) -> String {
        let order = whole_number(&self.order)
            .map(|value| value.to_string())
            .unwrap_or_else(|| self.order.trim().to_string());
        let fields = [
            self.name.trim(),
            self.name_en.trim(),
            self.short_name.trim(),
            self.code.trim(),
            self.color.trim(),
            if order.is_empty() { "0" } else { &order },
            if self.active { "1" } else { "0" },
        ]
        .join("\u{1f}");
        Sha256::digest(fields.as_bytes())
            .iter()
            .take(16)
            .map(|byte| format!("{byte:02x}"))
            .collect()
    }

    /// Where this row and the stored one differ, in words with
    /// the stored values: what a colleague's change looks like
    /// to the person whose save it refused.
    fn stored_differences(&self, stored: &Self) -> String {
        let text = crate::staff_text::current();
        let mut parts = Vec::new();
        for (label, typed, now) in [
            (text.msg_name, &self.name, &stored.name),
            (text.msg_english_name, &self.name_en, &stored.name_en),
            (text.msg_short_name, &self.short_name, &stored.short_name),
            (text.msg_category_code, &self.code, &stored.code),
            (text.ui_order, &self.order, &stored.order),
        ] {
            if typed.trim() != now.trim() {
                let now = if now.trim().is_empty() {
                    text.stale_blank
                } else {
                    now.trim()
                };
                parts.push(format!("{label}: {now}"));
            }
        }
        if self.color != stored.color {
            parts.push(text.cat_colour.to_string());
        }
        if self.active != stored.active {
            parts.push(format!(
                "{}: {}",
                text.cat_visible,
                if stored.active {
                    text.items_status_active
                } else {
                    text.items_status_inactive
                }
            ));
        }
        parts.join(" / ")
    }
}

/// The posted sheet's rows, in field-index order. `row_count`
/// is the sheet's own counter; a crafted number larger than the
/// posted fields can fill is cut to them.
pub fn category_sheet_rows(fields: &HashMap<String, String>) -> Vec<CategorySheetRow> {
    let row_count: usize = bulk_field(fields, "row_count").trim().parse().unwrap_or(0);
    (0..row_count.min(fields.len()))
        .map(|i| {
            let at = |key: &str| bulk_field(fields, &format!("row_{i}_{key}")).to_string();
            let id = at("id");
            CategorySheetRow {
                // An ID that is not one reads as a category that
                // is gone, never as a new row.
                id: (!id.trim().is_empty()).then(|| id.trim().parse::<i64>().unwrap_or(0)),
                name: at("name"),
                name_en: at("name_en"),
                short_name: at("short_name"),
                code: at("code"),
                color: at("color"),
                order: at("order"),
                active: bulk_checked(&at("active")),
                delete: bulk_checked(&at("delete")),
                was: at("was"),
            }
        })
        .collect()
}

/// Why the sheet was not saved. Row numbers are indexes into
/// the posted rows.
#[derive(Debug, Default)]
pub struct CategorySheetRefusal {
    /// One message per failing row.
    pub errors: Vec<(usize, String)>,
    /// The rows someone else changed or deleted after the sheet
    /// was opened: shown again against the current record, so
    /// saving once more is a decision, not an accident.
    pub stale: Vec<usize>,
}

/// The outcome of a sheet save.
pub enum CategorySheetSave {
    /// Everything was written.
    Saved(CategoryBulkOutcome),
    /// Nothing was written.
    Refused(CategorySheetRefusal),
}

/// The checked values of one row about to be written.
struct CategorySheetValues {
    /// Trimmed name.
    name: String,
    /// Trimmed English name, when given.
    name_en: Option<String>,
    /// Trimmed short name, when given.
    short_name: Option<String>,
    /// Trimmed code, when given.
    code: Option<String>,
    /// Palette index; None = rotation.
    color_index: Option<i32>,
    /// Parsed display order.
    display_order: i32,
}

/// Checks one row's typed fields.
fn category_sheet_values(row: &CategorySheetRow) -> Result<CategorySheetValues, String> {
    let mut errors: Vec<FieldError> = Vec::new();
    let text = crate::staff_text::current();
    let values = CategorySheetValues {
        name: required_text(
            &mut errors,
            "name",
            text.msg_name,
            &row.name,
            MAX_NAME_CHARS,
        ),
        name_en: optional_text(
            &mut errors,
            "name_en",
            text.msg_english_name,
            &row.name_en,
            MAX_NAME_CHARS,
        ),
        short_name: optional_text(
            &mut errors,
            "short_name",
            text.msg_short_name,
            &row.short_name,
            50,
        ),
        code: optional_text(&mut errors, "code", text.msg_category_code, &row.code, 50),
        color_index: parse_color_index(&mut errors, &row.color),
        display_order: parse_display_order(&mut errors, &row.order),
    };
    if errors.is_empty() {
        Ok(values)
    } else {
        Err(errors
            .into_iter()
            .map(|error| error.message)
            .collect::<Vec<_>>()
            .join(" "))
    }
}

/// Saves the whole category registration screen at once
/// (reskin build): every changed row is checked
/// before anything is written, then the deletions, updates and
/// inserts land in one transaction (items of a deleted category
/// move to the branch's uncategorised one, its subcategories
/// lift to top level). Only the rows the person changed are
/// written: a row left alone keeps whatever a colleague saved
/// meanwhile, and a changed row that a colleague also changed
/// refuses the save and is named. A row's parent and
/// availability window are NOT this screen's fields — updates
/// keep the stored ones; the full edit page owns them.
pub async fn save_categories_bulk(
    pool: &PgPool,
    branch_id: i64,
    rows: &[CategorySheetRow],
    staff_id: i64,
) -> Result<CategorySheetSave, AppError> {
    let existing = menu_repository::list_categories(pool, branch_id).await?;
    let system_ids: Vec<i64> = existing
        .iter()
        .filter(|category| category.is_system)
        .map(|category| category.id)
        .collect();
    let is_system = |row: &CategorySheetRow| row.id.is_some_and(|id| system_ids.contains(&id));
    let mut refusal = CategorySheetRefusal::default();
    let mut writes: Vec<(usize, &CategorySheetRow, CategorySheetValues)> = Vec::new();
    let mut deletes: Vec<(usize, &CategorySheetRow)> = Vec::new();
    let mut seen_ids: Vec<i64> = Vec::new();
    for (i, row) in rows.iter().enumerate() {
        if let Some(id) = row.id {
            if seen_ids.contains(&id) {
                refusal
                    .errors
                    .push((i, crate::staff_text::current().cat_sheet_twice.to_string()));
                continue;
            }
            seen_ids.push(id);
        }
        // The system category's row is display-only on this
        // screen: a save never renames, reorders, deactivates or
        // deletes it.
        if is_system(row) {
            if row.delete {
                refusal.errors.push((
                    i,
                    crate::staff_text::current()
                        .cat_system_no_delete
                        .to_string(),
                ));
            }
            continue;
        }
        if !row.touched() {
            continue;
        }
        if row.delete {
            if row.id.is_some() {
                deletes.push((i, row));
            }
            continue;
        }
        match category_sheet_values(row) {
            Ok(values) => writes.push((i, row, values)),
            Err(message) => refusal.errors.push((i, message)),
        }
    }
    if !refusal.errors.is_empty() {
        return Ok(CategorySheetSave::Refused(refusal));
    }
    let mut tx = pool.begin().await?;
    let mut ids: Vec<i64> = writes
        .iter()
        .filter_map(|(_, row, _)| row.id)
        .chain(deletes.iter().filter_map(|(_, row)| row.id))
        .collect();
    ids.sort_unstable();
    let locked: HashMap<i64, crate::models::menu::MenuCategory> =
        menu_repository::lock_categories(&mut tx, branch_id, &ids)
            .await?
            .into_iter()
            .map(|category| (category.id, category))
            .collect();
    // A category already deleted needs no second deletion.
    deletes.retain(|(_, row)| row.id.is_some_and(|id| locked.contains_key(&id)));
    for (i, row) in writes
        .iter()
        .map(|(i, row, _)| (*i, *row))
        .chain(deletes.iter().map(|(i, row)| (*i, *row)))
    {
        let Some(id) = row.id else {
            continue;
        };
        let text = crate::staff_text::current();
        match locked.get(&id).map(CategorySheetRow::stored) {
            Some(stored) if stored.was == row.was => {}
            Some(stored) => {
                let differences = row.stored_differences(&stored);
                refusal.stale.push(i);
                refusal.errors.push((
                    i,
                    if differences.is_empty() {
                        text.cat_sheet_changed.to_string()
                    } else {
                        text.fill1(text.cat_sheet_changed_to, differences)
                    },
                ));
            }
            None => {
                refusal.stale.push(i);
                refusal.errors.push((i, text.cat_sheet_gone.to_string()));
            }
        }
    }
    if !refusal.errors.is_empty() {
        refusal.errors.sort_by_key(|(i, _)| *i);
        return Ok(CategorySheetSave::Refused(refusal));
    }
    let mut outcome = CategoryBulkOutcome {
        created: Vec::new(),
        updated: Vec::new(),
        deleted: Vec::new(),
    };
    let mut deleted_ids: Vec<i64> = Vec::new();
    for (_, row) in &deletes {
        let Some(category) = row.id.and_then(|id| locked.get(&id)) else {
            continue;
        };
        menu_repository::delete_category(&mut tx, branch_id, category.id, staff_id).await?;
        deleted_ids.push(category.id);
        outcome.deleted.push((category.id, category.name.clone()));
    }
    for (_, row, values) in &writes {
        let stored = row.id.and_then(|id| locked.get(&id));
        let values = CategoryValues {
            name: &values.name,
            name_en: values.name_en.as_deref(),
            display_order: values.display_order,
            is_active: row.active,
            // A parent deleted by this same save has already let
            // its subcategories go to the top level.
            parent_id: stored
                .and_then(|category| category.parent_id)
                .filter(|parent| !deleted_ids.contains(parent)),
            window: stored.map(|category| category.window()).unwrap_or_default(),
            short_name: values.short_name.as_deref(),
            code: values.code.as_deref(),
            color_index: values.color_index,
        };
        match stored {
            Some(category) => {
                menu_repository::update_category(
                    &mut tx,
                    branch_id,
                    category.id,
                    &values,
                    staff_id,
                    None,
                )
                .await?;
                outcome.updated.push((category.id, values.name.to_string()));
            }
            None => {
                let id =
                    menu_repository::insert_category(&mut tx, branch_id, &values, staff_id).await?;
                outcome.created.push((id, values.name.to_string()));
            }
        }
    }
    tx.commit().await?;
    Ok(CategorySheetSave::Saved(outcome))
}

/// What the item quick register created (reskin build).
pub struct QuickRegisterOutcome {
    /// The created items: (id, name) per row.
    pub created: Vec<(i64, String)>,
}

/// One quick-register row as it was posted, for the refused
/// form: everything typed is shown again.
#[derive(Debug, Clone, Default)]
pub struct QuickRegisterRow {
    /// Name, as typed.
    pub name: String,
    /// Price, as typed.
    pub price: String,
    /// Tax-class select value.
    pub tax: String,
    /// Category select value.
    pub category: String,
}

/// The posted quick-register rows, in order.
pub fn quick_register_rows(fields: &HashMap<String, String>) -> Vec<QuickRegisterRow> {
    let row_count: usize = bulk_field(fields, "qrow_count").trim().parse().unwrap_or(0);
    (0..row_count.min(fields.len()))
        .map(|i| {
            let at = |key: &str| bulk_field(fields, &format!("q_{key}_{i}")).to_string();
            QuickRegisterRow {
                name: at("name"),
                price: at("price"),
                tax: at("tax"),
                category: at("category"),
            }
        })
        .collect()
}

/// The outcome of a quick register.
pub enum QuickRegisterSave {
    /// Every filled row was registered.
    Saved(QuickRegisterOutcome),
    /// Nothing was registered: one message per failing row, by
    /// row index; an empty list when no row was filled in.
    Refused(Vec<(usize, String)>),
}

/// Registers several items at once (reskin build,
/// spreadsheet shape): rows of name / price / tax class /
/// category, validated together and inserted in one
/// transaction with the standard defaults (kitchen
/// printer, active, no window, untracked stock). Detail
/// (options, windows, stock, codes) is the full editor's
/// job. A row with neither a name nor a price is an
/// untouched row and is skipped: the category select
/// always submits a value from the browser, so it cannot
/// mark a row as used, and its value is ignored for
/// skipped rows. A row with any content but no name is
/// a validation error, as is a sheet with no usable
/// rows at all.
pub async fn quick_register_items(
    pool: &PgPool,
    branch_id: i64,
    posted: &[QuickRegisterRow],
    staff_id: i64,
) -> Result<QuickRegisterSave, AppError> {
    let mut errors: Vec<(usize, String)> = Vec::new();
    struct Row {
        category_id: i64,
        name: String,
        price_yen: i64,
        tax_class: &'static str,
    }
    let mut rows: Vec<Row> = Vec::new();
    for (i, posted_row) in posted.iter().enumerate() {
        let QuickRegisterRow {
            name,
            price,
            tax,
            category,
        } = posted_row;
        if name.trim().is_empty() && price.trim().is_empty() {
            continue;
        }
        let mut row_errors: Vec<FieldError> = Vec::new();
        let name = required_text(
            &mut row_errors,
            "name",
            crate::staff_text::current().msg_name,
            name,
            MAX_NAME_CHARS,
        );
        let price_yen = match whole_number(price) {
            Some(value) if value >= 0 => value,
            _ => {
                row_errors.push(FieldError::new(
                    "price_yen",
                    crate::staff_text::current().msg_price_must_be_a_whole,
                ));
                0
            }
        };
        let tax_class = match crate::models::tax::parse_class(tax) {
            Some(class) => class,
            None => {
                row_errors.push(FieldError::new(
                    "tax_class",
                    crate::staff_text::current().msg_choose_a_tax_class,
                ));
                crate::models::tax::CLASS_STANDARD
            }
        };
        let category_id = match category.trim().parse::<i64>() {
            Ok(id)
                if menu_repository::find_category_in_branch(pool, branch_id, id)
                    .await?
                    .is_some() =>
            {
                id
            }
            _ => {
                row_errors.push(FieldError::new(
                    "category_id",
                    crate::staff_text::current().msg_choose_an_existing_category,
                ));
                0
            }
        };
        if !row_errors.is_empty() {
            errors.push((
                i,
                row_errors
                    .into_iter()
                    .map(|error| error.message)
                    .collect::<Vec<_>>()
                    .join(" "),
            ));
        }
        rows.push(Row {
            category_id,
            name,
            price_yen,
            tax_class,
        });
    }
    if rows.is_empty() || !errors.is_empty() {
        return Ok(QuickRegisterSave::Refused(errors));
    }
    let mut tx = pool.begin().await?;
    let mut created = Vec::new();
    for row in &rows {
        let values = ItemValues {
            category_id: row.category_id,
            name: &row.name,
            name_en: None,
            description: None,
            description_en: None,
            price_yen: row.price_yen,
            tax_class: row.tax_class,
            printer_target: "kitchen",
            is_sold_out: false,
            is_active: true,
            display_order: 0,
            highlight: "",
            window: AvailabilityWindow::default(),
            low_stock_threshold: None,
            initial_stock: None,
            code: None,
            barcode: None,
            cost_price_yen: None,
        };
        let id = menu_repository::insert_item(&mut tx, branch_id, &values, staff_id).await?;
        created.push((id, row.name.clone()));
    }
    tx.commit().await?;
    Ok(QuickRegisterSave::Saved(QuickRegisterOutcome { created }))
}
