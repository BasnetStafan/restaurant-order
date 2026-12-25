//! Server entry point: logging, the staff bootstrap, port
//! binding and graceful shutdown.

use std::{
    fs,
    net::SocketAddr,
    path::{Path, PathBuf},
};
use tokio::signal;
use tracing::info;
use tracing_appender::rolling::daily;
use tracing_subscriber::fmt::MakeWriter;
use tracing_subscriber::fmt::time::FormatTime;
use tracing_subscriber::{EnvFilter, Layer, Registry, fmt, prelude::*};

mod background;
mod log_routing;

use background::{drain_background, start_log_retention, supervise};

use app::config::CONFIG;
use app::routes;

/// Starts the HTTP server and blocks until a shutdown signal arrives.
#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let _guards = init_tracing()?;

    // Fail fast on missing secrets: a variable read lazily inside a
    // request would panic mid-traffic instead.
    validate_environment()?;
    warn_on_open_config();

    // One shared pool for every request; init_pool also runs the migrations.
    let pool = app::db::init_pool().await?;

    // Bootstraps the first staff account from the environment,
    // exactly once (only while the staff table is empty).
    app::services::staff_auth::bootstrap_staff(&pool).await?;

    // The staff session layer: its own cookie, scoped to /admin.
    let staff_session_layer = app::session_store::init_staff_session_layer(&pool)?;

    // The customer session layer: its own cookie, scoped to /,
    // over the same store table.
    let customer_session_layer = app::session_store::init_customer_session_layer(&pool)?;

    // Background tasks are drained after the HTTP server: once serve
    // returns, the watch fires and each loop finishes its pass.
    // Session 3 adds the print-job worker here, supervised the same way.
    let (shutdown_watch, shutdown_rx) = tokio::sync::watch::channel(false);
    let retention_task = supervise("log retention", shutdown_rx.clone(), {
        let rx = shutdown_rx.clone();
        move || Some(start_log_retention(rx.clone()))
    });
    // Expired session records are deleted on the configured
    // interval; the session store never removes them on its own.
    let session_task = supervise("expired session cleanup", shutdown_rx.clone(), {
        let pool = pool.clone();
        let rx = shutdown_rx.clone();
        move || {
            Some(app::session_store::start_session_cleanup(
                pool.clone(),
                rx.clone(),
            ))
        }
    });

    // The print worker (Session 3): drains the print_jobs
    // queue to the kitchen/counter printers.
    let print_task = supervise("print worker", shutdown_rx.clone(), {
        let pool = pool.clone();
        let rx = shutdown_rx.clone();
        move || {
            // The worker runs inside a span tagged with the
            // printer surface (Batch 3b): log routing keys off
            // the tag, so the worker's job outcomes land in
            // printer_app.log with the CloudPRNT requests
            // instead of falling back to the customer file.
            Some(tokio::spawn(tracing::Instrument::instrument(
                app::services::print_service::run_worker(pool.clone(), rx.clone()),
                tracing::info_span!("print_worker", surface = "printer"),
            )))
        }
    });

    // The day rollover (DV-6): empty sessions, stale calls,
    // carts and held drafts from before each branch's day
    // start, at boot and every five minutes.
    let rollover_task = supervise("day rollover", shutdown_rx.clone(), {
        let pool = pool.clone();
        let rx = shutdown_rx.clone();
        move || {
            Some(tokio::spawn(app::services::day_rollover::run_worker(
                pool.clone(),
                rx.clone(),
            )))
        }
    });

    // Square reconcile (WORKBOOK_SQUARE_PAYMENTS): pending
    // terminal checkouts re-read from Square every 30 s, so
    // a lost webhook never strands a paid bill.
    let square_task = supervise("square reconcile", shutdown_rx.clone(), {
        let pool = pool.clone();
        let rx = shutdown_rx.clone();
        move || {
            Some(tokio::spawn(
                app::services::square_service::run_reconcile_worker(pool.clone(), rx.clone()),
            ))
        }
    });

    let app = routes::create_router(pool, staff_session_layer, customer_session_layer);
    let addr: SocketAddr = format!("{}:{}", CONFIG.bind_host, CONFIG.port).parse()?;

    info!("{:<12} - {}", "LISTENING", addr);

    let listener = tokio::net::TcpListener::bind(addr).await?;
    axum::serve(
        listener,
        app.into_make_service_with_connect_info::<std::net::SocketAddr>(),
    )
    .with_graceful_shutdown(shutdown_signal())
    .await?;

    info!("{:<12} - {}", "SHUTTING DOWN", "Axum Server down.");
    let _ = shutdown_watch.send(true);
    drain_background("log retention", Some(retention_task)).await;
    drain_background("expired session cleanup", Some(session_task)).await;
    drain_background("print worker", Some(print_task)).await;
    drain_background("day rollover", Some(rollover_task)).await;
    drain_background("square reconcile", Some(square_task)).await;
    Ok(())
}

/// Checks that every required environment variable is set, and
/// that the bootstrap pair is both-or-neither.
///
/// # Errors
///
/// Returns an error naming the missing variable.
fn validate_environment() -> Result<(), Box<dyn std::error::Error>> {
    for name in ["DB_PASSWORD", "APP_DB_PASSWORD"] {
        match std::env::var(name) {
            Ok(value) if !value.trim().is_empty() => {}
            _ => {
                return Err(format!(
                    "{name} must be set and non-empty (see README / run.sh); refusing to start"
                )
                .into());
            }
        }
    }
    // Both or neither: "neither" means no bootstrap, the correct
    // state once a staff account exists.
    let staff_email = std::env::var("STAFF_EMAIL").is_ok_and(|v| !v.trim().is_empty());
    let staff_password = std::env::var("STAFF_PASSWORD").is_ok_and(|v| !v.trim().is_empty());
    if staff_email != staff_password {
        let missing = if staff_email {
            "STAFF_PASSWORD"
        } else {
            "STAFF_EMAIL"
        };
        return Err(format!(
            "{missing} must be set when its pair is set (staff bootstrap credentials are a pair); refusing to start"
        )
        .into());
    }
    Ok(())
}

/// Sets up tracing with one daily rolling file per surface.
///
/// The customer, staff and printer surfaces each write to
/// their own file (`customer_app.log`, `staff_app.log`,
/// `printer_app.log`),
/// routed by [`log_routing`]; the console carries every
/// surface.
/// Returns the writer guards; dropping them stops file logging.
fn init_tracing()
-> Result<Vec<tracing_appender::non_blocking::WorkerGuard>, Box<dyn std::error::Error>> {
    let log_dir = resolve_log_dir(&CONFIG.log_dir);
    fs::create_dir_all(&log_dir)?;

    let (customer_writer, customer_guard) =
        tracing_appender::non_blocking(daily(&log_dir, "customer_app.log"));
    let (staff_writer, staff_guard) =
        tracing_appender::non_blocking(daily(&log_dir, "staff_app.log"));
    let (printer_writer, printer_guard) =
        tracing_appender::non_blocking(daily(&log_dir, "printer_app.log"));

    let env_filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"));

    // The files are the record; the console copy is for watching
    // live. Layers are boxed into one Vec so they fit a single
    // registry.
    tracing_subscriber::registry()
        .with(vec![
            build_base_layer(customer_writer, false)
                .with_filter(log_routing::SurfaceFilter::new(
                    app::logging::Surface::Customer,
                ))
                .boxed(),
            build_base_layer(staff_writer, false)
                .with_filter(log_routing::SurfaceFilter::new(
                    app::logging::Surface::Staff,
                ))
                .boxed(),
            build_base_layer(printer_writer, false)
                .with_filter(log_routing::SurfaceFilter::new(
                    app::logging::Surface::Printer,
                ))
                .boxed(),
            build_base_layer(std::io::stdout, true),
        ])
        .with(log_routing::SurfaceTagLayer)
        .with(env_filter)
        .init();

    Ok(vec![customer_guard, staff_guard, printer_guard])
}

/// Warns at startup about development settings left open
/// (app review L7): the committed config.toml is open on
/// purpose for local work, and nothing else would say so
/// when the same file reaches an HTTPS deployment.
fn warn_on_open_config() {
    let config = &*app::config::CONFIG;
    if config.public_base_url.starts_with("https://") && !config.cookie_secure {
        tracing::warn!(
            "public_base_url is https:// but cookie_secure = false: session cookies \
             will also be sent over plain HTTP; set cookie_secure = true"
        );
    }
    for open in ["0.0.0.0/0", "::/0"] {
        if config
            .staff_allowed_ips
            .iter()
            .any(|entry| entry.trim() == open)
        {
            tracing::warn!(
                "staff_allowed_ips contains {open}: the /admin back office accepts \
                 every address; list the shop's addresses for a deployment"
            );
        }
    }
}

/// Resolves the configured log directory against the workspace root when relative.
pub(crate) fn resolve_log_dir(log_dir: &str) -> PathBuf {
    let configured_path = Path::new(log_dir);
    let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let workspace_root = manifest_dir.parent().unwrap_or(manifest_dir);

    if configured_path.is_absolute() {
        configured_path.to_path_buf()
    } else {
        workspace_root.join(configured_path)
    }
}

/// One tracing format layer over `writer`, shared by every
/// surface file and the console.
fn build_base_layer<W>(writer: W, ansi: bool) -> Box<dyn Layer<Registry> + Send + Sync>
where
    W: for<'a> MakeWriter<'a> + Send + Sync + 'static,
{
    fmt::layer()
        .with_target(true)
        .with_thread_names(true)
        .with_thread_ids(true)
        .with_file(true)
        .with_line_number(true)
        .with_level(true)
        .with_timer(JstReadableTime)
        .with_writer(writer)
        .with_ansi(ansi)
        .boxed()
}

/// Log timestamp in JST, e.g. `2026-11-14 17:12:43.175`.
///
/// The offset is explicit because the process timezone may be
/// UTC; `chrono::Local` would stamp lines 9 hours behind.
struct JstReadableTime;

impl FormatTime for JstReadableTime {
    fn format_time(&self, w: &mut fmt::format::Writer<'_>) -> std::fmt::Result {
        let jst = chrono::FixedOffset::east_opt(9 * 3600).expect("9 hours is a valid offset");
        write!(
            w,
            "{}",
            chrono::Utc::now()
                .with_timezone(&jst)
                .format("%Y-%m-%d %H:%M:%S%.3f")
        )
    }
}

/// Waits for Ctrl+C or SIGTERM.
async fn shutdown_signal() {
    let ctrl_c = async {
        signal::ctrl_c()
            .await
            .expect("failed to install Ctrl+C handler");
    };

    #[cfg(unix)]
    let terminate = async {
        signal::unix::signal(signal::unix::SignalKind::terminate())
            .expect("failed to install signal handler")
            .recv()
            .await;
    };

    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        () = ctrl_c => {},
        () = terminate => {},
    }
}
