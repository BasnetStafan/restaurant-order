//! The day rollover (DV-6, workbook spec-alignment §9.1):
//! the housekeeping that follows each branch's change of
//! business date. Empty table sessions from before the day
//! start are closed, stale staff calls expire, and takeout
//! carts and held register drafts nobody touched since the
//! day start are removed. Sessions with orders are never
//! closed here (WQ-5), and no money row is touched.
//!
//! One pass runs in one transaction and selects only rows
//! that are still stale, so running it twice changes
//! nothing the second time.

use sqlx::{PgConnection, PgPool};

use crate::error::AppError;
use crate::models::jst::business_date_sql;

/// How often the supervised task runs a pass.
pub const PASS_INTERVAL: std::time::Duration = std::time::Duration::from_secs(5 * 60);

/// What one pass changed.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct RolloverCounts {
    /// Empty sessions closed.
    pub sessions_closed: u64,
    /// Unsent cart lines of those sessions deleted.
    pub session_lines: u64,
    /// Staff calls expired.
    pub calls_expired: u64,
    /// Takeout cart lines purged.
    pub takeout_lines: u64,
    /// Takeout cart branch records removed.
    pub takeout_carts: u64,
    /// Held register drafts removed (with their lines).
    pub drafts_removed: u64,
}

impl RolloverCounts {
    /// Whether the pass changed anything.
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    /// The audit detail line.
    pub fn detail(&self) -> String {
        format!(
            "sessions closed {}, session cart lines {}, calls expired {}, \
             takeout cart lines {}, takeout carts {}, held drafts {}",
            self.sessions_closed,
            self.session_lines,
            self.calls_expired,
            self.takeout_lines,
            self.takeout_carts,
            self.drafts_removed
        )
    }
}

/// Each branch's current day start, as a SQL CTE named
/// `day_start (branch_id, starts_at)`: the business date of
/// now() at the branch's cutoff, plus that cutoff, in JST.
fn day_start_cte() -> String {
    let cutoff = "COALESCE((SELECT p.business_day_start FROM shop_profile p \
                  WHERE p.branch_id = br.id), '00:00'::time)";
    format!(
        "day_start AS (SELECT br.id AS branch_id, \
         (({date}) + {cutoff}) AT TIME ZONE 'Asia/Tokyo' AS starts_at FROM branches br)",
        date = business_date_sql("now()", cutoff)
    )
}

/// Runs one pass in its own transaction. With `apply` false
/// the transaction is rolled back: the counts say what a
/// real pass would do.
pub async fn run_pass(pool: &PgPool, apply: bool) -> Result<RolloverCounts, AppError> {
    let default_branch = crate::repositories::branch_repository::default_branch_id(pool).await?;
    let mut tx = pool.begin().await?;
    let counts = pass_in_tx(&mut tx, default_branch).await?;
    if apply {
        tx.commit().await?;
    } else {
        tx.rollback().await?;
    }
    Ok(counts)
}

async fn pass_in_tx(
    conn: &mut PgConnection,
    default_branch: i64,
) -> Result<RolloverCounts, AppError> {
    let cte = day_start_cte();
    let mut counts = RolloverCounts::default();

    // 1. Empty sessions from before the day start, with no
    // live order, no payment and no activity since then.
    let closed: Vec<i64> = sqlx::query_scalar(&format!(
        "WITH {cte} \
         UPDATE table_sessions ts SET status = 'closed', closed_at = now() \
         FROM day_start d \
         WHERE d.branch_id = ts.branch_id \
           AND ts.status IN ('open', 'bill_requested') \
           AND ts.opened_at < d.starts_at \
           AND NOT EXISTS (SELECT 1 FROM orders o WHERE o.table_session_id = ts.id \
                           AND o.status NOT IN ('cancelled', 'voided')) \
           AND NOT EXISTS (SELECT 1 FROM payments p WHERE p.table_session_id = ts.id) \
           AND NOT EXISTS (SELECT 1 FROM cart_lines cl WHERE cl.table_session_id = ts.id \
                           AND cl.updated_at >= d.starts_at) \
           AND NOT EXISTS (SELECT 1 FROM staff_calls c WHERE c.table_session_id = ts.id \
                           AND c.created_at >= d.starts_at) \
         RETURNING ts.id"
    ))
    .fetch_all(&mut *conn)
    .await?;
    counts.sessions_closed = closed.len() as u64;
    if !closed.is_empty() {
        counts.session_lines =
            sqlx::query("DELETE FROM cart_lines WHERE table_session_id = ANY($1)")
                .bind(&closed)
                .execute(&mut *conn)
                .await?
                .rows_affected();
    }

    // 2. Staff calls made before their branch's day start.
    let expired: Vec<i64> = sqlx::query_scalar(&format!(
        "WITH {cte} \
         UPDATE staff_calls c SET resolved_at = now() \
         FROM table_sessions ts, day_start d \
         WHERE ts.id = c.table_session_id AND d.branch_id = ts.branch_id \
           AND c.resolved_at IS NULL AND c.created_at < d.starts_at \
         RETURNING c.id"
    ))
    .fetch_all(&mut *conn)
    .await?;
    counts.calls_expired = expired.len() as u64;
    for id in &expired {
        audit_in_tx(conn, "call.expire", Some("staff_call"), Some(*id), None).await?;
    }

    // 3. Takeout carts last touched before the day start of
    // the cart's branch: the whole cart goes together.
    counts.takeout_lines = sqlx::query(&format!(
        "WITH {cte}, stale AS ( \
           SELECT cl.cart_key FROM cart_lines cl \
           LEFT JOIN takeout_carts tc ON tc.cart_key = cl.cart_key \
           JOIN day_start d ON d.branch_id = COALESCE(tc.branch_id, $1) \
           WHERE cl.cart_key IS NOT NULL \
           GROUP BY cl.cart_key, d.starts_at \
           HAVING max(cl.updated_at) < d.starts_at) \
         DELETE FROM cart_lines WHERE cart_key IN (SELECT cart_key FROM stale)"
    ))
    .bind(default_branch)
    .execute(&mut *conn)
    .await?
    .rows_affected();
    counts.takeout_carts = sqlx::query(&format!(
        "WITH {cte} \
         DELETE FROM takeout_carts tc USING day_start d \
         WHERE d.branch_id = tc.branch_id AND tc.created_at < d.starts_at \
           AND NOT EXISTS (SELECT 1 FROM cart_lines cl WHERE cl.cart_key = tc.cart_key)"
    ))
    .execute(&mut *conn)
    .await?
    .rows_affected();

    // 4. Held drafts nobody touched since the day start
    // (their lines go with them by cascade).
    counts.drafts_removed = sqlx::query(&format!(
        "WITH {cte} \
         DELETE FROM register_drafts rd USING day_start d \
         WHERE d.branch_id = rd.branch_id AND rd.updated_at < d.starts_at \
           AND NOT EXISTS (SELECT 1 FROM cart_lines cl WHERE cl.draft_id = rd.id \
                           AND cl.updated_at >= d.starts_at)"
    ))
    .execute(&mut *conn)
    .await?
    .rows_affected();

    // 5. One summary row when anything changed.
    if !counts.is_empty() {
        audit_in_tx(conn, "day.rollover", None, None, Some(&counts.detail())).await?;
    }
    Ok(counts)
}

/// An audit row inside the pass's transaction, so a
/// rolled-back pass leaves no trail of what it did not do.
async fn audit_in_tx(
    conn: &mut PgConnection,
    action: &str,
    target_type: Option<&str>,
    target_id: Option<i64>,
    detail: Option<&str>,
) -> Result<(), AppError> {
    sqlx::query(
        "INSERT INTO staff_audit_logs (staff_id, action, target_type, target_id, detail) \
         VALUES (NULL, $1, $2, $3, $4)",
    )
    .bind(action)
    .bind(target_type)
    .bind(target_id)
    .bind(detail)
    .execute(&mut *conn)
    .await?;
    Ok(())
}

/// The supervised task: one pass at boot, then one every
/// [`PASS_INTERVAL`]. A failed pass is logged and retried
/// at the next tick.
pub async fn run_worker(pool: PgPool, mut shutdown: tokio::sync::watch::Receiver<bool>) {
    loop {
        match run_pass(&pool, true).await {
            Ok(counts) if !counts.is_empty() => {
                tracing::info!("day rollover: {}", counts.detail());
            }
            Ok(_) => {}
            Err(e) => tracing::error!("day rollover pass failed: {e:?}"),
        }
        tokio::select! {
            () = tokio::time::sleep(PASS_INTERVAL) => {}
            _ = shutdown.changed() => return,
        }
    }
}
