//! Session store setup: the PostgreSQL-backed tower-sessions
//! layer for the staff surface, plus the expired-session
//! cleanup task. (Session 2 adds a second layer — separate
//! cookie, path `/` — for customer table sessions, over the
//! same store table.)

use sqlx::PgPool;
use time::Duration;
use tower_sessions::{Expiry, SessionManagerLayer, session_store::ExpiredDeletion};
use tower_sessions_sqlx_store::PostgresStore;

use crate::config::CONFIG;

/// Creates the staff session layer on the shared pool.
///
/// The session record keys the staff member by ID (see
/// [`crate::session`]). One store table serves every surface;
/// the cookie scope is what separates them.
pub fn init_staff_session_layer(
    pool: &PgPool,
) -> Result<SessionManagerLayer<PostgresStore>, sqlx::Error> {
    let store = PostgresStore::new(pool.clone());
    // No store.migrate(): the session schema and table are
    // owned by the migration history (20261114000002), because
    // the runtime role this pool connects as holds no DDL
    // rights (see init_pool's role split).

    Ok(SessionManagerLayer::new(store)
        .with_name("staff_session")
        // Scoped to /admin: the browser sends this cookie only
        // under the back office, shrinking where a leaked staff
        // cookie could be replayed.
        .with_path("/admin")
        // From config: false for local HTTP, true behind TLS.
        .with_secure(CONFIG.cookie_secure)
        // Explicit, not the library default: a session ID is a
        // credential, so script access to the cookie stays off
        // even if a future tower-sessions upgrade changes its
        // own default.
        .with_http_only(true)
        .with_same_site(tower_sessions::cookie::SameSite::Lax)
        .with_expiry(Expiry::OnInactivity(Duration::seconds(
            CONFIG.staff_session_ttl_duration().as_secs() as i64,
        ))))
}

/// Creates the customer session layer on the shared pool.
///
/// The customer cookie is named `customer_session` and scoped
/// to `/` (the whole customer surface, takeout included). It
/// keys nothing by itself: the record carries the bound table
/// session and the language choice (see [`crate::session`]).
/// Same store table as the staff layer; the cookie name and
/// path are what keep the surfaces apart.
pub fn init_customer_session_layer(
    pool: &PgPool,
) -> Result<SessionManagerLayer<PostgresStore>, sqlx::Error> {
    let store = PostgresStore::new(pool.clone());
    // No store.migrate(): see the staff layer.
    Ok(SessionManagerLayer::new(store)
        .with_name("customer_session")
        .with_path("/")
        .with_secure(CONFIG.cookie_secure)
        .with_http_only(true)
        .with_same_site(tower_sessions::cookie::SameSite::Lax)
        .with_expiry(Expiry::OnInactivity(Duration::seconds(
            CONFIG.customer_session_ttl_duration().as_secs() as i64,
        ))))
}

/// Starts the expired-session cleanup: a periodic loop deleting
/// session records past their expiry.
///
/// The store never deletes expired rows on its own (it only
/// offers [`ExpiredDeletion::delete_expired`]), so without this
/// loop the session table grows without bound. The first tick
/// fires at once, so a long-neglected table is cleaned at boot.
///
/// The caller keeps the returned handle and drains the task at
/// shutdown: the watch is consulted only between passes, so a
/// deletion pass in flight always runs to completion.
pub fn start_session_cleanup(
    pool: PgPool,
    mut shutdown: tokio::sync::watch::Receiver<bool>,
) -> tokio::task::JoinHandle<()> {
    let handle = tokio::spawn(async move {
        let store = PostgresStore::new(pool);
        let mut ticker = tokio::time::interval(std::time::Duration::from_secs(
            CONFIG.session_cleanup_interval_duration().as_secs(),
        ));
        loop {
            tokio::select! {
                _ = ticker.tick() => {}
                _ = shutdown.changed() => break,
            }
            if let Err(e) = store.delete_expired().await {
                // Housekeeping: a failed pass is logged and
                // retried on the next tick, never fatal.
                tracing::warn!("expired session cleanup failed: {e}");
            }
        }
        tracing::info!("expired session cleanup stopped");
    });
    tracing::info!(
        "expired session cleanup started (interval {})",
        CONFIG.session_cleanup_interval
    );
    handle
}
