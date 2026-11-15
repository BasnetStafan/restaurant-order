//! Print job persistence. Inserts happen inside the caller's
//! transaction (placement / billing), so paper can never be
//! lost by a crash between the order commit and the job
//! insert. The worker functions arrive in Session 3.

use sqlx::PgPool;

use crate::error::AppError;
use crate::models::ordering::PrintJob;

const COLUMNS: &str = "id, order_id, table_session_id, target, kind, status, attempts, \
    last_error, printed_at, next_attempt_at, created_at, updated_at";

/// Inserts one pending job inside the caller's transaction.
pub async fn insert_in_tx(
    conn: &mut sqlx::PgConnection,
    order_id: Option<i64>,
    table_session_id: Option<i64>,
    target: &str,
    kind: &str,
) -> Result<i64, AppError> {
    let id: i64 = sqlx::query_scalar(
        "INSERT INTO print_jobs (order_id, table_session_id, target, kind) \
         VALUES ($1, $2, $3, $4) RETURNING id",
    )
    .bind(order_id)
    .bind(table_session_id)
    .bind(target)
    .bind(kind)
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

/// Failed jobs, newest first: the staff alert list.
pub async fn list_failed(pool: &PgPool, limit: i64) -> Result<Vec<PrintJob>, AppError> {
    let jobs = sqlx::query_as::<_, PrintJob>(&format!(
        "SELECT {COLUMNS} FROM print_jobs WHERE status = 'failed' ORDER BY id DESC LIMIT $1"
    ))
    .bind(limit)
    .fetch_all(pool)
    .await?;
    Ok(jobs)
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
    let pairs: Vec<(i64, i64)> = sqlx::query_as(
        "SELECT order_id, id FROM print_jobs
          WHERE order_id = ANY($1) AND status = 'failed' ORDER BY id",
    )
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

/// The oldest due job: pending and past its retry instant.
/// The worker takes one at a time — a single printer pair
/// gains nothing from parallel sends, and ordered paper
/// matters more than throughput here.
pub async fn find_next_due(pool: &PgPool) -> Result<Option<PrintJob>, AppError> {
    let job = sqlx::query_as::<_, PrintJob>(
        "SELECT * FROM print_jobs
          WHERE status = 'pending' AND next_attempt_at <= now()
          ORDER BY id LIMIT 1",
    )
    .fetch_optional(pool)
    .await?;
    Ok(job)
}

/// Marks a job printed.
pub async fn mark_printed(pool: &PgPool, id: i64) -> Result<(), AppError> {
    sqlx::query(
        "UPDATE print_jobs SET status = 'printed', printed_at = now(),
                last_error = NULL
          WHERE id = $1",
    )
    .bind(id)
    .execute(pool)
    .await?;
    Ok(())
}

/// Records a failed attempt: bumps the counter, keeps the
/// error for the staff screen, and either schedules the retry
/// (status stays pending) or, at the attempt ceiling, flips
/// the job to failed.
pub async fn record_failure(
    pool: &PgPool,
    id: i64,
    error: &str,
    exhausted: bool,
    retry_after_seconds: i64,
) -> Result<(), AppError> {
    sqlx::query(
        "UPDATE print_jobs
            SET attempts = attempts + 1, last_error = $2,
                status = CASE WHEN $3 THEN 'failed' ELSE 'pending' END,
                next_attempt_at = now() + make_interval(secs => $4)
          WHERE id = $1",
    )
    .bind(id)
    .bind(error)
    .bind(exhausted)
    .bind(retry_after_seconds as f64)
    .execute(pool)
    .await?;
    Ok(())
}
