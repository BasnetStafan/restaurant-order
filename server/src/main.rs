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

/// How the binary was asked to run.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Mode {
    /// Serve HTTP until a shutdown signal (the default).
    Serve,
    /// Apply migrations, prepare the runtime role, create the
    /// owner account on an empty staff table, report, exit
    /// (release audit B6/B7).
    Provision,
    /// Load the release menu from a seed directory into the
    /// default branch, insert-only (WORKBOOK_MENU_HOMEPAGE D1).
    SeedMenu(std::path::PathBuf),
}

const USAGE: &str = "usage: server [--provision | --seed-menu <dir>]\n\
    \n\
    (no argument)  serve HTTP; in production, refuse to start while a migration is pending\n\
    --provision    apply pending migrations, prepare the runtime database role, create the\n\
    \x20              owner account from STAFF_EMAIL/STAFF_PASSWORD when no staff exist, and exit\n\
    --seed-menu <dir>  add the menu in <dir>/menu.json (photos in <dir>/photos) to the default\n\
    \x20              branch; what already exists is left alone, so a second run changes nothing";

/// Reads the command line: `--provision`, `--seed-menu <dir>`,
/// `--help`, or nothing.
fn parse_mode(args: impl IntoIterator<Item = String>) -> Result<Option<Mode>, String> {
    let mut mode = Mode::Serve;
    let mut args = args.into_iter();
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--provision" => mode = Mode::Provision,
            "--seed-menu" => match args.next() {
                Some(dir) if !dir.starts_with("--") => {
                    mode = Mode::SeedMenu(std::path::PathBuf::from(dir));
                }
                _ => return Err(format!("--seed-menu needs a directory\n{USAGE}")),
            },
            "--help" | "-h" => return Ok(None),
            other => return Err(format!("unknown argument: {other}\n{USAGE}")),
        }
    }
    Ok(Some(mode))
}

/// Builds the runtime with the configured worker stack (release
/// audit B6: the 2 MiB default overflowed) and runs the mode.
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mode = match parse_mode(std::env::args().skip(1))? {
        Some(mode) => mode,
        None => {
            println!("{USAGE}");
            return Ok(());
        }
    };
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .thread_stack_size(CONFIG.worker_stack_bytes())
        .build()?;
    match mode {
        Mode::Serve => runtime.block_on(serve()),
        Mode::Provision => runtime.block_on(provision()),
        Mode::SeedMenu(dir) => runtime.block_on(seed_menu(dir)),
    }
}

/// `server --provision`: migrations, the runtime role and the
/// owner bootstrap, then a summary on stdout. Logs go to the
/// console only, so a fresh host gets no stray log directory.
async fn provision() -> Result<(), Box<dyn std::error::Error>> {
    let _ = tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .with_writer(std::io::stderr)
        .try_init();
    validate_environment()?;
    let init = app::db::init_pool_with(app::db::MigrationPolicy::Apply).await?;
    app::services::staff_auth::bootstrap_staff(&init.pool).await?;
    let (staff, branches) = app::db::installation_counts(&init.pool).await?;
    println!("provision: {} migration(s) applied now", init.applied.len());
    for migration in &init.applied {
        println!("  {migration}");
    }
    println!("provision: staff accounts {staff}, branches {branches}");
    let small =
        app::services::image_upload::backfill_small_derivatives(&app::routes::uploads_dir());
    println!("provision: small photo variants made now: {small}");
    if staff == 0 {
        println!(
            "provision: no staff account exists; set STAFF_EMAIL and STAFF_PASSWORD and run again"
        );
    }
    init.pool.close().await;
    Ok(())
}

/// Loads the release menu (WORKBOOK_MENU_HOMEPAGE D1): the
/// schema must be current (run `--provision` first), and the
/// whole seed is validated before anything is written.
async fn seed_menu(dir: std::path::PathBuf) -> Result<(), Box<dyn std::error::Error>> {
    let _ = tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("warn")),
        )
        .with_writer(std::io::stderr)
        .try_init();
    validate_environment()?;
    let init = app::db::init_pool_with(app::db::MigrationPolicy::RefusePending).await?;
    let result = app::services::menu_seed::seed_menu(&init.pool, &dir).await;
    init.pool.close().await;
    let report = result?;
    println!("seed-menu: branch {}", report.branch_id);
    println!(
        "seed-menu: categories created {}, already present {}",
        report.categories_created, report.categories_kept
    );
    println!(
        "seed-menu: items created {} ({} hidden until priced), already present {}",
        report.items_created, report.items_hidden, report.items_kept
    );
    println!("seed-menu: photo files written {}", report.photos_written);
    println!(
        "seed-menu: homepage sections created {}",
        report.sections_created
    );
    Ok(())
}

/// Starts the HTTP server and blocks until a shutdown signal arrives.
async fn serve() -> Result<(), Box<dyn std::error::Error>> {
    let _guards = init_tracing()?;

    // Fail fast on missing secrets: a variable read lazily inside a
    // request would panic mid-traffic instead.
    validate_environment()?;
    validate_production_assets()?;
    warn_on_open_config();

    // One shared pool for every request. In dev init_pool also
    // runs the migrations; in production it refuses to start
    // while one is pending (release audit B6).
    let pool = app::db::init_pool().await?;

    // Bootstraps the first staff account from the environment,
    // exactly once (only while the staff table is empty).
    app::services::staff_auth::bootstrap_staff(&pool).await?;

    // Dev boot fills in missing small photo variants in the
    // background (GUX-17); production does it at provision.
    if !app::config::CONFIG.is_production() {
        tokio::task::spawn_blocking(|| {
            let made = app::services::image_upload::backfill_small_derivatives(
                &app::routes::uploads_dir(),
            );
            if made > 0 {
                tracing::info!("small photo variants made: {made}");
            }
        });
    }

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

/// Production names its asset directory explicitly (release
/// audit B6): without `ASSETS_DIR` the server would look for
/// assets in the build machine's source tree.
///
/// # Errors
///
/// Returns an error naming the problem with `ASSETS_DIR`.
fn validate_production_assets() -> Result<(), Box<dyn std::error::Error>> {
    if !CONFIG.is_production() {
        return Ok(());
    }
    let dir = std::env::var("ASSETS_DIR").unwrap_or_default();
    let problem = assets_dir_problem(dir.trim(), |path| Path::new(path).is_dir());
    match problem {
        Some(problem) => Err(format!("{problem}; refusing to start").into()),
        None => Ok(()),
    }
}

/// What is wrong with a production `ASSETS_DIR`, if anything.
fn assets_dir_problem(dir: &str, is_dir: impl Fn(&str) -> bool) -> Option<String> {
    if dir.is_empty() {
        Some(
            "ASSETS_DIR is unset while environment is \"production\"; point it at the \
             release bundle's assets directory"
                .to_string(),
        )
    } else if !Path::new(dir).is_absolute() {
        Some(format!(
            "ASSETS_DIR is not an absolute path ({dir}) while environment is \"production\""
        ))
    } else if !is_dir(dir) {
        Some(format!("ASSETS_DIR ({dir}) is not a directory"))
    } else {
        None
    }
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
    let listed = |open: &str| {
        config
            .staff_allowed_ips
            .iter()
            .any(|entry| entry.trim() == open)
    };
    for (open, family, other, other_family) in [
        ("0.0.0.0/0", "IPv4", "::/0", "IPv6"),
        ("::/0", "IPv6", "0.0.0.0/0", "IPv4"),
    ] {
        if !listed(open) {
            continue;
        }
        tracing::warn!(
            "staff_allowed_ips contains {open}: the /admin back office accepts \
             every {family} address; list the shop's addresses for a deployment"
        );
        // Each wildcard covers its own family only, so staff on
        // the other one would meet a 404.
        if !listed(other) {
            tracing::warn!(
                "staff_allowed_ips contains {open} but not {other}: staff connecting \
                 over {other_family} get a 404 on /admin unless their address is listed"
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

#[cfg(test)]
mod tests {
    use super::{Mode, assets_dir_problem, parse_mode};

    fn args(list: &[&str]) -> Vec<String> {
        list.iter().map(|arg| (*arg).to_string()).collect()
    }

    #[test]
    fn command_line_modes() {
        assert_eq!(parse_mode(args(&[])), Ok(Some(Mode::Serve)));
        assert_eq!(
            parse_mode(args(&["--provision"])),
            Ok(Some(Mode::Provision))
        );
        assert_eq!(parse_mode(args(&["--help"])), Ok(None));
        assert!(parse_mode(args(&["--migrate"])).is_err());
        assert_eq!(
            parse_mode(args(&["--seed-menu", "seed/menu"])),
            Ok(Some(Mode::SeedMenu("seed/menu".into())))
        );
        assert!(parse_mode(args(&["--seed-menu"])).is_err());
        assert!(parse_mode(args(&["--seed-menu", "--provision"])).is_err());
    }

    /// OR-06 (WORKBOOK_OPERABLE_RELEASE): production names its
    /// asset directory absolutely, and it must exist.
    #[test]
    fn production_assets_dir_rules() {
        let exists = |_: &str| true;
        let missing = |_: &str| false;
        assert!(assets_dir_problem("", exists).unwrap().contains("unset"));
        assert!(
            assets_dir_problem("views/assets", exists)
                .unwrap()
                .contains("absolute")
        );
        assert!(
            assets_dir_problem("/opt/timuru/assets", missing)
                .unwrap()
                .contains("not a directory")
        );
        assert!(assets_dir_problem("/opt/timuru/assets", exists).is_none());
    }
}
