//! Router assembly for restaurant-order.
//!
//! Each surface is assembled here with its own stack, and the
//! surface a request belongs to is declared by this assembly
//! (never guessed from the path) — the request log routes on
//! it. Inside a page stack the order is: compression
//! (outermost), request logging, the page cache header, CSRF
//! protection (innermost, staff only in Session 1). The staff
//! session layer wraps the staff stack, and the staff IP guard
//! wraps that: a refused source never touches a session.
//!
//! Session 2 adds the customer session layer and the ordering
//! routes; Session 5 adds the webhook sibling.

use std::path::PathBuf;

use axum::Router;
use axum::extract::{Request, State};
use axum::http::{HeaderValue, StatusCode, header};
use axum::middleware::Next;
use axum::response::Response;
use axum::routing::{get, post};
use sqlx::PgPool;
use tower_http::compression::CompressionLayer;
use tower_http::services::ServeDir;
use tower_sessions::SessionManagerLayer;
use tower_sessions_sqlx_store::PostgresStore;

use crate::controllers::staff;
use crate::logging::{self, Surface};
use crate::staff_ip_guard;

/// Returns the directory holding the static assets under `views/`.
///
/// An `ASSETS_DIR` environment value wins; otherwise the path is
/// resolved against the workspace root.
pub(crate) fn assets_dir() -> PathBuf {
    if let Ok(dir) = std::env::var("ASSETS_DIR")
        && !dir.trim().is_empty()
    {
        return PathBuf::from(dir);
    }
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .join("views")
        .join("assets")
}

/// Builds the full application router around the shared pool
/// and the staff session layer.
pub fn create_router(
    pool: PgPool,
    staff_session_layer: SessionManagerLayer<PostgresStore>,
) -> Router {
    // Warm the asset fingerprint at boot: computed lazily, its
    // tree read would otherwise land on the first page request.
    crate::asset_fingerprint();

    let assets = Router::new().nest_service("/assets", ServeDir::new(assets_dir()));

    // The health check is a sibling of the whole page stack: it
    // must not create a session, pass CSRF or write a request
    // log line — the monitor polls it constantly.
    let health = Router::new()
        .route("/healthz", get(healthz))
        .with_state(pool.clone());

    // Customer surface: the landing page only in Session 1.
    // Its session and CSRF layers arrive with ordering in
    // Session 2; the logging layer is already in place.
    let customer_routes: Router<PgPool> =
        Router::new().route("/", get(crate::controllers::home::home));
    let customer = page_stack(customer_routes, &pool, Surface::Customer);

    // Staff surface: session-backed, CSRF-protected, IP-guarded.
    let staff_routes: Router<PgPool> = Router::new()
        .route(
            "/staff/login",
            get(staff::auth::login_page).post(staff::auth::login),
        )
        .route("/staff/logout", post(staff::auth::logout))
        .route("/staff", get(staff::dashboard::dashboard))
        .route(
            "/staff/categories",
            get(staff::categories::list).post(staff::categories::create),
        )
        .route("/staff/categories/new", get(staff::categories::new_page))
        .route(
            "/staff/categories/{id}/edit",
            get(staff::categories::edit_page),
        )
        .route("/staff/categories/{id}", post(staff::categories::update))
        .route(
            "/staff/items",
            get(staff::items::list).post(staff::items::create),
        )
        .route("/staff/items/new", get(staff::items::new_page))
        .route("/staff/items/{id}/edit", get(staff::items::edit_page))
        .route("/staff/items/{id}", post(staff::items::update))
        .route(
            "/staff/items/{id}/sold-out",
            post(staff::items::toggle_sold_out),
        )
        .route(
            "/staff/tables",
            get(staff::tables::list).post(staff::tables::create),
        )
        .route("/staff/tables/{id}/rename", post(staff::tables::rename))
        .route(
            "/staff/tables/{id}/regenerate",
            post(staff::tables::regenerate),
        )
        .route("/staff/tables/{id}/active", post(staff::tables::set_active));
    let staff_router = page_stack(
        staff_routes.layer(axum::middleware::from_fn_with_state(
            pool.clone(),
            crate::csrf::protect,
        )),
        &pool,
        Surface::Staff,
    )
    .layer(staff_session_layer)
    .layer(axum::middleware::from_fn_with_state(
        staff_ip_guard::from_config(),
        staff_ip_guard::require_allowed_ip,
    ));

    Router::new()
        .merge(health)
        .merge(assets)
        .merge(customer)
        .merge(staff_router)
}

/// The page stack shared by the page surfaces: the cache
/// header, the pool state, request logging under the declared
/// surface, and compression around everything (so it encodes
/// the final body, after CSRF has rewritten the forms into
/// it).
fn page_stack(router: Router<PgPool>, pool: &PgPool, surface: Surface) -> Router {
    router
        .layer(axum::middleware::from_fn(default_cache_control))
        .with_state(pool.clone())
        .layer(axum::middleware::from_fn_with_state(
            surface,
            logging::request_log,
        ))
        .layer(CompressionLayer::new())
}

/// Answers the health check: 200 while the database responds.
async fn healthz(State(pool): State<PgPool>) -> StatusCode {
    match sqlx::query("SELECT 1").execute(&pool).await {
        Ok(_) => StatusCode::OK,
        Err(_) => StatusCode::SERVICE_UNAVAILABLE,
    }
}

/// Gives pages a private, no-cache default: signed-in HTML is
/// never stored by shared caches, and a back button after
/// logout re-requests instead of replaying.
async fn default_cache_control(request: Request, next: Next) -> Response {
    let mut response = next.run(request).await;
    if !response.headers().contains_key(header::CACHE_CONTROL) {
        response.headers_mut().insert(
            header::CACHE_CONTROL,
            HeaderValue::from_static("private, no-cache"),
        );
    }
    response
}
