//! Printing: job queueing rules shared by controllers (the
//! worker and renderer arrive in Session 3).
//!
//! Two rules live here:
//! - A reprint is always a NEW job; the original row is
//!   never mutated, so the paper trail shows exactly what
//!   was sent, when, and how often. A kitchen job's copy is
//!   stamped `reprint` (the stamp belongs on the ticket);
//!   a receipt or bill-slip job's copy keeps its kind,
//!   because its render is session-based and has no stamp
//!   (RP-01).
//! - A cancellation is announced on paper by queueing a fresh
//!   kitchen job for the cancelled order; the renderer prints
//!   any kitchen job whose order is cancelled as a
//!   cancellation ticket.

use sqlx::PgPool;

use crate::error::AppError;
use crate::repositories::print_job_repository;

/// Whether a branch's station has a printer set up, read on
/// the caller's connection (print cluster D).
pub async fn station_configured_in(
    conn: &mut sqlx::PgConnection,
    branch_id: i64,
    target: &str,
) -> bool {
    crate::services::printer_settings::load_effective_in(conn, branch_id)
        .await
        .station(target)
        .is_configured()
}

/// Queues one print job inside the caller's transaction,
/// only when the station has a printer set up (print
/// cluster D): an unconfigured station collects no jobs, so
/// nothing sits pending that no printer will ever take.
/// None when the station is not set up.
pub async fn queue_in_tx(
    conn: &mut sqlx::PgConnection,
    branch_id: i64,
    order_id: Option<i64>,
    table_session_id: Option<i64>,
    target: &str,
    kind: &str,
) -> Result<Option<i64>, AppError> {
    if !station_configured_in(conn, branch_id, target).await {
        tracing::info!("no {kind} job queued: the {target} station has no printer set up");
        return Ok(None);
    }
    print_job_repository::insert_in_tx(conn, branch_id, order_id, table_session_id, target, kind)
        .await
        .map(Some)
}

/// The kind a reprint of a job is queued as. The copy keeps
/// the paper type: a receipt re-queued as "reprint" would
/// dispatch to the kitchen-ticket renderer, which requires an
/// order_id a receipt job never has — the copy could only
/// fail (RP-01). Shared by Reprint and Reprint all (UX-K7).
pub fn reprint_kind(kind: &str) -> &'static str {
    match kind {
        "receipt" => "receipt",
        // A bill slip renders from the session like a
        // receipt: its copy keeps kind "bill" too.
        "bill" => "bill",
        // A formal receipt re-renders from its issuance
        // record: its copy keeps the kind too.
        "formal_receipt" => "formal_receipt",
        // A refund slip and a closing report re-render
        // from their record (refund_id / closing_id, copied
        // onto the copy by link_copy_in_tx).
        "refund" => "refund",
        "report" => "report",
        // A table QR re-renders from the original job's
        // held link (followed through reprint_of).
        "table_qr" => "table_qr",
        // A staff call slip re-renders from what its job
        // stored (copied onto the copy by link_copy_in_tx).
        "staff_call" => "staff_call",
        _ => "reprint",
    }
}

/// Queues a reprint of an existing job; returns the new job's
/// ID.
pub async fn queue_reprint(pool: &PgPool, job_id: i64) -> Result<i64, AppError> {
    let original = print_job_repository::find(pool, job_id)
        .await?
        .ok_or(AppError::NotFound)?;
    if original.kind == "drawer" {
        // A drawer job is an opening, not paper: there is
        // nothing to copy, and the drawer opens only on a
        // cash payment or the audited drawer action.
        return Err(AppError::Conflict(
            crate::staff_text::current()
                .msg_a_drawer_opening_cannot_be_reprinted
                .to_string(),
        ));
    }
    let kind = reprint_kind(&original.kind);
    let mut tx = pool.begin().await?;
    let new_id = queue_in_tx(
        &mut tx,
        original.branch_id,
        original.order_id,
        original.table_session_id,
        &original.target,
        kind,
    )
    .await?
    .ok_or_else(|| {
        AppError::Conflict(
            crate::staff_text::current()
                .msg_station_printer_not_set_up
                .to_string(),
        )
    })?;
    print_job_repository::link_copy_in_tx(&mut tx, new_id, original.id).await?;
    tx.commit().await?;
    Ok(new_id)
}

/// The distinct kitchen targets an order's jobs went
/// to: the cancellation ticket's destinations. Computed
/// from the order's job history, which never changes, so
/// a caller may read it before its transaction starts.
pub fn cancellation_targets(jobs: &[PrintJob]) -> Vec<String> {
    let mut targets: Vec<String> = Vec::new();
    for job in jobs {
        if job.kind == "kitchen" && !targets.contains(&job.target) {
            targets.push(job.target.clone());
        }
    }
    targets
}

/// Queues one cancellation ticket per target inside the
/// caller's transaction (S3-09): the ticket then exists
/// if and only if the cancellation itself commits —
/// queued after the commit, a failed insert used to lose
/// the kitchen's only notice of the cancellation.
pub async fn queue_cancellation_tickets_in_tx(
    conn: &mut sqlx::PgConnection,
    branch_id: i64,
    order_id: i64,
    targets: &[String],
) -> Result<(), AppError> {
    for target in targets {
        queue_in_tx(conn, branch_id, Some(order_id), None, target, "kitchen").await?;
    }
    Ok(())
}

pub async fn queue_cancellation_tickets(pool: &PgPool, order_id: i64) -> Result<(), AppError> {
    let jobs = print_job_repository::list_for_order(pool, order_id).await?;
    let targets = cancellation_targets(&jobs);
    // The order's branch comes from its own jobs (they
    // all carry it); an order without jobs has nothing
    // to cancel-print anyway.
    let Some(branch_id) = jobs.first().map(|job| job.branch_id) else {
        return Ok(());
    };
    let mut conn = pool.acquire().await?;
    queue_cancellation_tickets_in_tx(&mut conn, branch_id, order_id, &targets).await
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

use crate::models::ordering::PrintJob;
use crate::repositories::{order_repository, table_repository, table_session_repository};

/// Attempts before a job is declared failed. Shared with
/// the CloudPRNT channel: one attempt ceiling per job,
/// whichever channel carries it.
pub(crate) const MAX_ATTEMPTS: i32 = 8;

/// Seconds to wait before the next attempt, by the attempt
/// number just recorded (1-based). Shared with the
/// CloudPRNT channel, so a released claim backs off
/// exactly like a failed TCP send.
pub(crate) fn backoff_seconds(attempt: i32) -> i64 {
    match attempt {
        1 => 10,
        2 => 20,
        3 => 40,
        4 => 80,
        _ => 120,
    }
}

/// The order slip's place line (English, owner decision
/// 2026-12-12): the order's kind, pickup number and table
/// label, laid out by `escpos::slip_place_label`.
async fn place_label(pool: &WorkerPool, order: &crate::models::ordering::Order) -> String {
    let table_label = if order.kind == "takeout" {
        None
    } else {
        async {
            let session_id = order.table_session_id?;
            let session = table_session_repository::find_by_id(pool, session_id)
                .await
                .ok()??;
            let table = table_repository::find_by_id(pool, session.table_id)
                .await
                .ok()??;
            Some(table.label)
        }
        .await
    };
    crate::escpos::slip_place_label(
        &order.kind,
        order.pickup_number.as_deref(),
        table_label.as_deref(),
    )
}

/// Renders the bytes for one job. The CloudPRNT fetch
/// serves these same bytes, so a job prints identically
/// on either channel.
pub(crate) async fn render_job_bytes(
    pool: &WorkerPool,
    printers: &crate::services::printer_settings::EffectivePrinters,
    job: &PrintJob,
) -> Result<Vec<u8>, String> {
    match job.kind.as_str() {
        "kitchen" | "reprint" => {
            let order_id = job.order_id.ok_or("job has no order")?;
            let order = order_repository::find_with_items(pool, order_id)
                .await
                .map_err(|e| e.to_string())?
                .ok_or("order not found")?;
            let place = place_label(pool, &order.order).await;
            let time = crate::views::jst_text(order.order.created_at);
            // The target station's configured format
            // picks the command set and its paper the
            // width; the ticket layout is shared (see
            // escpos::TicketBuilder).
            let station = printers.station(&job.target);
            let columns = crate::escpos::paper_columns(station.paper_mm);
            Ok(match station.format {
                crate::config::PrinterFormat::StarPrnt => {
                    crate::escpos::render_kitchen_ticket::<crate::starprnt::StarTicket>(
                        &place,
                        &time,
                        &order,
                        &job.kind,
                        &job.target,
                        columns,
                    )
                }
                crate::config::PrinterFormat::EscPos => {
                    crate::escpos::render_kitchen_ticket::<crate::escpos::Ticket>(
                        &place,
                        &time,
                        &order,
                        &job.kind,
                        &job.target,
                        columns,
                    )
                }
            })
        }
        "table_qr" => crate::services::table_qr_print::render_job(pool, printers, job).await,
        "staff_call" => crate::services::staff_call_service::render_job(pool, printers, job).await,
        "bill" => crate::services::billing_service::render_bill_job(pool, printers, job)
            .await
            .map_err(|e| e.to_string()),
        "formal_receipt" => {
            crate::services::billing_service::render_formal_job(pool, printers, job)
                .await
                .map_err(|e| e.to_string())
        }
        "receipt" => crate::services::billing_service::render_receipt_job(pool, printers, job)
            .await
            .map_err(|e| e.to_string()),
        "refund" => crate::services::refund_service::render_refund_job(pool, printers, job)
            .await
            .map_err(|e| e.to_string()),
        "drawer" => Ok(match printers.station(&job.target).format {
            crate::config::PrinterFormat::StarPrnt => {
                crate::escpos::render_drawer_kick::<crate::starprnt::StarTicket>()
            }
            crate::config::PrinterFormat::EscPos => {
                crate::escpos::render_drawer_kick::<crate::escpos::Ticket>()
            }
        }),
        "report" => crate::services::register_service::render_report_job(pool, printers, job)
            .await
            .map_err(|e| e.to_string()),
        "test" => render_test_job(pool, printers, job).await,
        other => Err(format!("unknown job kind {other}")),
    }
}

/// The bytes of a test print (UX-M3): the station, the
/// branch, the time and the channel the station is set to now
/// (the one carrying this very slip).
async fn render_test_job(
    pool: &WorkerPool,
    printers: &crate::services::printer_settings::EffectivePrinters,
    job: &PrintJob,
) -> Result<Vec<u8>, String> {
    let branch_name = crate::repositories::branch_repository::find_branch(pool, job.branch_id)
        .await
        .map_err(|e| e.to_string())?
        .map(|branch| branch.name)
        .unwrap_or_default();
    let station = printers.station(&job.target);
    let station_label = if job.target == "kitchen" {
        "キッチン"
    } else {
        "レジ"
    };
    let channel_text = match station.channel {
        crate::config::PrinterChannel::Tcp => format!("TCP {}:{}", station.host, station.port),
        crate::config::PrinterChannel::CloudPrnt => format!("CloudPRNT {}", station.mac),
    };
    let time = crate::views::jst_text(chrono::Utc::now());
    Ok(match station.format {
        crate::config::PrinterFormat::StarPrnt => {
            crate::escpos::render_test_slip::<crate::starprnt::StarTicket>(
                station_label,
                &branch_name,
                &time,
                &channel_text,
            )
        }
        crate::config::PrinterFormat::EscPos => crate::escpos::render_test_slip::<
            crate::escpos::Ticket,
        >(
            station_label, &branch_name, &time, &channel_text
        ),
    })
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

/// How old a TCP claim may grow before it counts as left
/// behind (phase 6, ROB-5): a TCP send is bounded at 15 s
/// (5 s connect, 10 s write), and a station has at most one
/// send in flight, so a claim older than this outlived its
/// send.
const TCP_CLAIM_STALE_SECS: u64 = 30;

/// Returns one TCP claim to the queue as a failed attempt,
/// with the worker's backoff and attempt ceiling.
async fn release_tcp_claim(
    pool: &WorkerPool,
    job_id: i64,
    token: &str,
    attempts: i32,
    why: &str,
) -> Result<(), AppError> {
    if let Some((status, attempt)) = print_job_repository::release_claim(
        pool,
        job_id,
        token,
        why,
        MAX_ATTEMPTS,
        backoff_seconds(attempts + 1),
    )
    .await?
    {
        tracing::warn!(
            "print job {job_id} claim released ({why}); attempt {attempt}, now {status}"
        );
    }
    Ok(())
}

/// Releases every claim on a TCP station (phase 6, ROB-5):
/// run once when the worker starts, when no send of this
/// process can be in flight, so any TCP claim is a leftover
/// of a stop or crash mid-send. CloudPRNT claims are left to
/// their own timeout (the printer may still confirm them).
pub async fn release_tcp_claims_at_start(pool: &WorkerPool) -> Result<usize, AppError> {
    let mut released = 0;
    for (job_id, token, attempts, branch_id, target) in
        print_job_repository::list_all_claims(pool).await?
    {
        let printers = crate::services::printer_settings::load_effective(pool, branch_id).await;
        if printers.station(&target).channel == crate::config::PrinterChannel::Tcp {
            release_tcp_claim(
                pool,
                job_id,
                &token,
                attempts,
                "tcp claim left by a stopped worker",
            )
            .await?;
            released += 1;
        }
    }
    Ok(released)
}

/// Works one due job of one station if there is one; returns
/// whether it did (phase 6, ROB-6: one send in flight per
/// station, so one station's held or slow job never delays
/// another). Settings resolve at job time, per branch (W1):
/// the page's values over the config file, loaded fresh for
/// every job, so a save on the printer setup page routes the
/// very next job. The worker pushes only to stations on the
/// TCP channel; CloudPRNT stations pull their own jobs.
async fn send_next_for_station(
    pool: &WorkerPool,
    branch_id: i64,
    target: &str,
) -> Result<bool, AppError> {
    let printers = crate::services::printer_settings::load_effective(pool, branch_id).await;
    if printers.station(target).channel != crate::config::PrinterChannel::Tcp {
        return Ok(false);
    }
    for (job_id, token, attempts) in print_job_repository::list_stale_station_claims(
        pool,
        branch_id,
        target,
        TCP_CLAIM_STALE_SECS,
    )
    .await?
    {
        release_tcp_claim(
            pool,
            job_id,
            &token,
            attempts,
            "tcp claim outlived its send",
        )
        .await?;
    }
    process_next_for_branch(pool, branch_id, &printers, &[target.to_string()]).await
}

/// Works one due job of one branch if there is one;
/// returns whether it did.
async fn process_next_for_branch(
    pool: &WorkerPool,
    branch_id: i64,
    printers: &crate::services::printer_settings::EffectivePrinters,
    tcp_targets: &[String],
) -> Result<bool, AppError> {
    // Claim before sending (CR-10): the job leaves
    // `pending` under a fresh claim token first, and the
    // settlement writes below are conditioned on that
    // token — a job whose claim moved on while its bytes
    // were in flight (the station flipped to CloudPRNT,
    // the claim sweep released it) is never settled from
    // a stale snapshot, and a station flipped to TCP
    // never has a claimed job pushed twice.
    let token = crate::session::generate_token();
    let Some(job_id) =
        print_job_repository::claim_next_due(pool, branch_id, tcp_targets, &token).await?
    else {
        return Ok(false);
    };
    let Some(job) = print_job_repository::find(pool, job_id).await? else {
        return Ok(false);
    };
    let station = printers.station(&job.target);
    let (host, port) = (station.host.clone(), station.port);
    let outcome = match render_job_bytes(pool, printers, &job).await {
        Ok(bytes) => send_to_printer(&host, port, &bytes).await,
        Err(message) => Err(message),
    };
    match outcome {
        Ok(()) => {
            if print_job_repository::confirm_claim(pool, job.id, &token).await? {
                tracing::info!(
                    "print job {} sent to {} over TCP (delivery unconfirmed)",
                    job.id,
                    job.target
                );
            } else {
                tracing::warn!(
                    "print job {} sent on {} but its claim had moved on; \
                     not settled as printed",
                    job.id,
                    job.target
                );
            }
        }
        Err(message) => {
            match print_job_repository::release_claim(
                pool,
                job.id,
                &token,
                &message,
                MAX_ATTEMPTS,
                backoff_seconds(job.attempts + 1),
            )
            .await?
            {
                Some((status, attempt)) => {
                    tracing::warn!(
                        "print job {} attempt {} failed (now {status}): {}",
                        job.id,
                        attempt,
                        message
                    );
                }
                None => {
                    tracing::warn!(
                        "print job {} failed on {} but its claim had moved on; \
                         failure not recorded: {}",
                        job.id,
                        job.target,
                        message
                    );
                }
            }
        }
    }
    Ok(true)
}

/// When a branch's queue is looked at next, after its last
/// look worked a job, found nothing, or failed.
fn next_look(outcome: &Result<bool, AppError>, now: tokio::time::Instant) -> tokio::time::Instant {
    match outcome {
        Ok(true) => now,
        Ok(false) => now + Duration::from_secs(2),
        Err(_) => now + Duration::from_secs(5),
    }
}

/// The worker loop. Every station's queue runs on its own
/// pace (app review L6, per station since phase 6 ROB-6): one
/// send in flight per (branch, station) at a time, drained
/// back to back while it has due jobs. One query per pass
/// finds the stations with due jobs, so quiet ones cost
/// nothing; a station that had nothing it could send waits
/// two seconds (five after a failure) before it is looked at
/// again. A station whose TCP printer is unreachable (up to
/// its connect timeout) never holds another station's queue,
/// in its own branch or any other. TCP claims left by an
/// earlier stop are released when the loop starts. The
/// shutdown watch ends the loop (RP-12); the sends already
/// in flight always finish first, so a stop never strands a
/// job mid-send, and the idle waits are interruptible.
pub async fn run_worker(pool: WorkerPool, mut shutdown: tokio::sync::watch::Receiver<bool>) {
    use std::collections::HashMap;
    use tokio::time::Instant;
    // (Branch ID, station) -> (a send in flight, when to look next).
    let mut branches: HashMap<StationKey, (bool, Instant)> = HashMap::new();
    let mut sends: tokio::task::JoinSet<(StationKey, Result<bool, AppError>)> =
        tokio::task::JoinSet::new();
    let mut task_branch: HashMap<tokio::task::Id, StationKey> = HashMap::new();
    match release_tcp_claims_at_start(&pool).await {
        Ok(0) => {}
        Ok(n) => tracing::warn!("print worker released {n} tcp claim(s) left by a stop"),
        Err(e) => tracing::error!("print worker start-up claim release failed: {e}"),
    }
    loop {
        if *shutdown.borrow() {
            break;
        }
        // CloudPRNT housekeeping rides this loop: claims
        // left unconfirmed past their timeout return to
        // the queue as failed attempts.
        if let Err(e) = crate::services::cloudprnt_service::release_stale_claims(&pool).await {
            tracing::error!("cloudprnt stale-claim pass failed: {e}");
        }
        // A test print nobody collected fails after its
        // answer window (UX-M3), so it never prints late.
        if let Err(e) = print_job_repository::expire_waiting_tests(&pool).await {
            tracing::error!("test print expiry pass failed: {e}");
        }
        let now = Instant::now();
        let mut wake = now + Duration::from_secs(2);
        match print_job_repository::stations_with_due_jobs(&pool).await {
            Ok(due) => {
                for station_key in due {
                    let entry = branches.entry(station_key.clone()).or_insert((false, now));
                    if entry.0 {
                        continue;
                    }
                    if entry.1 > now {
                        wake = wake.min(entry.1);
                        continue;
                    }
                    entry.0 = true;
                    let worker_pool = pool.clone();
                    let key = station_key.clone();
                    let handle = sends.spawn(async move {
                        let outcome = send_next_for_station(&worker_pool, key.0, &key.1).await;
                        (key, outcome)
                    });
                    task_branch.insert(handle.id(), station_key);
                }
            }
            Err(e) => {
                tracing::error!("print worker pass failed: {e}");
                wake = now + Duration::from_secs(5);
            }
        }
        tokio::select! {
            Some(joined) = sends.join_next(), if !sends.is_empty() => {
                settle(joined, &mut branches, &mut task_branch);
            }
            () = tokio::time::sleep_until(wake) => {}
            _ = shutdown.changed() => break,
        }
    }
    while let Some(joined) = sends.join_next().await {
        settle(joined, &mut branches, &mut task_branch);
    }
    tracing::info!("print worker stopped");
}

/// A print station: (branch ID, target).
type StationKey = (i64, String);

/// Records one finished station send: the station is free
/// again and gets its next look time.
fn settle(
    joined: Result<(StationKey, Result<bool, AppError>), tokio::task::JoinError>,
    branches: &mut std::collections::HashMap<StationKey, (bool, tokio::time::Instant)>,
    task_branch: &mut std::collections::HashMap<tokio::task::Id, StationKey>,
) {
    let now = tokio::time::Instant::now();
    match joined {
        Ok((id, outcome)) => {
            if let Err(e) = &outcome {
                tracing::error!("print worker pass failed for station {id:?}: {e}");
            }
            task_branch.retain(|_, branch| *branch != id);
            branches.insert(id, (false, next_look(&outcome, now)));
        }
        Err(e) => {
            tracing::error!("print worker station send panicked: {e}");
            if let Some(id) = task_branch.remove(&e.id()) {
                branches.insert(id, (false, now + Duration::from_secs(5)));
            }
        }
    }
}

#[cfg(test)]
mod reprint_kind_tests {
    use super::reprint_kind;

    /// FN-7: a refund slip and a closing report reprint as
    /// themselves, never as a kitchen ticket.
    #[test]
    fn reprint_kinds_keep_their_paper() {
        assert_eq!(reprint_kind("refund"), "refund");
        assert_eq!(reprint_kind("report"), "report");
        assert_eq!(reprint_kind("receipt"), "receipt");
        assert_eq!(reprint_kind("staff_call"), "staff_call");
        assert_eq!(reprint_kind("kitchen"), "reprint");
    }
}
