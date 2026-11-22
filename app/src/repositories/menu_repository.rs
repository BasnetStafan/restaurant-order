//! Menu category and item persistence.

use chrono::{DateTime, Utc};
use sqlx::PgPool;

use crate::error::AppError;
use crate::models::menu::{MenuCategory, MenuItem, MenuItemListRow};

/// The editable values of one category, shared by insert and
/// update so the two paths cannot drift apart.
pub struct CategoryValues<'a> {
    /// Category name as registered (Japanese).
    pub name: &'a str,
    /// Optional English name for the dine-in toggle.
    pub name_en: Option<&'a str>,
    /// Sort key within the menu.
    pub display_order: i32,
    /// Whether the category currently shows.
    pub is_active: bool,
}

/// The editable values of one item, shared by insert and
/// update so the two paths cannot drift apart.
pub struct ItemValues<'a> {
    /// The category this item belongs to.
    pub category_id: i64,
    /// Item name as registered (Japanese).
    pub name: &'a str,
    /// Optional English name for the dine-in toggle.
    pub name_en: Option<&'a str>,
    /// Optional description as registered (Japanese).
    pub description: Option<&'a str>,
    /// Optional English description for the dine-in toggle.
    pub description_en: Option<&'a str>,
    /// Tax-inclusive price in whole yen.
    pub price_yen: i64,
    /// Consumption-tax class: 10 or 8 (percent).
    pub tax_rate: i32,
    /// Print routing: "kitchen" or "counter".
    pub printer_target: &'a str,
    /// Whether the item is marked sold out.
    pub is_sold_out: bool,
    /// Whether the item currently shows.
    pub is_active: bool,
    /// Sort key within the category.
    pub display_order: i32,
    /// Card highlight flag: "", "popular" or "recommended".
    pub highlight: &'a str,
}

/// Every category, in display order.
pub async fn list_categories(pool: &PgPool) -> Result<Vec<MenuCategory>, AppError> {
    let categories = sqlx::query_as::<_, MenuCategory>(
        "SELECT id, name, name_en, display_order, is_active, created_at, updated_at \
         FROM menu_categories ORDER BY display_order, id",
    )
    .fetch_all(pool)
    .await?;
    Ok(categories)
}

/// One category by ID.
pub async fn find_category(pool: &PgPool, id: i64) -> Result<Option<MenuCategory>, AppError> {
    let category = sqlx::query_as::<_, MenuCategory>(
        "SELECT id, name, name_en, display_order, is_active, created_at, updated_at \
         FROM menu_categories WHERE id = $1",
    )
    .bind(id)
    .fetch_optional(pool)
    .await?;
    Ok(category)
}

/// Inserts one category; returns its new ID.
pub async fn insert_category(
    pool: &PgPool,
    values: &CategoryValues<'_>,
    updated_by: i64,
) -> Result<i64, AppError> {
    let id: i64 = sqlx::query_scalar(
        "INSERT INTO menu_categories (name, name_en, display_order, is_active, updated_by) \
         VALUES ($1, $2, $3, $4, $5) RETURNING id",
    )
    .bind(values.name)
    .bind(values.name_en)
    .bind(values.display_order)
    .bind(values.is_active)
    .bind(updated_by)
    .fetch_one(pool)
    .await?;
    Ok(id)
}

/// Updates one category in place.
pub async fn update_category(
    pool: &PgPool,
    id: i64,
    values: &CategoryValues<'_>,
    updated_by: i64,
    expected: Option<DateTime<Utc>>,
) -> Result<u64, AppError> {
    // The form-ticket guard: see update_item.
    let rows = sqlx::query(
        "UPDATE menu_categories SET name = $2, name_en = $3, display_order = $4, \
         is_active = $5, updated_by = $6 WHERE id = $1 \
         AND ($7::timestamptz IS NULL OR updated_at = $7)",
    )
    .bind(id)
    .bind(values.name)
    .bind(values.name_en)
    .bind(values.display_order)
    .bind(values.is_active)
    .bind(updated_by)
    .bind(expected)
    .execute(pool)
    .await?
    .rows_affected();
    Ok(rows)
}

/// Counts menu items, for the dashboard.
pub async fn count_items(pool: &PgPool) -> Result<i64, AppError> {
    let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM menu_items")
        .fetch_one(pool)
        .await?;
    Ok(count)
}

/// Items for the staff list, in menu order, optionally narrowed
/// to one category.
/// How many items the staff items list shows under a
/// category filter (the pager's total).
/// The LIKE pattern for a name search: the term wrapped
/// in `%`, with LIKE's own wildcards in the typed text
/// escaped so a name containing `%` or `_` still matches
/// literally (F-10). None when there is no search.
fn name_search_pattern(search: Option<&str>) -> Option<String> {
    search.map(|term| {
        let escaped = term
            .replace('\\', "\\\\")
            .replace('%', "\\%")
            .replace('_', "\\_");
        format!("%{escaped}%")
    })
}

pub async fn count_items_filtered(
    pool: &PgPool,
    category_id: Option<i64>,
    search: Option<&str>,
) -> Result<i64, AppError> {
    let count: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM menu_items i
          WHERE ($1::BIGINT IS NULL OR i.category_id = $1)
            AND ($2::TEXT IS NULL OR i.name ILIKE $2 OR i.name_en ILIKE $2)",
    )
    .bind(category_id)
    .bind(name_search_pattern(search))
    .fetch_one(pool)
    .await?;
    Ok(count)
}

/// One page of the staff items list, in menu order (D6:
/// the whole menu no longer loads to show twenty rows).
pub async fn list_items_paged(
    pool: &PgPool,
    category_id: Option<i64>,
    search: Option<&str>,
    limit: i64,
    offset: i64,
) -> Result<Vec<MenuItemListRow>, AppError> {
    let items = sqlx::query_as::<_, MenuItemListRow>(
        "SELECT i.id, i.category_id, c.name AS category_name, i.name, i.name_en, \
         i.price_yen, i.tax_rate, i.printer_target, i.is_sold_out, i.is_active, \
         i.display_order \
         FROM menu_items i JOIN menu_categories c ON c.id = i.category_id \
         WHERE ($1::BIGINT IS NULL OR i.category_id = $1) \
           AND ($2::TEXT IS NULL OR i.name ILIKE $2 OR i.name_en ILIKE $2) \
         ORDER BY c.display_order, c.id, i.display_order, i.id \
         LIMIT $3 OFFSET $4",
    )
    .bind(category_id)
    .bind(name_search_pattern(search))
    .bind(limit)
    .bind(offset)
    .fetch_all(pool)
    .await?;
    Ok(items)
}

/// One item by ID.
pub async fn find_item(pool: &PgPool, id: i64) -> Result<Option<MenuItem>, AppError> {
    let item = sqlx::query_as::<_, MenuItem>(
        "SELECT id, category_id, name, name_en, description, description_en, \
         price_yen, tax_rate, printer_target, is_sold_out, is_active, image_path, \
         highlight, display_order, created_at, updated_at FROM menu_items WHERE id = $1",
    )
    .bind(id)
    .fetch_optional(pool)
    .await?;
    Ok(item)
}

/// Inserts one item; returns its new ID.
pub async fn insert_item(
    pool: &PgPool,
    values: &ItemValues<'_>,
    updated_by: i64,
) -> Result<i64, AppError> {
    let id: i64 = sqlx::query_scalar(
        "INSERT INTO menu_items (category_id, name, name_en, description, description_en, \
         price_yen, tax_rate, printer_target, is_sold_out, is_active, display_order, \
         updated_by, highlight) VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13) RETURNING id",
    )
    .bind(values.category_id)
    .bind(values.name)
    .bind(values.name_en)
    .bind(values.description)
    .bind(values.description_en)
    .bind(values.price_yen)
    .bind(values.tax_rate)
    .bind(values.printer_target)
    .bind(values.is_sold_out)
    .bind(values.is_active)
    .bind(values.display_order)
    .bind(updated_by)
    .bind(values.highlight)
    .fetch_one(pool)
    .await?;
    Ok(id)
}

/// Updates one item in place. The image path is not editable
/// in Session 1, so it is left untouched here.
pub async fn update_item(
    pool: &PgPool,
    id: i64,
    values: &ItemValues<'_>,
    updated_by: i64,
    expected: Option<DateTime<Utc>>,
) -> Result<u64, AppError> {
    // The form-ticket guard (docs/LOCKING_INVENTORY.md):
    // with `expected`, the stamp rides the WHERE — a
    // record that moved after the form was rendered
    // matches zero rows and the caller refuses as stale.
    let rows = sqlx::query(
        "UPDATE menu_items SET category_id = $2, name = $3, name_en = $4, \
         description = $5, description_en = $6, price_yen = $7, tax_rate = $8, \
         printer_target = $9, is_sold_out = $10, is_active = $11, display_order = $12, \
         updated_by = $13, highlight = $14 WHERE id = $1 \
         AND ($15::timestamptz IS NULL OR updated_at = $15)",
    )
    .bind(id)
    .bind(values.category_id)
    .bind(values.name)
    .bind(values.name_en)
    .bind(values.description)
    .bind(values.description_en)
    .bind(values.price_yen)
    .bind(values.tax_rate)
    .bind(values.printer_target)
    .bind(values.is_sold_out)
    .bind(values.is_active)
    .bind(values.display_order)
    .bind(updated_by)
    .bind(values.highlight)
    .bind(expected)
    .execute(pool)
    .await?
    .rows_affected();
    Ok(rows)
}

/// Sets (or clears) one item's image path: the image
/// upload flow's attach step, kept apart from update_item
/// so the edit form never carries the path.
pub async fn update_item_image(
    pool: &PgPool,
    id: i64,
    image_path: Option<&str>,
    updated_by: i64,
) -> Result<(), AppError> {
    sqlx::query("UPDATE menu_items SET image_path = $2, updated_by = $3 WHERE id = $1")
        .bind(id)
        .bind(image_path)
        .bind(updated_by)
        .execute(pool)
        .await?;
    Ok(())
}

/// Flips one item's sold-out flag: the floor's quick action.
pub async fn set_item_sold_out(
    pool: &PgPool,
    id: i64,
    is_sold_out: bool,
    updated_by: i64,
) -> Result<(), AppError> {
    sqlx::query("UPDATE menu_items SET is_sold_out = $2, updated_by = $3 WHERE id = $1")
        .bind(id)
        .bind(is_sold_out)
        .bind(updated_by)
        .execute(pool)
        .await?;
    Ok(())
}

/// Every active item as a full row (the customer menu needs
/// descriptions, which the staff list row omits), in menu
/// order.
pub async fn list_active_items(pool: &PgPool) -> Result<Vec<MenuItem>, AppError> {
    let items = sqlx::query_as::<_, MenuItem>(
        "SELECT i.id, i.category_id, i.name, i.name_en, i.description, \
         i.description_en, i.price_yen, i.tax_rate, i.printer_target, \
         i.is_sold_out, i.is_active, i.image_path, i.highlight, i.display_order, \
         i.created_at, i.updated_at \
         FROM menu_items i JOIN menu_categories c ON c.id = i.category_id \
         WHERE i.is_active AND c.is_active \
         ORDER BY c.display_order, c.id, i.display_order, i.id",
    )
    .fetch_all(pool)
    .await?;
    Ok(items)
}
