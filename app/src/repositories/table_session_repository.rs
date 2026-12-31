//! Table session persistence.

use sqlx::PgPool;

use crate::error::AppError;
use crate::models::ordering::TableSession;

const COLUMNS: &str = "id, table_id, branch_id, status, opened_at, closed_at, created_at, updated_at, register_pay_at, register_pay_amount_yen, frozen_total_yen, frozen_tax_json, bill_discount_kind, bill_discount_value, bill_discount_yen, bill_discount_label, voided_at, voided_by, bill_started_by";

/// The table's live session (open or bill_requested), if any.
/// At most one can exist — a partial unique index enforces it.
pub async fn find_live_by_table(
    db: impl sqlx::PgExecutor<'_>,
    table_id: i64,
) -> Result<Option<TableSession>, AppError> {
    Ok(sqlx::query_as::<_, TableSession>(&format!(
        "SELECT {COLUMNS} FROM table_sessions \
         WHERE table_id = $1 AND status IN ('open', 'bill_requested') ORDER BY id DESC"
    ))
    .bind(table_id)
    .fetch_optional(db)
    .await?)
}

/// The tables of a branch with a live session (open or
/// bill_requested).
pub async fn live_table_ids(pool: &PgPool, branch_id: i64) -> Result<Vec<i64>, AppError> {
    Ok(sqlx::query_scalar(
        "SELECT table_id FROM table_sessions \
         WHERE branch_id = $1 AND status IN ('open', 'bill_requested')",
    )
    .bind(branch_id)
    .fetch_all(pool)
    .await?)
}

/// Whether a visit has a payment in progress.
pub async fn has_pending_payment(conn: &mut sqlx::PgConnection, id: i64) -> Result<bool, AppError> {
    Ok(sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM payments \
          WHERE table_session_id = $1 AND status = 'pending')",
    )
    .bind(id)
    .fetch_one(conn)
    .await?)
}

/// One table session by ID.
pub async fn find_by_id(
    db: impl sqlx::PgExecutor<'_>,
    id: i64,
) -> Result<Option<TableSession>, AppError> {
    Ok(sqlx::query_as::<_, TableSession>(&format!(
        "SELECT {COLUMNS} FROM table_sessions WHERE id = $1"
    ))
    .bind(id)
    .fetch_optional(db)
    .await?)
}

/// Opens a session for the table unless a live one already
/// exists (the insert is ignored on the partial unique index),
/// so concurrent first scans converge on one session.
pub async fn open_for_table(pool: &PgPool, table_id: i64) -> Result<TableSession, AppError> {
    insert_unless_live(pool, table_id).await?;
    match find_live_by_table(pool, table_id).await? {
        Some(session) => Ok(session),
        None => Err(AppError::Conflict(
            "table session could not be opened".to_string(),
        )),
    }
}

/// Inserts a live session for the table unless one exists. True
/// when this call opened it; false when someone else's is live.
pub async fn insert_unless_live(
    db: impl sqlx::PgExecutor<'_>,
    table_id: i64,
) -> Result<bool, AppError> {
    // The session inherits its branch from the table
    // row itself (W1): the token -> table -> branch
    // chain is resolved in SQL, never from a request.
    // The row lock waits for a deletion in progress and
    // then finds no table to open.
    let done = sqlx::query(
        "INSERT INTO table_sessions (table_id, branch_id) \
         SELECT id, branch_id FROM dining_tables \
          WHERE id = $1 AND deleted_at IS NULL FOR KEY SHARE \
         ON CONFLICT (table_id) WHERE status IN ('open', 'bill_requested') DO NOTHING",
    )
    .bind(table_id)
    .execute(db)
    .await?;
    Ok(done.rows_affected() == 1)
}

/// Freezes the bill (M6): open → bill_requested and writes
/// the total/tax snapshot in the same update, so a session
/// is never bill_requested without its frozen figures.
/// Returns the rows affected (0 when the session was not
/// open — a lost request race).
pub async fn freeze_bill(
    conn: &mut sqlx::PgConnection,
    id: i64,
    total_yen: i64,
    tax_json: &str,
    started_by: Option<i64>,
) -> Result<u64, AppError> {
    Ok(sqlx::query(
        "UPDATE table_sessions
            SET status = 'bill_requested', frozen_total_yen = $2, frozen_tax_json = $3,
                bill_started_by = $4
          WHERE id = $1 AND status = 'open'",
    )
    .bind(id)
    .bind(total_yen)
    .bind(tax_json)
    .bind(started_by)
    .execute(&mut *conn)
    .await?
    .rows_affected())
}

/// One session by ID, locked FOR UPDATE inside the caller's
/// transaction (the billing money paths serialise on this
/// row: captures and counter payments cannot interleave).
pub async fn find_by_id_in_tx(
    tx: &mut sqlx::PgConnection,
    id: i64,
) -> Result<Option<TableSession>, AppError> {
    Ok(sqlx::query_as::<_, TableSession>(&format!(
        "SELECT {COLUMNS} FROM table_sessions WHERE id = $1 FOR UPDATE"
    ))
    .bind(id)
    .fetch_optional(&mut *tx)
    .await?)
}

/// The session move, with MONEY-5's settlement stamp: when the
/// session closes, every order of it that has no `sales_at` yet
/// takes the closing instant, so the whole bill counts on the
/// business date it was paid (WORKBOOK_BILL_BUSINESS_DATE).
/// One statement, so the stamp and the close cannot part.
const SET_STATUS_SQL: &str = "WITH moved AS ( \
         UPDATE table_sessions SET status = $2, \
         closed_at = CASE WHEN $2 = 'closed' THEN now() ELSE closed_at END \
         WHERE id = $1 RETURNING id, status) \
     UPDATE orders o SET sales_at = now() \
       FROM moved m \
      WHERE m.status = 'closed' AND o.table_session_id = m.id AND o.sales_at IS NULL";

/// Closes a visit whose bill is fully paid, inside the payment's
/// transaction (WORKBOOK_QR_PER_PARTY): the session closes, its
/// orders still on the way count as served, its open staff calls
/// are resolved, and the table's QR stops until staff make a new
/// one for the next party. `staff_id` is who took the payment;
/// None for a payment that arrived by itself.
pub async fn close_paid_in_tx(
    tx: &mut sqlx::PgConnection,
    id: i64,
    staff_id: Option<i64>,
) -> Result<(), AppError> {
    set_status_in_tx(&mut *tx, id, "closed").await?;
    sqlx::query(
        "WITH waiting AS ( \
             SELECT id, branch_id, status FROM orders \
              WHERE table_session_id = $1 AND status IN ('placed', 'cooking', 'ready') \
              ORDER BY id FOR UPDATE), \
         served AS ( \
             UPDATE orders o SET status = 'served', updated_by = COALESCE($2, o.updated_by) \
               FROM waiting w WHERE o.id = w.id \
             RETURNING o.id, w.branch_id, w.status AS from_status) \
         INSERT INTO order_status_events (order_id, branch_id, from_status, to_status, staff_id) \
         SELECT id, branch_id, from_status, 'served', $2 FROM served ORDER BY id",
    )
    .bind(id)
    .bind(staff_id)
    .execute(&mut *tx)
    .await?;
    sqlx::query(
        "UPDATE staff_calls SET resolved_at = now() \
         WHERE table_session_id = $1 AND resolved_at IS NULL",
    )
    .bind(id)
    .execute(&mut *tx)
    .await?;
    sqlx::query(
        "UPDATE dining_tables t SET qr_retired_at = now() \
           FROM table_sessions s WHERE s.id = $1 AND t.id = s.table_id",
    )
    .bind(id)
    .execute(&mut *tx)
    .await?;
    Ok(())
}

/// One session's status, locked, or None while another
/// transaction (a payment, an order) holds it.
pub async fn try_lock_status_in_tx(
    tx: &mut sqlx::PgConnection,
    id: i64,
) -> Result<Option<String>, AppError> {
    Ok(
        sqlx::query_scalar(
            "SELECT status FROM table_sessions WHERE id = $1 FOR UPDATE SKIP LOCKED",
        )
        .bind(id)
        .fetch_optional(&mut *tx)
        .await?,
    )
}

/// Moves a session to a new status inside the caller's
/// transaction, stamping closed_at (and the orders' sales_at)
/// when it closes.
pub async fn set_status_in_tx(
    tx: &mut sqlx::PgConnection,
    id: i64,
    status: &str,
) -> Result<(), AppError> {
    sqlx::query(SET_STATUS_SQL)
        .bind(id)
        .bind(status)
        .execute(&mut *tx)
        .await?;
    Ok(())
}

/// The billing list's sessions: live ones (open /
/// bill_requested) plus today's closed ones, newest first —
/// the count for the pager. Open sessions with a zero bill
/// are excluded here (Batch 5): the billing list has never
/// shown them, and counting them would make the pager lie
/// about how many rows its pages hold.
fn billable_where(branch_id: i64) -> String {
    format!(
        "(status IN ('open', 'bill_requested') \
     OR (status = 'closed' AND {})) \
 AND (status <> 'open' OR COALESCE(( \
     SELECT SUM(o.total_yen) FROM orders o \
      WHERE o.table_session_id = table_sessions.id AND o.status NOT IN ('cancelled', 'voided')), 0) > 0)",
        crate::models::jst::since_business_day_start_sql("closed_at", branch_id)
    )
}

/// How many sessions the billing list shows (the pager's
/// total).
pub async fn count_billable(
    pool: &PgPool,
    branch_id: i64,
    include_settled: bool,
) -> Result<i64, AppError> {
    let billable = billable_where(branch_id);
    Ok(sqlx::query_scalar(&format!(
        "SELECT count(*) FROM table_sessions \
         WHERE branch_id = $1 AND {billable} \
         AND ($2 OR status <> 'closed')"
    ))
    .bind(branch_id)
    .bind(include_settled)
    .fetch_one(pool)
    .await?)
}

/// How many of the branch's billable sessions are
/// waiting on a bill request right now (the billing
/// list's summary card).
pub async fn count_bill_requested(pool: &PgPool, branch_id: i64) -> Result<i64, AppError> {
    let billable = billable_where(branch_id);
    Ok(sqlx::query_scalar(&format!(
        "SELECT count(*) FROM table_sessions \
         WHERE branch_id = $1 AND {billable} \
         AND status = 'bill_requested'"
    ))
    .bind(branch_id)
    .fetch_one(pool)
    .await?)
}

/// One page of the billing list's sessions.
pub async fn list_billable_paged(
    pool: &PgPool,
    branch_id: i64,
    limit: i64,
    offset: i64,
    include_settled: bool,
) -> Result<Vec<TableSession>, AppError> {
    let billable = billable_where(branch_id);
    Ok(sqlx::query_as::<_, TableSession>(&format!(
        "SELECT {COLUMNS} FROM table_sessions \
         WHERE branch_id = $3 AND {billable}
          AND ($4 OR status <> 'closed')
          ORDER BY id DESC LIMIT $1 OFFSET $2"
    ))
    .bind(limit)
    .bind(offset)
    .bind(branch_id)
    .bind(include_settled)
    .fetch_all(pool)
    .await?)
}

/// Records the customer's pay-at-the-register intent: the
/// first tap wins (the WHERE clause keeps repeats from
/// moving the time or the amount), so the intent is
/// idempotent by construction.
pub async fn record_register_pay_intent(
    pool: &PgPool,
    session_id: i64,
    amount_yen: i64,
) -> Result<(), AppError> {
    sqlx::query(
        "UPDATE table_sessions \
         SET register_pay_at = now(), register_pay_amount_yen = $2 \
         WHERE id = $1 AND register_pay_at IS NULL",
    )
    .bind(session_id)
    .bind(amount_yen)
    .execute(pool)
    .await?;
    Ok(())
}

/// Stores the session's bill discount fields (design
/// section 3.2): entered kind/value/label plus the resolved
/// yen. Pass kind None to clear the discount.
pub async fn set_bill_discount(
    conn: &mut sqlx::PgConnection,
    id: i64,
    kind: Option<&str>,
    value: Option<i64>,
    label: Option<&str>,
    resolved_yen: i64,
) -> Result<(), AppError> {
    sqlx::query(
        "UPDATE table_sessions SET bill_discount_kind = $2, bill_discount_value = $3, \
         bill_discount_yen = $4, bill_discount_label = $5 WHERE id = $1",
    )
    .bind(id)
    .bind(kind)
    .bind(value)
    .bind(resolved_yen)
    .bind(label)
    .execute(&mut *conn)
    .await?;
    Ok(())
}

/// Re-freezes a bill_requested session's snapshot (design
/// section 3.5): overwrites the frozen total/tax rows in
/// place. Only the billing service calls this, after it has
/// proven no payment exists. Returns the rows affected.
pub async fn refreeze_bill(
    conn: &mut sqlx::PgConnection,
    id: i64,
    total_yen: i64,
    tax_json: &str,
) -> Result<u64, AppError> {
    Ok(sqlx::query(
        "UPDATE table_sessions
            SET frozen_total_yen = $2, frozen_tax_json = $3
          WHERE id = $1 AND status = 'bill_requested'",
    )
    .bind(id)
    .bind(total_yen)
    .bind(tax_json)
    .execute(&mut *conn)
    .await?
    .rows_affected())
}

/// Unlocks the bill: bill_requested → open and clears the
/// freeze snapshot, so a later request re-freezes from the
/// then-current orders. Who started the bill (DV-13) and the
/// guest's pay-at-register choice belong to that request and
/// are cleared with it, and so is the bill discount: it was
/// given on the bill being taken back (the billing service
/// clears its shares in the same transaction, workbook §6.3).
/// Returns the rows affected.
pub async fn unlock_bill_in_tx(conn: &mut sqlx::PgConnection, id: i64) -> Result<u64, AppError> {
    Ok(sqlx::query(
        "UPDATE table_sessions
            SET status = 'open', frozen_total_yen = NULL, frozen_tax_json = NULL, bill_started_by = NULL,
                register_pay_at = NULL, register_pay_amount_yen = NULL,
                bill_discount_kind = NULL, bill_discount_value = NULL, bill_discount_label = NULL,
                bill_discount_yen = 0
          WHERE id = $1 AND status = 'bill_requested'",
    )
    .bind(id)
    .execute(&mut *conn)
    .await?
    .rows_affected())
}

/// Locks a session row for the rest of the caller's
/// transaction and returns its status (workbook §6.3, step
/// 1 of every bill writer). None when the session is gone.
pub async fn lock_status_in_tx(
    conn: &mut sqlx::PgConnection,
    id: i64,
) -> Result<Option<String>, AppError> {
    Ok(
        sqlx::query_scalar("SELECT status FROM table_sessions WHERE id = $1 FOR UPDATE")
            .bind(id)
            .fetch_optional(&mut *conn)
            .await?,
    )
}
