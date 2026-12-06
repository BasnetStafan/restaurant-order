//! Background-task supervision and housekeeping for the
//! server binary: the `supervise` restart wrapper, the
//! graceful drain at shutdown, and log-retention pruning.

use std::fs;
use std::path::Path;

use app::config::CONFIG;

use crate::resolve_log_dir;

/// Supervises one background task (Pass 3, OBS-2): if the
/// task ends before the shutdown watch fires - a panic or
/// an unexpected exit - the end is logged at error level
/// and the task restarts after a short delay. Shutdown
/// semantics are unchanged: once the watch fires, the
/// pass in flight finishes, then the supervisor returns.
pub(crate) fn supervise<F>(
    name: &'static str,
    mut shutdown: tokio::sync::watch::Receiver<bool>,
    mut start: F,
) -> tokio::task::JoinHandle<()>
where
    F: FnMut() -> Option<tokio::task::JoinHandle<()>> + Send + 'static,
{
    tokio::spawn(async move {
        loop {
            let Some(mut handle) = start() else {
                // The task is disabled (e.g. no payment
                // gateway configured): wait out the shutdown.
                let _ = shutdown.changed().await;
                return;
            };
            tokio::select! {
                result = &mut handle => {
                    if *shutdown.borrow() {
                        return;
                    }
                    match result {
                        Ok(()) => tracing::error!(
                            "background task {name} ended unexpectedly; restarting in 5s"
                        ),
                        Err(e) => tracing::error!(
                            "background task {name} panicked: {e}; restarting in 5s"
                        ),
                    }
                    tokio::select! {
                        () = tokio::time::sleep(std::time::Duration::from_secs(5)) => {}
                        _ = shutdown.changed() => return,
                    }
                }
                _ = shutdown.changed() => {
                    // Let the worker finish the pass in
                    // flight, as the drain contract promises.
                    let _ = handle.await;
                    return;
                }
            }
        }
    })
}

/// Starts the log retention pass (Pass 3, OBS-1): once at
/// boot and then daily, rotated log files older than the
/// configured retention are deleted. A retention of zero
/// disables pruning.
pub(crate) fn start_log_retention(
    mut shutdown: tokio::sync::watch::Receiver<bool>,
) -> tokio::task::JoinHandle<()> {
    tokio::spawn(async move {
        let days = CONFIG.log_retention_days;
        if days == 0 {
            let _ = shutdown.changed().await;
            return;
        }
        let log_dir = resolve_log_dir(&CONFIG.log_dir);
        loop {
            prune_old_logs(&log_dir, days);
            tokio::select! {
                () = tokio::time::sleep(std::time::Duration::from_secs(24 * 60 * 60)) => {}
                _ = shutdown.changed() => return,
            }
        }
    })
}

/// The app's own log file names: the three init_tracing in
/// main.rs writes, plus `webhook_app.log`, which is no
/// longer written but whose dated files still age out
/// here. Retention is scoped to
/// them and their daily-rotated siblings
/// (`<name>.YYYY-MM-DD`): the pass used to delete ANY
/// file in the log directory older than the window,
/// including files that are not the app's logs at all —
/// an operator's `manual-start.log` in the same directory
/// was fair game (Batch 3b, platform P3).
const OWN_LOG_FILES: [&str; 4] = [
    "customer_app.log",
    "staff_app.log",
    "webhook_app.log",
    "printer_app.log",
];

/// Whether a file name is one of the app's own log files
/// or a rotated sibling of one.
fn is_own_log_file(name: &str) -> bool {
    OWN_LOG_FILES
        .iter()
        .any(|base| name == *base || name.starts_with(&format!("{base}.")))
}

/// Deletes rotated log files whose last write is older
/// than the retention window. The file being written
/// today never qualifies.
fn prune_old_logs(log_dir: &Path, retention_days: u32) {
    let cutoff = std::time::SystemTime::now()
        - std::time::Duration::from_secs(u64::from(retention_days) * 24 * 60 * 60);
    let Ok(entries) = fs::read_dir(log_dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let Ok(metadata) = entry.metadata() else {
            continue;
        };
        if !metadata.is_file() {
            continue;
        }
        if !entry.file_name().to_str().is_some_and(is_own_log_file) {
            continue;
        }
        let stale = metadata
            .modified()
            .map(|mtime| mtime < cutoff)
            .unwrap_or(false);
        if stale {
            match fs::remove_file(&path) {
                Ok(()) => tracing::info!("pruned old log file {path:?}"),
                Err(e) => tracing::warn!("could not prune log file {path:?}: {e}"),
            }
        }
    }
}

/// Awaits one background task's drain after the shutdown watch
/// fires (P-3). The tasks stop on their own between passes; a
/// task that overruns the grace period is aborted, so a stuck
/// pass cannot hold the process open past the platform's stop
/// window (ECS Fargate allows 30 seconds by default).
pub(crate) async fn drain_background(name: &str, task: Option<tokio::task::JoinHandle<()>>) {
    let Some(mut handle) = task else {
        return;
    };
    match tokio::time::timeout(std::time::Duration::from_secs(10), &mut handle).await {
        Ok(Ok(())) => {}
        Ok(Err(e)) => tracing::warn!("background task {name} ended abnormally: {e}"),
        Err(_) => {
            handle.abort();
            tracing::warn!("background task {name} did not stop within 10s; aborted");
        }
    }
}
