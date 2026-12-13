//! Staff menu administration: form validation and persistence
//! for categories and items. Controllers render; this layer
//! decides what may be saved and returns one error per failing
//! field (English: the staff surface).

use std::collections::HashMap;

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
        price_yen: match form.price_yen.trim().parse::<i64>() {
            Ok(value) if value >= 0 => value,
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

/// Reads one field of a multi-row form submission (the
/// category registration screen and the item quick
/// register post indexed fields, `row_3_name` style);
/// a missing key reads as blank.
/// A checkbox value as the forms submit it: the boxes
/// carry value="1" (the house form pattern); "on" (a
/// bare checkbox) and "true" count as checked too.
fn bulk_checked(value: &str) -> bool {
    matches!(value.trim(), "1" | "on" | "true")
}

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

/// Saves the whole category registration screen at once
/// (reskin build, Airレジ shape): every row is validated
/// before anything is written, then deletions run (each
/// in the repository's own transaction: items land in
/// the branch's uncategorised category, subcategories
/// lift to top level), then updates and inserts land in
/// one transaction. A row's parent and availability
/// window are NOT this screen's fields — updates keep
/// the stored ones; the full edit page owns them.
pub async fn save_categories_bulk(
    pool: &PgPool,
    branch_id: i64,
    fields: &HashMap<String, String>,
    staff_id: i64,
) -> Result<CategoryBulkOutcome, AppError> {
    let existing = menu_repository::list_categories(pool, branch_id).await?;
    let by_id: HashMap<i64, &crate::models::menu::MenuCategory> =
        existing.iter().map(|c| (c.id, c)).collect();
    let row_count: usize = bulk_field(fields, "row_count").trim().parse().unwrap_or(0);
    let mut errors: Vec<FieldError> = Vec::new();
    struct Row {
        id: Option<i64>,
        delete: bool,
        name: String,
        name_en: Option<String>,
        short_name: Option<String>,
        code: Option<String>,
        color_index: Option<i32>,
        display_order: i32,
        is_active: bool,
    }
    let mut rows: Vec<Row> = Vec::new();
    let mut seen_ids: Vec<i64> = Vec::new();
    for i in 0..row_count {
        let at = |key: &str| bulk_field(fields, &format!("row_{i}_{key}"));
        let label = crate::staff_text::current().fill1(crate::staff_text::current().msg_row, i + 1);
        let id_raw = at("id").trim();
        let id = if id_raw.is_empty() {
            None
        } else {
            match id_raw.parse::<i64>() {
                Ok(id) if by_id.contains_key(&id) => {
                    if seen_ids.contains(&id) {
                        errors.push(FieldError::new(
                            "bulk",
                            &format!("{label}: the same category appears twice."),
                        ));
                    }
                    seen_ids.push(id);
                    Some(id)
                }
                _ => {
                    errors.push(FieldError::new(
                        "bulk",
                        &format!("{label}: unknown category."),
                    ));
                    None
                }
            }
        };
        let delete = bulk_checked(at("delete"));
        if delete {
            match id.and_then(|id| by_id.get(&id)) {
                Some(category) if category.is_system => {
                    errors.push(FieldError::new(
                        "bulk",
                        &format!("{label}: the uncategorised category cannot be deleted."),
                    ));
                }
                Some(_) => {}
                None => {
                    errors.push(FieldError::new(
                        "bulk",
                        &format!("{label}: only an existing category can be deleted."),
                    ));
                }
            }
            rows.push(Row {
                id,
                delete: true,
                name: String::new(),
                name_en: None,
                short_name: None,
                code: None,
                color_index: None,
                display_order: 0,
                is_active: false,
            });
            continue;
        }
        let mut row_errors: Vec<FieldError> = Vec::new();
        let name = required_text(
            &mut row_errors,
            "name",
            crate::staff_text::current().msg_name,
            at("name"),
            MAX_NAME_CHARS,
        );
        let name_en = optional_text(
            &mut row_errors,
            "name_en",
            crate::staff_text::current().msg_english_name,
            at("name_en"),
            MAX_NAME_CHARS,
        );
        let short_name = optional_text(
            &mut row_errors,
            "short_name",
            crate::staff_text::current().msg_short_name,
            at("short_name"),
            50,
        );
        let code = optional_text(
            &mut row_errors,
            "code",
            crate::staff_text::current().msg_category_code,
            at("code"),
            50,
        );
        let color_index = parse_color_index(&mut row_errors, at("color"));
        let display_order = parse_display_order(&mut row_errors, at("order"));
        for error in row_errors {
            errors.push(FieldError::new(
                "bulk",
                &format!("{label}: {}", error.message),
            ));
        }
        rows.push(Row {
            id,
            delete: false,
            name,
            name_en,
            short_name,
            code,
            color_index,
            display_order,
            is_active: bulk_checked(at("active")),
        });
    }
    if !errors.is_empty() {
        return Err(AppError::Validation(errors));
    }
    let mut outcome = CategoryBulkOutcome {
        created: Vec::new(),
        updated: Vec::new(),
        deleted: Vec::new(),
    };
    let mut tx = pool.begin().await?;
    for row in rows.iter().filter(|row| row.delete) {
        let id = row.id.unwrap_or(0);
        let name = by_id.get(&id).map(|c| c.name.clone()).unwrap_or_default();
        menu_repository::delete_category(&mut tx, branch_id, id, staff_id).await?;
        outcome.deleted.push((id, name));
    }
    for row in rows.iter().filter(|row| !row.delete) {
        // The system category's row is display-only on
        // this screen: a save never renames, reorders or
        // deactivates it.
        if row
            .id
            .and_then(|id| by_id.get(&id))
            .is_some_and(|category| category.is_system)
        {
            continue;
        }
        let (parent_id, window) = match row.id.and_then(|id| by_id.get(&id)) {
            Some(category) => (category.parent_id, category.window()),
            None => (None, AvailabilityWindow::default()),
        };
        let values = CategoryValues {
            name: &row.name,
            name_en: row.name_en.as_deref(),
            display_order: row.display_order,
            is_active: row.is_active,
            parent_id,
            window,
            short_name: row.short_name.as_deref(),
            code: row.code.as_deref(),
            color_index: row.color_index,
        };
        match row.id {
            Some(id) => {
                menu_repository::update_category(&mut tx, branch_id, id, &values, staff_id, None)
                    .await?;
                outcome.updated.push((id, row.name.clone()));
            }
            None => {
                let id =
                    menu_repository::insert_category(&mut tx, branch_id, &values, staff_id).await?;
                outcome.created.push((id, row.name.clone()));
            }
        }
    }
    tx.commit().await?;
    Ok(outcome)
}

/// What the item quick register created (reskin build).
pub struct QuickRegisterOutcome {
    /// The created items: (id, name) per row.
    pub created: Vec<(i64, String)>,
}

/// Registers several items at once (reskin build,
/// Airレジ shape): rows of name / price / tax class /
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
    fields: &HashMap<String, String>,
    staff_id: i64,
) -> Result<QuickRegisterOutcome, AppError> {
    let row_count: usize = bulk_field(fields, "qrow_count").trim().parse().unwrap_or(0);
    let mut errors: Vec<FieldError> = Vec::new();
    struct Row {
        category_id: i64,
        name: String,
        price_yen: i64,
        tax_class: &'static str,
    }
    let mut rows: Vec<Row> = Vec::new();
    for i in 0..row_count {
        let at = |key: &str| bulk_field(fields, &format!("q_{key}_{i}"));
        let (name, price, tax, category) = (at("name"), at("price"), at("tax"), at("category"));
        if name.trim().is_empty() && price.trim().is_empty() {
            continue;
        }
        let label = crate::staff_text::current().fill1(crate::staff_text::current().msg_row, i + 1);
        let mut row_errors: Vec<FieldError> = Vec::new();
        let name = required_text(
            &mut row_errors,
            "name",
            crate::staff_text::current().msg_name,
            name,
            MAX_NAME_CHARS,
        );
        let price_yen = match price.trim().parse::<i64>() {
            Ok(value) if value >= 0 => value,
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
        for error in row_errors {
            errors.push(FieldError::new(
                "quick",
                &format!("{label}: {}", error.message),
            ));
        }
        rows.push(Row {
            category_id,
            name,
            price_yen,
            tax_class,
        });
    }
    if rows.is_empty() && errors.is_empty() {
        errors.push(FieldError::new(
            "quick",
            crate::staff_text::current().msg_enter_at_least_one_item,
        ));
    }
    if !errors.is_empty() {
        return Err(AppError::Validation(errors));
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
    Ok(QuickRegisterOutcome { created })
}
