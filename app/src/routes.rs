//! Router assembly for restaurant-order.
//!
//! Each surface is assembled here with its own stack, and the
//! surface a request belongs to is declared by this assembly
//! (never guessed from the path) — the request log routes on
//! it. Inside a page stack the order is: compression
//! (outermost), request logging, the page cache header, CSRF
//! protection (innermost). Each surface's session layer wraps
//! its page stack, and the staff IP guard wraps the staff
//! stack outermost: a refused source never touches a session.
//!
//! The CloudPRNT build adds the printer sibling (no session,
//! no CSRF — it authenticates by HTTP Basic).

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

use crate::controllers::customer::{billing, dine_in, info, takeout};
use crate::controllers::staff;
use crate::logging::{self, Surface};
use crate::staff_ip_guard;

/// Returns the directory holding uploaded images (app review
/// L5): the configured `uploads_dir`, resolved against the
/// workspace root when relative, or the asset tree's
/// `images/uploads` when unset.
pub fn uploads_dir() -> PathBuf {
    match crate::config::CONFIG
        .uploads_dir
        .as_deref()
        .map(str::trim)
        .filter(|dir| !dir.is_empty())
    {
        Some(dir) if std::path::Path::new(dir).is_absolute() => PathBuf::from(dir),
        Some(dir) => PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .unwrap()
            .join(dir),
        None => assets_dir().join("images").join("uploads"),
    }
}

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

/// The router fallback (U12): an unknown address renders
/// a styled error page with a real 404 — never an empty
/// body.
async fn top_not_found(uri: axum::http::Uri) -> axum::response::Response {
    // One fallback for the merged router (axum merges
    // panic when two routers both carry one), branching
    // by surface prefix (U12). Handler-level misses keep
    // their own localized pages; a bare unknown address
    // on the customer side renders in the shop's default
    // language, since the per-surface session layers do
    // not wrap this outermost fallback.
    if uri.path().starts_with("/admin") {
        crate::controllers::staff::not_found()
    } else {
        crate::controllers::customer::error_response(
            crate::messages::CUSTOMER_PAGE_NOT_FOUND_MESSAGE.to_string(),
            false,
            axum::http::StatusCode::NOT_FOUND,
        )
    }
}

/// The staff catch-all: an unknown `/admin` address.
async fn staff_not_found() -> axum::response::Response {
    crate::controllers::staff::not_found()
}

/// Whether a request belongs to the kitchen screen: the
/// kitchen page itself, or an action sent from it (htmx
/// names the page in HX-Current-URL; a plain form post in
/// its Referer).
fn from_kitchen_screen(req: &axum::extract::Request) -> bool {
    let on_kitchen = |url: &str| {
        let path = url
            .split_once("://")
            .map_or(url, |(_, rest)| rest.find('/').map_or("", |at| &rest[at..]));
        path == "/admin/kitchen"
            || path.starts_with("/admin/kitchen?")
            || path.starts_with("/admin/kitchen/")
    };
    on_kitchen(req.uri().path())
        || ["hx-current-url", "referer"].iter().any(|name| {
            req.headers()
                .get(*name)
                .and_then(|value| value.to_str().ok())
                .is_some_and(on_kitchen)
        })
}

/// Puts the staff member's language in scope for the whole
/// request (UX-X1): handler messages and error pages built
/// without the session read it through
/// `staff_text::current()`. The kitchen screen is English
/// for everyone (owner decision 2026-12-12), so its page and
/// the actions sent from it run in English.
async fn staff_locale_scope(
    axum::extract::State(pool): axum::extract::State<sqlx::PgPool>,
    req: axum::extract::Request,
    next: axum::middleware::Next,
) -> axum::response::Response {
    let locale = if from_kitchen_screen(&req) {
        crate::staff_text::Locale::En
    } else {
        match req.extensions().get::<tower_sessions::Session>() {
            Some(session) => crate::session::staff_locale(session).await,
            None => crate::staff_text::Locale::En,
        }
    };
    // The admin shell names the shop (Shop settings), not a
    // fixed brand.
    let branch_id = crate::repositories::branch_repository::default_branch_id(&pool)
        .await
        .unwrap_or(1);
    let shop_name = crate::repositories::cms_repository::display_shop_name(&pool, branch_id).await;
    crate::staff_text::with_request_shop_name(
        shop_name,
        crate::staff_text::with_request_locale(locale, next.run(req)),
    )
    .await
}

/// The error backstop for the human surfaces: a
/// framework-level refusal (an unreadable form or query,
/// a wrong method, an oversized body, a CSRF refusal)
/// arrives as a bare plain-text response — this layer
/// rewrites those into the surface's styled, bilingual
/// error page with the status preserved, so a person
/// never meets raw framework text. Handler-rendered
/// pages (HTML) and the machine surface (the printer
/// protocol — a separate router, never layered with
/// this) pass through untouched.
async fn error_backstop(
    req: axum::extract::Request,
    next: axum::middleware::Next,
) -> axum::response::Response {
    use axum::http::header::CONTENT_TYPE;
    use axum::response::IntoResponse;

    let path = req.uri().path().to_string();
    let session = req.extensions().get::<tower_sessions::Session>().cloned();
    let response = next.run(req).await;
    let status = response.status();
    let content_type = response
        .headers()
        .get(CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .unwrap_or("")
        .to_string();
    let plain = content_type.starts_with("text/plain");
    let untyped = content_type.is_empty();
    let rewrite = match status.as_u16() {
        400 | 405 | 413 | 422 => plain || untyped,
        403 | 500 => plain,
        _ => false,
    };
    if !rewrite {
        return response;
    }
    tracing::warn!("error backstop rewrote a bare {status} response for {path} ({content_type})");
    if path.starts_with("/admin") {
        let (heading, message) = match &session {
            Some(session) => {
                let text = crate::session::staff_text(session).await;
                (
                    text.error_unreadable_heading.to_string(),
                    text.error_unreadable_message.to_string(),
                )
            }
            None => (
                "That request could not be read".to_string(),
                "A field was left empty, or a value arrived in a format this page cannot use. Nothing was saved \u{2014} go back, check the entries, and try again.".to_string(),
            ),
        };
        crate::controllers::staff::request_error(status, &heading, &message)
    } else {
        let en = match &session {
            Some(session) => crate::controllers::customer::is_en(session).await,
            None => false,
        };
        crate::controllers::customer::error_response(
            crate::customer_text::localize_message(
                crate::messages::CUSTOMER_REQUEST_UNREADABLE_MESSAGE,
                en,
            ),
            en,
            status,
        )
        .into_response()
    }
}

/// Builds the full application router around the shared pool
/// and the two session layers.
pub fn create_router(
    pool: PgPool,
    staff_session_layer: SessionManagerLayer<PostgresStore>,
    customer_session_layer: SessionManagerLayer<PostgresStore>,
) -> Router {
    // Warm the asset fingerprint at boot: computed lazily, its
    // tree read would otherwise land on the first page request.
    crate::asset_fingerprint();
    // And the shop's name, for error pages built without a
    // database.
    if let Ok(runtime) = tokio::runtime::Handle::try_current() {
        runtime.spawn(crate::controllers::customer::warm_shop_name(pool.clone()));
    }

    // Uploads have their own directory (L5); the more specific
    // prefix wins over the asset tree's.
    let assets = Router::new()
        .nest_service("/assets/images/uploads", ServeDir::new(uploads_dir()))
        .nest_service("/assets", ServeDir::new(assets_dir()));

    // The health check is a sibling of the whole page stack: it
    // must not create a session, pass CSRF or write a request
    // log line — the monitor polls it constantly.
    // The crawler files sit beside it for the same reason.
    let health = Router::new()
        .route("/healthz", get(healthz))
        .route("/robots.txt", get(crate::seo::robots))
        .route("/sitemap.xml", get(crate::seo::sitemap))
        .with_state(pool.clone());

    // Customer surface: the landing page, the dine-in flow
    // bound by the QR entry (/t/{token}), and takeout
    // (Session 4). Session-backed and CSRF-protected like the
    // staff surface, under its own cookie.
    // Takeout's ordering pages sit behind the branch's takeout
    // switch (first-release scope, RS-02): with it off they answer
    // the not-available page. The branch link and the language
    // post stay open (they only choose a branch or a language).
    let guest_takeout_routes: Router<PgPool> = Router::new()
        .route("/takeout", get(takeout::menu))
        .route("/takeout/item/{id}", get(takeout::item_page))
        .route("/takeout/item/{id}/add", post(takeout::add_to_cart))
        .route("/takeout/cart", get(takeout::cart_page))
        .route("/takeout/cart/line", post(takeout::update_line))
        .route("/takeout/checkout", post(takeout::checkout))
        .route("/takeout/done", get(takeout::done))
        .route(
            "/takeout/status",
            get(takeout::status_page).post(takeout::status_lookup),
        )
        .route("/takeout/reorder/{id}", post(takeout::reorder))
        .route_layer(axum::middleware::from_fn_with_state(
            pool.clone(),
            takeout::switch_gate,
        ));
    let customer_routes: Router<PgPool> = Router::new()
        .route("/", get(crate::controllers::home::home))
        .route("/info/{slug}", get(info::info_page))
        .route("/t/{token}", get(dine_in::entry))
        .route("/visit-ended", get(dine_in::visit_ended))
        .route("/scan-again", get(dine_in::scan_again_page))
        .route("/lang", post(dine_in::set_lang))
        .route("/menu", get(dine_in::menu))
        .route("/item/{id}", get(dine_in::item_page))
        .route("/item/{id}/add", post(dine_in::add_to_cart))
        .route("/cart", get(dine_in::cart_page))
        .route("/cart/summary", get(dine_in::cart_summary))
        .route("/cart/line", post(dine_in::update_line))
        .route("/order", post(dine_in::place_order))
        .route("/orders", get(dine_in::orders_page))
        .route("/orders/{id}/reorder", post(dine_in::reorder))
        .route(
            "/call-staff",
            get(dine_in::call_staff_state).post(dine_in::call_staff),
        )
        .route("/bill", get(billing::bill_page))
        .route("/bill/request", post(billing::request_bill))
        .route("/bill/pay-at-register", post(billing::pay_at_register))
        .route("/takeout/b/{code}", get(takeout::branch_entry))
        .route("/takeout/lang", post(takeout::set_lang))
        .merge(guest_takeout_routes);
    let customer = page_stack(
        customer_routes
            .layer(axum::middleware::from_fn_with_state(
                pool.clone(),
                crate::csrf::protect,
            ))
            .layer(axum::middleware::from_fn(error_backstop))
            .layer(axum::middleware::from_fn(crate::guest_lang::scope)),
        &pool,
        Surface::Customer,
    )
    .layer(customer_session_layer);

    // Staff surface: session-backed, CSRF-protected, IP-guarded.
    // Counter entry sits behind the takeout switch for its takeout
    // mode (RS-04): one layer reads the request's takeout intent, so
    // no handler can be missed.
    let counter_entry_routes: Router<PgPool> = Router::new()
        .route("/admin/counter-entry", get(staff::counter_entry::home))
        .route(
            "/admin/counter-entry/item/{id}",
            get(staff::counter_entry::item_page),
        )
        .route(
            "/admin/counter-entry/item/{id}/add",
            post(staff::counter_entry::add),
        )
        .route(
            "/admin/counter-entry/place",
            post(staff::counter_entry::place),
        )
        .route(
            "/admin/counter-entry/line",
            post(staff::counter_entry::update_line),
        )
        .route(
            "/admin/counter-entry/discard",
            post(staff::counter_entry::discard),
        )
        .route(
            "/admin/counter-entry/drafts",
            get(staff::counter_entry::drafts),
        )
        .route(
            "/admin/counter-entry/drafts/{id}/delete",
            post(staff::counter_entry::delete_draft),
        )
        .route(
            "/admin/counter-entry/hold",
            post(staff::counter_entry::hold),
        )
        .route(
            "/admin/counter-entry/line-discount",
            post(staff::counter_entry::line_discount),
        )
        .route(
            "/admin/counter-entry/line-tax-kind",
            post(staff::counter_entry::line_tax_kind),
        )
        .route(
            "/admin/counter-entry/custom",
            post(staff::counter_entry::custom_item),
        )
        .route(
            "/admin/counter-entry/delete-selected",
            post(staff::counter_entry::delete_selected),
        )
        .route(
            "/admin/counter-entry/undo",
            post(staff::counter_entry::undo),
        )
        .route(
            "/admin/counter-entry/quote",
            get(staff::counter_entry::quote),
        )
        .route_layer(axum::middleware::from_fn_with_state(
            pool.clone(),
            staff::takeout_gate::counter_entry,
        ));
    let staff_routes: Router<PgPool> = Router::new()
        .merge(counter_entry_routes)
        .route("/admin", get(staff::auth::entry).post(staff::auth::login))
        .route("/admin/audit", get(staff::audit::list))
        .route("/admin/audit/export", get(staff::audit::export))
        .route("/admin/logout", post(staff::auth::logout))
        .route("/admin/lang", post(staff::auth::set_lang))
        .route(
            "/admin/categories",
            get(staff::categories::list).post(staff::categories::create),
        )
        .route("/admin/categories/new", get(staff::categories::new_page))
        .route(
            "/admin/categories/bulk-save",
            post(staff::categories::bulk_save),
        )
        .route(
            "/admin/categories/{id}/edit",
            get(staff::categories::edit_page),
        )
        .route("/admin/categories/{id}", post(staff::categories::update))
        .route(
            "/admin/categories/export",
            get(staff::menu_bulk::export_categories),
        )
        .route(
            "/admin/items",
            get(staff::items::list).post(staff::items::create),
        )
        .route("/admin/items/new", get(staff::items::new_page))
        .route(
            "/admin/items/quick-register",
            post(staff::items::quick_register),
        )
        .route("/admin/items/bulk", get(staff::menu_bulk::bulk_page))
        .route(
            "/admin/items/bulk/preview",
            post(staff::menu_bulk::bulk_preview),
        )
        .route(
            "/admin/items/bulk/apply",
            post(staff::menu_bulk::bulk_apply),
        )
        .route("/admin/items/export", get(staff::menu_bulk::export_items))
        .route(
            "/admin/items/import",
            // Read well past the CSV limit, so a file over it
            // gets its message instead of a cut connection.
            get(staff::menu_bulk::import_page)
                .post(staff::menu_bulk::import_upload)
                .layer(axum::extract::DefaultBodyLimit::max(21 * 1024 * 1024)),
        )
        .route(
            "/admin/items/import/{id}",
            get(staff::menu_bulk::import_preview),
        )
        .route(
            "/admin/items/import/{id}/apply",
            post(staff::menu_bulk::import_apply),
        )
        .route("/admin/items/{id}/edit", get(staff::items::edit_page))
        .route("/admin/items/{id}", post(staff::items::update))
        .route(
            "/admin/items/sold-outs",
            get(staff::items::sold_outs_page).post(staff::items::sold_outs_save),
        )
        .route(
            "/admin/items/{id}/sold-out",
            post(staff::items::toggle_sold_out),
        )
        .route("/admin/items/{id}/stock", post(staff::items::adjust_stock))
        .route(
            "/admin/items/{id}/image",
            post(staff::items::upload_image).layer(axum::extract::DefaultBodyLimit::max(
                staff::content::MAP_FORM_MAX_BYTES,
            )),
        )
        .route(
            "/admin/items/{id}/image/remove",
            post(staff::items::remove_image),
        )
        .route("/admin/items/{id}/options", get(staff::options::page))
        .route(
            "/admin/items/{id}/options/attach",
            post(staff::options::attach),
        )
        .route(
            "/admin/items/{id}/options/{gid}/detach",
            post(staff::options::detach),
        )
        .route(
            "/admin/items/{id}/options/{gid}/order",
            post(staff::options::set_order),
        )
        .route(
            "/admin/items/{id}/options/{gid}/required",
            post(staff::options::set_required),
        )
        .route(
            "/admin/options",
            get(staff::options::registry_list).post(staff::options::registry_create),
        )
        .route("/admin/options/new", get(staff::options::registry_new_page))
        .route(
            "/admin/options/{id}/edit",
            get(staff::options::registry_edit_page),
        )
        .route("/admin/options/{id}", post(staff::options::registry_update))
        .route(
            "/admin/options/{id}/delete",
            post(staff::options::registry_delete),
        )
        .route(
            "/admin/options/{id}/values",
            post(staff::options::value_create),
        )
        .route(
            "/admin/options/{id}/values/{vid}",
            post(staff::options::value_update),
        )
        .route(
            "/admin/options/{id}/values/{vid}/delete",
            post(staff::options::value_delete),
        )
        .route(
            "/admin/tables",
            get(staff::tables::list).post(staff::tables::create),
        )
        .route("/admin/tables/qr", get(staff::tables::qr_sheet))
        .route("/admin/tables/print-qr", post(staff::tables::print_qr))
        .route(
            "/admin/tables/regenerate-all",
            post(staff::tables::regenerate_all),
        )
        .route("/admin/tables/{id}/rename", post(staff::tables::rename))
        .route(
            "/admin/tables/{id}/regenerate",
            post(staff::tables::regenerate),
        )
        .route("/admin/tables/{id}/active", post(staff::tables::set_active))
        .route("/admin/tables/{id}/delete", post(staff::tables::delete))
        .route("/admin/orders", get(staff::orders::list))
        .route(
            "/admin/printers",
            get(staff::printers::show).post(staff::printers::save),
        )
        .route("/admin/printers/test", post(staff::printers::test_print))
        .route("/admin/setup", get(staff::setup::page))
        .route("/admin/setup/mark", post(staff::setup::mark))
        .route(
            "/admin/printers/test/{id}",
            get(staff::printers::test_state),
        )
        .route(
            "/admin/calls/{id}/resolve",
            post(staff::orders::resolve_call),
        )
        .route("/admin/kitchen", get(staff::kitchen::board))
        .route("/admin/service", get(staff::service::view))
        .route(
            "/admin/orders/{id}/priority",
            post(staff::orders::set_priority),
        )
        .route("/admin/orders/{id}/advance", post(staff::orders::advance))
        .route("/admin/orders/{id}/cancel", post(staff::orders::cancel))
        .route("/admin/orders/{id}/comp", post(staff::orders::comp))
        .route("/admin/orders/{id}/void", post(staff::orders::void_order))
        .route(
            "/admin/orders/{id}/refund",
            post(staff::orders::refund_order),
        )
        .route(
            "/admin/print-jobs/{id}/reprint",
            post(staff::orders::reprint),
        )
        .route(
            "/admin/print-jobs/reprint-today",
            post(staff::orders::reprint_today),
        )
        .route(
            "/admin/print-jobs/{id}/dismiss",
            post(staff::orders::dismiss_print_job),
        )
        .route("/admin/billing", get(staff::billing::list))
        .route(
            "/admin/billing/tiles/reorder",
            post(staff::billing::reorder_tiles),
        )
        .route("/admin/billing/{id}", get(staff::billing::detail))
        .route("/admin/billing/{id}/receipt", get(staff::billing::receipt))
        .route("/admin/billing/{id}/start", post(staff::billing::start))
        .route(
            "/admin/table-sessions/{id}/phones/{phone_no}/remove",
            post(staff::billing::remove_phone),
        )
        .route(
            "/admin/table-sessions/{id}/phones/reset",
            post(staff::billing::reset_phones),
        )
        .route("/admin/billing/{id}/pay", post(staff::billing::pay))
        .route(
            "/admin/billing/{id}/square",
            post(staff::billing::square_start),
        )
        .route(
            "/admin/billing/{id}/square/status",
            get(staff::billing::square_status),
        )
        .route(
            "/admin/billing/{id}/square/{payment_id}/cancel",
            post(staff::billing::square_cancel),
        )
        .route(
            "/admin/billing/{id}/alerts/{alert_id}/resolve",
            post(staff::billing::alert_resolve),
        )
        .route("/admin/billing/{id}/unlock", post(staff::billing::unlock))
        .route(
            "/admin/billing/{id}/bill-slip",
            post(staff::billing::print_bill_slip),
        )
        .route(
            "/admin/billing/{id}/formal-receipt",
            post(staff::billing::issue_formal_receipt),
        )
        .route(
            "/admin/billing/{id}/reprint-receipt",
            post(staff::billing::reprint_receipt),
        )
        .route(
            "/admin/billing/{id}/discount",
            post(staff::billing::discount),
        )
        .route("/admin/billing/{id}/void", post(staff::billing::void_bill))
        .route("/admin/billing/{id}/comp", post(staff::billing::comp))
        .route("/admin/billing/{id}/refund", post(staff::billing::refund))
        .route("/admin/register/cash", get(staff::register::cash_page))
        .route(
            "/admin/register/cash/float",
            post(staff::register::cash_float),
        )
        .route("/admin/register/cash/in", post(staff::register::cash_in))
        .route("/admin/register/cash/out", post(staff::register::cash_out))
        .route(
            "/admin/register/cash/drawer",
            post(staff::register::cash_drawer),
        )
        .route(
            "/admin/register/closing",
            get(staff::register::closing_page),
        )
        .route(
            "/admin/register/closing/check",
            post(staff::register::closing_check),
        )
        .route(
            "/admin/register/closing/close",
            post(staff::register::closing_close),
        )
        .route(
            "/admin/register/closing/{id}/print",
            post(staff::register::closing_print),
        )
        .route("/admin/reports", get(staff::reports::day))
        .route("/admin/dashboard", get(staff::dashboard::analytics))
        .route("/admin/home/tiles", get(staff::dashboard::home_tiles))
        .route("/admin/reports/items", get(staff::reports::items))
        .route("/admin/reports/categories", get(staff::reports::categories))
        .route("/admin/reports/range", get(staff::reports::range))
        .route(
            "/admin/content/shop",
            get(staff::content::shop_page).post(staff::content::shop_save),
        )
        .route(
            "/admin/content/shop/map",
            post(staff::content::shop_map_save).layer(axum::extract::DefaultBodyLimit::max(
                staff::content::MAP_FORM_MAX_BYTES,
            )),
        )
        .route(
            "/admin/content/shop/map/remove",
            post(staff::content::shop_map_remove),
        )
        .route(
            "/admin/content/homepage",
            get(staff::content::homepage_page).post(staff::content::homepage_save),
        )
        .route(
            "/admin/content/homepage/sections",
            post(staff::content::homepage_section_add),
        )
        .route(
            "/admin/content/homepage/sections/{id}",
            post(staff::content::homepage_section_save),
        )
        .route(
            "/admin/content/homepage/sections/{id}/remove",
            post(staff::content::homepage_section_remove),
        )
        .route(
            "/admin/content/notices",
            get(staff::content::notices_list).post(staff::content::notice_create),
        )
        .route(
            "/admin/content/notices/new",
            get(staff::content::notice_new_page),
        )
        .route(
            "/admin/content/notices/{id}/edit",
            get(staff::content::notice_edit_page),
        )
        .route(
            "/admin/content/notices/{id}",
            post(staff::content::notice_update),
        )
        .route(
            "/admin/content/notices/{id}/delete",
            post(staff::content::notice_delete),
        )
        .route(
            "/admin/content/pages",
            get(staff::content::pages_list).post(staff::content::page_create),
        )
        .route(
            "/admin/content/pages/new",
            get(staff::content::page_new_page),
        )
        .route(
            "/admin/content/pages/{id}/edit",
            get(staff::content::page_edit_page),
        )
        .route(
            "/admin/content/pages/{id}",
            post(staff::content::page_update),
        )
        .route(
            "/admin/content/pages/{id}/delete",
            post(staff::content::page_delete),
        )
        .route(
            "/admin/account/password",
            get(staff::account::password_page).post(staff::account::password_change),
        )
        .route(
            "/admin/staff",
            get(staff::accounts::list).post(staff::accounts::create),
        )
        .route("/admin/staff/sessions", get(staff::accounts::sessions_page))
        .route(
            "/admin/staff/sessions/revoke",
            post(staff::accounts::sessions_revoke),
        )
        .route("/admin/staff/new", get(staff::accounts::new_page))
        .route("/admin/staff/{id}/edit", get(staff::accounts::edit_page))
        .route("/admin/staff/{id}", post(staff::accounts::update))
        .route(
            "/admin/branches",
            get(staff::branches::list_page).post(staff::branches::create_branch),
        )
        .route("/admin/branches/new", get(staff::branches::new_page))
        .route("/admin/branches/{id}/edit", get(staff::branches::edit_page))
        .route("/admin/branches/{id}", post(staff::branches::update_branch))
        .route(
            "/admin/branches/{id}/active",
            post(staff::branches::set_active),
        )
        .route("/admin/branch", post(staff::branches::switch_branch))
        // An unknown staff address answers inside the staff
        // layers, so its 404 page reads in the session's
        // language (the outer fallback sits outside them).
        .route("/admin/{*rest}", axum::routing::any(staff_not_found));
    let staff_router = page_stack(
        staff_routes
            .layer(axum::middleware::from_fn_with_state(
                pool.clone(),
                crate::csrf::protect,
            ))
            .layer(axum::middleware::from_fn(error_backstop))
            .layer(axum::middleware::from_fn_with_state(
                pool.clone(),
                staff_locale_scope,
            )),
        &pool,
        Surface::Staff,
    )
    .layer(staff_session_layer)
    .layer(axum::middleware::from_fn_with_state(
        staff_ip_guard::from_config(),
        staff_ip_guard::require_allowed_ip,
    ));

    // Printer surface: CloudPRNT delivery. No session, no
    // CSRF — the handlers verify HTTP Basic credentials
    // (the protocol's own authentication); request logging
    // under the Printer surface.
    let cloudprnt: Router = Router::new()
        .route(
            "/cloudprnt",
            post(crate::controllers::cloudprnt::poll)
                .get(crate::controllers::cloudprnt::job_fetch)
                .delete(crate::controllers::cloudprnt::job_confirm)
                .layer(axum::extract::DefaultBodyLimit::max(64 * 1024)),
        )
        .with_state(pool.clone())
        .layer(axum::middleware::from_fn_with_state(
            Surface::Printer,
            logging::request_log,
        ));

    // Payment surface: Square webhooks. No session, no
    // CSRF — the handler verifies Square's HMAC signature;
    // request logging under the Printer surface (the other
    // no-session machine surface).
    let square: Router = Router::new()
        .route(
            "/square/webhook",
            post(crate::controllers::square_webhook::webhook)
                .layer(axum::extract::DefaultBodyLimit::max(64 * 1024)),
        )
        .with_state(pool.clone())
        .layer(axum::middleware::from_fn_with_state(
            Surface::Printer,
            logging::request_log,
        ));

    Router::new()
        .merge(health)
        .merge(assets)
        .merge(customer)
        .merge(staff_router)
        .merge(cloudprnt)
        .merge(square)
        .fallback(top_not_found)
}

/// The page stack shared by the page surfaces: the cache
/// header, the pool state, request logging under the declared
/// surface, and compression around everything (so it encodes
/// the final body, after CSRF has rewritten the forms into
/// it). CSRF is layered by the caller, before this stack, so
/// it sits innermost.
fn page_stack(router: Router<PgPool>, pool: &PgPool, surface: Surface) -> Router {
    router
        // App review M11: a handler panic answers the
        // surface's styled 500 page instead of dropping the
        // connection, and no request runs without a bound.
        .layer(tower_http::catch_panic::CatchPanicLayer::custom(
            move |_panic: Box<dyn std::any::Any + Send + 'static>| surface_failure(surface),
        ))
        .layer(axum::middleware::from_fn_with_state(
            surface,
            request_timeout,
        ))
        .layer(axum::middleware::from_fn(security_headers))
        .layer(axum::middleware::from_fn(default_cache_control))
        .with_state(pool.clone())
        .layer(axum::middleware::from_fn_with_state(
            surface,
            logging::request_log,
        ))
        .layer(CompressionLayer::new())
}

/// How long an ordinary page request may run (app review
/// M11).
const REQUEST_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(30);

/// How long an upload (a multipart post: menu import, item
/// and shop images) may run, body transfer included.
const UPLOAD_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(120);

/// Bounds every human-surface request (app review M11): a
/// slow database chain or a slow client no longer holds a
/// connection forever. Past the bound the surface's styled
/// server-error page answers with 503.
async fn request_timeout(
    State(surface): State<Surface>,
    req: axum::extract::Request,
    next: Next,
) -> Response {
    let upload = req
        .headers()
        .get(axum::http::header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .is_some_and(|value| value.starts_with("multipart/form-data"));
    let limit = if upload {
        UPLOAD_TIMEOUT
    } else {
        REQUEST_TIMEOUT
    };
    let path = req.uri().path().to_string();
    match tokio::time::timeout(limit, next.run(req)).await {
        Ok(response) => response,
        Err(_) => {
            tracing::error!("request timed out after {}s: {path}", limit.as_secs());
            let mut response = surface_failure(surface);
            *response.status_mut() = StatusCode::SERVICE_UNAVAILABLE;
            response
        }
    }
}

/// The surface's styled server-error page, for a panic or a
/// timeout: built outside the handler, so it reads no
/// session (staff wording falls back to English).
fn surface_failure(surface: Surface) -> Response {
    tracing::error!("request failed outside its handler ({surface:?})");
    match surface {
        Surface::Staff => {
            let text = crate::staff_text::current();
            crate::controllers::staff::request_error(
                StatusCode::INTERNAL_SERVER_ERROR,
                text.err_server_heading,
                text.err_server_message,
            )
        }
        _ => crate::controllers::customer::error_response(
            crate::messages::CUSTOMER_SERVER_ERROR_MESSAGE.to_string(),
            false,
            StatusCode::INTERNAL_SERVER_ERROR,
        ),
    }
}

/// Answers the health check: 200 while the database responds.
async fn healthz(State(pool): State<PgPool>) -> StatusCode {
    match sqlx::query("SELECT 1").execute(&pool).await {
        Ok(_) => StatusCode::OK,
        Err(_) => StatusCode::SERVICE_UNAVAILABLE,
    }
}

/// Baseline security headers on every page response.
///
/// The CSP keeps content first-party (see
/// `CONTENT_SECURITY_POLICY`). Inline scripts and styles
/// stay allowed because the templates use inline confirm handlers and style
/// attributes - all first-party and Askama-escaped - while
/// `frame-ancestors 'none'` (and the legacy X-Frame-Options)
/// deny framing outright. No HSTS here: TLS is terminated
/// upstream (the dev tunnel; the production reverse proxy
/// at deployment), which is where the header belongs.
async fn security_headers(request: Request, next: Next) -> Response {
    let mut response = next.run(request).await;
    let headers = response.headers_mut();
    headers.insert(
        axum::http::HeaderName::from_static("content-security-policy"),
        HeaderValue::from_static(CONTENT_SECURITY_POLICY),
    );
    headers.insert(
        axum::http::HeaderName::from_static("x-content-type-options"),
        HeaderValue::from_static("nosniff"),
    );
    headers.insert(
        axum::http::HeaderName::from_static("x-frame-options"),
        HeaderValue::from_static("DENY"),
    );
    headers.insert(
        axum::http::HeaderName::from_static("referrer-policy"),
        HeaderValue::from_static("same-origin"),
    );
    response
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

/// The Content-Security-Policy for page responses: every
/// source, including form targets, is our own origin.
const CONTENT_SECURITY_POLICY: &str = "default-src 'self'; script-src 'self' 'unsafe-inline'; \
     style-src 'self' 'unsafe-inline'; img-src 'self' data:; \
     font-src 'self'; connect-src 'self'; object-src 'none'; \
     base-uri 'self'; form-action 'self'; frame-ancestors 'none'";
