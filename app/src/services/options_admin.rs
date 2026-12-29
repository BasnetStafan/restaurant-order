//! Staff option administration (Phase D): the registry
//! (groups + values, registered once) and the attachments
//! (which groups an item offers, in which order).
//! Validation mirrors the catalog services: per-field
//! errors, typed input kept on refusal.

use serde::Deserialize;
use sqlx::PgPool;

use crate::error::AppError;
use crate::repositories::{menu_repository, options_repository};
use crate::validation::FieldError;

/// The registry-group create/edit form.
#[derive(Debug, Deserialize)]
pub struct OptionGroupForm {
    /// The one-time form ticket (edit form only; empty
    /// on create — docs/LOCKING_INVENTORY.md).
    #[serde(default)]
    pub form_ticket: String,
    /// Group name as registered (Japanese).
    pub name: String,
    /// Optional English name.
    pub name_en: String,
    /// Selection kind (W5): "single" or "multi"; absent
    /// (older posts) means "single".
    #[serde(default)]
    pub selection_kind: String,
    /// Minimum picks for a multi group (W5), blank = the
    /// required flag's default.
    #[serde(default)]
    pub min_select: String,
    /// Maximum picks for a multi group (W5), blank =
    /// unbounded.
    #[serde(default)]
    pub max_select: String,
}

/// The option-value create form.
#[derive(Debug, Deserialize)]
pub struct OptionValueForm {
    /// Value name as registered (Japanese).
    pub name: String,
    /// Optional English name.
    pub name_en: String,
    /// Signed price delta in whole yen, typed as text
    /// (may be negative; blank means 0).
    pub price_delta_yen: String,
    /// Display order, typed as text and parsed here.
    pub display_order: String,
}

/// The edit form of one registered value (its table row).
#[derive(Debug, Clone, Default, Deserialize)]
pub struct OptionValueEditForm {
    /// The value's `updated_at` when the row was shown, as
    /// epoch microseconds.
    #[serde(default)]
    pub stamp: String,
    /// Value name (Japanese).
    #[serde(default)]
    pub name: String,
    /// Optional English name.
    #[serde(default)]
    pub name_en: String,
    /// Signed price change in yen, as typed; blank means none.
    #[serde(default)]
    pub price_delta_yen: String,
    /// Display order, as typed; blank means 0.
    #[serde(default)]
    pub display_order: String,
    /// Checkbox: present when guests can choose the value.
    pub is_active: Option<String>,
}

/// The attach form on an item's options page: one
/// registered group, chosen from the picker.
#[derive(Debug, Deserialize)]
pub struct AttachForm {
    /// The registry group to attach (from the picker).
    pub group_id: String,
    /// Display order on the item, typed as text.
    pub display_order: String,
    /// Checkbox (W5): a pick in this group is required on
    /// the item. Present when ticked; the attach form
    /// renders it ticked by default (the pre-W5 rule).
    pub is_required: Option<String>,
    /// Hidden marker the current attach form always
    /// sends (W5): its presence means an absent
    /// `is_required` checkbox was a deliberate uncheck.
    /// Without it (a pre-W5 post) the attachment keeps
    /// the historical default: required.
    #[serde(default)]
    pub is_required_marker: Option<String>,
}

/// The per-attachment required-flag form (W5).
#[derive(Debug, Deserialize)]
pub struct AttachmentRequiredForm {
    /// Checkbox: present when the group is required on
    /// the item.
    pub is_required: Option<String>,
}

/// The per-attachment display-order form.
#[derive(Debug, Deserialize)]
pub struct AttachmentOrderForm {
    /// Display order on the item, typed as text.
    pub display_order: String,
}

/// Trims a required name field.
fn required_name(errors: &mut Vec<FieldError>, raw: &str) -> String {
    let value = raw.trim().to_string();
    if value.is_empty() {
        errors.push(FieldError::new(
            "name",
            crate::staff_text::current().msg_name_is_required,
        ));
    } else if value.chars().count() > 100 {
        errors.push(FieldError::new(
            "name",
            crate::staff_text::current().msg_name_must_be_100_characters,
        ));
    }
    value
}

/// Trims an optional name field to None when blank.
fn optional_name(raw: &str) -> Option<String> {
    let value = raw.trim();
    if value.is_empty() {
        None
    } else {
        Some(value.to_string())
    }
}

/// Parses a display-order field: blank means 0.
fn parse_order(errors: &mut Vec<FieldError>, raw: &str) -> i32 {
    let raw = raw.trim();
    if raw.is_empty() {
        return 0;
    }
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

/// Parses a price-change field: blank means no change, a minus
/// sign is allowed.
fn parse_delta(errors: &mut Vec<FieldError>, raw: &str) -> i64 {
    if raw.trim().is_empty() {
        return 0;
    }
    crate::validation::whole_number(raw).unwrap_or_else(|| {
        errors.push(FieldError::new(
            "price_delta_yen",
            crate::staff_text::current().msg_price_change_must_be_a,
        ));
        0
    })
}

/// Proves the item exists before option work.
async fn require_item(pool: &PgPool, item_id: i64) -> Result<(), AppError> {
    match menu_repository::find_item(pool, item_id).await? {
        Some(_) => Ok(()),
        None => Err(AppError::NotFound),
    }
}

/// Proves the registry group exists before option work.
async fn require_group(pool: &PgPool, group_id: i64) -> Result<(), AppError> {
    match options_repository::find_group(pool, group_id).await? {
        Some(_) => Ok(()),
        None => Err(AppError::NotFound),
    }
}

/// Validates a group form's selection rules (W5,
/// workbook section 2). A `single` group stores NULL
/// limits (its bounds come from the required flag alone);
/// a `multi` group's explicit limits must be sane:
/// min >= 0, max >= 1, min <= max when both are set.
fn group_rules(
    errors: &mut Vec<FieldError>,
    form: &OptionGroupForm,
) -> options_repository::GroupRules {
    let kind = match form.selection_kind.trim() {
        "" | "single" => "single",
        "multi" => "multi",
        _ => {
            errors.push(FieldError::new(
                "selection_kind",
                crate::staff_text::current().msg_choose_a_selection_type,
            ));
            "single"
        }
    };
    if kind == "single" {
        return options_repository::GroupRules {
            selection_kind: "single",
            min_select: None,
            max_select: None,
        };
    }
    let parse_limit = |errors: &mut Vec<FieldError>,
                       field: &'static str,
                       label: &str,
                       raw: &str|
     -> Option<i32> {
        let raw = raw.trim();
        if raw.is_empty() {
            return None;
        }
        let value =
            crate::validation::whole_number(raw).and_then(|value| i32::try_from(value).ok());
        if value.is_none() {
            let text = crate::staff_text::current();
            errors.push(FieldError::new(
                field,
                &text.fill1(text.err_whole_number, label),
            ));
        }
        value
    };
    let min_select = parse_limit(
        errors,
        "min_select",
        crate::staff_text::current().msg_minimum_picks,
        &form.min_select,
    );
    let max_select = parse_limit(
        errors,
        "max_select",
        crate::staff_text::current().msg_maximum_picks,
        &form.max_select,
    );
    if let Some(min) = min_select
        && min < 0
    {
        errors.push(FieldError::new(
            "min_select",
            crate::staff_text::current().msg_minimum_picks_cannot_be_negative,
        ));
    }
    if let Some(max) = max_select
        && max < 1
    {
        errors.push(FieldError::new(
            "max_select",
            crate::staff_text::current().msg_maximum_picks_must_be_at,
        ));
    }
    if let (Some(min), Some(max)) = (min_select, max_select)
        && min > max
    {
        errors.push(FieldError::new(
            "min_select",
            crate::staff_text::current().msg_minimum_picks_cannot_exceed_maximum,
        ));
    }
    options_repository::GroupRules {
        selection_kind: "multi",
        min_select,
        max_select,
    }
}

// ---------------------------------------------------------------------
// Registry groups.

/// Creates one registry group; returns its ID.
pub async fn create_group(
    pool: &PgPool,
    form: &OptionGroupForm,
    staff_id: i64,
) -> Result<i64, AppError> {
    let mut errors = Vec::new();
    let name = required_name(&mut errors, &form.name);
    let rules = group_rules(&mut errors, form);
    if !errors.is_empty() {
        return Err(AppError::Validation(errors));
    }
    options_repository::insert_group(
        pool,
        &name,
        optional_name(&form.name_en).as_deref(),
        &rules,
        staff_id,
    )
    .await
}

/// Renames one registry group. Renaming is safe for
/// history: carts and orders snapshot names at placement.
pub async fn update_group(
    pool: &PgPool,
    group_id: i64,
    form: &OptionGroupForm,
    staff_id: i64,
    expected: Option<i64>,
) -> Result<(), AppError> {
    require_group(pool, group_id).await?;
    let mut errors = Vec::new();
    let name = required_name(&mut errors, &form.name);
    let rules = group_rules(&mut errors, form);
    if !errors.is_empty() {
        return Err(AppError::Validation(errors));
    }
    let stamp = crate::services::form_ticket_service::expected_stamp(expected)?;
    let rows = options_repository::update_group(
        pool,
        group_id,
        &name,
        optional_name(&form.name_en).as_deref(),
        &rules,
        staff_id,
        stamp,
    )
    .await?;
    if rows == 0 && expected.is_some() {
        return Err(crate::services::form_ticket_service::stale_conflict());
    }
    Ok(())
}

/// Deletes one registry group (its values cascade).
/// Refused while any item still attaches the group —
/// deleting it would silently strip the option from
/// those dishes.
pub async fn delete_group(pool: &PgPool, group_id: i64) -> Result<(), AppError> {
    require_group(pool, group_id).await?;
    let attached = options_repository::attachment_count(pool, group_id).await?;
    if attached > 0 {
        return Err(AppError::Conflict(crate::staff_text::current().fill1(
            crate::staff_text::current().msg_this_group_is_attached_to,
            attached,
        )));
    }
    options_repository::delete_group(pool, group_id).await
}

// ---------------------------------------------------------------------
// Registry values.

/// Creates one value in a registry group; returns its ID.
pub async fn create_value(
    pool: &PgPool,
    group_id: i64,
    form: &OptionValueForm,
    staff_id: i64,
) -> Result<i64, AppError> {
    require_group(pool, group_id).await?;
    let mut errors = Vec::new();
    let name = required_name(&mut errors, &form.name);
    let delta = parse_delta(&mut errors, &form.price_delta_yen);
    let display_order = parse_order(&mut errors, &form.display_order);
    if !errors.is_empty() {
        return Err(AppError::Validation(errors));
    }
    options_repository::insert_value(
        pool,
        group_id,
        &name,
        optional_name(&form.name_en).as_deref(),
        delta,
        display_order,
        staff_id,
    )
    .await
}

/// Updates one value of a registry group; returns the value as
/// it stood before. Refused as stale when somebody else changed
/// it after the row was shown.
pub async fn update_value(
    pool: &PgPool,
    group_id: i64,
    value_id: i64,
    form: &OptionValueEditForm,
    staff_id: i64,
) -> Result<crate::models::options::OptionValue, AppError> {
    let before = match options_repository::find_value(pool, value_id).await? {
        Some(value) if value.group_id == group_id => value,
        _ => return Err(AppError::NotFound),
    };
    let mut errors = Vec::new();
    let name = required_name(&mut errors, &form.name);
    let delta = parse_delta(&mut errors, &form.price_delta_yen);
    let display_order = parse_order(&mut errors, &form.display_order);
    if !errors.is_empty() {
        return Err(AppError::Validation(errors));
    }
    let Some(stamp) =
        crate::services::form_ticket_service::expected_stamp(form.stamp.trim().parse().ok())?
    else {
        return Err(crate::services::form_ticket_service::stale_conflict());
    };
    let rows = options_repository::update_value(
        pool,
        value_id,
        &name,
        optional_name(&form.name_en).as_deref(),
        delta,
        display_order,
        form.is_active.is_some(),
        staff_id,
        stamp,
    )
    .await?;
    if rows == 0 {
        return Err(crate::services::form_ticket_service::stale_conflict());
    }
    Ok(before)
}

/// Deletes one value of a registry group. Refused while a
/// live cart line references the value — the cart would
/// lose the choice it already priced.
pub async fn delete_value(pool: &PgPool, group_id: i64, value_id: i64) -> Result<(), AppError> {
    match options_repository::find_value(pool, value_id).await? {
        Some(value) if value.group_id == group_id => {}
        _ => return Err(AppError::NotFound),
    }
    let refs = options_repository::cart_reference_count(pool, value_id).await?;
    if refs > 0 {
        return Err(AppError::Conflict(
            crate::staff_text::current()
                .msg_this_value_is_in_a
                .to_string(),
        ));
    }
    options_repository::delete_value(pool, value_id).await
}

// ---------------------------------------------------------------------
// Attachments.

/// Attaches one registered group to one item.
pub async fn attach_group(pool: &PgPool, item_id: i64, form: &AttachForm) -> Result<i64, AppError> {
    require_item(pool, item_id).await?;
    let mut errors = Vec::new();
    let group_id = match form.group_id.trim().parse::<i64>() {
        Ok(id) => id,
        Err(_) => {
            errors.push(FieldError::new(
                "group_id",
                crate::staff_text::current().msg_choose_a_group_to_attach,
            ));
            0
        }
    };
    let display_order = parse_order(&mut errors, &form.display_order);
    if !errors.is_empty() {
        return Err(AppError::Validation(errors));
    }
    require_group(pool, group_id).await?;
    if options_repository::is_attached(pool, item_id, group_id).await? {
        return Err(AppError::Conflict(
            crate::staff_text::current()
                .msg_that_group_is_already_attached
                .to_string(),
        ));
    }
    options_repository::insert_attachment(
        pool,
        item_id,
        group_id,
        display_order,
        form.is_required_marker.is_none() || form.is_required.is_some(),
    )
    .await?;
    Ok(group_id)
}

/// Sets one attachment's required flag (W5).
pub async fn set_attachment_required(
    pool: &PgPool,
    item_id: i64,
    group_id: i64,
    form: &AttachmentRequiredForm,
) -> Result<(), AppError> {
    require_item(pool, item_id).await?;
    if !options_repository::is_attached(pool, item_id, group_id).await? {
        return Err(AppError::NotFound);
    }
    options_repository::update_attachment_required(
        pool,
        item_id,
        group_id,
        form.is_required.is_some(),
    )
    .await
}

/// Detaches one group from one item (the registry entry
/// itself is untouched).
pub async fn detach_group(pool: &PgPool, item_id: i64, group_id: i64) -> Result<(), AppError> {
    require_item(pool, item_id).await?;
    if !options_repository::is_attached(pool, item_id, group_id).await? {
        return Err(AppError::NotFound);
    }
    options_repository::delete_attachment(pool, item_id, group_id).await
}

/// Sets one attachment's display order on the item.
pub async fn set_attachment_order(
    pool: &PgPool,
    item_id: i64,
    group_id: i64,
    form: &AttachmentOrderForm,
) -> Result<(), AppError> {
    require_item(pool, item_id).await?;
    if !options_repository::is_attached(pool, item_id, group_id).await? {
        return Err(AppError::NotFound);
    }
    let mut errors = Vec::new();
    let display_order = parse_order(&mut errors, &form.display_order);
    if !errors.is_empty() {
        return Err(AppError::Validation(errors));
    }
    options_repository::update_attachment_order(pool, item_id, group_id, display_order).await
}
