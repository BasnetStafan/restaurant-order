//! Menu category and item persistence.

use chrono::{DateTime, FixedOffset, Utc};
use sqlx::{PgConnection, PgPool};

use crate::error::AppError;
use crate::models::menu::{AvailabilityWindow, MenuCategory, MenuItem, MenuItemListRow};

/// The full column list of a category row, in struct order:
/// every `MenuCategory` query selects exactly these.
const CATEGORY_COLUMNS: &str = "id, branch_id, parent_id, name, name_en, display_order, \
    is_active, available_from, available_to, available_weekdays, available_start_time, \
    available_end_time, short_name, code, color_index, is_system, created_at, updated_at";

/// The full column list of an item row, in struct order:
/// every `MenuItem` query selects exactly these.
const ITEM_COLUMNS: &str = "id, category_id, branch_id, name, name_en, description, \
    description_en, price_yen, tax_class, printer_target, is_sold_out, is_active, \
    image_path, highlight, display_order, available_from, available_to, \
    available_weekdays, available_start_time, available_end_time, stock_quantity, \
    low_stock_threshold, code, barcode, cost_price_yen, diet_tags, allergens_checked, \
    created_at, updated_at";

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
    /// Parent category (W5); None is top level. Validated
    /// by the catalog service before it reaches here.
    pub parent_id: Option<i64>,
    /// Availability window (W5).
    pub window: AvailabilityWindow,
    /// Short name (reskin build); None shows the full name.
    pub short_name: Option<&'a str>,
    /// Optional category code (reskin build).
    pub code: Option<&'a str>,
    /// Stored tile colour (reskin build); None = rotation.
    pub color_index: Option<i32>,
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
    /// Consumption-tax class: 'standard' or 'reduced'.
    pub tax_class: &'a str,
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
    /// Availability window (W5).
    pub window: AvailabilityWindow,
    /// Low-stock warning level (W6); None = no warning.
    /// Written by insert and update alike (it is config).
    pub low_stock_threshold: Option<i64>,
    /// Initial stock on create (W6); None = untracked.
    /// Only the insert reads this — the update never
    /// writes stock_quantity (stock moves only through
    /// stock_movements, workbook STOCK section 5).
    pub initial_stock: Option<i64>,
    /// Product code (reskin build); None = unregistered.
    pub code: Option<&'a str>,
    /// Barcode (reskin build); None = unregistered.
    pub barcode: Option<&'a str>,
    /// Cost price in yen (reskin build); staff-only
    /// master data, never read by a money path.
    pub cost_price_yen: Option<i64>,
}

/// The staff items list's stock filter (W6): which
/// stock state a list call narrows to. The SQL clause
/// each variant adds lives in the clause builder below.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StockFilter {
    /// Tracked, threshold set, stock at or below it.
    Low,
    /// Tracked and empty (stock = 0).
    Out,
    /// Any tracked item.
    Tracked,
    /// Untracked items (stock IS NULL).
    Untracked,
}

/// The WHERE fragment a stock filter adds (static text
/// per variant — no user input reaches it).
fn stock_filter_clause(filter: Option<StockFilter>) -> &'static str {
    match filter {
        None => "",
        Some(StockFilter::Low) => {
            " AND i.stock_quantity IS NOT NULL \
            AND i.low_stock_threshold IS NOT NULL \
            AND i.stock_quantity <= i.low_stock_threshold"
        }
        Some(StockFilter::Out) => " AND i.stock_quantity = 0",
        Some(StockFilter::Tracked) => " AND i.stock_quantity IS NOT NULL",
        Some(StockFilter::Untracked) => " AND i.stock_quantity IS NULL",
    }
}

/// Every category of one branch, in display order.
pub async fn list_categories(pool: &PgPool, branch_id: i64) -> Result<Vec<MenuCategory>, AppError> {
    let categories = sqlx::query_as::<_, MenuCategory>(&format!(
        "SELECT {CATEGORY_COLUMNS} \
         FROM menu_categories WHERE branch_id = $1 ORDER BY display_order, id"
    ))
    .bind(branch_id)
    .fetch_all(pool)
    .await?;
    Ok(categories)
}

/// One category by ID.
pub async fn find_category(pool: &PgPool, id: i64) -> Result<Option<MenuCategory>, AppError> {
    let category = sqlx::query_as::<_, MenuCategory>(&format!(
        "SELECT {CATEGORY_COLUMNS} FROM menu_categories WHERE id = $1"
    ))
    .bind(id)
    .fetch_optional(pool)
    .await?;
    Ok(category)
}

/// Inserts one category; returns its new ID.
pub async fn insert_category(
    conn: &mut PgConnection,
    branch_id: i64,
    values: &CategoryValues<'_>,
    updated_by: i64,
) -> Result<i64, AppError> {
    let id: i64 = sqlx::query_scalar(
        "INSERT INTO menu_categories (branch_id, parent_id, name, name_en, display_order, \
         is_active, available_from, available_to, available_weekdays, available_start_time, \
         available_end_time, updated_by, short_name, code, color_index) \
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15) RETURNING id",
    )
    .bind(branch_id)
    .bind(values.parent_id)
    .bind(values.name)
    .bind(values.name_en)
    .bind(values.display_order)
    .bind(values.is_active)
    .bind(values.window.from)
    .bind(values.window.to)
    .bind(values.window.weekdays)
    .bind(values.window.start)
    .bind(values.window.end)
    .bind(updated_by)
    .bind(values.short_name)
    .bind(values.code)
    .bind(values.color_index)
    .fetch_one(&mut *conn)
    .await?;
    Ok(id)
}

/// Updates one category in place.
pub async fn update_category(
    conn: &mut PgConnection,
    branch_id: i64,
    id: i64,
    values: &CategoryValues<'_>,
    updated_by: i64,
    expected: Option<DateTime<Utc>>,
) -> Result<u64, AppError> {
    // The form-ticket guard: see update_item. The branch
    // predicate makes a cross-branch write a no-row
    // refusal, never a write into another branch.
    let rows = sqlx::query(
        "UPDATE menu_categories SET name = $2, name_en = $3, display_order = $4, \
         is_active = $5, updated_by = $6, parent_id = $9, available_from = $10, \
         available_to = $11, available_weekdays = $12, available_start_time = $13, \
         available_end_time = $14, short_name = $15, code = $16, color_index = $17 \
         WHERE id = $1 AND branch_id = $8 \
         AND ($7::timestamptz IS NULL OR updated_at = $7)",
    )
    .bind(id)
    .bind(values.name)
    .bind(values.name_en)
    .bind(values.display_order)
    .bind(values.is_active)
    .bind(updated_by)
    .bind(expected)
    .bind(branch_id)
    .bind(values.parent_id)
    .bind(values.window.from)
    .bind(values.window.to)
    .bind(values.window.weekdays)
    .bind(values.window.start)
    .bind(values.window.end)
    .bind(values.short_name)
    .bind(values.code)
    .bind(values.color_index)
    .execute(&mut *conn)
    .await?
    .rows_affected();
    Ok(rows)
}

/// Locks the named categories of one branch for the caller's
/// transaction, in ID order (two sheet saves then never wait on
/// each other in a circle), and returns them as they are now.
pub async fn lock_categories(
    conn: &mut PgConnection,
    branch_id: i64,
    ids: &[i64],
) -> Result<Vec<MenuCategory>, AppError> {
    let categories = sqlx::query_as::<_, MenuCategory>(&format!(
        "SELECT {CATEGORY_COLUMNS} FROM menu_categories \
         WHERE branch_id = $1 AND id = ANY($2) ORDER BY id FOR UPDATE"
    ))
    .bind(branch_id)
    .bind(ids)
    .fetch_all(&mut *conn)
    .await?;
    Ok(categories)
}

/// Counts menu items, for the dashboard.
/// The items page's stat-strip counts for one branch:
/// active items, how many of them are effectively sold
/// out (manual flag or tracked stock at zero — the
/// model's own rule), active categories, and the
/// (global) option groups.
#[derive(Debug, Default, Clone, sqlx::FromRow)]
pub struct MenuCounts {
    /// Active items in the branch.
    pub active_items: i64,
    /// Active items currently sold out.
    pub sold_out: i64,
    /// Active categories in the branch.
    pub categories: i64,
    /// Option groups (a global registry).
    pub option_groups: i64,
}

/// Loads the stat-strip counts in one round trip.
pub async fn menu_counts(pool: &PgPool, branch_id: i64) -> Result<MenuCounts, AppError> {
    let counts: MenuCounts = sqlx::query_as(
        "SELECT \
            (SELECT count(*) FROM menu_items WHERE branch_id = $1 AND is_active) AS active_items, \
            (SELECT count(*) FROM menu_items WHERE branch_id = $1 AND is_active \
                AND (is_sold_out OR stock_quantity = 0)) AS sold_out, \
            (SELECT count(*) FROM menu_categories WHERE branch_id = $1 AND is_active) AS categories, \
            (SELECT count(*) FROM option_groups) AS option_groups",
    )
    .bind(branch_id)
    .fetch_one(pool)
    .await?;
    Ok(counts)
}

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

/// The LIKE pattern for a product-code search (reskin
/// build): a PREFIX match, as Airレジ's settings search
/// does — typing the head of a code finds it. Same
/// escaping discipline as the name pattern.
fn code_search_pattern(search: Option<&str>) -> Option<String> {
    search.map(|term| {
        let escaped = term
            .replace('\\', "\\\\")
            .replace('%', "\\%")
            .replace('_', "\\_");
        format!("{escaped}%")
    })
}

/// The search predicate the staff items list shares
/// (count + page): name / English name partial, product
/// code prefix, barcode partial (reskin build).
const SEARCH_PREDICATE: &str = "($2::TEXT IS NULL OR i.name ILIKE $2 OR i.name_en ILIKE $2 \
    OR i.code ILIKE {CODE} OR i.barcode ILIKE $2)";

pub async fn count_items_filtered(
    pool: &PgPool,
    branch_id: i64,
    category_id: Option<i64>,
    search: Option<&str>,
    stock_filter: Option<StockFilter>,
) -> Result<i64, AppError> {
    let count: i64 = sqlx::query_scalar(&format!(
        "SELECT count(*) FROM menu_items i
          WHERE i.branch_id = $3
            AND ($1::BIGINT IS NULL OR i.category_id = $1
                 OR i.category_id IN (SELECT id FROM menu_categories WHERE parent_id = $1))
            AND {}{}",
        SEARCH_PREDICATE.replace("{CODE}", "$4"),
        stock_filter_clause(stock_filter)
    ))
    .bind(category_id)
    .bind(name_search_pattern(search))
    .bind(branch_id)
    .bind(code_search_pattern(search))
    .fetch_one(pool)
    .await?;
    Ok(count)
}

/// One page of the staff items list, in menu order (D6:
/// the whole menu no longer loads to show twenty rows).
pub async fn list_items_paged(
    pool: &PgPool,
    branch_id: i64,
    category_id: Option<i64>,
    search: Option<&str>,
    stock_filter: Option<StockFilter>,
    limit: i64,
    offset: i64,
) -> Result<Vec<MenuItemListRow>, AppError> {
    let items = sqlx::query_as::<_, MenuItemListRow>(&format!(
        "SELECT i.id, i.category_id, i.branch_id, c.name AS category_name, i.name, i.name_en, \
         i.price_yen, i.tax_class, i.printer_target, i.is_sold_out, i.is_active, \
         i.display_order, i.image_path, i.stock_quantity, i.low_stock_threshold, \
         p.name AS category_parent_name, \
         (i.available_from IS NOT NULL OR i.available_to IS NOT NULL \
          OR i.available_weekdays IS NOT NULL OR i.available_start_time IS NOT NULL \
          OR i.available_end_time IS NOT NULL) AS has_window \
         FROM menu_items i JOIN menu_categories c ON c.id = i.category_id \
         LEFT JOIN menu_categories p ON p.id = c.parent_id \
         WHERE i.branch_id = $5
           AND ($1::BIGINT IS NULL OR i.category_id = $1
                OR i.category_id IN (SELECT id FROM menu_categories WHERE parent_id = $1)) \
           AND {}{} \
         ORDER BY COALESCE(p.display_order, c.display_order), \
           CASE WHEN c.parent_id IS NULL THEN 0 ELSE 1 END, \
           c.display_order, c.id, i.display_order, i.id \
         LIMIT $3 OFFSET $4",
        SEARCH_PREDICATE.replace("{CODE}", "$6"),
        stock_filter_clause(stock_filter)
    ))
    .bind(category_id)
    .bind(name_search_pattern(search))
    .bind(limit)
    .bind(offset)
    .bind(branch_id)
    .bind(code_search_pattern(search))
    .fetch_all(pool)
    .await?;
    Ok(items)
}

/// One item by ID.
/// One item as a list row (joined category names and
/// the window flag), scoped to a branch: the items
/// list's in-place row swaps rebuild through here.
pub async fn find_item_list_row(
    pool: &PgPool,
    branch_id: i64,
    id: i64,
) -> Result<Option<MenuItemListRow>, AppError> {
    let row = sqlx::query_as::<_, MenuItemListRow>(
        "SELECT i.id, i.category_id, i.branch_id, c.name AS category_name, i.name, i.name_en, \
         i.price_yen, i.tax_class, i.printer_target, i.is_sold_out, i.is_active, \
         i.display_order, i.image_path, i.stock_quantity, i.low_stock_threshold, \
         p.name AS category_parent_name, \
         (i.available_from IS NOT NULL OR i.available_to IS NOT NULL \
          OR i.available_weekdays IS NOT NULL OR i.available_start_time IS NOT NULL \
          OR i.available_end_time IS NOT NULL) AS has_window \
         FROM menu_items i JOIN menu_categories c ON c.id = i.category_id \
         LEFT JOIN menu_categories p ON p.id = c.parent_id \
         WHERE i.id = $1 AND i.branch_id = $2",
    )
    .bind(id)
    .bind(branch_id)
    .fetch_optional(pool)
    .await?;
    Ok(row)
}

pub async fn find_item(pool: &PgPool, id: i64) -> Result<Option<MenuItem>, AppError> {
    let item = sqlx::query_as::<_, MenuItem>(&format!(
        "SELECT {ITEM_COLUMNS} FROM menu_items WHERE id = $1"
    ))
    .bind(id)
    .fetch_optional(pool)
    .await?;
    Ok(item)
}

/// One item by ID, scoped to a branch: an item of
/// another branch reads as absent (the customer item
/// page and the staff edit page resolve through here,
/// so a cross-branch ID is a 404, never data).
pub async fn find_item_in_branch(
    pool: &PgPool,
    branch_id: i64,
    id: i64,
) -> Result<Option<MenuItem>, AppError> {
    let item = sqlx::query_as::<_, MenuItem>(&format!(
        "SELECT {ITEM_COLUMNS} FROM menu_items WHERE id = $1 AND branch_id = $2"
    ))
    .bind(id)
    .bind(branch_id)
    .fetch_optional(pool)
    .await?;
    Ok(item)
}

/// One category by ID, scoped to a branch (the staff
/// edit page's resolution; see find_item_in_branch).
pub async fn find_category_in_branch(
    pool: &PgPool,
    branch_id: i64,
    id: i64,
) -> Result<Option<MenuCategory>, AppError> {
    let category = sqlx::query_as::<_, MenuCategory>(&format!(
        "SELECT {CATEGORY_COLUMNS} FROM menu_categories WHERE id = $1 AND branch_id = $2"
    ))
    .bind(id)
    .bind(branch_id)
    .fetch_optional(pool)
    .await?;
    Ok(category)
}

/// Inserts one item; returns its new ID. The branch is
/// the caller-validated branch of the item's category
/// (the service refuses a category of another branch),
/// stored denormalised so menu reads scope on the item
/// row alone.
pub async fn insert_item(
    conn: &mut PgConnection,
    branch_id: i64,
    values: &ItemValues<'_>,
    updated_by: i64,
) -> Result<i64, AppError> {
    let id: i64 = sqlx::query_scalar(
        "INSERT INTO menu_items (category_id, branch_id, name, name_en, description, \
         description_en, price_yen, tax_rate, printer_target, is_sold_out, is_active, \
         display_order, updated_by, highlight, available_from, available_to, \
         available_weekdays, available_start_time, available_end_time, stock_quantity, \
         low_stock_threshold, code, barcode, cost_price_yen, tax_class) \
         VALUES ($1, $14, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $15, $16, \
         $17, $18, $19, $20, $21, $22, $23, $24, $25) RETURNING id",
    )
    .bind(values.category_id)
    .bind(values.name)
    .bind(values.name_en)
    .bind(values.description)
    .bind(values.description_en)
    .bind(values.price_yen)
    .bind(crate::models::tax::legacy_rate(values.tax_class))
    .bind(values.printer_target)
    .bind(values.is_sold_out)
    .bind(values.is_active)
    .bind(values.display_order)
    .bind(updated_by)
    .bind(values.highlight)
    .bind(branch_id)
    .bind(values.window.from)
    .bind(values.window.to)
    .bind(values.window.weekdays)
    .bind(values.window.start)
    .bind(values.window.end)
    .bind(values.initial_stock)
    .bind(values.low_stock_threshold)
    .bind(values.code)
    .bind(values.barcode)
    .bind(values.cost_price_yen)
    .bind(values.tax_class)
    .fetch_one(&mut *conn)
    .await?;
    Ok(id)
}

/// Updates one item in place. The image path is not editable
/// in Session 1, so it is left untouched here.
pub async fn update_item(
    conn: &mut PgConnection,
    branch_id: i64,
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
         updated_by = $13, highlight = $14, available_from = $17, available_to = $18, \
         available_weekdays = $19, available_start_time = $20, available_end_time = $21, \
         low_stock_threshold = $22, code = $23, barcode = $24, cost_price_yen = $25, \
         tax_class = $26 \
         WHERE id = $1 AND branch_id = $16 \
         AND ($15::timestamptz IS NULL OR updated_at = $15)",
    )
    .bind(id)
    .bind(values.category_id)
    .bind(values.name)
    .bind(values.name_en)
    .bind(values.description)
    .bind(values.description_en)
    .bind(values.price_yen)
    .bind(crate::models::tax::legacy_rate(values.tax_class))
    .bind(values.printer_target)
    .bind(values.is_sold_out)
    .bind(values.is_active)
    .bind(values.display_order)
    .bind(updated_by)
    .bind(values.highlight)
    .bind(expected)
    .bind(branch_id)
    .bind(values.window.from)
    .bind(values.window.to)
    .bind(values.window.weekdays)
    .bind(values.window.start)
    .bind(values.window.end)
    .bind(values.low_stock_threshold)
    .bind(values.code)
    .bind(values.barcode)
    .bind(values.cost_price_yen)
    .bind(values.tax_class)
    .execute(&mut *conn)
    .await?
    .rows_affected();
    Ok(rows)
}

/// Sets (or clears) one item's image path: the image
/// upload flow's attach step, kept apart from update_item
/// so the edit form never carries the path. Returns the row's
/// stamps before and after the write, read under one lock, so
/// the edit form open beside the photo can stay valid; `None`
/// when the item is not in the branch.
pub async fn update_item_image(
    pool: &PgPool,
    branch_id: i64,
    id: i64,
    image_path: Option<&str>,
    updated_by: i64,
) -> Result<Option<(DateTime<Utc>, DateTime<Utc>)>, AppError> {
    let stamps = sqlx::query_as::<_, (DateTime<Utc>, DateTime<Utc>)>(
        "WITH prev AS (SELECT id, updated_at FROM menu_items \
         WHERE id = $1 AND branch_id = $4 FOR UPDATE) \
         UPDATE menu_items m SET image_path = $2, updated_by = $3 \
         FROM prev WHERE m.id = prev.id \
         RETURNING prev.updated_at, m.updated_at",
    )
    .bind(id)
    .bind(image_path)
    .bind(updated_by)
    .bind(branch_id)
    .fetch_optional(pool)
    .await?;
    Ok(stamps)
}

/// Flips one item's sold-out flag: the floor's quick action.
pub async fn set_item_sold_out(
    pool: &PgPool,
    branch_id: i64,
    id: i64,
    is_sold_out: bool,
    updated_by: i64,
) -> Result<(), AppError> {
    sqlx::query(
        "UPDATE menu_items SET is_sold_out = $2, updated_by = $3 \
         WHERE id = $1 AND branch_id = $4",
    )
    .bind(id)
    .bind(is_sold_out)
    .bind(updated_by)
    .bind(branch_id)
    .execute(pool)
    .await?;
    Ok(())
}

/// Every active item as a full row (the customer menu needs
/// descriptions, which the staff list row omits), in menu
/// order.
pub async fn list_active_items(pool: &PgPool, branch_id: i64) -> Result<Vec<MenuItem>, AppError> {
    let items = sqlx::query_as::<_, MenuItem>(
        "SELECT i.id, i.category_id, i.branch_id, i.name, i.name_en, i.description, \
         i.description_en, i.price_yen, i.tax_class, i.printer_target, \
         i.is_sold_out, i.is_active, i.image_path, i.highlight, i.display_order, \
         i.available_from, i.available_to, i.available_weekdays, \
         i.available_start_time, i.available_end_time, i.stock_quantity, \
         i.low_stock_threshold, i.code, i.barcode, i.cost_price_yen, \
         i.diet_tags, i.allergens_checked, i.created_at, i.updated_at \
         FROM menu_items i JOIN menu_categories c ON c.id = i.category_id \
         WHERE i.branch_id = $1 AND i.is_active AND c.is_active \
         ORDER BY c.display_order, c.id, i.display_order, i.id",
    )
    .bind(branch_id)
    .fetch_all(pool)
    .await?;
    Ok(items)
}

/// Every item of a branch, active or not, in menu order:
/// the CSV export's row set (W5).
pub async fn list_all_items(pool: &PgPool, branch_id: i64) -> Result<Vec<MenuItem>, AppError> {
    let items = sqlx::query_as::<_, MenuItem>(
        "SELECT i.id, i.category_id, i.branch_id, i.name, i.name_en, i.description, \
         i.description_en, i.price_yen, i.tax_class, i.printer_target, \
         i.is_sold_out, i.is_active, i.image_path, i.highlight, i.display_order, \
         i.available_from, i.available_to, i.available_weekdays, \
         i.available_start_time, i.available_end_time, i.stock_quantity, \
         i.low_stock_threshold, i.code, i.barcode, i.cost_price_yen, \
         i.diet_tags, i.allergens_checked, i.created_at, i.updated_at \
         FROM menu_items i JOIN menu_categories c ON c.id = i.category_id \
         WHERE i.branch_id = $1 \
         ORDER BY c.display_order, c.id, i.display_order, i.id",
    )
    .bind(branch_id)
    .fetch_all(pool)
    .await?;
    Ok(items)
}

// ---------------------------------------------------------------------
// W5: subcategories, scheduled availability, bulk operations.
// Workbook: docs/workbooks/WORKBOOK_MENU.md.

/// Whether a category has child categories (the service
/// refuses a parent for such a category: two levels max).
/// The branch's system "Uncategorised" category ID
/// (reskin build), creating the row when a branch somehow
/// lacks one (the migration seeds existing branches; the
/// branch service seeds new ones). The row is the landing
/// place for items whose category is deleted.
pub async fn ensure_system_category(
    conn: &mut PgConnection,
    branch_id: i64,
    updated_by: i64,
) -> Result<i64, AppError> {
    if let Some(id) = sqlx::query_scalar::<_, i64>(
        "SELECT id FROM menu_categories WHERE branch_id = $1 AND is_system ORDER BY id LIMIT 1",
    )
    .bind(branch_id)
    .fetch_optional(&mut *conn)
    .await?
    {
        return Ok(id);
    }
    // The partial unique index
    // menu_categories_one_system_per_branch makes the
    // one-per-branch rule structural: when a concurrent
    // transaction wins the insert race, this insert is a
    // no-op and the winner's row is re-read instead of a
    // duplicate being created (usage audit, 2026-12-04).
    if let Some(id) = sqlx::query_scalar::<_, i64>(
        "INSERT INTO menu_categories (branch_id, name, name_en, display_order, is_active, \
         is_system, updated_by) VALUES ($1, '未設定', 'Uncategorised', 999999, true, true, $2) \
         ON CONFLICT (branch_id) WHERE is_system DO NOTHING RETURNING id",
    )
    .bind(branch_id)
    .bind(updated_by)
    .fetch_optional(&mut *conn)
    .await?
    {
        return Ok(id);
    }
    sqlx::query_scalar::<_, i64>(
        "SELECT id FROM menu_categories WHERE branch_id = $1 AND is_system ORDER BY id LIMIT 1",
    )
    .bind(branch_id)
    .fetch_optional(&mut *conn)
    .await?
    .ok_or_else(|| {
        AppError::Conflict("system category insert conflicted but no row exists".to_string())
    })
}

/// What a category deletion moved (reskin build).
pub struct CategoryDeleteOutcome {
    /// Items reassigned to the system category.
    pub items_moved: u64,
    /// Subcategories lifted to top level.
    pub children_lifted: u64,
}

/// Deletes one category (reskin build, Airレジ semantics):
/// its items are reassigned to the branch's system
/// "Uncategorised" category — never deleted — and its
/// subcategories are lifted to top level. The system
/// category itself refuses. One transaction.
pub async fn delete_category(
    tx: &mut PgConnection,
    branch_id: i64,
    id: i64,
    updated_by: i64,
) -> Result<CategoryDeleteOutcome, AppError> {
    // The caller owns the transaction (the bulk save is
    // all-or-nothing); this function only writes.
    let category = sqlx::query_as::<_, MenuCategory>(&format!(
        "SELECT {CATEGORY_COLUMNS} FROM menu_categories WHERE id = $1 AND branch_id = $2"
    ))
    .bind(id)
    .bind(branch_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(AppError::NotFound)?;
    if category.is_system {
        return Err(AppError::Conflict(
            crate::staff_text::current()
                .cat_system_no_delete
                .to_string(),
        ));
    }
    let system_id = ensure_system_category(tx, branch_id, updated_by).await?;
    let items_moved = sqlx::query(
        "UPDATE menu_items SET category_id = $2, updated_by = $3 WHERE category_id = $1",
    )
    .bind(id)
    .bind(system_id)
    .bind(updated_by)
    .execute(&mut *tx)
    .await?
    .rows_affected();
    let children_lifted = sqlx::query(
        "UPDATE menu_categories SET parent_id = NULL, updated_by = $2 WHERE parent_id = $1",
    )
    .bind(id)
    .bind(updated_by)
    .execute(&mut *tx)
    .await?
    .rows_affected();
    sqlx::query("DELETE FROM menu_categories WHERE id = $1 AND branch_id = $2")
        .bind(id)
        .bind(branch_id)
        .execute(&mut *tx)
        .await?;
    Ok(CategoryDeleteOutcome {
        items_moved,
        children_lifted,
    })
}

pub async fn has_children(pool: &PgPool, category_id: i64) -> Result<bool, AppError> {
    let count: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM menu_categories WHERE parent_id = $1")
            .bind(category_id)
            .fetch_one(pool)
            .await?;
    Ok(count > 0)
}

/// Whether an availability window allows ordering at a JST
/// instant (workbook section 3). Pure: the caller supplies
/// the JST "now", so unit tests pin the boundaries.
///
/// Rules: the date range and the weekday mask test the
/// SERVICE day — today, except in the after-midnight leg
/// of an overnight window, where the service day is the
/// day the window opened. The time range is start-inclusive
/// and end-exclusive; start > end reads as overnight;
/// start == end (refused by the admin forms) reads as
/// all-day here rather than never.
pub fn window_allows(window: &AvailabilityWindow, now: DateTime<FixedOffset>) -> bool {
    use chrono::{Datelike, Duration};
    let today = now.date_naive();
    let time = now.time();
    let overnight_leg = match (window.start, window.end) {
        (Some(start), Some(end)) if start > end => time < end,
        _ => false,
    };
    let service_day = if overnight_leg {
        today - Duration::days(1)
    } else {
        today
    };
    if let Some(from) = window.from
        && service_day < from
    {
        return false;
    }
    if let Some(to) = window.to
        && service_day > to
    {
        return false;
    }
    if let Some(mask) = window.weekdays {
        let bit = service_day.weekday().num_days_from_monday();
        if mask & (1_i16 << bit) == 0 {
            return false;
        }
    }
    match (window.start, window.end) {
        (None, None) => true,
        (Some(start), None) => time >= start,
        (None, Some(end)) => time < end,
        (Some(start), Some(end)) => {
            if start < end {
                time >= start && time < end
            } else if start > end {
                time >= start || time < end
            } else {
                true
            }
        }
    }
}

/// An item's orderability at an instant, in the precedence
/// the displays use (workbook MENU section 3, extended by
/// workbook STOCK section 2): an inactive chain hides the
/// item entirely; sold out — the manual flag OR a tracked
/// stock at zero — outranks the schedule; either window
/// (the item's own or its category's) can close it. A
/// parent category's window does NOT cascade — only its
/// is_active does. Stock above zero never changes this
/// quantity-free verdict: the quantity gate lives at
/// cart add and at the placement decrement.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Availability {
    /// Orderable right now.
    Orderable,
    /// The manual sold-out flag is set.
    SoldOut,
    /// A window (item or category) is closed right now.
    OutOfWindow,
    /// The item, its category or its parent category is
    /// inactive.
    Inactive,
}

/// The shared availability computation over raw fields, so
/// the struct callers and the placement re-check (which
/// reads one joined row) can never disagree.
#[allow(clippy::too_many_arguments)]
pub fn availability_of(
    item_active: bool,
    item_sold_out: bool,
    item_stock: Option<i64>,
    item_window: &AvailabilityWindow,
    category_active: bool,
    category_window: &AvailabilityWindow,
    parent_active: Option<bool>,
    now: DateTime<FixedOffset>,
) -> Availability {
    if !item_active || !category_active || parent_active == Some(false) {
        return Availability::Inactive;
    }
    if item_sold_out || item_stock == Some(0) {
        return Availability::SoldOut;
    }
    if !window_allows(item_window, now) || !window_allows(category_window, now) {
        return Availability::OutOfWindow;
    }
    Availability::Orderable
}

/// Availability of a fully loaded item with its category
/// (and parent category, when the category is a child).
pub fn availability_at(
    item: &MenuItem,
    category: &MenuCategory,
    parent: Option<&MenuCategory>,
    now: DateTime<FixedOffset>,
) -> Availability {
    availability_of(
        item.is_active,
        item.is_sold_out,
        item.stock_quantity,
        &item.window(),
        category.is_active,
        &category.window(),
        parent.map(|p| p.is_active),
        now,
    )
}

/// One joined row of everything orderability needs (the
/// placement transactions' re-check reads this on their
/// own connection, inside the lock).
#[derive(Debug, sqlx::FromRow)]
pub struct OrderabilityRow {
    /// The item's active flag.
    pub item_active: bool,
    /// The item's sold-out flag.
    pub item_sold_out: bool,
    /// The item's window start date.
    pub item_from: Option<chrono::NaiveDate>,
    /// The item's window end date.
    pub item_to: Option<chrono::NaiveDate>,
    /// The item's weekday mask.
    pub item_weekdays: Option<i16>,
    /// The item's window start time.
    pub item_start: Option<chrono::NaiveTime>,
    /// The item's window end time.
    pub item_end: Option<chrono::NaiveTime>,
    /// The category's active flag.
    pub category_active: bool,
    /// The category's window start date.
    pub category_from: Option<chrono::NaiveDate>,
    /// The category's window end date.
    pub category_to: Option<chrono::NaiveDate>,
    /// The category's weekday mask.
    pub category_weekdays: Option<i16>,
    /// The category's window start time.
    pub category_start: Option<chrono::NaiveTime>,
    /// The category's window end time.
    pub category_end: Option<chrono::NaiveTime>,
    /// The parent category's active flag (NULL when the
    /// category is top-level).
    pub parent_active: Option<bool>,
    /// Units on hand (W6); None = untracked. The
    /// placement reads it to know which lines decrement;
    /// the conditional decrement itself is the quantity
    /// check, so a stale read here can never oversell.
    pub stock_quantity: Option<i64>,
}

impl OrderabilityRow {
    /// This row's availability at a JST instant.
    pub fn availability(&self, now: DateTime<FixedOffset>) -> Availability {
        let item_window = AvailabilityWindow {
            from: self.item_from,
            to: self.item_to,
            weekdays: self.item_weekdays,
            start: self.item_start,
            end: self.item_end,
        };
        let category_window = AvailabilityWindow {
            from: self.category_from,
            to: self.category_to,
            weekdays: self.category_weekdays,
            start: self.category_start,
            end: self.category_end,
        };
        availability_of(
            self.item_active,
            self.item_sold_out,
            self.stock_quantity,
            &item_window,
            self.category_active,
            &category_window,
            self.parent_active,
            now,
        )
    }
}

/// Reads one item's orderability row on a bare connection
/// (the placement transactions call this under their lock;
/// the row is scoped to the branch like every menu read).
pub async fn orderability_on(
    conn: &mut PgConnection,
    branch_id: i64,
    item_id: i64,
) -> Result<Option<OrderabilityRow>, AppError> {
    let row = sqlx::query_as::<_, OrderabilityRow>(
        "SELECT i.is_active AS item_active, i.is_sold_out AS item_sold_out, \
         i.stock_quantity AS stock_quantity, \
         i.available_from AS item_from, i.available_to AS item_to, \
         i.available_weekdays AS item_weekdays, \
         i.available_start_time AS item_start, i.available_end_time AS item_end, \
         c.is_active AS category_active, \
         c.available_from AS category_from, c.available_to AS category_to, \
         c.available_weekdays AS category_weekdays, \
         c.available_start_time AS category_start, \
         c.available_end_time AS category_end, \
         p.is_active AS parent_active \
         FROM menu_items i \
         JOIN menu_categories c ON c.id = i.category_id \
         LEFT JOIN menu_categories p ON p.id = c.parent_id \
         WHERE i.id = $1 AND i.branch_id = $2",
    )
    .bind(item_id)
    .bind(branch_id)
    .fetch_optional(&mut *conn)
    .await?;
    Ok(row)
}

/// The bulk scope's current prices, (item id, price) in ID
/// order, locking the rows until the caller's transaction ends.
pub async fn lock_scope_prices(
    conn: &mut PgConnection,
    branch_id: i64,
    category_id: Option<i64>,
) -> Result<Vec<(i64, i64)>, AppError> {
    let rows = sqlx::query_as::<_, (i64, i64)>(
        "SELECT id, price_yen FROM menu_items \
         WHERE branch_id = $1 AND ($2::BIGINT IS NULL OR category_id = $2) \
         ORDER BY id FOR UPDATE",
    )
    .bind(branch_id)
    .bind(category_id)
    .fetch_all(&mut *conn)
    .await?;
    Ok(rows)
}

/// The items a bulk operation would touch, in menu order:
/// (id, name, price). Scope: one category's direct items,
/// or the whole branch when `category_id` is None.
pub async fn bulk_scope_items(
    pool: &PgPool,
    branch_id: i64,
    category_id: Option<i64>,
) -> Result<Vec<(i64, String, i64)>, AppError> {
    let rows = sqlx::query_as::<_, (i64, String, i64)>(
        "SELECT i.id, i.name, i.price_yen FROM menu_items i \
         JOIN menu_categories c ON c.id = i.category_id \
         WHERE i.branch_id = $1 AND ($2::BIGINT IS NULL OR i.category_id = $2) \
         ORDER BY c.display_order, c.id, i.display_order, i.id",
    )
    .bind(branch_id)
    .bind(category_id)
    .fetch_all(pool)
    .await?;
    Ok(rows)
}

/// Bulk activate/deactivate inside the caller's
/// transaction: flips `is_active` on the scope's items and
/// returns how many rows actually changed state.
pub async fn bulk_set_items_active(
    conn: &mut PgConnection,
    branch_id: i64,
    category_id: Option<i64>,
    active: bool,
    updated_by: i64,
) -> Result<u64, AppError> {
    let rows = sqlx::query(
        "UPDATE menu_items SET is_active = $3, updated_by = $4 \
         WHERE branch_id = $1 AND ($2::BIGINT IS NULL OR category_id = $2) \
         AND is_active <> $3",
    )
    .bind(branch_id)
    .bind(category_id)
    .bind(active)
    .bind(updated_by)
    .execute(&mut *conn)
    .await?
    .rows_affected();
    Ok(rows)
}

/// Bulk price write inside the caller's transaction: sets
/// each (id, new price) pair computed by the service (the
/// rounding rule lives there, in the workbook).
pub async fn bulk_set_item_prices(
    conn: &mut PgConnection,
    updates: &[(i64, i64)],
    updated_by: i64,
) -> Result<u64, AppError> {
    let mut changed = 0_u64;
    for (id, price) in updates {
        changed +=
            sqlx::query("UPDATE menu_items SET price_yen = $2, updated_by = $3 WHERE id = $1")
                .bind(id)
                .bind(price)
                .bind(updated_by)
                .execute(&mut *conn)
                .await?
                .rows_affected();
    }
    Ok(changed)
}

/// The landing hero's photo: the stored image path of the
/// branch's recommended item, falling back to a popular
/// item, then to any active item with a photo, among the
/// visible categories only (MH-39). None when
/// the branch has no item photo at all - the landing then
/// keeps its designed medallion visual. A lookup failure
/// also degrades to None: the hero must never take the
/// landing page down.
pub async fn hero_image_path(pool: &PgPool, branch_id: i64) -> Option<String> {
    sqlx::query_scalar(
        "SELECT i.image_path FROM menu_items i \
         JOIN menu_categories c ON c.id = i.category_id AND c.branch_id = $1 AND c.is_active \
         LEFT JOIN menu_categories parent ON parent.id = c.parent_id \
         WHERE i.branch_id = $1 AND i.is_active AND COALESCE(parent.is_active, true) \
         AND i.image_path IS NOT NULL AND i.image_path <> '' \
         ORDER BY CASE i.highlight WHEN 'recommended' THEN 0 \
         WHEN 'popular' THEN 1 ELSE 2 END, i.display_order, i.id \
         LIMIT 1",
    )
    .bind(branch_id)
    .fetch_optional(pool)
    .await
    .ok()
    .flatten()
}

/// One category for the homepage's menu at a glance: its
/// names, how many visible items it holds, the lowest price
/// among them and a lead photo.
#[derive(sqlx::FromRow)]
pub struct GlanceCategory {
    /// The category's id (links a card to its dish list).
    pub id: i64,
    /// Display name (Japanese).
    pub name: String,
    /// English name, when registered.
    pub name_en: Option<String>,
    /// Visible items in the category.
    pub items: i64,
    /// Lowest tax-inclusive price among them, in yen.
    pub min_price_yen: i64,
    /// The lead photo: a recommended item's, else a popular
    /// one's, else the first item with a photo.
    pub image_path: Option<String>,
}

/// The branch's visible categories that hold at least one
/// visible item, in menu order (WORKBOOK_MENU_HOMEPAGE MH-13).
/// Hidden items and hidden categories never count. Failures
/// degrade to an empty list: the section is then omitted.
pub async fn glance_categories(pool: &PgPool, branch_id: i64) -> Vec<GlanceCategory> {
    sqlx::query_as(
        "SELECT c.id, c.name, c.name_en, count(i.id) AS items, min(i.price_yen) AS min_price_yen, \
         (SELECT p.image_path FROM menu_items p \
          WHERE p.category_id = c.id AND p.branch_id = $1 AND p.is_active \
          AND p.image_path LIKE '/assets/images/uploads/%' \
          ORDER BY CASE p.highlight WHEN 'recommended' THEN 0 WHEN 'popular' THEN 1 ELSE 2 END, \
          p.display_order, p.id LIMIT 1) AS image_path \
         FROM menu_categories c \
         JOIN menu_items i ON i.category_id = c.id AND i.branch_id = $1 AND i.is_active \
         LEFT JOIN menu_categories parent ON parent.id = c.parent_id \
         WHERE c.branch_id = $1 AND c.is_active AND COALESCE(parent.is_active, true) \
         GROUP BY c.id ORDER BY c.display_order, c.id",
    )
    .bind(branch_id)
    .fetch_all(pool)
    .await
    .unwrap_or_default()
}

/// One visible dish for the homepage's dish lists (the menu
/// at a glance and the food and drink sections).
#[derive(sqlx::FromRow)]
pub struct HomeDish {
    /// The dish's category.
    pub category_id: i64,
    /// Display name (Japanese).
    pub name: String,
    /// English name, when registered.
    pub name_en: Option<String>,
    /// Card text (Japanese), when registered.
    pub description: Option<String>,
    /// Card text (English), when registered.
    pub description_en: Option<String>,
    /// Tax-inclusive price in yen.
    pub price_yen: i64,
    /// Stored dish photo path, when the item has one.
    pub image_path: Option<String>,
    /// '' | 'popular' | 'recommended'.
    pub highlight: String,
}

/// Every visible dish of the branch's visible categories, in
/// menu order (category order, then item order). Failures
/// degrade to empty: the lists are then omitted.
pub async fn home_dishes(pool: &PgPool, branch_id: i64) -> Vec<HomeDish> {
    sqlx::query_as(
        "SELECT i.category_id, i.name, i.name_en, i.description, i.description_en, \
         i.price_yen, i.image_path, i.highlight \
         FROM menu_items i \
         JOIN menu_categories c ON c.id = i.category_id AND c.branch_id = $1 AND c.is_active \
         LEFT JOIN menu_categories parent ON parent.id = c.parent_id \
         WHERE i.branch_id = $1 AND i.is_active AND COALESCE(parent.is_active, true) \
         ORDER BY c.display_order, c.id, i.display_order, i.id",
    )
    .bind(branch_id)
    .fetch_all(pool)
    .await
    .unwrap_or_default()
}

/// One food and drink section of the homepage: a category
/// the shop picked, with its story.
#[derive(sqlx::FromRow)]
pub struct HomeSection {
    /// The section's category.
    pub category_id: i64,
    /// Category name (Japanese).
    pub name: String,
    /// Category name (English), when registered.
    pub name_en: Option<String>,
    /// The story (Japanese); may be empty.
    pub story: String,
    /// The story (English); may be empty.
    pub story_en: String,
}

/// The branch's homepage sections whose category is visible,
/// in the shop's order. Whether a section has dishes to show
/// is decided by the caller from `home_dishes`. Failures
/// degrade to empty.
pub async fn home_sections(pool: &PgPool, branch_id: i64) -> Vec<HomeSection> {
    sqlx::query_as(
        "SELECT s.category_id, c.name, c.name_en, s.story, s.story_en \
         FROM homepage_sections s \
         JOIN menu_categories c ON c.id = s.category_id AND c.branch_id = $1 AND c.is_active \
         LEFT JOIN menu_categories parent ON parent.id = c.parent_id \
         WHERE s.branch_id = $1 AND COALESCE(parent.is_active, true) \
         ORDER BY s.display_order, s.id",
    )
    .bind(branch_id)
    .fetch_all(pool)
    .await
    .unwrap_or_default()
}

/// One highlighted item for the public homepage: the fields
/// the signature and popular cards render, nothing more.
#[derive(sqlx::FromRow)]
pub struct HighlightedItem {
    /// Display name (Japanese).
    pub name: String,
    /// English name, when registered.
    pub name_en: Option<String>,
    /// Card text (Japanese), when registered.
    pub description: Option<String>,
    /// Card text (English), when registered.
    pub description_en: Option<String>,
    /// Tax-inclusive price in yen.
    pub price_yen: i64,
    /// Stored dish photo path, when the item has one.
    pub image_path: Option<String>,
}

/// The active items of the branch's visible categories
/// (MH-39) carrying one highlight kind ("recommended" or
/// "popular"), in menu order. Powers the
/// homepage's signature and popular sections; an empty vec
/// hides the section, and a lookup failure degrades to
/// empty for the same reason the hero lookup does.
pub async fn highlighted_items(
    pool: &PgPool,
    branch_id: i64,
    highlight: &str,
) -> Vec<HighlightedItem> {
    sqlx::query_as(
        "SELECT i.name, i.name_en, i.description, i.description_en, i.price_yen, i.image_path \
         FROM menu_items i \
         JOIN menu_categories c ON c.id = i.category_id AND c.branch_id = $1 AND c.is_active \
         LEFT JOIN menu_categories parent ON parent.id = c.parent_id \
         WHERE i.branch_id = $1 AND i.is_active AND COALESCE(parent.is_active, true) \
         AND i.highlight = $2 \
         AND NOT i.is_sold_out AND COALESCE(i.stock_quantity, 1) <> 0 \
         ORDER BY i.display_order, i.id",
    )
    .bind(branch_id)
    .bind(highlight)
    .fetch_all(pool)
    .await
    .unwrap_or_default()
}

/// The stored photo path of one item of the branch, by id
/// (the homepage story photo, phase 4). None when the item
/// is missing, inactive, of another branch, in a hidden
/// category (MH-39) or has no photo;
/// failures degrade to None as above.
pub async fn item_image_path_by_id(pool: &PgPool, branch_id: i64, item_id: i64) -> Option<String> {
    sqlx::query_scalar(
        "SELECT i.image_path FROM menu_items i \
         JOIN menu_categories c ON c.id = i.category_id AND c.branch_id = $1 AND c.is_active \
         LEFT JOIN menu_categories parent ON parent.id = c.parent_id \
         WHERE i.branch_id = $1 AND i.id = $2 AND i.is_active \
         AND COALESCE(parent.is_active, true) \
         AND i.image_path IS NOT NULL AND i.image_path <> ''",
    )
    .bind(branch_id)
    .bind(item_id)
    .fetch_optional(pool)
    .await
    .ok()
    .flatten()
}

/// Outcome of a sold-outs list save (UX-M6).
pub enum SoldOutsSave {
    /// Every requested change applied: the IDs that changed
    /// with their new flag.
    Saved(Vec<(i64, bool)>),
    /// An item is not an item of this branch.
    UnknownItem,
    /// An item to change no longer has the flag the list was
    /// opened with (changed elsewhere meanwhile): nothing saved.
    Stale,
}

/// Applies a sold-outs list in one transaction (UX-M6):
/// `changes` holds (item, flag as loaded, flag wanted) for the
/// items whose tick changed. The rows are locked, every loaded
/// flag is checked against the stored one, and only then are
/// the flags written: a stale or foreign item saves nothing.
pub async fn save_sold_outs(
    pool: &PgPool,
    branch_id: i64,
    changes: &[(i64, bool, bool)],
    updated_by: i64,
) -> Result<SoldOutsSave, AppError> {
    let mut tx = pool.begin().await?;
    let ids: Vec<i64> = changes.iter().map(|(id, _, _)| *id).collect();
    let stored: Vec<(i64, bool)> = sqlx::query_as(
        "SELECT id, is_sold_out FROM menu_items \
         WHERE branch_id = $1 AND id = ANY($2) FOR UPDATE",
    )
    .bind(branch_id)
    .bind(&ids)
    .fetch_all(&mut *tx)
    .await?;
    if stored.len() != ids.len() {
        return Ok(SoldOutsSave::UnknownItem);
    }
    for (id, loaded, _) in changes {
        let current = stored
            .iter()
            .find(|(sid, _)| sid == id)
            .map(|(_, flag)| *flag);
        if current != Some(*loaded) {
            return Ok(SoldOutsSave::Stale);
        }
    }
    for (id, _, wanted) in changes {
        sqlx::query(
            "UPDATE menu_items SET is_sold_out = $2, updated_by = $3 \
             WHERE id = $1 AND branch_id = $4",
        )
        .bind(id)
        .bind(wanted)
        .bind(updated_by)
        .bind(branch_id)
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;
    Ok(SoldOutsSave::Saved(
        changes
            .iter()
            .map(|(id, _, wanted)| (*id, *wanted))
            .collect(),
    ))
}

/// Sets an item's allergen and dietary tags and its "allergens
/// checked" state (UX-G2, UQ5-6). `tags` must hold codes of the
/// fixed set only; the database check refuses any other.
pub async fn set_item_tags(
    conn: &mut sqlx::PgConnection,
    branch_id: i64,
    id: i64,
    tags: &[String],
    allergens_checked: bool,
) -> Result<(), AppError> {
    sqlx::query(
        "UPDATE menu_items SET diet_tags = $1, allergens_checked = $2 \
         WHERE id = $3 AND branch_id = $4",
    )
    .bind(tags)
    .bind(allergens_checked)
    .bind(id)
    .bind(branch_id)
    .execute(conn)
    .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{AvailabilityWindow, window_allows};
    use chrono::{FixedOffset, NaiveDate, NaiveTime, TimeZone};

    fn jst(year: i32, month: u32, day: u32, hour: u32, min: u32) -> chrono::DateTime<FixedOffset> {
        FixedOffset::east_opt(9 * 3600)
            .unwrap()
            .with_ymd_and_hms(year, month, day, hour, min, 0)
            .unwrap()
    }

    fn date(year: i32, month: u32, day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(year, month, day).unwrap()
    }

    fn time(hour: u32, min: u32) -> NaiveTime {
        NaiveTime::from_hms_opt(hour, min, 0).unwrap()
    }

    #[test]
    fn empty_window_always_allows() {
        let window = AvailabilityWindow::default();
        assert!(window_allows(&window, jst(2026, 12, 3, 3, 0)));
        assert!(window_allows(&window, jst(2026, 12, 3, 23, 59)));
    }

    #[test]
    fn date_range_bounds_are_inclusive() {
        let window = AvailabilityWindow {
            from: Some(date(2026, 12, 3)),
            to: Some(date(2026, 12, 5)),
            ..Default::default()
        };
        assert!(!window_allows(&window, jst(2026, 12, 2, 12, 0)));
        assert!(window_allows(&window, jst(2026, 12, 3, 0, 0)));
        assert!(window_allows(&window, jst(2026, 12, 5, 23, 59)));
        assert!(!window_allows(&window, jst(2026, 12, 6, 0, 0)));
    }

    #[test]
    fn weekday_mask_uses_jst_weekday() {
        // 2026-12-03 is a Thursday; mask = Thursday only (bit 3).
        let window = AvailabilityWindow {
            weekdays: Some(1 << 3),
            ..Default::default()
        };
        assert!(window_allows(&window, jst(2026, 12, 3, 12, 0)));
        assert!(!window_allows(&window, jst(2026, 12, 4, 12, 0)));
    }

    #[test]
    fn same_day_window_is_start_inclusive_end_exclusive() {
        let window = AvailabilityWindow {
            start: Some(time(11, 0)),
            end: Some(time(14, 0)),
            ..Default::default()
        };
        assert!(!window_allows(&window, jst(2026, 12, 3, 10, 59)));
        assert!(window_allows(&window, jst(2026, 12, 3, 11, 0)));
        assert!(window_allows(&window, jst(2026, 12, 3, 13, 59)));
        assert!(!window_allows(&window, jst(2026, 12, 3, 14, 0)));
    }

    #[test]
    fn overnight_window_and_service_day() {
        // Friday 22:00 - 02:00; mask = Friday only (bit 4).
        // 2026-12-04 is a Friday.
        let window = AvailabilityWindow {
            weekdays: Some(1 << 4),
            start: Some(time(22, 0)),
            end: Some(time(2, 0)),
            ..Default::default()
        };
        assert!(window_allows(&window, jst(2026, 12, 4, 22, 30)));
        // Saturday 01:00 is Friday's window still serving.
        assert!(window_allows(&window, jst(2026, 12, 5, 1, 0)));
        // Saturday 23:00 is not Friday's window.
        assert!(!window_allows(&window, jst(2026, 12, 5, 23, 0)));
        // Friday 21:00 is before the window.
        assert!(!window_allows(&window, jst(2026, 12, 4, 21, 0)));
    }
}
