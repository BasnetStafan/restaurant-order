//! Cart persistence. One cart table, three owners: a dine-in
//! cart hangs off the table session (shared by every phone at
//! the table); a takeout cart hangs off a random key held in
//! the phone session; a register (counter entry) takeout cart
//! hangs off a register draft row (register hold/recall,
//! design section 1.2).

use chrono::{DateTime, Utc};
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
    /// A register draft receipt (counter entry takeout).
    Draft(i64),
}

impl CartOwner {
    /// The (column-selecting) SQL fragment values: exactly one
    /// of the three binds is non-null in every query below.
    fn binds(&self) -> (Option<i64>, Option<&str>, Option<i64>) {
        match self {
            CartOwner::TableSession(id) => (Some(*id), None, None),
            CartOwner::Key(key) => (None, Some(key.as_str()), None),
            CartOwner::Draft(id) => (None, None, Some(*id)),
        }
    }
}

const OWNER_WHERE: &str = "((table_session_id IS NOT NULL AND table_session_id = $1) \
    OR (cart_key IS NOT NULL AND cart_key = $2) \
    OR (draft_id IS NOT NULL AND draft_id = $3))";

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
    let (ts, key, draft) = owner.binds();
    let lines = sqlx::query_as::<_, CartLine>(&format!(
        "SELECT cl.id, cl.item_id, \
         COALESCE(mi.name, cl.custom_name) AS item_name, mi.name_en AS item_name_en, \
         COALESCE(mi.price_yen, cl.custom_price_yen, 0) AS item_price_yen, \
         COALESCE(mi.tax_class, cl.custom_tax_class, 'standard') AS tax_class, \
         COALESCE(mi.printer_target, 'kitchen') AS printer_target, \
         cl.quantity, cl.note, cl.discount_kind, cl.discount_value, cl.discount_yen, \
         cl.tax_kind, \
         COALESCE(cl.tax_kind, CASE WHEN cl.table_session_id IS NOT NULL \
                                    THEN 'eat_in' ELSE 'takeout' END) AS mode, \
         cl.created_at, \
         COALESCE(mi.is_sold_out OR mi.stock_quantity = 0, false) AS item_is_sold_out, \
         COALESCE(mi.is_active, true) AS item_is_active \
         FROM cart_lines cl LEFT JOIN menu_items mi ON mi.id = cl.item_id \
         WHERE {OWNER_WHERE} ORDER BY cl.id"
    ))
    .bind(ts)
    .bind(key)
    .bind(draft)
    .fetch_all(&mut *conn)
    .await?;
    let mut result = Vec::new();
    for line in lines {
        let options = sqlx::query_as::<_, LineOption>(
            // AR-2 (owner, 2026-12-13; app review M9): the
            // option's price delta is read live, as the item
            // price is; the copy taken at add time stands in
            // only if the value row is gone.
            "SELECT clo.option_value_id, clo.option_name, clo.value_name, \
                    COALESCE(ov.price_delta_yen, clo.price_delta_yen) AS price_delta_yen, \
                    clo.option_name_en, clo.value_name_en \
             FROM cart_line_options clo \
             LEFT JOIN option_values ov ON ov.id = clo.option_value_id \
             WHERE clo.cart_line_id = $1 ORDER BY clo.id",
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
    let (ts, key, draft) = owner.binds();
    let id: i64 = sqlx::query_scalar(
        "INSERT INTO cart_lines (table_session_id, cart_key, draft_id, item_id, quantity, note) \
         VALUES ($1, $2, $3, $4, $5, $6) RETURNING id",
    )
    .bind(ts)
    .bind(key)
    .bind(draft)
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
    option: &crate::models::ordering::LineOption,
) -> Result<(), AppError> {
    sqlx::query(
        "INSERT INTO cart_line_options \
         (cart_line_id, option_value_id, option_name, value_name, price_delta_yen, \
          option_name_en, value_name_en) \
         VALUES ($1, $2, $3, $4, $5, $6, $7)",
    )
    .bind(line_id)
    .bind(option.option_value_id)
    .bind(&option.option_name)
    .bind(&option.value_name)
    .bind(option.price_delta_yen)
    .bind(option.option_name_en.as_deref())
    .bind(option.value_name_en.as_deref())
    .execute(pool)
    .await?;
    Ok(())
}

/// The one line-quantity cap, shared by every write path
/// (M12): a single add, the quantity update and a merge
/// all stop at the same number.
pub const MAX_LINE_QUANTITY: i32 = 20;

/// Adds to a line's quantity (the identical-line merge), up to
/// the cap, and returns how many were really added; None when the
/// line is no longer there. The owner predicate matches every
/// other line mutation: a bare line id must never be enough to
/// touch a cart. The row is locked between the read and the
/// write, so two phones adding at once each hear the truth.
pub async fn add_quantity(
    pool: &PgPool,
    owner: &CartOwner,
    line_id: i64,
    delta: i32,
) -> Result<Option<i32>, AppError> {
    let (ts, key, draft) = owner.binds();
    let mut tx = pool.begin().await?;
    let held: Option<i32> = sqlx::query_scalar(&format!(
        "SELECT quantity FROM cart_lines WHERE id = $4 AND {OWNER_WHERE} FOR UPDATE"
    ))
    .bind(ts)
    .bind(key)
    .bind(draft)
    .bind(line_id)
    .fetch_optional(&mut *tx)
    .await?;
    let Some(held) = held else {
        return Ok(None);
    };
    let quantity = held.saturating_add(delta).min(MAX_LINE_QUANTITY).max(held);
    sqlx::query("UPDATE cart_lines SET quantity = $1 WHERE id = $2")
        .bind(quantity)
        .bind(line_id)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    refresh_line_discount(pool, owner, line_id).await?;
    Ok(Some(quantity - held))
}

/// [`set_quantity`] for a change made from a quantity the person
/// saw: it applies only while the line still holds `shown`.
/// Returns false, with nothing changed, when another phone moved
/// or removed the line in between, so neither change is lost
/// without a word.
pub async fn set_quantity_from(
    pool: &PgPool,
    owner: &CartOwner,
    line_id: i64,
    quantity: i32,
    shown: i32,
) -> Result<bool, AppError> {
    let (ts, key, draft) = owner.binds();
    let sql = if quantity <= 0 {
        format!("DELETE FROM cart_lines WHERE id = $4 AND quantity = $5 AND {OWNER_WHERE}")
    } else {
        format!(
            "UPDATE cart_lines SET quantity = LEAST($6, {MAX_LINE_QUANTITY}) \
             WHERE id = $4 AND quantity = $5 AND {OWNER_WHERE}"
        )
    };
    let mut query = sqlx::query(&sql)
        .bind(ts)
        .bind(key)
        .bind(draft)
        .bind(line_id)
        .bind(shown);
    if quantity > 0 {
        query = query.bind(quantity);
    }
    let changed = query.execute(pool).await?.rows_affected() > 0;
    if changed && quantity > 0 {
        refresh_line_discount(pool, owner, line_id).await?;
    }
    Ok(changed)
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
    let (ts, key, draft) = owner.binds();
    if quantity <= 0 {
        sqlx::query(&format!(
            "DELETE FROM cart_lines WHERE id = $4 AND {OWNER_WHERE}"
        ))
        .bind(ts)
        .bind(key)
        .bind(draft)
        .bind(line_id)
        .execute(pool)
        .await?;
    } else {
        sqlx::query(&format!(
            "UPDATE cart_lines SET quantity = $4 WHERE id = $5 AND {OWNER_WHERE}"
        ))
        .bind(ts)
        .bind(key)
        .bind(draft)
        .bind(quantity.min(MAX_LINE_QUANTITY))
        .bind(line_id)
        .execute(pool)
        .await?;
        refresh_line_discount(pool, owner, line_id).await?;
    }
    Ok(())
}

/// Re-resolves a line's item discount after its quantity
/// changed (design section 3.3): a percent discount
/// re-resolves against the new gross; a fixed-yen discount
/// is capped at the new gross. The gross is recomputed from
/// the live item price plus the line's option deltas, the
/// same formula as `CartLineWithOptions::unit_price_yen`
/// (floored at zero, M13).
async fn refresh_line_discount(
    pool: &PgPool,
    owner: &CartOwner,
    line_id: i64,
) -> Result<(), AppError> {
    let (ts, key, draft) = owner.binds();
    sqlx::query(&format!(
        "UPDATE cart_lines cl SET discount_yen = CASE \
           WHEN cl.discount_kind = 'percent' THEN \
             (GREATEST(COALESCE((SELECT price_yen FROM menu_items \
                WHERE id = cl.item_id), cl.custom_price_yen, 0) \
              + COALESCE((SELECT SUM(COALESCE(ov.price_delta_yen, clo.price_delta_yen)) \
                FROM cart_line_options clo \
                LEFT JOIN option_values ov ON ov.id = clo.option_value_id \
                WHERE clo.cart_line_id = cl.id), 0), 0) \
              * cl.quantity * COALESCE(cl.discount_value, 0)) / 100 \
           WHEN cl.discount_kind = 'yen' THEN \
             LEAST(cl.discount_yen, \
               GREATEST(COALESCE((SELECT price_yen FROM menu_items \
                WHERE id = cl.item_id), cl.custom_price_yen, 0) \
              + COALESCE((SELECT SUM(COALESCE(ov.price_delta_yen, clo.price_delta_yen)) \
                FROM cart_line_options clo \
                LEFT JOIN option_values ov ON ov.id = clo.option_value_id \
                WHERE clo.cart_line_id = cl.id), 0), 0) \
              * cl.quantity) \
           ELSE 0 END \
         WHERE cl.id = $4 AND {OWNER_WHERE}"
    ))
    .bind(ts)
    .bind(key)
    .bind(draft)
    .bind(line_id)
    .execute(pool)
    .await?;
    Ok(())
}

/// Sets (or clears) one cart line's item discount. The
/// caller (the register) resolves the yen amount from the
/// line's current gross; this write stores the entered form
/// and the resolved yen together.
pub async fn set_line_discount(
    pool: &PgPool,
    owner: &CartOwner,
    line_id: i64,
    kind: Option<&str>,
    value: Option<i64>,
    resolved_yen: i64,
) -> Result<(), AppError> {
    let (ts, key, draft) = owner.binds();
    sqlx::query(&format!(
        "UPDATE cart_lines SET discount_kind = $4, discount_value = $5, discount_yen = $6 \
         WHERE id = $7 AND {OWNER_WHERE}"
    ))
    .bind(ts)
    .bind(key)
    .bind(draft)
    .bind(kind)
    .bind(value)
    .bind(resolved_yen)
    .bind(line_id)
    .execute(pool)
    .await?;
    Ok(())
}

/// Inserts one custom (ad-hoc) register line: no menu item
/// stands behind it -- the name, tax-inclusive price and tax
/// class keyed in at the counter ride on the line itself and
/// are snapshotted at placement like any menu item's.
/// Custom lines never merge: each insert is its own line.
/// Returns the new line's ID.
pub async fn insert_custom_line(
    pool: &PgPool,
    owner: &CartOwner,
    name: &str,
    price_yen: i64,
    tax_class: &str,
    quantity: i32,
    tax_kind: Option<&str>,
) -> Result<i64, AppError> {
    let (ts, key, draft) = owner.binds();
    let id: i64 = sqlx::query_scalar(
        "INSERT INTO cart_lines (table_session_id, cart_key, draft_id, item_id, \
         quantity, tax_kind, custom_name, custom_price_yen, custom_tax_class, \
         custom_tax_rate) \
         VALUES ($1, $2, $3, NULL, $4, $5, $6, $7, $8, $9) RETURNING id",
    )
    .bind(ts)
    .bind(key)
    .bind(draft)
    .bind(quantity)
    .bind(tax_kind)
    .bind(name)
    .bind(price_yen)
    .bind(tax_class)
    .bind(crate::models::tax::legacy_rate(tax_class))
    .fetch_one(pool)
    .await?;
    Ok(id)
}

/// Sets (or clears) one cart line's eat-in / takeout tax
/// toggle. The owner predicate matches every other line
/// mutation. Only the register calls this; phone carts keep
/// NULL, which reads as the cart's default mode.
pub async fn set_line_tax_kind(
    pool: &PgPool,
    owner: &CartOwner,
    line_id: i64,
    kind: Option<&str>,
) -> Result<(), AppError> {
    let (ts, key, draft) = owner.binds();
    sqlx::query(&format!(
        "UPDATE cart_lines SET tax_kind = $4 \
         WHERE id = $5 AND {OWNER_WHERE}"
    ))
    .bind(ts)
    .bind(key)
    .bind(draft)
    .bind(kind)
    .bind(line_id)
    .execute(pool)
    .await?;
    Ok(())
}

/// Deletes several of the owner's lines at once (the
/// register slip's Delete selected). IDs outside the
/// owner's cart simply match nothing.
pub async fn delete_lines(
    pool: &PgPool,
    owner: &CartOwner,
    line_ids: &[i64],
) -> Result<(), AppError> {
    if line_ids.is_empty() {
        return Ok(());
    }
    let (ts, key, draft) = owner.binds();
    sqlx::query(&format!(
        "DELETE FROM cart_lines WHERE id = ANY($4) AND {OWNER_WHERE}"
    ))
    .bind(ts)
    .bind(key)
    .bind(draft)
    .bind(line_ids)
    .execute(pool)
    .await?;
    Ok(())
}

/// Empties the owner's cart (after placement).
pub async fn clear(pool: &PgPool, owner: &CartOwner) -> Result<(), AppError> {
    let (ts, key, draft) = owner.binds();
    sqlx::query(&format!("DELETE FROM cart_lines WHERE {OWNER_WHERE}"))
        .bind(ts)
        .bind(key)
        .bind(draft)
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
    let (ts, key, draft) = owner.binds();
    sqlx::query(&format!("DELETE FROM cart_lines WHERE {OWNER_WHERE}"))
        .bind(ts)
        .bind(key)
        .bind(draft)
        .execute(&mut *conn)
        .await?;
    Ok(())
}

// ---------------------------------------------------------------------
// Register drafts (register hold/recall, design section 1.2):
// a draft is a first-class saved register receipt. Existence
// is the state — a draft lives until it is placed or
// discarded, and any staff member may recall any draft.

/// One register draft row, with its creator's display name.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct RegisterDraft {
    /// Surrogate draft ID.
    pub id: i64,
    /// The staff member who created the draft.
    pub staff_id: i64,
    /// The creator's display name.
    pub staff_name: String,
    /// The draft mode ('takeout'; dine-in uses sessions).
    pub mode: String,
    /// The branch this row belongs to (W1).
    pub branch_id: i64,
    /// Optional staff memo (e.g. the customer's name).
    pub label: Option<String>,
    /// When the draft was created.
    pub created_at: DateTime<Utc>,
    /// When the draft last changed.
    pub updated_at: DateTime<Utc>,
}

const DRAFT_COLUMNS: &str = "d.id, d.staff_id, s.display_name AS staff_name, d.mode, \
    d.branch_id, d.label, d.created_at, d.updated_at";

/// Creates an empty takeout draft for a staff member
/// in one branch (the register's working branch: a
/// draft, its cart and the order it becomes all belong
/// to that branch).
pub async fn create_draft(pool: &PgPool, branch_id: i64, staff_id: i64) -> Result<i64, AppError> {
    let id: i64 = sqlx::query_scalar(
        "INSERT INTO register_drafts (staff_id, mode, branch_id) \
         VALUES ($1, 'takeout', $2) RETURNING id",
    )
    .bind(staff_id)
    .bind(branch_id)
    .fetch_one(pool)
    .await?;
    Ok(id)
}

/// Creates a draft inside a transaction (the lazy
/// conversion of a legacy per-staff cart).
pub async fn create_draft_in_tx(
    conn: &mut sqlx::PgConnection,
    branch_id: i64,
    staff_id: i64,
) -> Result<i64, AppError> {
    let id: i64 = sqlx::query_scalar(
        "INSERT INTO register_drafts (staff_id, mode, branch_id) \
         VALUES ($1, 'takeout', $2) RETURNING id",
    )
    .bind(staff_id)
    .bind(branch_id)
    .fetch_one(&mut *conn)
    .await?;
    Ok(id)
}

/// One draft by ID.
pub async fn find_draft(pool: &PgPool, id: i64) -> Result<Option<RegisterDraft>, AppError> {
    let draft = sqlx::query_as::<_, RegisterDraft>(&format!(
        "SELECT {DRAFT_COLUMNS} FROM register_drafts d \
         JOIN staff s ON s.id = d.staff_id WHERE d.id = $1"
    ))
    .bind(id)
    .fetch_optional(pool)
    .await?;
    Ok(draft)
}

/// A staff member's most recent draft (the register's
/// default working receipt), when one exists.
pub async fn latest_draft_for_staff(
    pool: &PgPool,
    branch_id: i64,
    staff_id: i64,
) -> Result<Option<RegisterDraft>, AppError> {
    let draft = sqlx::query_as::<_, RegisterDraft>(&format!(
        "SELECT {DRAFT_COLUMNS} FROM register_drafts d \
         JOIN staff s ON s.id = d.staff_id WHERE d.staff_id = $1 AND d.branch_id = $2 \
         ORDER BY d.updated_at DESC, d.id DESC LIMIT 1"
    ))
    .bind(staff_id)
    .bind(branch_id)
    .fetch_optional(pool)
    .await?;
    Ok(draft)
}

/// Every open draft, most recently touched first — the
/// held-receipts list (shared across staff).
pub async fn list_drafts(pool: &PgPool, branch_id: i64) -> Result<Vec<RegisterDraft>, AppError> {
    let drafts = sqlx::query_as::<_, RegisterDraft>(&format!(
        "SELECT {DRAFT_COLUMNS} FROM register_drafts d \
         JOIN staff s ON s.id = d.staff_id WHERE d.branch_id = $1 \
         ORDER BY d.updated_at DESC, d.id DESC"
    ))
    .bind(branch_id)
    .fetch_all(pool)
    .await?;
    Ok(drafts)
}

/// Sets a draft's label (the Hold action's memo).
pub async fn set_draft_label(
    pool: &PgPool,
    draft_id: i64,
    label: Option<&str>,
) -> Result<(), AppError> {
    sqlx::query("UPDATE register_drafts SET label = $2, updated_at = now() WHERE id = $1")
        .bind(draft_id)
        .bind(label)
        .execute(pool)
        .await?;
    Ok(())
}

/// Touches a draft's updated_at (recall makes it the most
/// recent draft for its creator's default view).
pub async fn touch_draft(pool: &PgPool, draft_id: i64) -> Result<(), AppError> {
    sqlx::query("UPDATE register_drafts SET updated_at = now() WHERE id = $1")
        .bind(draft_id)
        .execute(pool)
        .await?;
    Ok(())
}

/// Deletes a draft row; its cart lines go with it (the
/// draft_id foreign key is ON DELETE CASCADE).
pub async fn delete_draft(pool: &PgPool, draft_id: i64) -> Result<(), AppError> {
    sqlx::query("DELETE FROM register_drafts WHERE id = $1")
        .bind(draft_id)
        .execute(pool)
        .await?;
    Ok(())
}

/// Deletes a draft row inside a transaction (placement
/// consumes the draft in the same transaction as the order).
pub async fn delete_draft_in_tx(
    conn: &mut sqlx::PgConnection,
    draft_id: i64,
) -> Result<(), AppError> {
    sqlx::query("DELETE FROM register_drafts WHERE id = $1")
        .bind(draft_id)
        .execute(&mut *conn)
        .await?;
    Ok(())
}

/// How many lines sit under a legacy cart key (the lazy
/// conversion's trigger check).
pub async fn count_key_lines(pool: &PgPool, cart_key: &str) -> Result<i64, AppError> {
    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM cart_lines WHERE cart_key = $1")
        .bind(cart_key)
        .fetch_one(pool)
        .await?;
    Ok(count)
}

/// Moves every line under a legacy cart key onto a draft
/// (the one-off lazy conversion of design section 1.2).
pub async fn move_key_lines_to_draft(
    pool: &PgPool,
    cart_key: &str,
    draft_id: i64,
) -> Result<(), AppError> {
    sqlx::query("UPDATE cart_lines SET draft_id = $2, cart_key = NULL WHERE cart_key = $1")
        .bind(cart_key)
        .bind(draft_id)
        .execute(pool)
        .await?;
    Ok(())
}

/// The branch a phone takeout cart belongs to (DV-5), when
/// recorded. A key with no row is the default branch's.
pub async fn takeout_cart_branch(pool: &PgPool, cart_key: &str) -> Result<Option<i64>, AppError> {
    let branch: Option<i64> =
        sqlx::query_scalar("SELECT branch_id FROM takeout_carts WHERE cart_key = $1")
            .bind(cart_key)
            .fetch_optional(pool)
            .await?;
    Ok(branch)
}

/// Records the branch of a phone takeout cart (DV-5). A key
/// keeps the branch it was first given.
pub async fn record_takeout_cart(
    pool: &PgPool,
    cart_key: &str,
    branch_id: i64,
) -> Result<(), AppError> {
    sqlx::query(
        "INSERT INTO takeout_carts (cart_key, branch_id) VALUES ($1, $2) \
         ON CONFLICT (cart_key) DO NOTHING",
    )
    .bind(cart_key)
    .bind(branch_id)
    .execute(pool)
    .await?;
    Ok(())
}

/// UX-C8: a removed cart line exactly as it was stored, kept
/// for the slip's Undo window. Timestamps are kept as epoch
/// microseconds (the database's own precision), so a restore
/// puts back the identical row.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct RemovedLine {
    /// The line's id, restored as is (its place in the list).
    pub id: i64,
    /// Owner: table session.
    pub table_session_id: Option<i64>,
    /// Owner: takeout cart key.
    pub cart_key: Option<String>,
    /// Owner: register draft.
    pub draft_id: Option<i64>,
    /// The menu item (None for a custom line).
    pub item_id: Option<i64>,
    /// Quantity.
    pub quantity: i32,
    /// Line note.
    pub note: Option<String>,
    /// Created, epoch microseconds.
    pub created_us: i64,
    /// Updated, epoch microseconds.
    pub updated_us: i64,
    /// Item discount kind.
    pub discount_kind: Option<String>,
    /// Item discount entered value.
    pub discount_value: Option<i64>,
    /// Item discount resolved yen.
    pub discount_yen: i64,
    /// Eat-in / takeout tax kind.
    pub tax_kind: Option<String>,
    /// Custom line name.
    pub custom_name: Option<String>,
    /// Custom line price.
    pub custom_price_yen: Option<i64>,
    /// Custom line tax rate.
    pub custom_tax_rate: Option<i32>,
    /// Custom line tax class.
    pub custom_tax_class: Option<String>,
    /// The line's chosen options.
    pub options: Vec<RemovedOption>,
}

/// UX-C8: one chosen option of a removed line, as stored.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, sqlx::FromRow)]
pub struct RemovedOption {
    /// The option row's id, restored as is.
    pub id: i64,
    /// Its line.
    pub cart_line_id: i64,
    /// The chosen value.
    pub option_value_id: i64,
    /// Option name snapshot.
    pub option_name: String,
    /// Value name snapshot.
    pub value_name: String,
    /// Price delta.
    pub price_delta_yen: i64,
    /// English option name.
    pub option_name_en: Option<String>,
    /// English value name.
    pub value_name_en: Option<String>,
}

#[derive(sqlx::FromRow)]
struct RemovedLineRow {
    id: i64,
    table_session_id: Option<i64>,
    cart_key: Option<String>,
    draft_id: Option<i64>,
    item_id: Option<i64>,
    quantity: i32,
    note: Option<String>,
    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
    discount_kind: Option<String>,
    discount_value: Option<i64>,
    discount_yen: i64,
    tax_kind: Option<String>,
    custom_name: Option<String>,
    custom_price_yen: Option<i64>,
    custom_tax_rate: Option<i32>,
    custom_tax_class: Option<String>,
}

/// UX-C8: removes the named lines of one owner and returns
/// them exactly as stored, options included, in list order.
/// One transaction, so what is returned is precisely what
/// was deleted.
pub async fn take_lines(
    pool: &PgPool,
    owner: &CartOwner,
    line_ids: &[i64],
) -> Result<Vec<RemovedLine>, AppError> {
    if line_ids.is_empty() {
        return Ok(Vec::new());
    }
    let (ts, key, draft) = owner.binds();
    let mut tx = pool.begin().await?;
    let rows = sqlx::query_as::<_, RemovedLineRow>(&format!(
        "SELECT id, table_session_id, cart_key, draft_id, item_id, quantity, note, created_at, \
         updated_at, discount_kind, discount_value, discount_yen, tax_kind, custom_name, \
         custom_price_yen, custom_tax_rate, custom_tax_class \
         FROM cart_lines WHERE id = ANY($4) AND {OWNER_WHERE} ORDER BY id FOR UPDATE"
    ))
    .bind(ts)
    .bind(key)
    .bind(draft)
    .bind(line_ids)
    .fetch_all(&mut *tx)
    .await?;
    let ids: Vec<i64> = rows.iter().map(|row| row.id).collect();
    let options = sqlx::query_as::<_, RemovedOption>(
        "SELECT id, cart_line_id, option_value_id, option_name, value_name, price_delta_yen, \
         option_name_en, value_name_en FROM cart_line_options WHERE cart_line_id = ANY($1) ORDER BY id",
    )
    .bind(&ids)
    .fetch_all(&mut *tx)
    .await?;
    sqlx::query("DELETE FROM cart_lines WHERE id = ANY($1)")
        .bind(&ids)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(rows
        .into_iter()
        .map(|row| RemovedLine {
            options: options
                .iter()
                .filter(|option| option.cart_line_id == row.id)
                .cloned()
                .collect(),
            id: row.id,
            table_session_id: row.table_session_id,
            cart_key: row.cart_key,
            draft_id: row.draft_id,
            item_id: row.item_id,
            quantity: row.quantity,
            note: row.note,
            created_us: row.created_at.timestamp_micros(),
            updated_us: row.updated_at.timestamp_micros(),
            discount_kind: row.discount_kind,
            discount_value: row.discount_value,
            discount_yen: row.discount_yen,
            tax_kind: row.tax_kind,
            custom_name: row.custom_name,
            custom_price_yen: row.custom_price_yen,
            custom_tax_rate: row.custom_tax_rate,
            custom_tax_class: row.custom_tax_class,
        })
        .collect())
}

/// UX-C8: puts removed lines back exactly — same ids (so the
/// same place in the list), same fields, same options — in
/// one transaction. A line already back (a repeated Undo) is
/// left alone, so restoring twice restores once. Returns how
/// many lines came back.
pub async fn restore_lines(pool: &PgPool, lines: &[RemovedLine]) -> Result<usize, AppError> {
    let mut tx = pool.begin().await?;
    let mut restored = 0;
    for line in lines {
        let created = DateTime::from_timestamp_micros(line.created_us).unwrap_or_else(Utc::now);
        let updated = DateTime::from_timestamp_micros(line.updated_us).unwrap_or(created);
        let inserted = sqlx::query(
            "INSERT INTO cart_lines (id, table_session_id, cart_key, draft_id, item_id, quantity, \
             note, created_at, updated_at, discount_kind, discount_value, discount_yen, tax_kind, \
             custom_name, custom_price_yen, custom_tax_rate, custom_tax_class) \
             OVERRIDING SYSTEM VALUE \
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16, $17) \
             ON CONFLICT (id) DO NOTHING",
        )
        .bind(line.id)
        .bind(line.table_session_id)
        .bind(&line.cart_key)
        .bind(line.draft_id)
        .bind(line.item_id)
        .bind(line.quantity)
        .bind(&line.note)
        .bind(created)
        .bind(updated)
        .bind(&line.discount_kind)
        .bind(line.discount_value)
        .bind(line.discount_yen)
        .bind(&line.tax_kind)
        .bind(&line.custom_name)
        .bind(line.custom_price_yen)
        .bind(line.custom_tax_rate)
        .bind(&line.custom_tax_class)
        .execute(&mut *tx)
        .await?
        .rows_affected();
        if inserted == 0 {
            continue;
        }
        restored += 1;
        for option in &line.options {
            sqlx::query(
                "INSERT INTO cart_line_options (id, cart_line_id, option_value_id, option_name, \
                 value_name, price_delta_yen, option_name_en, value_name_en) OVERRIDING SYSTEM VALUE \
                 VALUES ($1, $2, $3, $4, $5, $6, $7, $8) ON CONFLICT (id) DO NOTHING",
            )
            .bind(option.id)
            .bind(option.cart_line_id)
            .bind(option.option_value_id)
            .bind(&option.option_name)
            .bind(&option.value_name)
            .bind(option.price_delta_yen)
            .bind(&option.option_name_en)
            .bind(&option.value_name_en)
            .execute(&mut *tx)
            .await?;
        }
    }
    tx.commit().await?;
    Ok(restored)
}
