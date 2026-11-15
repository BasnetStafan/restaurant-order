//! Cart persistence. One cart table, two owners: a dine-in
//! cart hangs off the table session (shared by every phone at
//! the table); a takeout cart hangs off a random key held in
//! the phone session.

use sqlx::PgPool;

use crate::error::AppError;
use crate::models::ordering::{CartLine, CartLineWithOptions, LineOption};

/// Who a cart belongs to.
#[derive(Debug, Clone)]
pub enum CartOwner {
    /// A dine-in table session.
    TableSession(i64),
    /// A takeout cart key from the phone session.
    Key(String),
}

impl CartOwner {
    /// The (column-selecting) SQL fragment values: exactly one
    /// of the two binds is non-null in every query below.
    fn binds(&self) -> (Option<i64>, Option<&str>) {
        match self {
            CartOwner::TableSession(id) => (Some(*id), None),
            CartOwner::Key(key) => (None, Some(key.as_str())),
        }
    }
}

const OWNER_WHERE: &str = "((table_session_id IS NOT NULL AND table_session_id = $1) \
    OR (cart_key IS NOT NULL AND cart_key = $2))";

/// Every line of the owner's cart with the item's current
/// display data and each line's chosen options.
pub async fn list_lines(
    pool: &PgPool,
    owner: &CartOwner,
) -> Result<Vec<CartLineWithOptions>, AppError> {
    let mut conn = pool.acquire().await?;
    list_lines_on(&mut conn, owner).await
}

/// [`list_lines`] on a caller-held connection, so order
/// placement reads the cart inside its own transaction.
pub async fn list_lines_on(
    conn: &mut sqlx::PgConnection,
    owner: &CartOwner,
) -> Result<Vec<CartLineWithOptions>, AppError> {
    let (ts, key) = owner.binds();
    let lines = sqlx::query_as::<_, CartLine>(&format!(
        "SELECT cl.id, cl.item_id, mi.name AS item_name, mi.name_en AS item_name_en, \
         mi.price_yen AS item_price_yen, mi.tax_rate, mi.printer_target, \
         cl.quantity, cl.note \
         FROM cart_lines cl JOIN menu_items mi ON mi.id = cl.item_id \
         WHERE {OWNER_WHERE} ORDER BY cl.id"
    ))
    .bind(ts)
    .bind(key)
    .fetch_all(&mut *conn)
    .await?;
    let mut result = Vec::new();
    for line in lines {
        let options = sqlx::query_as::<_, LineOption>(
            "SELECT option_value_id, option_name, value_name, price_delta_yen \
             FROM cart_line_options WHERE cart_line_id = $1 ORDER BY id",
        )
        .bind(line.id)
        .fetch_all(&mut *conn)
        .await?;
        result.push(CartLineWithOptions { line, options });
    }
    Ok(result)
}

/// Inserts one cart line; returns its new ID.
pub async fn insert_line(
    pool: &PgPool,
    owner: &CartOwner,
    item_id: i64,
    quantity: i32,
    note: Option<&str>,
) -> Result<i64, AppError> {
    let (ts, key) = owner.binds();
    let id: i64 = sqlx::query_scalar(
        "INSERT INTO cart_lines (table_session_id, cart_key, item_id, quantity, note) \
         VALUES ($1, $2, $3, $4, $5) RETURNING id",
    )
    .bind(ts)
    .bind(key)
    .bind(item_id)
    .bind(quantity)
    .bind(note)
    .fetch_one(pool)
    .await?;
    Ok(id)
}

/// Records one chosen option on a cart line (names and delta
/// snapshotted from the value's group at selection time).
pub async fn insert_line_option(
    pool: &PgPool,
    line_id: i64,
    option_value_id: i64,
    option_name: &str,
    value_name: &str,
    price_delta_yen: i64,
) -> Result<(), AppError> {
    sqlx::query(
        "INSERT INTO cart_line_options \
         (cart_line_id, option_value_id, option_name, value_name, price_delta_yen) \
         VALUES ($1, $2, $3, $4, $5)",
    )
    .bind(line_id)
    .bind(option_value_id)
    .bind(option_name)
    .bind(value_name)
    .bind(price_delta_yen)
    .execute(pool)
    .await?;
    Ok(())
}

/// Adds to a line's quantity (the identical-line merge).
/// The owner predicate matches every other line mutation:
/// a bare line id must never be enough to touch a cart.
/// The one line-quantity cap, shared by every write path
/// (M12): a single add, the quantity update and a merge
/// all stop at the same number.
pub const MAX_LINE_QUANTITY: i32 = 20;

pub async fn add_quantity(
    pool: &PgPool,
    owner: &CartOwner,
    line_id: i64,
    delta: i32,
) -> Result<(), AppError> {
    let (ts, key) = owner.binds();
    sqlx::query(&format!(
        "UPDATE cart_lines SET quantity = LEAST(quantity + $3, {MAX_LINE_QUANTITY}) \
         WHERE id = $4 AND {OWNER_WHERE}"
    ))
    .bind(ts)
    .bind(key)
    .bind(delta)
    .bind(line_id)
    .execute(pool)
    .await?;
    Ok(())
}

/// Sets a line's quantity; 0 or less deletes the line. The
/// owner predicate keeps one phone from touching another
/// cart's lines.
pub async fn set_quantity(
    pool: &PgPool,
    owner: &CartOwner,
    line_id: i64,
    quantity: i32,
) -> Result<(), AppError> {
    let (ts, key) = owner.binds();
    if quantity <= 0 {
        sqlx::query(&format!(
            "DELETE FROM cart_lines WHERE id = $3 AND {OWNER_WHERE}"
        ))
        .bind(ts)
        .bind(key)
        .bind(line_id)
        .execute(pool)
        .await?;
    } else {
        sqlx::query(&format!(
            "UPDATE cart_lines SET quantity = $3 WHERE id = $4 AND {OWNER_WHERE}"
        ))
        .bind(ts)
        .bind(key)
        .bind(quantity.min(MAX_LINE_QUANTITY))
        .bind(line_id)
        .execute(pool)
        .await?;
    }
    Ok(())
}

/// Empties the owner's cart (after placement).
pub async fn clear(pool: &PgPool, owner: &CartOwner) -> Result<(), AppError> {
    let (ts, key) = owner.binds();
    sqlx::query(&format!("DELETE FROM cart_lines WHERE {OWNER_WHERE}"))
        .bind(ts)
        .bind(key)
        .execute(pool)
        .await?;
    Ok(())
}

/// Empties a table session's cart inside a transaction (the
/// placement path clears through its own connection).
pub async fn clear_in_tx(
    conn: &mut sqlx::PgConnection,
    table_session_id: i64,
) -> Result<(), AppError> {
    sqlx::query("DELETE FROM cart_lines WHERE table_session_id = $1")
        .bind(table_session_id)
        .execute(&mut *conn)
        .await?;
    Ok(())
}

/// Empties any owner's cart inside a transaction.
pub async fn clear_owner_in_tx(
    conn: &mut sqlx::PgConnection,
    owner: &CartOwner,
) -> Result<(), AppError> {
    let (ts, key) = owner.binds();
    sqlx::query(&format!("DELETE FROM cart_lines WHERE {OWNER_WHERE}"))
        .bind(ts)
        .bind(key)
        .execute(&mut *conn)
        .await?;
    Ok(())
}
