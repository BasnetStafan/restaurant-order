//! Table access (KR-1, spec §15.4, WORKBOOK_TABLE_ACCESS): each
//! phone that joins a table's visit holds a row here, its right
//! to change that visit. Refused attempts are kept append-only
//! in `table_access_events` and shown to staff for the rest of
//! the business date. No customer identity is stored: a phone
//! is "Phone n" of one visit, nothing more.

use std::collections::HashMap;

use chrono::{DateTime, NaiveDate, Utc};
use sqlx::PgPool;

use crate::error::AppError;
use crate::models::jst::branch_business_date_sql;
use crate::models::ordering::TableSession;

/// A phone joining more than this many minutes after the visit
/// opened shows as "New phone" on the tile (TQ-2 (a)).
pub const LATE_JOIN_MINUTES: i64 = 15;

/// A visit only returning phones joined, still unused after this
/// many minutes, makes way for the next party (TA-15).
pub const RETURN_IDLE_MINUTES: i64 = 15;

/// One phone of a visit.
#[derive(Clone, sqlx::FromRow)]
pub struct Phone {
    /// Row ID: the right the phone's session holds.
    pub id: i64,
    /// The visit it belongs to.
    pub table_session_id: i64,
    /// 1, 2, 3… within the visit.
    pub phone_no: i32,
    /// When it joined.
    pub joined_at: DateTime<Utc>,
    /// None while live; "removed" or "reset" once staff ended it.
    pub removal: Option<String>,
}

/// What a refused attempt was (the event kinds of the table).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum RefusedKind {
    /// Opening the link (join or open).
    Join,
    /// Adding to the cart, changing a line, reordering.
    Add,
    /// Placing an order.
    Order,
    /// Calling staff, requesting the bill, paying at the register.
    Action,
}

impl RefusedKind {
    /// The stored code.
    pub fn code(self) -> &'static str {
        match self {
            Self::Join => "join_refused",
            Self::Add => "add_refused",
            Self::Order => "order_refused",
            Self::Action => "action_refused",
        }
    }
}

/// Loads the phone rows with these IDs.
pub async fn find_many(db: impl sqlx::PgExecutor<'_>, ids: &[i64]) -> Result<Vec<Phone>, AppError> {
    Ok(sqlx::query_as(
        "SELECT id, table_session_id, phone_no, joined_at, removal \
         FROM table_session_phones WHERE id = ANY($1)",
    )
    .bind(ids)
    .fetch_all(db)
    .await?)
}

/// Loads one phone row.
pub async fn find(db: impl sqlx::PgExecutor<'_>, id: i64) -> Result<Option<Phone>, AppError> {
    Ok(sqlx::query_as(
        "SELECT id, table_session_id, phone_no, joined_at, removal \
         FROM table_session_phones WHERE id = $1",
    )
    .bind(id)
    .fetch_optional(db)
    .await?)
}

/// Locks the table's row for one QR entry, so entries at one table
/// run one after another (TA-17). Orders and payments only refer
/// to the row and do not wait for it.
pub async fn lock_table_entry(
    conn: &mut sqlx::PgConnection,
    table_id: i64,
) -> Result<(), AppError> {
    sqlx::query("SELECT id FROM dining_tables WHERE id = $1 FOR NO KEY UPDATE")
        .bind(table_id)
        .execute(&mut *conn)
        .await?;
    Ok(())
}

/// Adds a phone to the visit in a transaction of its own; see
/// [`join_on`].
pub async fn join(pool: &PgPool, table_session_id: i64) -> Result<Phone, AppError> {
    let mut tx = pool.begin().await?;
    let phone = join_on(&mut tx, table_session_id, None).await?;
    tx.commit().await?;
    Ok(phone)
}

/// Adds a phone to the visit as the next Phone n. The session
/// row lock serialises simultaneous scans, so two phones never
/// share a number. `returned_from` is the visit this phone was
/// billed on earlier today, when it comes back (TA-4).
pub async fn join_on(
    conn: &mut sqlx::PgConnection,
    table_session_id: i64,
    returned_from: Option<i64>,
) -> Result<Phone, AppError> {
    sqlx::query("SELECT id FROM table_sessions WHERE id = $1 FOR UPDATE")
        .bind(table_session_id)
        .execute(&mut *conn)
        .await?;
    let phone: Phone = sqlx::query_as(
        "INSERT INTO table_session_phones (table_session_id, phone_no, returned_from) \
         SELECT $1, COALESCE(MAX(phone_no), 0) + 1, $2::bigint FROM table_session_phones \
          WHERE table_session_id = $1 \
         RETURNING id, table_session_id, phone_no, joined_at, removal",
    )
    .bind(table_session_id)
    .bind(returned_from)
    .fetch_one(&mut *conn)
    .await?;
    Ok(phone)
}

/// Whether the visit was started again by the party of one of the
/// `ended` visits: a phone in it (not one staff removed) came from
/// such a visit, directly or through visits in between. A visit a
/// phone joined fresh may have held two parties, so nothing is
/// followed back through it (TA-18).
pub async fn is_same_party(
    conn: &mut sqlx::PgConnection,
    table_session_id: i64,
    ended: &[i64],
) -> Result<bool, AppError> {
    Ok(sqlx::query_scalar(
        "WITH RECURSIVE earlier (id) AS ( \
             SELECT returned_from FROM table_session_phones \
              WHERE table_session_id = $1 AND returned_from IS NOT NULL \
                AND removal IS DISTINCT FROM 'removed' \
             UNION \
             SELECT p.returned_from FROM table_session_phones p \
               JOIN earlier e ON e.id = p.table_session_id \
              WHERE p.returned_from IS NOT NULL \
                AND p.removal IS DISTINCT FROM 'removed' \
                AND NOT EXISTS (SELECT 1 FROM table_session_phones n \
                                 WHERE n.table_session_id = e.id \
                                   AND n.returned_from IS NULL \
                                   AND n.removal IS DISTINCT FROM 'removed')) \
         SELECT EXISTS (SELECT 1 FROM earlier WHERE id = ANY($2))",
    )
    .bind(table_session_id)
    .bind(ended)
    .fetch_one(&mut *conn)
    .await?)
}

/// Closes an unused visit that only returning phones ever joined
/// (TA-15): open, with nothing ordered, in the cart or asked of
/// staff, and no phone joining for [`RETURN_IDLE_MINUTES`]. A paid
/// guest who opened the link from elsewhere must not be sitting in
/// the next party's visit. The visit is locked first and checked
/// after, so a cart line, order or call being added is seen. True
/// when it was closed.
pub async fn close_unused_return(
    conn: &mut sqlx::PgConnection,
    table_session_id: i64,
) -> Result<bool, AppError> {
    sqlx::query("SELECT id FROM table_sessions WHERE id = $1 FOR UPDATE")
        .bind(table_session_id)
        .execute(&mut *conn)
        .await?;
    let done = sqlx::query(&format!(
        "UPDATE table_sessions ts SET status = 'closed', closed_at = now() \
          WHERE ts.id = $1 AND ts.status = 'open' \
            AND EXISTS (SELECT 1 FROM table_session_phones p WHERE p.table_session_id = ts.id) \
            AND NOT EXISTS (SELECT 1 FROM table_session_phones p \
                             WHERE p.table_session_id = ts.id \
                               AND (p.returned_from IS NULL \
                                    OR p.joined_at > now() - interval '{RETURN_IDLE_MINUTES} minutes')) \
            AND NOT EXISTS (SELECT 1 FROM orders o WHERE o.table_session_id = ts.id) \
            AND NOT EXISTS (SELECT 1 FROM payments y WHERE y.table_session_id = ts.id) \
            AND NOT EXISTS (SELECT 1 FROM cart_lines c WHERE c.table_session_id = ts.id) \
            AND NOT EXISTS (SELECT 1 FROM staff_calls s WHERE s.table_session_id = ts.id)"
    ))
    .bind(table_session_id)
    .execute(&mut *conn)
    .await?;
    Ok(done.rows_affected() == 1)
}

/// Whether the phone still holds a right to the visit, read on
/// the caller's transaction (the placement re-check, under the
/// session lock).
pub async fn is_live_on(
    conn: &mut sqlx::PgConnection,
    phone_id: i64,
    table_session_id: i64,
) -> Result<bool, AppError> {
    let live: Option<i64> = sqlx::query_scalar(
        "SELECT id FROM table_session_phones \
         WHERE id = $1 AND table_session_id = $2 AND removed_at IS NULL",
    )
    .bind(phone_id)
    .bind(table_session_id)
    .fetch_optional(&mut *conn)
    .await?;
    Ok(live.is_some())
}

/// Stamps the phone that placed a round, on the placement's
/// transaction.
pub async fn set_order_phone(
    conn: &mut sqlx::PgConnection,
    order_id: i64,
    phone_id: i64,
) -> Result<(), AppError> {
    sqlx::query("UPDATE orders SET phone_id = $2 WHERE id = $1")
        .bind(order_id)
        .bind(phone_id)
        .execute(&mut *conn)
        .await?;
    Ok(())
}

/// The visit's phones, in number order (the S-12 panel).
pub async fn list_for_session(
    pool: &PgPool,
    table_session_id: i64,
) -> Result<Vec<Phone>, AppError> {
    Ok(sqlx::query_as(
        "SELECT id, table_session_id, phone_no, joined_at, removal \
         FROM table_session_phones WHERE table_session_id = $1 ORDER BY phone_no",
    )
    .bind(table_session_id)
    .fetch_all(pool)
    .await?)
}

/// Ends one live phone's right ("Remove phone n"). Returns false
/// when no live phone has that number.
pub async fn remove(
    pool: &PgPool,
    table_session_id: i64,
    phone_no: i32,
    staff_id: i64,
) -> Result<bool, AppError> {
    let done = sqlx::query(
        "UPDATE table_session_phones \
         SET removed_at = now(), removed_by = $3, removal = 'removed' \
         WHERE table_session_id = $1 AND phone_no = $2 AND removed_at IS NULL",
    )
    .bind(table_session_id)
    .bind(phone_no)
    .bind(staff_id)
    .execute(pool)
    .await?;
    Ok(done.rows_affected() == 1)
}

/// Ends every live phone's right ("Reset phones"). Each phone may
/// scan again and rejoin. Returns how many were live.
pub async fn reset(pool: &PgPool, table_session_id: i64, staff_id: i64) -> Result<u64, AppError> {
    let done = sqlx::query(
        "UPDATE table_session_phones \
         SET removed_at = now(), removed_by = $2, removal = 'reset' \
         WHERE table_session_id = $1 AND removed_at IS NULL",
    )
    .bind(table_session_id)
    .bind(staff_id)
    .execute(pool)
    .await?;
    Ok(done.rows_affected())
}

/// Records one refused attempt (append-only). A failure to record
/// never turns the refusal into an error: it is logged.
pub async fn record_refused(
    pool: &PgPool,
    branch_id: i64,
    table_id: i64,
    table_session_id: Option<i64>,
    kind: RefusedKind,
) {
    let result = sqlx::query(
        "INSERT INTO table_access_events (branch_id, table_id, table_session_id, kind) \
         VALUES ($1, $2, $3, $4)",
    )
    .bind(branch_id)
    .bind(table_id)
    .bind(table_session_id)
    .bind(kind.code())
    .execute(pool)
    .await;
    if let Err(e) = result {
        tracing::error!(table_id, "table access event record failed: {e}");
    }
}

/// The business date an instant falls on for the branch (its
/// cutoff), e.g. the date a visit ended.
pub async fn business_date_of(
    pool: &PgPool,
    branch_id: i64,
    instant: DateTime<Utc>,
) -> Result<NaiveDate, AppError> {
    let expr = branch_business_date_sql("$1::timestamptz", branch_id);
    Ok(sqlx::query_scalar(&format!("SELECT {expr}"))
        .bind(instant)
        .fetch_one(pool)
        .await?)
}

/// The business date a closed visit ended on (TA-4): the date it
/// was billed or voided, whichever date it opened on. A visit with
/// no live order, payment or void is one the day rollover closed
/// (the same test the rollover selects by), and it stays with the
/// date it opened on.
pub async fn ended_business_date(
    pool: &PgPool,
    visit: &TableSession,
) -> Result<NaiveDate, AppError> {
    let settled: bool = visit.voided_at.is_some()
        || sqlx::query_scalar(
            "SELECT EXISTS (SELECT 1 FROM orders o WHERE o.table_session_id = $1 \
                            AND o.status NOT IN ('cancelled', 'voided')) \
                 OR EXISTS (SELECT 1 FROM payments p WHERE p.table_session_id = $1)",
        )
        .bind(visit.id)
        .fetch_one(pool)
        .await?;
    let ended = match visit.closed_at {
        Some(closed_at) if settled => closed_at,
        _ => visit.opened_at,
    };
    business_date_of(pool, visit.branch_id, ended).await
}

/// The access notices of one live visit's tile.
#[derive(Default, Clone)]
pub struct TileAccess {
    /// Live phones.
    pub phones: i64,
    /// The latest live phone that joined late (TQ-2), if any.
    pub late_join_at: Option<DateTime<Utc>>,
}

/// Live-phone counts and late joins for the branch's open visits,
/// keyed by session.
pub async fn tile_access(
    pool: &PgPool,
    branch_id: i64,
) -> Result<HashMap<i64, TileAccess>, AppError> {
    let rows: Vec<(i64, i64, Option<DateTime<Utc>>)> = sqlx::query_as(&format!(
        "SELECT s.id, count(p.id), \
                max(p.joined_at) FILTER (WHERE p.joined_at > s.opened_at + interval '{LATE_JOIN_MINUTES} minutes') \
         FROM table_sessions s \
         JOIN table_session_phones p ON p.table_session_id = s.id AND p.removed_at IS NULL \
         WHERE s.branch_id = $1 AND s.status <> 'closed' \
         GROUP BY s.id"
    ))
    .bind(branch_id)
    .fetch_all(pool)
    .await?;
    Ok(rows
        .into_iter()
        .map(|(id, phones, late_join_at)| {
            (
                id,
                TileAccess {
                    phones,
                    late_join_at,
                },
            )
        })
        .collect())
}

/// Today's refused attempts of one kind at one table, as the board
/// lists them: repeats fold into one line with their count.
#[derive(sqlx::FromRow)]
pub struct BlockedAttempt {
    /// The table.
    pub table_id: i64,
    /// Its label.
    pub table_label: String,
    /// The event code.
    pub kind: String,
    /// The latest attempt of this kind at this table.
    pub created_at: DateTime<Utc>,
    /// How many attempts of this kind today.
    pub attempts: i64,
}

/// Today's refused attempts in the branch, grouped by table and
/// kind, latest first (the board list and the tiles' "Blocked
/// attempt" notice). "Today" is the business date under the branch
/// cutoff, so the list clears at the rollover.
pub async fn blocked_today(pool: &PgPool, branch_id: i64) -> Result<Vec<BlockedAttempt>, AppError> {
    let day = branch_business_date_sql("e.created_at", branch_id);
    let today = branch_business_date_sql("now()", branch_id);
    Ok(sqlx::query_as(&format!(
        "SELECT e.table_id, t.label AS table_label, e.kind, \
                max(e.created_at) AS created_at, count(*) AS attempts \
         FROM table_access_events e JOIN dining_tables t ON t.id = e.table_id \
         WHERE e.branch_id = $1 AND e.created_at > now() - interval '2 days' \
           AND {day} = {today} \
         GROUP BY e.table_id, t.label, e.kind \
         ORDER BY max(e.created_at) DESC, e.table_id, e.kind LIMIT 50"
    ))
    .bind(branch_id)
    .fetch_all(pool)
    .await?)
}

/// Who placed each order of the given orders: the phone number,
/// or None for a staff (counter) round or an order placed before
/// phones were recorded. Keyed by order ID.
pub async fn round_phones(
    pool: &PgPool,
    order_ids: &[i64],
) -> Result<HashMap<i64, Option<i32>>, AppError> {
    if order_ids.is_empty() {
        return Ok(HashMap::new());
    }
    let rows: Vec<(i64, Option<i32>)> = sqlx::query_as(
        "SELECT o.id, p.phone_no FROM orders o \
         LEFT JOIN table_session_phones p ON p.id = o.phone_id \
         WHERE o.id = ANY($1)",
    )
    .bind(order_ids)
    .fetch_all(pool)
    .await?;
    Ok(rows.into_iter().collect())
}
