//! Printing: job queueing rules shared by controllers (the
//! worker and renderer arrive in Session 3).
//!
//! Two rules live here:
//! - A reprint is always a NEW job stamped `reprint`; the
//!   original row is never mutated, so the paper trail shows
//!   exactly what was sent, when, and how often.
//! - A cancellation is announced on paper by queueing a fresh
//!   kitchen job for the cancelled order; the renderer prints
//!   any kitchen job whose order is cancelled as a
//!   cancellation ticket.

use sqlx::PgPool;

use crate::error::AppError;
use crate::repositories::print_job_repository;

/// Queues a reprint of an existing job; returns the new job's
/// ID.
pub async fn queue_reprint(pool: &PgPool, job_id: i64) -> Result<i64, AppError> {
    let original = print_job_repository::find(pool, job_id)
        .await?
        .ok_or(AppError::NotFound)?;
    let mut conn = pool.acquire().await?;
    print_job_repository::insert_in_tx(
        &mut conn,
        original.order_id,
        original.table_session_id,
        &original.target,
        "reprint",
    )
    .await
}

/// Queues cancellation tickets for an order: one fresh
/// kitchen job per target the order originally printed to.
pub async fn queue_cancellation_tickets(pool: &PgPool, order_id: i64) -> Result<(), AppError> {
    let jobs = print_job_repository::list_for_order(pool, order_id).await?;
    let mut targets: Vec<&str> = Vec::new();
    for job in &jobs {
        if job.kind == "kitchen" && !targets.contains(&job.target.as_str()) {
            targets.push(job.target.as_str());
        }
    }
    let mut conn = pool.acquire().await?;
    for target in targets {
        print_job_repository::insert_in_tx(&mut conn, Some(order_id), None, target, "kitchen")
            .await?;
    }
    Ok(())
}

// ---------------------------------------------------------------------
// The worker (Session 3): polls due jobs, renders, sends over
// raw TCP, and records the outcome. One job at a time — a
// printer pair gains nothing from parallel sends, and paper
// order matters. Retry cadence: 10s, 20s, 40s, 80s, then
// every 120s; after 8 attempts the job is marked failed and
// surfaces on the staff orders page for a manual reprint.

use std::time::Duration;

use sqlx::PgPool as WorkerPool;
use tokio::io::AsyncWriteExt;

use crate::config::CONFIG;
use crate::models::ordering::PrintJob;
use crate::repositories::{order_repository, table_repository, table_session_repository};

/// Attempts before a job is declared failed.
const MAX_ATTEMPTS: i32 = 8;

/// Seconds to wait before the next attempt, by the attempt
/// number just recorded (1-based).
fn backoff_seconds(attempt: i32) -> i64 {
    match attempt {
        1 => 10,
        2 => 20,
        3 => 40,
        4 => 80,
        _ => 120,
    }
}

/// The place line for a ticket: the table for dine-in; for
/// takeout, the marker plus the pickup number (NEW-1 —
/// the kitchen hands the bag over by that number, so it
/// belongs on the ticket the kitchen works from).
async fn place_label(pool: &WorkerPool, order: &crate::models::ordering::Order) -> String {
    if order.kind == "takeout" {
        return match order.pickup_number.as_deref() {
            Some(number) if !number.is_empty() => {
                format!("テイクアウト 受付番号 {number}")
            }
            _ => "テイクアウト".to_string(),
        };
    }
    let label = async {
        let session_id = order.table_session_id?;
        let session = table_session_repository::find_by_id(pool, session_id)
            .await
            .ok()??;
        let table = table_repository::find_by_id(pool, session.table_id)
            .await
            .ok()??;
        Some(table.label)
    }
    .await;
    match label {
        Some(label) => format!("テーブル {label}"),
        None => "店内".to_string(),
    }
}

/// Renders the bytes for one job.
async fn render_job_bytes(pool: &WorkerPool, job: &PrintJob) -> Result<Vec<u8>, String> {
    match job.kind.as_str() {
        "kitchen" | "reprint" => {
            let order_id = job.order_id.ok_or("job has no order")?;
            let order = order_repository::find_with_items(pool, order_id)
                .await
                .map_err(|e| e.to_string())?
                .ok_or("order not found")?;
            let place = place_label(pool, &order.order).await;
            let time = crate::views::jst_text(order.order.created_at);
            let shop_name = crate::repositories::cms_repository::display_shop_name(pool).await;
            Ok(crate::escpos::render_kitchen_ticket(
                &shop_name,
                &place,
                &time,
                &order,
                &job.kind,
                &job.target,
            ))
        }
        "receipt" => crate::services::billing_service::render_receipt_job(pool, job)
            .await
            .map_err(|e| e.to_string()),
        other => Err(format!("unknown job kind {other}")),
    }
}

/// Sends bytes to a printer endpoint with a connect+write
/// timeout; the printer closing the connection is success.
async fn send_to_printer(host: &str, port: u16, bytes: &[u8]) -> Result<(), String> {
    let connect = tokio::net::TcpStream::connect((host, port));
    let mut stream = tokio::time::timeout(Duration::from_secs(5), connect)
        .await
        .map_err(|_| "connect timed out".to_string())?
        .map_err(|e| format!("connect failed: {e}"))?;
    tokio::time::timeout(Duration::from_secs(10), stream.write_all(bytes))
        .await
        .map_err(|_| "write timed out".to_string())?
        .map_err(|e| format!("write failed: {e}"))?;
    let _ = stream.shutdown().await;
    Ok(())
}

/// Works one due job if there is one; returns whether it did.
pub async fn process_next(pool: &WorkerPool) -> Result<bool, AppError> {
    let Some(job) = print_job_repository::find_next_due(pool).await? else {
        return Ok(false);
    };
    let (host, port) = CONFIG.printer_endpoint(&job.target);
    let outcome = match render_job_bytes(pool, &job).await {
        Ok(bytes) => send_to_printer(&host, port, &bytes).await,
        Err(message) => Err(message),
    };
    match outcome {
        Ok(()) => {
            print_job_repository::mark_printed(pool, job.id).await?;
            tracing::info!("print job {} printed on {}", job.id, job.target);
        }
        Err(message) => {
            let attempt = job.attempts + 1;
            let exhausted = attempt >= MAX_ATTEMPTS;
            print_job_repository::record_failure(
                pool,
                job.id,
                &message,
                exhausted,
                backoff_seconds(attempt),
            )
            .await?;
            tracing::warn!(
                "print job {} attempt {} failed: {}",
                job.id,
                attempt,
                message
            );
        }
    }
    Ok(true)
}

/// The worker loop: drains due jobs back to back, then polls
/// every two seconds. Runs until the process ends; the server
/// supervises it like its other background tasks.
pub async fn run_worker(pool: WorkerPool) {
    loop {
        match process_next(&pool).await {
            Ok(true) => {}
            Ok(false) => tokio::time::sleep(Duration::from_secs(2)).await,
            Err(e) => {
                tracing::error!("print worker pass failed: {e}");
                tokio::time::sleep(Duration::from_secs(5)).await;
            }
        }
    }
}
