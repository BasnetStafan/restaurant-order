//! Option persistence: the registry (groups and values)
//! and the item attachments (Phase D). Customer reads go
//! through the attachments, so an item offers exactly the
//! groups attached to it, in attachment order.

use std::collections::HashMap;

use chrono::{DateTime, Utc};
use sqlx::PgPool;

use crate::error::AppError;
use crate::models::options::{OptionGroup, OptionGroupWithValues, OptionValue};

const GROUP_COLUMNS: &str = "id, name, name_en, selection_kind, min_select, max_select, \
    created_at, updated_at";
const VALUE_COLUMNS: &str = "id, group_id, name, name_en, price_delta_yen, \
    display_order, is_active, created_at, updated_at";
/// GROUP_COLUMNS qualified for the attachment joins (both
/// tables carry created_at there).
const GROUP_COLUMNS_G: &str = "g.id, g.name, g.name_en, g.selection_kind, g.min_select, \
    g.max_select, g.created_at, g.updated_at";

/// Every group attached to one item, each with its
/// values, in attachment display order. `active_values_only`
/// narrows values to the ones a customer may pick (the
/// staff editor sees all).
pub async fn list_for_item(
    pool: &PgPool,
    item_id: i64,
    active_values_only: bool,
) -> Result<Vec<OptionGroupWithValues>, AppError> {
    let rows = sqlx::query_as::<_, AttachedGroupRow>(&format!(
        "SELECT {GROUP_COLUMNS_G}, a.is_required FROM option_groups g \
         JOIN item_option_attachments a ON a.group_id = g.id \
         WHERE a.item_id = $1 ORDER BY a.display_order, g.id"
    ))
    .bind(item_id)
    .fetch_all(pool)
    .await?;
    let mut result = Vec::new();
    for row in rows {
        let values = list_values(pool, row.group.id, active_values_only).await?;
        result.push(OptionGroupWithValues {
            group: row.group,
            values,
            is_required: row.is_required,
        });
    }
    Ok(result)
}

/// One attached group row: the group plus its attachment's
/// required flag (W5).
#[derive(sqlx::FromRow)]
struct AttachedGroupRow {
    /// The attached registry group.
    #[sqlx(flatten)]
    group: OptionGroup,
    /// Whether a pick is required on this item.
    is_required: bool,
}

/// The IDs of items that carry at least one attached
/// group (the menu cards offer these through the item
/// page, the EC "choose options" pattern, instead of a
/// quick add).
pub async fn item_ids_with_options(pool: &PgPool) -> Result<Vec<i64>, AppError> {
    let ids =
        sqlx::query_scalar("SELECT DISTINCT item_id FROM item_option_attachments ORDER BY item_id")
            .fetch_all(pool)
            .await?;
    Ok(ids)
}

// ---------------------------------------------------------------------
// The registry.

/// Every registered group, in name order (the registry
/// list and the attach pickers).
pub async fn list_groups(pool: &PgPool) -> Result<Vec<OptionGroup>, AppError> {
    let groups = sqlx::query_as::<_, OptionGroup>(&format!(
        "SELECT {GROUP_COLUMNS} FROM option_groups ORDER BY name, id"
    ))
    .fetch_all(pool)
    .await?;
    Ok(groups)
}

/// One registry group by ID.
pub async fn find_group(pool: &PgPool, id: i64) -> Result<Option<OptionGroup>, AppError> {
    let group = sqlx::query_as::<_, OptionGroup>(&format!(
        "SELECT {GROUP_COLUMNS} FROM option_groups WHERE id = $1"
    ))
    .bind(id)
    .fetch_optional(pool)
    .await?;
    Ok(group)
}

/// Inserts one registry group; returns its new ID.
pub async fn insert_group(
    pool: &PgPool,
    name: &str,
    name_en: Option<&str>,
    rules: &GroupRules,
    updated_by: i64,
) -> Result<i64, AppError> {
    let id: i64 = sqlx::query_scalar(
        "INSERT INTO option_groups (name, name_en, selection_kind, min_select, max_select, \
         updated_by) VALUES ($1, $2, $3, $4, $5, $6) RETURNING id",
    )
    .bind(name)
    .bind(name_en)
    .bind(rules.selection_kind)
    .bind(rules.min_select)
    .bind(rules.max_select)
    .bind(updated_by)
    .fetch_one(pool)
    .await?;
    Ok(id)
}

/// A group's selection rules (W5): the kind plus the
/// optional min/max pick counts (multi groups only; a
/// single group stores NULL limits — the service
/// normalises before it reaches here).
pub struct GroupRules {
    /// "single" or "multi".
    pub selection_kind: &'static str,
    /// Minimum picks for a multi group; None = default.
    pub min_select: Option<i32>,
    /// Maximum picks for a multi group; None = unbounded.
    pub max_select: Option<i32>,
}

/// Updates one registry group's names.
pub async fn update_group(
    pool: &PgPool,
    id: i64,
    name: &str,
    name_en: Option<&str>,
    rules: &GroupRules,
    updated_by: i64,
    expected: Option<DateTime<Utc>>,
) -> Result<u64, AppError> {
    // The form-ticket guard (docs/LOCKING_INVENTORY.md):
    // with `expected`, the stamp rides the WHERE.
    let rows = sqlx::query(
        "UPDATE option_groups SET name = $1, name_en = $2, updated_by = $3, \
         selection_kind = $6, min_select = $7, max_select = $8 \
         WHERE id = $4 AND ($5::timestamptz IS NULL OR updated_at = $5)",
    )
    .bind(name)
    .bind(name_en)
    .bind(updated_by)
    .bind(id)
    .bind(expected)
    .bind(rules.selection_kind)
    .bind(rules.min_select)
    .bind(rules.max_select)
    .execute(pool)
    .await?
    .rows_affected();
    Ok(rows)
}

/// Deletes one registry group (its values cascade; the
/// service refuses while items still attach it).
pub async fn delete_group(pool: &PgPool, id: i64) -> Result<(), AppError> {
    sqlx::query("DELETE FROM option_groups WHERE id = $1")
        .bind(id)
        .execute(pool)
        .await?;
    Ok(())
}

/// How many values a group carries.
pub async fn value_count(pool: &PgPool, group_id: i64) -> Result<i64, AppError> {
    let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM option_values WHERE group_id = $1")
        .bind(group_id)
        .fetch_one(pool)
        .await?;
    Ok(count)
}

/// How many items a group is attached to.
/// Every attachment count by group, in ONE grouped query
/// (D8; the registry list asked per group before).
pub async fn attachment_counts(pool: &PgPool) -> Result<Vec<(i64, i64)>, AppError> {
    let rows: Vec<(i64, i64)> =
        sqlx::query_as("SELECT group_id, COUNT(*) FROM item_option_attachments GROUP BY group_id")
            .fetch_all(pool)
            .await?;
    Ok(rows)
}

/// Every option value's (group, name, delta) in registry
/// display order, in ONE query (D8) — the registry list
/// builds its per-group summary lines from these rows.
pub async fn all_value_summaries(pool: &PgPool) -> Result<Vec<(i64, String, i64)>, AppError> {
    let rows: Vec<(i64, String, i64)> = sqlx::query_as(
        "SELECT group_id, name, price_delta_yen FROM option_values \
         ORDER BY group_id, display_order, id",
    )
    .fetch_all(pool)
    .await?;
    Ok(rows)
}

pub async fn attachment_count(pool: &PgPool, group_id: i64) -> Result<i64, AppError> {
    let count: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM item_option_attachments WHERE group_id = $1")
            .bind(group_id)
            .fetch_one(pool)
            .await?;
    Ok(count)
}

/// One group's values in display order.
pub async fn list_values(
    pool: &PgPool,
    group_id: i64,
    active_only: bool,
) -> Result<Vec<OptionValue>, AppError> {
    let values = sqlx::query_as::<_, OptionValue>(&format!(
        "SELECT {VALUE_COLUMNS} FROM option_values \
         WHERE group_id = $1 AND ($2 = false OR is_active) ORDER BY display_order, id"
    ))
    .bind(group_id)
    .bind(active_only)
    .fetch_all(pool)
    .await?;
    Ok(values)
}

/// One option value by ID.
pub async fn find_value(pool: &PgPool, id: i64) -> Result<Option<OptionValue>, AppError> {
    let value = sqlx::query_as::<_, OptionValue>(&format!(
        "SELECT {VALUE_COLUMNS} FROM option_values WHERE id = $1"
    ))
    .bind(id)
    .fetch_optional(pool)
    .await?;
    Ok(value)
}

/// Inserts one option value; returns its new ID.
pub async fn insert_value(
    pool: &PgPool,
    group_id: i64,
    name: &str,
    name_en: Option<&str>,
    price_delta_yen: i64,
    display_order: i32,
    updated_by: i64,
) -> Result<i64, AppError> {
    let id: i64 = sqlx::query_scalar(
        "INSERT INTO option_values \
         (group_id, name, name_en, price_delta_yen, display_order, updated_by) \
         VALUES ($1, $2, $3, $4, $5, $6) RETURNING id",
    )
    .bind(group_id)
    .bind(name)
    .bind(name_en)
    .bind(price_delta_yen)
    .bind(display_order)
    .bind(updated_by)
    .fetch_one(pool)
    .await?;
    Ok(id)
}

/// Updates one option value as long as it still stands as the
/// form last saw it; returns how many rows changed. Carts read
/// the price change live, so open carts reprice; placed orders
/// keep their own copy.
#[allow(clippy::too_many_arguments)]
pub async fn update_value(
    pool: &PgPool,
    id: i64,
    name: &str,
    name_en: Option<&str>,
    price_delta_yen: i64,
    display_order: i32,
    is_active: bool,
    updated_by: i64,
    expected: DateTime<Utc>,
) -> Result<u64, AppError> {
    let done = sqlx::query(
        "UPDATE option_values SET name = $2, name_en = $3, price_delta_yen = $4, \
         display_order = $5, is_active = $6, updated_by = $7 \
         WHERE id = $1 AND updated_at = $8",
    )
    .bind(id)
    .bind(name)
    .bind(name_en)
    .bind(price_delta_yen)
    .bind(display_order)
    .bind(is_active)
    .bind(updated_by)
    .bind(expected)
    .execute(pool)
    .await?;
    Ok(done.rows_affected())
}

/// Deletes one option value (the service refuses while a
/// live cart line references it).
pub async fn delete_value(pool: &PgPool, id: i64) -> Result<(), AppError> {
    sqlx::query("DELETE FROM option_values WHERE id = $1")
        .bind(id)
        .execute(pool)
        .await?;
    Ok(())
}

/// How many live cart lines reference a value.
pub async fn cart_reference_count(pool: &PgPool, value_id: i64) -> Result<i64, AppError> {
    let count: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM cart_line_options WHERE option_value_id = $1")
            .bind(value_id)
            .fetch_one(pool)
            .await?;
    Ok(count)
}

// ---------------------------------------------------------------------
// Attachments.

/// One attachment row: the group plus its per-item order
/// and required flag.
#[derive(sqlx::FromRow)]
struct AttachmentRow {
    /// The attached registry group.
    #[sqlx(flatten)]
    group: OptionGroup,
    /// The group's order on this item.
    display_order: i32,
    /// Whether a pick is required on this item (W5).
    is_required: bool,
}

/// The groups attached to one item as (group, display
/// order, required) triples, in display order.
pub async fn list_attachments(
    pool: &PgPool,
    item_id: i64,
) -> Result<Vec<(OptionGroup, i32, bool)>, AppError> {
    let rows = sqlx::query_as::<_, AttachmentRow>(&format!(
        "SELECT {GROUP_COLUMNS_G}, a.display_order, a.is_required FROM option_groups g \
         JOIN item_option_attachments a ON a.group_id = g.id \
         WHERE a.item_id = $1 ORDER BY a.display_order, g.id"
    ))
    .bind(item_id)
    .fetch_all(pool)
    .await?;
    Ok(rows
        .into_iter()
        .map(|row| (row.group, row.display_order, row.is_required))
        .collect())
}

/// Attaches one group to one item at a display order.
pub async fn insert_attachment(
    pool: &PgPool,
    item_id: i64,
    group_id: i64,
    display_order: i32,
    is_required: bool,
) -> Result<(), AppError> {
    sqlx::query(
        "INSERT INTO item_option_attachments (item_id, group_id, display_order, is_required) \
         VALUES ($1, $2, $3, $4)",
    )
    .bind(item_id)
    .bind(group_id)
    .bind(display_order)
    .bind(is_required)
    .execute(pool)
    .await?;
    Ok(())
}

/// Sets one attachment's required flag (W5).
pub async fn update_attachment_required(
    pool: &PgPool,
    item_id: i64,
    group_id: i64,
    is_required: bool,
) -> Result<(), AppError> {
    sqlx::query(
        "UPDATE item_option_attachments SET is_required = $1 \
         WHERE item_id = $2 AND group_id = $3",
    )
    .bind(is_required)
    .bind(item_id)
    .bind(group_id)
    .execute(pool)
    .await?;
    Ok(())
}

/// Detaches one group from one item.
pub async fn delete_attachment(pool: &PgPool, item_id: i64, group_id: i64) -> Result<(), AppError> {
    sqlx::query("DELETE FROM item_option_attachments WHERE item_id = $1 AND group_id = $2")
        .bind(item_id)
        .bind(group_id)
        .execute(pool)
        .await?;
    Ok(())
}

/// Sets one attachment's display order.
pub async fn update_attachment_order(
    pool: &PgPool,
    item_id: i64,
    group_id: i64,
    display_order: i32,
) -> Result<(), AppError> {
    sqlx::query(
        "UPDATE item_option_attachments SET display_order = $1 \
         WHERE item_id = $2 AND group_id = $3",
    )
    .bind(display_order)
    .bind(item_id)
    .bind(group_id)
    .execute(pool)
    .await?;
    Ok(())
}

/// Whether a group is attached to an item.
pub async fn is_attached(pool: &PgPool, item_id: i64, group_id: i64) -> Result<bool, AppError> {
    let count: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM item_option_attachments WHERE item_id = $1 AND group_id = $2",
    )
    .bind(item_id)
    .bind(group_id)
    .fetch_one(pool)
    .await?;
    Ok(count > 0)
}

/// The registry's English names behind chosen option values, by
/// value ID: (group, value).
pub async fn english_names(
    pool: &PgPool,
    value_ids: &[i64],
) -> Result<HashMap<i64, (Option<String>, Option<String>)>, AppError> {
    let rows: Vec<(i64, Option<String>, Option<String>)> = sqlx::query_as(
        "SELECT v.id, g.name_en, v.name_en FROM option_values v \
         JOIN option_groups g ON g.id = v.group_id WHERE v.id = ANY($1)",
    )
    .bind(value_ids)
    .fetch_all(pool)
    .await?;
    Ok(rows
        .into_iter()
        .map(|(id, group_en, value_en)| (id, (group_en, value_en)))
        .collect())
}
