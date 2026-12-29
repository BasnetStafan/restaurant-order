//! Print job persistence. Inserts happen inside the caller's
//! transaction (placement / billing), so paper can never be
//! lost by a crash between the order commit and the job
//! insert. The worker functions arrive in Session 3.

use sqlx::PgPool;

use crate::error::AppError;
use crate::models::ordering::PrintJob;

const COLUMNS: &str = "id, branch_id, order_id, table_session_id, target, kind, status, attempts, \
    last_error, printed_at, next_attempt_at, created_at, updated_at, reprint_of";

/// Inserts one pending job inside the caller's transaction.
pub async fn insert_in_tx(
    conn: &mut sqlx::PgConnection,
    branch_id: i64,
    order_id: Option<i64>,
    table_session_id: Option<i64>,
    target: &str,
    kind: &str,
) -> Result<i64, AppError> {
    let id: i64 = sqlx::query_scalar(
        "INSERT INTO print_jobs (branch_id, order_id, table_session_id, target, kind) \
         VALUES ($5, $1, $2, $3, $4) RETURNING id",
    )
    .bind(order_id)
    .bind(table_session_id)
    .bind(target)
    .bind(kind)
    .bind(branch_id)
    .fetch_one(&mut *conn)
    .await?;
    Ok(id)
}

/// One job by ID.
pub async fn find(pool: &PgPool, id: i64) -> Result<Option<PrintJob>, AppError> {
    let job =
        sqlx::query_as::<_, PrintJob>(&format!("SELECT {COLUMNS} FROM print_jobs WHERE id = $1"))
            .bind(id)
            .fetch_optional(pool)
            .await?;
    Ok(job)
}

/// The newest receipt job of one table session, when the
/// session was settled and a receipt was queued: the
/// billing page's reprint source (RP-01).
pub async fn find_latest_receipt_for_session(
    pool: &PgPool,
    session_id: i64,
) -> Result<Option<PrintJob>, AppError> {
    let job = sqlx::query_as::<_, PrintJob>(&format!(
        "SELECT {COLUMNS} FROM print_jobs \
         WHERE table_session_id = $1 AND kind = 'receipt' ORDER BY id DESC LIMIT 1"
    ))
    .bind(session_id)
    .fetch_optional(pool)
    .await?;
    Ok(job)
}

/// A failed job that still needs attention (DV-9): not
/// dismissed, and no reprint of it has printed. A test print
/// (UX-M3) is never a printing problem: its result belongs to
/// the Printers page alone (UQ-4 (a)). Used with the table
/// alias `j`.
pub const UNRESOLVED_FAILED: &str = "j.status = 'failed' AND j.kind <> 'test' \
     AND j.dismissed_at IS NULL \
     AND NOT EXISTS (SELECT 1 FROM print_jobs r WHERE r.reprint_of = j.id AND r.status = 'printed')";

/// A failed job from today: the branch's current business
/// date (ROB-3). Used with the alias `j`.
fn failed_today(branch_id: i64) -> String {
    crate::models::jst::since_business_day_start_sql("j.created_at", branch_id)
}

/// One half of the Printing problems panel (UX-K7): today's
/// (JST) unresolved failed jobs, or the earlier ones, newest
/// first, up to `limit` each. Two lists, so a busy day never
/// pushes the earlier jobs (and their Earlier summary) off the
/// panel.
pub async fn list_failed_part(
    pool: &PgPool,
    branch_id: i64,
    today: bool,
    limit: i64,
) -> Result<Vec<PrintJob>, AppError> {
    let when = if today {
        failed_today(branch_id)
    } else {
        format!("NOT ({})", failed_today(branch_id))
    };
    let jobs = sqlx::query_as::<_, PrintJob>(&format!(
        "SELECT {COLUMNS} FROM print_jobs j \
         WHERE j.branch_id = $2 AND {UNRESOLVED_FAILED} AND {when} \
         ORDER BY j.id DESC LIMIT $1"
    ))
    .bind(limit)
    .bind(branch_id)
    .fetch_all(pool)
    .await?;
    Ok(jobs)
}

/// A reprint of the job is queued and not yet printed or
/// failed (UX-K7). It does not resolve the job (DV-9: only a
/// printed reprint does); it only keeps the job out of the
/// red banner's count and out of a second Reprint all.
const REPRINT_QUEUED: &str = "EXISTS (SELECT 1 FROM print_jobs q WHERE q.reprint_of = j.id \
     AND q.status IN ('pending', 'claimed'))";

/// The listed jobs whose reprint is queued (UX-K7), for the
/// "Reprint queued" badge.
pub async fn reprint_queued_ids(pool: &PgPool, ids: &[i64]) -> Result<Vec<i64>, AppError> {
    if ids.is_empty() {
        return Ok(Vec::new());
    }
    let rows: Vec<i64> = sqlx::query_scalar(&format!(
        "SELECT j.id FROM print_jobs j WHERE j.id = ANY($1) AND {REPRINT_QUEUED}"
    ))
    .bind(ids)
    .fetch_all(pool)
    .await?;
    Ok(rows)
}

/// The panel's counts over every unresolved failed job of
/// the branch, not only the listed ones (UX-K7): (today's
/// jobs still awaiting a reprint — the red banner — and
/// older jobs — the Earlier summary).
pub async fn failed_counts(pool: &PgPool, branch_id: i64) -> Result<(i64, i64), AppError> {
    let failed_today = failed_today(branch_id);
    let counts: (i64, i64) = sqlx::query_as(&format!(
        "SELECT count(*) FILTER (WHERE {failed_today} AND NOT {REPRINT_QUEUED}), \
                count(*) FILTER (WHERE NOT ({failed_today})) \
         FROM print_jobs j WHERE j.branch_id = $1 AND {UNRESOLVED_FAILED}"
    ))
    .bind(branch_id)
    .fetch_one(pool)
    .await?;
    Ok(counts)
}

/// A failed job to reprint: (ID, order, table session,
/// target, kind).
type ReprintSource = (i64, Option<i64>, Option<i64>, String, String);

/// Reprint all (UX-K7): inside the caller's transaction,
/// one reprint per unresolved failed job of the branch from
/// today that has no reprint queued yet, each linked to its
/// original. A branch-scoped advisory lock serialises two
/// taps, so the second finds the copies and queues nothing.
/// The originals are never changed (DV-9 resolves them when
/// a copy prints). Returns (original ID, copy ID) pairs.
/// Jobs whose kind is in `excluded` are left alone (the
/// caller's permissions: FN-6).
pub async fn reprint_today_in_tx(
    conn: &mut sqlx::PgConnection,
    branch_id: i64,
    excluded: &[&str],
) -> Result<Vec<(i64, i64)>, AppError> {
    sqlx::query("SELECT pg_advisory_xact_lock(hashtext('print.reprint_today'), $1::int)")
        .bind(branch_id as i32)
        .execute(&mut *conn)
        .await?;
    let failed_today = failed_today(branch_id);
    let originals: Vec<ReprintSource> = sqlx::query_as(&format!(
        "SELECT j.id, j.order_id, j.table_session_id, j.target, j.kind FROM print_jobs j \
             WHERE j.branch_id = $1 AND {UNRESOLVED_FAILED} AND {failed_today} \
               AND NOT {REPRINT_QUEUED} AND j.kind <> ALL($2) ORDER BY j.id"
    ))
    .bind(branch_id)
    .bind(excluded)
    .fetch_all(&mut *conn)
    .await?;
    let mut pairs = Vec::with_capacity(originals.len());
    for (id, order_id, session_id, target, kind) in originals {
        let copy = insert_in_tx(
            conn,
            branch_id,
            order_id,
            session_id,
            &target,
            crate::services::print_service::reprint_kind(&kind),
        )
        .await?;
        link_copy_in_tx(conn, copy, id).await?;
        pairs.push((id, copy));
    }
    Ok(pairs)
}

/// Whether the kitchen printer is printing, for the kitchen
/// display's warning strip: (today's failed kitchen slips still
/// awaiting a reprint, slips not printing). A slip is not
/// printing once a try has failed, or a minute after it was
/// queued: a slip on its way to a working printer is neither.
pub async fn kitchen_trouble(pool: &PgPool, branch_id: i64) -> Result<(i64, i64), AppError> {
    let failed_today = failed_today(branch_id);
    let counts: (i64, i64) = sqlx::query_as(&format!(
        "SELECT count(*) FILTER (WHERE {UNRESOLVED_FAILED} AND {failed_today} AND NOT {REPRINT_QUEUED}), \
                count(*) FILTER (WHERE j.status IN ('pending', 'claimed') \
                                 AND (j.attempts > 0 OR j.created_at < now() - interval '1 minute')) \
         FROM print_jobs j \
         WHERE j.branch_id = $1 AND j.target = 'kitchen' AND j.kind <> 'test' \
           AND j.status IN ('failed', 'pending', 'claimed')"
    ))
    .bind(branch_id)
    .fetch_one(pool)
    .await?;
    Ok(counts)
}

/// In-flight jobs (pending or claimed), oldest first:
/// the staff board's visibility into paper that has not
/// landed yet (Batch 3b, platform P3). Oldest first
/// because a stuck job matters more than a fresh one.
pub async fn list_in_flight(
    pool: &PgPool,
    branch_id: i64,
    limit: i64,
) -> Result<Vec<PrintJob>, AppError> {
    let jobs = sqlx::query_as::<_, PrintJob>(&format!(
        "SELECT {COLUMNS} FROM print_jobs \
         WHERE branch_id = $2 AND status IN ('pending', 'claimed') AND kind <> 'test' \
         ORDER BY id ASC LIMIT $1"
    ))
    .bind(limit)
    .bind(branch_id)
    .fetch_all(pool)
    .await?;
    Ok(jobs)
}

/// How long a test print may wait for its printer (UX-M3):
/// the Printers page stops asking after this, and the worker
/// fails a test job still waiting, so a printer switched on
/// later never prints a stale test slip.
pub const TEST_ANSWER_SECS: i64 = 60;

/// Queues a test print for one station of a branch (UX-M3):
/// a job of kind `test` with no order or session. One test per
/// station at a time: a test of the station still waiting to
/// be sent (pending, whatever its age: the worker's expiry pass
/// fails an old one within a loop) or claimed within the last
/// [`TEST_ANSWER_SECS`] is returned instead of a second one, so
/// two taps never print two slips. An older claim is a printer
/// that took the slip and went quiet; it no longer blocks a new
/// test for the length of the claim timeout. A branch-and-station
/// advisory lock serialises two taps. Returns (job ID, whether
/// it is new).
pub async fn queue_test(
    pool: &PgPool,
    branch_id: i64,
    target: &str,
) -> Result<(i64, bool), AppError> {
    let mut tx = pool.begin().await?;
    sqlx::query("SELECT pg_advisory_xact_lock(hashtext('print.test.' || $2), $1::int)")
        .bind(branch_id as i32)
        .bind(target)
        .execute(&mut *tx)
        .await?;
    let open: Option<i64> = sqlx::query_scalar(
        "SELECT id FROM print_jobs WHERE branch_id = $1 AND target = $2 AND kind = 'test' \
           AND (status = 'pending' OR (status = 'claimed' \
                AND created_at > now() - make_interval(secs => $3))) \
         ORDER BY id DESC LIMIT 1",
    )
    .bind(branch_id)
    .bind(target)
    .bind(TEST_ANSWER_SECS as f64)
    .fetch_optional(&mut *tx)
    .await?;
    if let Some(id) = open {
        tx.commit().await?;
        return Ok((id, false));
    }
    let id = insert_in_tx(&mut tx, branch_id, None, None, target, "test").await?;
    tx.commit().await?;
    Ok((id, true))
}

/// Fails every test print still waiting past
/// [`TEST_ANSWER_SECS`] (UX-M3): a CloudPRNT station that never
/// collected it, or a TCP job the worker never reached. Runs on
/// the print worker's loop. A claimed job is left to its claim
/// timeout, which fails it on the first release.
pub async fn expire_waiting_tests(pool: &PgPool) -> Result<u64, AppError> {
    let rows = sqlx::query(
        "UPDATE print_jobs SET status = 'failed', \
                last_error = 'no answer from the printer' \
          WHERE kind = 'test' AND status = 'pending' \
            AND created_at < now() - make_interval(secs => $1)",
    )
    .bind(TEST_ANSWER_SECS as f64)
    .execute(pool)
    .await?
    .rows_affected();
    Ok(rows)
}

/// Jobs of one order, oldest first.
/// The failed print jobs of MANY orders in one query
/// (D3): (order ID, job ID) pairs for the floor page's
/// per-row warning badges, replacing one query per row.
pub async fn failed_ids_for_orders(
    pool: &PgPool,
    order_ids: &[i64],
) -> Result<Vec<(i64, i64)>, AppError> {
    if order_ids.is_empty() {
        return Ok(Vec::new());
    }
    let pairs: Vec<(i64, i64)> = sqlx::query_as(&format!(
        "SELECT j.order_id, j.id FROM print_jobs j
              WHERE j.order_id = ANY($1) AND {UNRESOLVED_FAILED} ORDER BY j.id"
    ))
    .bind(order_ids)
    .fetch_all(pool)
    .await?;
    Ok(pairs)
}

pub async fn list_for_order(pool: &PgPool, order_id: i64) -> Result<Vec<PrintJob>, AppError> {
    let jobs = sqlx::query_as::<_, PrintJob>(&format!(
        "SELECT {COLUMNS} FROM print_jobs WHERE order_id = $1 ORDER BY id"
    ))
    .bind(order_id)
    .fetch_all(pool)
    .await?;
    Ok(jobs)
}

/// Whether a due pending job exists for one target (the
/// CloudPRNT poll's pre-check; the claim itself is the
/// atomic step that follows).
pub async fn exists_due_for_target(
    pool: &PgPool,
    branch_id: i64,
    target: &str,
) -> Result<bool, AppError> {
    let found: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM print_jobs
          WHERE branch_id = $2 AND target = $1 AND status = 'pending' \
            AND next_attempt_at <= now())",
    )
    .bind(target)
    .bind(branch_id)
    .fetch_one(pool)
    .await?;
    Ok(found)
}

/// One station's outstanding CloudPRNT claim, if any:
/// (job ID, token, attempts so far) of the job offered to
/// the printer and not yet confirmed.
pub async fn find_claim_for_target(
    pool: &PgPool,
    branch_id: i64,
    target: &str,
) -> Result<Option<(i64, String, i32)>, AppError> {
    let row: Option<(i64, Option<String>, i32)> = sqlx::query_as(
        "SELECT id, cloudprnt_token, attempts FROM print_jobs
          WHERE branch_id = $2 AND target = $1 AND status = 'claimed' ORDER BY id LIMIT 1",
    )
    .bind(target)
    .bind(branch_id)
    .fetch_optional(pool)
    .await?;
    Ok(row.and_then(|(id, token, attempts)| token.map(|t| (id, t, attempts))))
}

/// The (branch, station) pairs that have a pending job due
/// now: the print worker looks only at these, so a quiet
/// station costs it nothing (app review L6; per station since
/// phase 6, ROB-6).
pub async fn stations_with_due_jobs(pool: &PgPool) -> Result<Vec<(i64, String)>, AppError> {
    let rows = sqlx::query_as(
        "SELECT DISTINCT branch_id, target FROM print_jobs \
          WHERE status = 'pending' AND next_attempt_at <= now()",
    )
    .fetch_all(pool)
    .await?;
    Ok(rows)
}

/// One station's claims older than `secs` (phase 6, ROB-5):
/// (id, token, attempts). For TCP stations the worker sends
/// at most one job per station and a send is bounded, so a
/// claim this old was left by a send that never finished.
pub async fn list_stale_station_claims(
    pool: &PgPool,
    branch_id: i64,
    target: &str,
    secs: u64,
) -> Result<Vec<(i64, String, i32)>, AppError> {
    let rows: Vec<(i64, Option<String>, i32)> = sqlx::query_as(
        "SELECT id, cloudprnt_token, attempts FROM print_jobs
          WHERE status = 'claimed' AND branch_id = $1 AND target = $2
            AND cloudprnt_claimed_at < now() - make_interval(secs => $3)
          ORDER BY id",
    )
    .bind(branch_id)
    .bind(target)
    .bind(secs as f64)
    .fetch_all(pool)
    .await?;
    Ok(rows
        .into_iter()
        .filter_map(|(id, token, attempts)| token.map(|t| (id, t, attempts)))
        .collect())
}

/// Every outstanding claim: (id, token, attempts, branch,
/// target). The worker releases the TCP ones at start.
pub async fn list_all_claims(
    pool: &PgPool,
) -> Result<Vec<(i64, String, i32, i64, String)>, AppError> {
    let rows: Vec<(i64, Option<String>, i32, i64, String)> = sqlx::query_as(
        "SELECT id, cloudprnt_token, attempts, branch_id, target FROM print_jobs
          WHERE status = 'claimed' ORDER BY id",
    )
    .fetch_all(pool)
    .await?;
    Ok(rows
        .into_iter()
        .filter_map(|(id, token, attempts, branch, target)| {
            token.map(|t| (id, t, attempts, branch, target))
        })
        .collect())
}

/// Claims the oldest due job among `targets` for
/// delivery: one statement, so the pending check rides
/// the mutation itself. At most one claim per station
/// may be outstanding (CR-01): the NOT EXISTS refuses to
/// claim a further job while one for the same station
/// is already out, and the partial unique index
/// `print_jobs_one_claim_per_target` (migration 21) is
/// the database-level backstop — a claim that loses
/// either race reads as "nothing to claim", never as an
/// error and never as a second claim. The token marks
/// the claim: the fetch, confirmation and settlement
/// writes all address the job by it.
pub async fn claim_next_due(
    pool: &PgPool,
    branch_id: i64,
    targets: &[String],
    token: &str,
) -> Result<Option<i64>, AppError> {
    if targets.is_empty() {
        return Ok(None);
    }
    // The UPDATE's own status predicate is load-bearing,
    // not redundant with the CTE's: when two claims race
    // for the same row, the loser blocks on the row lock
    // and PostgreSQL re-checks the UPDATE's WHERE against
    // the winner's committed version — 'pending' now fails
    // and the loser claims nothing. The CTE snapshot and
    // the NOT EXISTS are evaluated once and cannot see the
    // winner (proven by the cloudprnt sim's concurrency
    // case, 2026-11-21: without the predicate both polls
    // were offered the same job under different tokens).
    let claimed = sqlx::query_scalar(
        "WITH next AS (
             SELECT id, target FROM print_jobs
              WHERE branch_id = $3 AND target = ANY($1) AND status = 'pending'
                AND next_attempt_at <= now()
              ORDER BY id LIMIT 1
         )
         UPDATE print_jobs AS j
            SET status = 'claimed', cloudprnt_token = $2,
                cloudprnt_claimed_at = now(), cloudprnt_served_at = NULL
           FROM next
          WHERE j.id = next.id
            AND j.status = 'pending'
            AND NOT EXISTS (SELECT 1 FROM print_jobs AS c
                             WHERE c.branch_id = $3 AND c.target = next.target
                               AND c.status = 'claimed')
          RETURNING j.id",
    )
    .bind(targets)
    .bind(token)
    .bind(branch_id)
    .fetch_optional(pool)
    .await;
    match claimed {
        Ok(id) => Ok(id),
        // The unique index arbitrated a race the NOT
        // EXISTS could not see: nothing was claimed.
        Err(e) if is_unique_violation(&e) => Ok(None),
        Err(e) => Err(e.into()),
    }
}

/// Whether `error` is a PostgreSQL unique violation
/// (SQLSTATE 23505): the shape of losing a race the
/// database arbitrates.
fn is_unique_violation(error: &sqlx::Error) -> bool {
    matches!(error, sqlx::Error::Database(db) if db.code().as_deref() == Some("23505"))
}

/// Stamps a claimed job as served under its token, once:
/// true only for the first fetch of the claim, so a claimed
/// job's bytes can never be handed out twice.
pub async fn mark_served(pool: &PgPool, id: i64, token: &str) -> Result<bool, AppError> {
    let rows = sqlx::query(
        "UPDATE print_jobs SET cloudprnt_served_at = now()
          WHERE id = $1 AND status = 'claimed' AND cloudprnt_token = $2
            AND cloudprnt_served_at IS NULL",
    )
    .bind(id)
    .bind(token)
    .execute(pool)
    .await?
    .rows_affected();
    Ok(rows == 1)
}

/// The job a confirmation names: the station's job under
/// this token, claimed or already released (a release
/// keeps the last served token so a late success can still
/// settle the job).
pub async fn find_confirmable(
    pool: &PgPool,
    branch_id: i64,
    target: &str,
    token: &str,
) -> Result<Option<PrintJob>, AppError> {
    let job = sqlx::query_as::<_, PrintJob>(&format!(
        "SELECT {COLUMNS} FROM print_jobs
          WHERE branch_id = $3 AND target = $1 AND cloudprnt_token = $2
            AND status IN ('claimed', 'pending', 'failed')"
    ))
    .bind(target)
    .bind(token)
    .bind(branch_id)
    .fetch_optional(pool)
    .await?;
    Ok(job)
}

/// The token of the station's claimed job whose bytes were
/// served, for a confirmation that arrives without one.
pub async fn find_served_claim_token(
    pool: &PgPool,
    branch_id: i64,
    target: &str,
) -> Result<Option<String>, AppError> {
    let token: Option<Option<String>> = sqlx::query_scalar(
        "SELECT cloudprnt_token FROM print_jobs
          WHERE branch_id = $2 AND target = $1 AND status = 'claimed'
            AND cloudprnt_served_at IS NOT NULL
          ORDER BY id LIMIT 1",
    )
    .bind(target)
    .bind(branch_id)
    .fetch_optional(pool)
    .await?;
    Ok(token.flatten())
}

/// The claimed job for a station and token: the fetch and
/// confirmation steps address a job by both.
pub async fn find_claimed(
    pool: &PgPool,
    branch_id: i64,
    target: &str,
    token: &str,
) -> Result<Option<PrintJob>, AppError> {
    let job = sqlx::query_as::<_, PrintJob>(&format!(
        "SELECT {COLUMNS} FROM print_jobs
          WHERE branch_id = $3 AND target = $1 AND status = 'claimed' \
            AND cloudprnt_token = $2"
    ))
    .bind(target)
    .bind(token)
    .bind(branch_id)
    .fetch_optional(pool)
    .await?;
    Ok(job)
}

/// Confirms a CloudPRNT claim as printed. The status and
/// token conditions ride the UPDATE, so a confirmation
/// for a claim that has already been released changes
/// nothing and reports false.
pub async fn confirm_claim(pool: &PgPool, id: i64, token: &str) -> Result<bool, AppError> {
    // A served job's success confirmation settles it even
    // when the claim has since been released (pending, or
    // failed at the ceiling): the paper came out, so the
    // job must not be offered again. A re-claim writes a
    // fresh token, so an old confirmation can never settle
    // a newer serve.
    let rows = sqlx::query(
        "UPDATE print_jobs
            SET status = 'printed', printed_at = now(), last_error = NULL,
                cloudprnt_token = NULL, cloudprnt_claimed_at = NULL
          WHERE id = $1 AND status IN ('claimed', 'pending', 'failed')
            AND cloudprnt_token = $2",
    )
    .bind(id)
    .bind(token)
    .execute(pool)
    .await?
    .rows_affected();
    Ok(rows == 1)
}

/// Releases a claim back to the queue as a failed
/// attempt, clearing the claim. The status and token
/// conditions ride the UPDATE, so a release for a claim
/// that has already been settled or swept changes
/// nothing. The attempt ceiling is applied inside the
/// UPDATE from the row's own counter (CR-05) — never
/// from a snapshot the caller read earlier — and the
/// row's landing state comes back with the write:
/// `Some((status, attempts))` as recorded, or `None`
/// when the claim had already moved on.
pub async fn release_claim(
    pool: &PgPool,
    id: i64,
    token: &str,
    error: &str,
    max_attempts: i32,
    retry_after_seconds: i64,
) -> Result<Option<(String, i32)>, AppError> {
    let landed: Option<(String, i32)> = sqlx::query_as(
        "UPDATE print_jobs
            SET attempts = attempts + 1, last_error = $3,
                status = CASE WHEN attempts + 1 >= $4 OR kind = 'test' \
                              THEN 'failed' ELSE 'pending' END,
                next_attempt_at = now() + make_interval(secs => $5),
                cloudprnt_claimed_at = NULL
          WHERE id = $1 AND status = 'claimed' AND cloudprnt_token = $2
          RETURNING status, attempts",
    )
    .bind(id)
    .bind(token)
    .bind(error)
    .bind(max_attempts)
    .bind(retry_after_seconds as f64)
    .fetch_optional(pool)
    .await?;
    Ok(landed)
}

/// Claims that have sat unconfirmed past the timeout:
/// (job ID, token, attempts so far). The printer died
/// mid-job, or its confirmation was lost; the caller
/// releases each as a failed attempt. One pass takes
/// at most 100 claims (CR-18): the sweep runs on every
/// worker loop, so a backlog drains over a few passes
/// instead of one unbounded burst.
pub async fn list_stale_claims(
    pool: &PgPool,
    timeout_secs: u64,
) -> Result<Vec<(i64, String, i32)>, AppError> {
    let rows: Vec<(i64, Option<String>, i32)> = sqlx::query_as(
        "SELECT id, cloudprnt_token, attempts FROM print_jobs
          WHERE status = 'claimed'
            AND cloudprnt_claimed_at < now() - make_interval(secs => $1)
          ORDER BY id LIMIT 100",
    )
    .bind(timeout_secs as f64)
    .fetch_all(pool)
    .await?;
    Ok(rows
        .into_iter()
        .filter_map(|(id, token, attempts)| token.map(|t| (id, t, attempts)))
        .collect())
}

/// Marks `copy_id` as a reprint of `original_id` (DV-9:
/// once the copy prints, the original leaves the panel) and
/// gives it the original's record links (formal receipt,
/// refund, closing, staff call), in one statement inside the
/// caller's transaction: the copy is never seen without them.
pub async fn link_copy_in_tx(
    conn: &mut sqlx::PgConnection,
    copy_id: i64,
    original_id: i64,
) -> Result<(), AppError> {
    sqlx::query(
        "UPDATE print_jobs c SET reprint_of = o.id, formal_receipt_id = o.formal_receipt_id, \
                refund_id = o.refund_id, closing_id = o.closing_id, staff_call_id = o.staff_call_id, \
                call_reasons = o.call_reasons, called_at = o.called_at \
         FROM print_jobs o WHERE o.id = $2 AND c.id = $1",
    )
    .bind(copy_id)
    .bind(original_id)
    .execute(&mut *conn)
    .await?;
    Ok(())
}

/// Dismisses a failed job with a reason (DV-9). Only a
/// failed, not yet dismissed job changes; returns whether it
/// did.
pub async fn dismiss(
    pool: &PgPool,
    id: i64,
    staff_id: i64,
    reason: &str,
) -> Result<bool, AppError> {
    let affected = sqlx::query(
        "UPDATE print_jobs SET dismissed_at = now(), dismissed_by = $2, dismiss_reason = $3 \
         WHERE id = $1 AND status = 'failed' AND dismissed_at IS NULL",
    )
    .bind(id)
    .bind(staff_id)
    .bind(reason)
    .execute(pool)
    .await?
    .rows_affected();
    Ok(affected > 0)
}
