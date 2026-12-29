//! The takeout front (Session 4): menu, item, phone-session
//! cart, checkout (name + phone), confirmation with the
//! pickup number, and the status lookup. No table binding —
//! the cart is keyed by the phone session. Bilingual like
//! the dine-in front: Japanese by default, English when the
//! phone session's toggle says so (one session key, shared
//! with dine-in, so a choice on either front covers both).
//!
//! Payment: always at pickup, taken by staff at hand-over
//! (spec M7).

use std::net::SocketAddr;

use axum::Form;
use axum::extract::{ConnectInfo, Path, Query, State};
use axum::http::HeaderMap;
use axum::response::{IntoResponse, Redirect, Response};
use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use tower_sessions::Session;

use super::dine_in::{LangForm, added_message, cart_bar, menu_card, option_group_views};
use super::{
    error_response_chrome, fragment, fragment_response, is_en, is_hx, reorder_lines,
    set_flash_message, take_flash_message, tax_summary_rows, toggle_return,
};
use crate::controllers::render;
use crate::customer_text::{
    display_description, display_name, localize_message, status_label, tax_note, texts,
};
use crate::error::AppError;
use crate::messages::{
    CUSTOMER_ITEM_UNAVAILABLE_MESSAGE, CUSTOMER_NAME_REQUIRED_MESSAGE,
    CUSTOMER_PHONE_INVALID_MESSAGE, CUSTOMER_STATUS_NOT_FOUND_MESSAGE,
    CUSTOMER_STATUS_THROTTLED_MESSAGE, CUSTOMER_TAKEOUT_RATE_LIMITED_MESSAGE,
};
use crate::pricing::display_price;
use crate::repositories::cart_repository::{self, CartOwner};
use crate::repositories::{
    menu_repository, options_repository, order_repository, payment_repository,
};
use crate::services::ordering_service;
use crate::session::{SESSION_CART_KEY, SESSION_LANG, SESSION_TAKEOUT_BRANCH_ID};
use crate::views::customer::dinein::{
    CartBadgeTemplate, CartBarTemplate, CartLineView, CartToastTemplate, MenuGroup,
};
use crate::views::customer::takeout::{
    LastOrderView, PhoneOrderView, StatusResultTemplate, TakeoutCartLinesTemplate,
    TakeoutCartTemplate, TakeoutDoneTemplate, TakeoutItemTemplate, TakeoutMenuTemplate,
    TakeoutStatusTemplate,
};

/// A generic 500 page (customer-facing, session language).
fn server_error(context: &str, error: &AppError, en: bool) -> Response {
    tracing::error!("{context}: {error}");
    super::error_response(
        crate::messages::CUSTOMER_SERVER_ERROR_MESSAGE.to_string(),
        en,
        axum::http::StatusCode::INTERNAL_SERVER_ERROR,
    )
}

/// The phone session's takeout branch (DV-5): the branch a
/// takeout code chose while it stays active, else the
/// default branch. A stored branch that has since been
/// deactivated is cleared. Returns the branch and whether a
/// code chose it.
async fn takeout_branch(pool: &PgPool, session: &Session) -> Result<(i64, bool), AppError> {
    if let Ok(Some(id)) = session.get::<i64>(SESSION_TAKEOUT_BRANCH_ID).await {
        if crate::repositories::branch_repository::is_active(pool, id).await? {
            return Ok((id, true));
        }
        let _ = session.remove::<i64>(SESSION_TAKEOUT_BRANCH_ID).await;
    }
    Ok((
        crate::repositories::branch_repository::default_branch_id(pool).await?,
        false,
    ))
}

/// Middleware on takeout's ordering routes (first-release
/// scope, RS-02): while the phone's takeout branch (the same
/// rule the menu uses) has takeout switched off, every one of
/// them answers the not-available page (a GET) or sends the
/// phone to it (a post; htmx posts through HX-Redirect). The
/// handler never runs, so nothing is created.
pub async fn switch_gate(
    State(pool): State<PgPool>,
    req: axum::extract::Request,
    next: axum::middleware::Next,
) -> Response {
    let Some(session) = req.extensions().get::<Session>().cloned() else {
        return next.run(req).await;
    };
    let branch = match takeout_branch(&pool, &session).await {
        Ok((branch, _)) => branch,
        Err(e) => {
            return server_error(
                "takeout branch resolution failed",
                &e,
                is_en(&session).await,
            );
        }
    };
    if crate::repositories::cms_repository::takeout_enabled(&pool, branch).await {
        return next.run(req).await;
    }
    if req.method() != axum::http::Method::GET {
        let mut response = Redirect::to("/takeout").into_response();
        if is_hx(req.headers()) {
            response = Response::new(axum::body::Body::empty());
            response.headers_mut().insert(
                "hx-redirect",
                axum::http::HeaderValue::from_static("/takeout"),
            );
        }
        return response;
    }
    let en = is_en(&session).await;
    let shop_name = crate::repositories::cms_repository::display_shop_name(&pool, branch).await;
    render(crate::views::customer::takeout::TakeoutOffTemplate {
        asset_version: crate::asset_fingerprint().to_string(),
        en,
        t: crate::customer_text::texts(en),
        shop_name,
    })
}

/// Returns the phone-session cart key, minting and storing
/// one on first use. DV-5: a cart belongs to one branch.
/// When the session's takeout branch is not the cart's
/// branch, the old cart's lines are deleted (another
/// branch's items cannot be ordered here) and a new key is
/// minted for the current branch.
async fn cart_key(pool: &PgPool, session: &Session) -> String {
    let branch = match takeout_branch(pool, session).await {
        Ok((branch, _)) => Some(branch),
        Err(e) => {
            tracing::error!("takeout branch resolution failed: {e}");
            None
        }
    };
    if let Ok(Some(key)) = session.get::<String>(SESSION_CART_KEY).await
        && !key.is_empty()
    {
        let Some(branch) = branch else {
            return key;
        };
        let cart_branch = match cart_repository::takeout_cart_branch(pool, &key).await {
            Ok(Some(id)) => Some(id),
            Ok(None) => crate::repositories::branch_repository::default_branch_id(pool)
                .await
                .ok(),
            Err(e) => {
                tracing::error!("takeout cart branch read failed: {e}");
                return key;
            }
        };
        if cart_branch == Some(branch) {
            if let Err(e) = cart_repository::record_takeout_cart(pool, &key, branch).await {
                tracing::error!("takeout cart branch record failed: {e}");
            }
            return key;
        }
        if let Err(e) = cart_repository::clear(pool, &CartOwner::Key(key)).await {
            tracing::error!("old takeout cart clear failed: {e}");
        }
    }
    let key = uuid::Uuid::new_v4().to_string();
    if let Some(branch) = branch
        && let Err(e) = cart_repository::record_takeout_cart(pool, &key, branch).await
    {
        tracing::error!("takeout cart branch record failed: {e}");
    }
    let _ = session.insert(SESSION_CART_KEY, key.clone()).await;
    key
}

/// GET /takeout/b/{code} — a branch's takeout link (DV-5):
/// an active branch's code makes it this phone's takeout
/// branch and opens the menu; an unknown or inactive code
/// gets a not-available page and changes nothing.
pub async fn branch_entry(
    State(pool): State<PgPool>,
    session: Session,
    Path(code): Path<String>,
) -> Response {
    let en = is_en(&session).await;
    let code = code.trim().to_lowercase();
    match crate::repositories::branch_repository::find_by_public_code(&pool, &code).await {
        Ok(Some(branch)) if branch.is_active => {
            let _ = session.insert(SESSION_TAKEOUT_BRANCH_ID, branch.id).await;
            Redirect::to("/takeout").into_response()
        }
        Ok(_) => {
            error_response_chrome(
                &pool,
                crate::messages::CUSTOMER_BRANCH_UNAVAILABLE_MESSAGE.to_string(),
                en,
                axum::http::StatusCode::NOT_FOUND,
            )
            .await
        }
        Err(e) => server_error("takeout branch lookup failed", &e, en),
    }
}

/// The cart's line count for the header badge.
async fn cart_count(pool: &PgPool, key: &str) -> i32 {
    cart_repository::list_lines(pool, &CartOwner::Key(key.to_string()))
        .await
        .map(|lines| ordering_service::cart_totals(&lines).0)
        .unwrap_or(0)
}

/// Builds the grouped menu (names resolved in the session
/// language, English where registered).
async fn menu_groups(
    pool: &PgPool,
    session: &Session,
) -> Result<
    (
        Vec<MenuGroup>,
        crate::views::customer::dinein::MenuFiltersView,
    ),
    AppError,
> {
    let en = is_en(session).await;
    // The takeout menu is the phone's takeout branch's
    // (DV-5; the default branch unless a code chose one).
    let (branch_id, _) = takeout_branch(pool, session).await?;
    let categories = menu_repository::list_categories(pool, branch_id).await?;
    let items = menu_repository::list_active_items(pool, branch_id).await?;
    let option_item_ids = options_repository::item_ids_with_options(pool).await?;
    let t = texts(en);
    // Hierarchy + availability (W5), the dine-in menu's
    // own construction: parent sections, then one
    // subsection per subcategory.
    let now = crate::models::jst::jst_now();
    let mut groups: Vec<MenuGroup> = Vec::new();
    for category in categories
        .iter()
        .filter(|c| c.is_active && c.parent_id.is_none())
    {
        let own: Vec<_> = items
            .iter()
            .filter(|item| item.category_id == category.id)
            .map(|item| {
                menu_card(
                    item,
                    en,
                    &t,
                    crate::models::tax::MODE_TAKEOUT,
                    &option_item_ids,
                    super::dine_in::item_unavailable(item, &categories, now),
                )
            })
            .collect();
        let mut subgroups: Vec<MenuGroup> = Vec::new();
        for child in categories
            .iter()
            .filter(|c| c.is_active && c.parent_id == Some(category.id))
        {
            let child_items: Vec<_> = items
                .iter()
                .filter(|item| item.category_id == child.id)
                .map(|item| {
                    menu_card(
                        item,
                        en,
                        &t,
                        crate::models::tax::MODE_TAKEOUT,
                        &option_item_ids,
                        super::dine_in::item_unavailable(item, &categories, now),
                    )
                })
                .collect();
            if !child_items.is_empty() {
                subgroups.push(MenuGroup {
                    id: child.id,
                    name: display_name(&child.name, &child.name_en, en).to_string(),
                    items: child_items,
                    subgroups: Vec::new(),
                });
            }
        }
        if !own.is_empty() || !subgroups.is_empty() {
            groups.push(MenuGroup {
                id: category.id,
                name: display_name(&category.name, &category.name_en, en).to_string(),
                items: own,
                subgroups,
            });
        }
    }
    Ok((groups, super::dine_in::menu_filters(&items, &t)))
}

/// This phone's previous order (the menu's order-again
/// rail): the order the checkout remembered in the phone
/// session, whichever way it was paid.
async fn last_order_view(pool: &PgPool, session: &Session) -> Option<LastOrderView> {
    let order_id = session
        .get::<i64>(crate::session::SESSION_TAKEOUT_ORDER_ID)
        .await
        .ok()
        .flatten()?;
    let order = order_repository::find(pool, order_id)
        .await
        .ok()
        .flatten()?;
    if order.kind != "takeout" {
        return None;
    }
    let en = is_en(session).await;
    let items = order_repository::list_items(pool, order.id).await.ok()?;
    Some(LastOrderView {
        order_id: order.id,
        pickup_number: order.pickup_number.clone().unwrap_or_default(),
        item_names: items
            .iter()
            .map(|line| display_name(&line.item.name, &line.item.name_en, en).to_string())
            .collect(),
        total_text: display_price(order.total_yen),
    })
}

/// GET /takeout — the menu.
pub async fn menu(State(pool): State<PgPool>, session: Session) -> Response {
    let en = is_en(&session).await;
    let key = cart_key(&pool, &session).await;
    let lines = cart_repository::list_lines(&pool, &CartOwner::Key(key))
        .await
        .unwrap_or_default();
    let (count, total) = ordering_service::cart_totals(&lines);
    let last_order = last_order_view(&pool, &session).await;
    // DV-5: a branch chosen by code is named on the menu.
    let branch_name = match takeout_branch(&pool, &session).await {
        Ok((branch_id, true)) => {
            crate::repositories::branch_repository::find_branch(&pool, branch_id)
                .await
                .ok()
                .flatten()
                .map(|branch| {
                    if en && !branch.name_en.is_empty() {
                        branch.name_en
                    } else {
                        branch.name
                    }
                })
        }
        _ => None,
    };
    match menu_groups(&pool, &session).await {
        Ok((groups, filters)) => render(TakeoutMenuTemplate {
            filters,
            branch_name,
            asset_version: crate::asset_fingerprint().to_string(),
            en,
            t: texts(en),
            cart_count: i64::from(count),
            groups,
            notices: super::menu_notices(&pool, en).await,
            chrome: super::customer_chrome(&pool, en).await,
            last_order,
            bar: cart_bar(count, total, "/takeout/cart", &texts(en)),
            flash: take_flash_message(&session).await,
        }),
        Err(e) => server_error("takeout menu load failed", &e, en),
    }
}

/// POST /takeout/lang — the takeout front's language toggle:
/// the same session key the dine-in toggle writes, so one
/// choice covers both fronts on this phone; the return
/// target is the takeout page the guest was on (C-05;
/// the takeout menu when the return path is missing or
/// not one of this front's pages - see toggle_return),
/// never the dine-in one.
pub async fn set_lang(session: Session, Form(form): Form<LangForm>) -> Response {
    let lang = if form.lang == "en" { "en" } else { "ja" };
    let _ = session.insert(SESSION_LANG, lang).await;
    let next = toggle_return(form.next.as_deref(), true);
    if next.starts_with(STATUS_PATH) {
        keep_status(&session).await;
    }
    let mut response = Redirect::to(&next).into_response();
    crate::guest_lang::remember(&mut response, lang == "en");
    response
}

/// GET /takeout/item/{id} — the item page. A notice
/// left by a redirect renders from the one-shot session
/// flash (C-14) - never from a ?error= query string,
/// which anyone could fill with arbitrary text on the
/// shop's own page.
pub async fn item_page(
    State(pool): State<PgPool>,
    session: Session,
    Path(id): Path<i64>,
) -> Response {
    let flash = take_flash_message(&session).await;
    render_item(&pool, &session, id, flash, None).await
}

/// Renders the item page (shared by the page and add errors).
async fn render_item(
    pool: &PgPool,
    session: &Session,
    id: i64,
    error: Option<String>,
    echo: Option<super::ItemEcho>,
) -> Response {
    let en = is_en(session).await;
    let t = texts(en);
    let error = error.map(|message| localize_message(&message, en));
    // The takeout item page serves the takeout branch's
    // menu only (W1, DV-5).
    let takeout_branch_id = match takeout_branch(pool, session).await {
        Ok((branch, _)) => branch,
        Err(e) => return server_error("takeout branch resolution failed", &e, en),
    };
    let item = match menu_repository::find_item(pool, id).await {
        Ok(Some(item)) if item.is_active && item.branch_id == takeout_branch_id => item,
        Ok(_) => {
            return error_response_chrome(
                pool,
                CUSTOMER_ITEM_UNAVAILABLE_MESSAGE.to_string(),
                en,
                axum::http::StatusCode::NOT_FOUND,
            )
            .await;
        }
        Err(e) => return server_error("takeout item load failed", &e, en),
    };
    let groups = match options_repository::list_for_item(pool, id, true).await {
        Ok(groups) => option_group_views(groups, en, echo.as_ref()),
        Err(e) => return server_error("takeout options load failed", &e, en),
    };
    let key = cart_key(pool, session).await;
    let lines = cart_repository::list_lines(pool, &CartOwner::Key(key))
        .await
        .unwrap_or_default();
    let (count, total) = ordering_service::cart_totals(&lines);
    let category = menu_repository::find_category(pool, item.category_id)
        .await
        .ok()
        .flatten();
    let category_name = match &category {
        Some(category) => display_name(&category.name, &category.name_en, en).to_string(),
        None => String::new(),
    };
    // W5: out-of-window items show the badge, no form.
    let unavailable = match &category {
        Some(category) => {
            let parent = match category.parent_id {
                Some(parent_id) => menu_repository::find_category(pool, parent_id)
                    .await
                    .ok()
                    .flatten(),
                None => None,
            };
            menu_repository::availability_at(
                &item,
                category,
                parent.as_ref(),
                crate::models::jst::jst_now(),
            ) == menu_repository::Availability::OutOfWindow
        }
        None => false,
    };
    let rate = item.effective_rate(crate::models::tax::MODE_TAKEOUT);
    let tax_amount = crate::models::tax::tax_from_inclusive(
        item.price_yen,
        rate,
        crate::models::tax::TaxRounding::configured(),
    );
    let image_src = match &item.image_path {
        Some(path) => crate::image_paths::medium_path(path),
        None => "/assets/images/no-image.svg".to_string(),
    };
    let category_id = item.category_id;
    let highlight_label = match item.highlight.as_str() {
        "popular" => t.popular.to_string(),
        "recommended" => t.recommended.to_string(),
        _ => String::new(),
    };
    let tax_note = tax_note(rate, &t);
    let bar = cart_bar(count, total, "/takeout/cart", &t);
    let tags = super::dine_in::item_tags(&item, &t);
    render(TakeoutItemTemplate {
        tags,
        asset_version: crate::asset_fingerprint().to_string(),
        en,
        t,
        cart_count: i64::from(count),
        chrome: super::customer_chrome(pool, en).await,
        item_id: item.id,
        name: display_name(&item.name, &item.name_en, en).to_string(),
        description: display_description(&item.description, &item.description_en, en).to_string(),
        price_text: display_price(item.price_yen),
        price_yen: item.price_yen,
        sold_out: item.effectively_sold_out(),
        unavailable,
        groups,
        error,
        quantity_value: echo.as_ref().map(|e| e.quantity).unwrap_or(1),
        note_value: echo.as_ref().map(|e| e.note.clone()).unwrap_or_default(),
        image_src,
        highlight_label,
        tax_note,
        tax_amount_text: display_price(tax_amount),
        category_id,
        category_name,
        bar,
    })
}

/// The quick-add answer for htmx submits (shared shape with
/// dine-in): the toast that says what went in, or why nothing
/// did, and the badge and bottom-bar swaps. A refused add
/// (GBUG-4), or one the quantity limit left at nothing, tells the
/// page script to keep the modal open.
async fn add_answer(
    pool: &PgPool,
    key: &str,
    item_id: i64,
    outcome: Result<ordering_service::Added, &str>,
    en: bool,
) -> Response {
    let lines = match cart_repository::list_lines(pool, &CartOwner::Key(key.to_string())).await {
        Ok(lines) => lines,
        Err(e) => return server_error("takeout cart load failed", &e, en),
    };
    let (count, total) = ordering_service::cart_totals(&lines);
    let t = texts(en);
    let (message, refused) = match outcome {
        Ok(added) => added_message(added, &item_name(pool, item_id, en).await, &t),
        Err(message) => (localize_message(message, en), true),
    };
    let mut body = fragment(CartToastTemplate {
        close_label: t.close_label.to_string(),
        message,
        refused,
    });
    body.push_str(&fragment(CartBadgeTemplate { count, oob: true }));
    body.push_str(&fragment(CartBarTemplate {
        bar: cart_bar(count, total, "/takeout/cart", &t),
        oob: true,
    }));
    super::refused_add_header(fragment_response(body), refused)
}

/// A dish's name in the guest's language; empty when it is gone.
async fn item_name(pool: &PgPool, item_id: i64, en: bool) -> String {
    match menu_repository::find_item(pool, item_id).await {
        Ok(Some(item)) => display_name(&item.name, &item.name_en, en).to_string(),
        _ => String::new(),
    }
}

/// POST /takeout/item/{id}/add (form fields: quantity, note,
/// opt_<group_id> radios).
pub async fn add_to_cart(
    State(pool): State<PgPool>,
    session: Session,
    headers: HeaderMap,
    Path(id): Path<i64>,
    body: axum::body::Bytes,
) -> Response {
    // Pair-preserving parse (W5), as on the dine-in add.
    let form = crate::form_pairs::FormPairs::parse(&body);
    let en = is_en(&session).await;
    let key = cart_key(&pool, &session).await;
    // A non-numeric quantity is a validation error, never a
    // silent 1: parsing to 0 drops into the service's range
    // check, which answers with the standard quantity
    // message. A missing field defaults to 1.
    let quantity: i32 = match form.get("quantity") {
        None => 1,
        Some(v) => crate::validation::whole_number(v)
            .and_then(|value| i32::try_from(value).ok())
            .unwrap_or(0),
    };
    let note = form.get("note");
    let choices: Vec<i64> = form.option_value_ids();
    // The echo a refused add hands back to the page (U8).
    let echo = super::ItemEcho {
        quantity,
        note: note.unwrap_or_default().to_string(),
        chosen: choices.clone(),
    };
    match ordering_service::add_to_cart(
        &pool,
        &CartOwner::Key(key.clone()),
        id,
        quantity,
        note,
        &choices,
    )
    .await
    {
        Ok(added) => {
            if is_hx(&headers) {
                return add_answer(&pool, &key, id, Ok(added), en).await;
            }
            let (message, refused) =
                added_message(added, &item_name(&pool, id, en).await, &texts(en));
            if refused {
                return render_item(&pool, &session, id, Some(message), Some(echo)).await;
            }
            // Basnet's call, same as dine-in: the detail-page
            // add returns to the item cards, not the cart;
            // the confirmation rides the flash slot.
            set_flash_message(&session, message).await;
            Redirect::to("/takeout").into_response()
        }
        Err(AppError::Conflict(message)) => {
            if is_hx(&headers) {
                add_answer(&pool, &key, id, Err(&message), en).await
            } else {
                render_item(&pool, &session, id, Some(message), Some(echo)).await
            }
        }
        Err(e) => server_error("takeout add failed", &e, en),
    }
}

/// GET /takeout/cart — the cart + checkout form.
pub async fn cart_page(State(pool): State<PgPool>, session: Session) -> Response {
    let en = is_en(&session).await;
    let key = cart_key(&pool, &session).await;
    match build_cart(&pool, &key, String::new(), String::new(), None, en).await {
        Ok(mut template) => {
            template.notice = take_flash_message(&session).await;
            render(template)
        }
        Err(response) => response,
    }
}

/// Builds the cart page (shared by the page and checkout
/// errors).
#[allow(clippy::result_large_err)]
async fn build_cart(
    pool: &PgPool,
    key: &str,
    name_value: String,
    phone_value: String,
    error: Option<String>,
    en: bool,
) -> Result<TakeoutCartTemplate, Response> {
    let error = error.map(|message| localize_message(&message, en));
    let lines = match cart_repository::list_lines(pool, &CartOwner::Key(key.to_string())).await {
        Ok(lines) => lines,
        Err(e) => return Err(server_error("takeout cart load failed", &e, en)),
    };
    let (count, total) = ordering_service::cart_totals(&lines);
    // Lines that cannot be ordered right now are marked, as on the
    // dine-in cart.
    let unavailable = async {
        let branch_id = ordering_service::takeout_cart_branch(pool, key).await?;
        ordering_service::unavailable_lines(pool, branch_id, &lines).await
    };
    let unavailable = match unavailable.await {
        Ok(unavailable) => unavailable,
        Err(e) => {
            return Err(server_error(
                "takeout cart availability load failed",
                &e,
                en,
            ));
        }
    };
    let views: Vec<CartLineView> = lines
        .iter()
        .map(|line| CartLineView {
            line_id: line.line.id,
            name: display_name(&line.line.item_name, &line.line.item_name_en, en).to_string(),
            options_text: line
                .options
                .iter()
                .map(|o| {
                    format!(
                        "{}: {}",
                        display_name(&o.option_name, &o.option_name_en, en),
                        display_name(&o.value_name, &o.value_name_en, en)
                    )
                })
                .collect::<Vec<_>>()
                .join(" / "),
            unit_price_text: display_price(line.unit_price_yen()),
            quantity: line.line.quantity,
            line_total_text: display_price(line.line_total_yen()),
            note: line.line.note.clone().unwrap_or_default(),
            unavailable: unavailable.contains(&line.line.id),
        })
        .collect();
    Ok(TakeoutCartTemplate {
        asset_version: crate::asset_fingerprint().to_string(),
        en,
        t: texts(en),
        cart_count: i64::from(count),
        chrome: super::customer_chrome(pool, en).await,
        has_lines: !views.is_empty(),
        lines: views,
        total_text: display_price(total),
        total_yen: total,
        tax_rows: tax_summary_rows(&lines),
        name_value,
        phone_value,
        error,
        notice: None,
    })
}

/// Renders the cart page.
async fn render_cart(
    pool: &PgPool,
    key: &str,
    name_value: String,
    phone_value: String,
    error: Option<String>,
    en: bool,
) -> Response {
    match build_cart(pool, key, name_value, phone_value, error, en).await {
        Ok(template) => render(template),
        Err(response) => response,
    }
}

/// The HX answer for a takeout cart line update (the
/// postback build): the rebuilt lines region plus the
/// header badge out of band (this page has no cart bar). The checkout
/// form is NOT part of the swap (its typed name/phone
/// survive); when the update empties the cart, the
/// checkout block is cleared out of band instead.
async fn takeout_lines_answer(pool: &PgPool, key: &str, en: bool) -> Response {
    match build_cart(pool, key, String::new(), String::new(), None, en).await {
        Ok(template) => {
            let count = i32::try_from(template.cart_count).unwrap_or(i32::MAX);
            let mut body = fragment(TakeoutCartLinesTemplate::from_page(&template));
            body.push_str(&fragment(CartBadgeTemplate { count, oob: true }));
            if !template.has_lines {
                body.push_str("<div id=\"takeout-checkout\" hx-swap-oob=\"innerHTML\"></div>");
            }
            fragment_response(body)
        }
        Err(response) => response,
    }
}

/// The quantity-update form.
#[derive(Deserialize)]
pub struct LineForm {
    /// Cart line ID.
    pub line_id: i64,
    /// New quantity; 0 removes the line.
    #[serde(default)]
    pub quantity: Option<String>,
}

/// POST /takeout/cart/line. An empty or unreadable quantity changes
/// nothing: the lines come back as they are.
pub async fn update_line(
    State(pool): State<PgPool>,
    session: Session,
    headers: HeaderMap,
    Form(form): Form<LineForm>,
) -> Response {
    let hx = is_hx(&headers);
    let en = is_en(&session).await;
    let key = cart_key(&pool, &session).await;
    let quantity = form
        .quantity
        .as_deref()
        .and_then(crate::validation::whole_number)
        .and_then(|value| i32::try_from(value).ok())
        .filter(|value| *value >= 0);
    if let Some(quantity) = quantity
        && let Err(e) = cart_repository::set_quantity(
            &pool,
            &CartOwner::Key(key.clone()),
            form.line_id,
            quantity,
        )
        .await
    {
        return server_error("takeout cart update failed", &e, en);
    }
    if hx {
        takeout_lines_answer(&pool, &key, en).await
    } else {
        Redirect::to("/takeout/cart").into_response()
    }
}

/// The checkout form.
#[derive(Deserialize)]
pub struct CheckoutForm {
    /// Customer name.
    pub name: String,
    /// The total the page showed (rule CF-D3): the order is
    /// placed at exactly this total or not at all.
    pub confirmed_total: Option<String>,
    /// Customer phone (hyphens allowed; stored as digits).
    /// Any other posted field (an old page's payment choice
    /// included) is ignored: takeout is always paid at
    /// pickup.
    pub phone: String,
}

/// Normalises a typed phone number to digits: full-width digits
/// and the usual separators (hyphens of any kind, spaces, dots,
/// brackets) are accepted. None when anything else stands in it or
/// when the shape is not a plausible Japanese number (0…, 10–11
/// digits).
pub fn normalise_phone(raw: &str) -> Option<String> {
    let mut digits = String::new();
    for c in crate::validation::half_width(raw).chars() {
        match c {
            '0'..='9' => digits.push(c),
            '-' | ' ' | '.' | '(' | ')' | '\u{2010}'..='\u{2015}' | '\u{30FC}' | '\u{FF70}' => {}
            _ => return None,
        }
    }
    if (10..=11).contains(&digits.len()) && digits.starts_with('0') {
        Some(digits)
    } else {
        None
    }
}

/// POST /takeout/checkout: validates and places the order.
pub async fn checkout(
    State(pool): State<PgPool>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    session: Session,
    Form(form): Form<CheckoutForm>,
) -> Response {
    let en = is_en(&session).await;
    let key = cart_key(&pool, &session).await;
    let name = form.name.trim().to_string();
    if name.is_empty() || name.chars().count() > 50 {
        return render_cart(
            &pool,
            &key,
            name,
            form.phone.clone(),
            Some(CUSTOMER_NAME_REQUIRED_MESSAGE.to_string()),
            en,
        )
        .await;
    }
    let Some(phone) = normalise_phone(&form.phone) else {
        return render_cart(
            &pool,
            &key,
            name,
            form.phone.clone(),
            Some(CUSTOMER_PHONE_INVALID_MESSAGE.to_string()),
            en,
        )
        .await;
    };
    // Phase 6 (SEC-7): placement limits per phone and per
    // client IP, checked before the order transaction.
    let ip = crate::staff_ip_guard::throttle_source(&addr, &headers);
    if !crate::auth_throttle::takeout_placement_allowed(&phone, &ip) {
        return render_cart(
            &pool,
            &key,
            name,
            form.phone.clone(),
            Some(CUSTOMER_TAKEOUT_RATE_LIMITED_MESSAGE.to_string()),
            en,
        )
        .await;
    }
    let confirmed = ordering_service::Confirmed::Guest {
        signature: None,
        total_yen: form
            .confirmed_total
            .as_deref()
            .and_then(crate::validation::whole_number),
    };
    match ordering_service::place_takeout_order(&pool, &key, &name, &phone, None, &confirmed).await
    {
        Ok((order_id, pickup_number)) => {
            crate::auth_throttle::takeout_record_placement(&phone, &ip);
            // Remember the order as this phone's own: the
            // confirmation and the reorder check ownership by
            // it, and the menu shows it as the previous-order
            // rail.
            let _ = session
                .insert(crate::session::SESSION_TAKEOUT_ORDER_ID, order_id)
                .await;
            Redirect::to(&format!("/takeout/done?pickup={pickup_number}")).into_response()
        }
        Err(AppError::Conflict(message)) => {
            render_cart(&pool, &key, name, form.phone.clone(), Some(message), en).await
        }
        Err(e) => server_error("takeout placement failed", &e, en),
    }
}

/// The confirmation query, and the status page's: the link there
/// carries the number, to fill the form in.
#[derive(Deserialize)]
pub struct DoneQuery {
    /// The pickup number.
    pub pickup: Option<String>,
}

/// GET /takeout/done — the confirmation. The page is
/// earned, not addressable (RP-04): it renders only for
/// the order THIS phone just placed — the order ID the
/// checkout stored in the phone session — and only when the
/// pickup number in the query is that order's own.
/// Anything else (an invented number, another phone's
/// number, a stale bookmark) redirects to the takeout
/// menu with a generic message and discloses nothing.
pub async fn done(
    State(pool): State<PgPool>,
    session: Session,
    Query(query): Query<DoneQuery>,
) -> Response {
    let en = is_en(&session).await;
    let stored = session
        .get::<i64>(crate::session::SESSION_TAKEOUT_ORDER_ID)
        .await
        .ok()
        .flatten();
    let order = match stored {
        Some(order_id) => match order_repository::find(&pool, order_id).await {
            Ok(order) => order.filter(|order| order.kind == "takeout"),
            Err(e) => return server_error("takeout confirmation load failed", &e, en),
        },
        None => None,
    };
    let asked = query
        .pickup
        .as_deref()
        .map(|pickup| pickup.trim().to_uppercase());
    let order =
        order.filter(|order| asked.is_some() && order.pickup_number.as_deref() == asked.as_deref());
    let Some(order) = order else {
        set_flash_message(
            &session,
            localize_message(CUSTOMER_STATUS_NOT_FOUND_MESSAGE, en),
        )
        .await;
        return Redirect::to("/takeout").into_response();
    };
    let items = match order_repository::list_items(&pool, order.id).await {
        Ok(items) => items,
        Err(e) => return server_error("takeout confirmation items failed", &e, en),
    };
    let paid = match payment_repository::paid_order_ids(&pool, &[order.id]).await {
        Ok(paid) => paid.contains(&order.id),
        Err(e) => return server_error("takeout confirmation payment check failed", &e, en),
    };
    let lines = items
        .iter()
        .map(|line| {
            format!(
                "{} \u{d7}{} \u{2014} {}",
                display_name(&line.item.name, &line.item.name_en, en),
                line.item.quantity,
                display_price(line.item.line_total_yen)
            )
        })
        .collect();
    render(TakeoutDoneTemplate {
        asset_version: crate::asset_fingerprint().to_string(),
        en,
        t: texts(en),
        cart_count: 0,
        chrome: super::customer_chrome(&pool, en).await,
        pickup_number: order.pickup_number.clone().unwrap_or_default(),
        lines,
        total_text: display_price(order.total_yen),
        pay_at_pickup: order.total_yen > 0 && order.status != "cancelled" && !paid,
        wait_line: crate::services::takeout_wait::wait_line(
            &pool,
            order.branch_id,
            &order.status,
            &texts(en),
        )
        .await,
    })
}

/// The status page's address.
const STATUS_PATH: &str = "/takeout/status";
/// The phone-session key of the last lookup's outcome.
const STATUS_VIEW_KEY: &str = "takeout_status_view";
/// Set for the one visit that may show that outcome again.
const STATUS_KEEP_KEY: &str = "takeout_status_keep";

/// A lookup's outcome, kept in the phone's own session so the
/// language toggle can show it again: the pair was proven (or
/// refused) in this session already, so nothing is looked up or
/// counted a second time.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct StatusView {
    /// The order the pair matched.
    order_id: Option<i64>,
    /// The refusal, as its messages.rs constant.
    error: Option<String>,
    /// The pickup number as typed.
    pickup: String,
    /// The phone: normalised, or as typed when it is no number.
    phone: String,
}

/// Lets the next visit to the status page show the last outcome.
async fn keep_status(session: &Session) {
    let _ = session.insert(STATUS_KEEP_KEY, true).await;
}

/// Sends the phone to the status page with a refusal on it, the
/// typed pair kept.
async fn status_refusal(session: &Session, error: &str, pickup: String, phone: String) -> Response {
    let view = StatusView {
        order_id: None,
        error: Some(error.to_string()),
        pickup,
        phone,
    };
    let _ = session.insert(STATUS_VIEW_KEY, view).await;
    keep_status(session).await;
    Redirect::to(STATUS_PATH).into_response()
}

/// A pickup number as typed or linked, in the shape it is issued.
fn typed_pickup(raw: &str) -> String {
    crate::validation::half_width(raw)
        .to_uppercase()
        .chars()
        .take(20)
        .collect()
}

/// Builds the status page for an outcome: the order as it is now,
/// in the phone's language.
#[allow(clippy::result_large_err)]
async fn status_template(
    pool: &PgPool,
    session: &Session,
    en: bool,
    view: &StatusView,
) -> Result<TakeoutStatusTemplate, Response> {
    let key = cart_key(pool, session).await;
    let count = cart_count(pool, &key).await;
    let order = match view.order_id {
        Some(id) => match order_repository::find(pool, id).await {
            Ok(order) => order,
            Err(e) => return Err(server_error("takeout status load failed", &e, en)),
        },
        None => None,
    };
    // The returning regular's history: today's other
    // orders under the same phone number. Shown ONLY after
    // the pair matched: a phone number alone must never
    // disclose today's orders - their pickup numbers are
    // the other half of the credential.
    let phone_orders = match &order {
        None => Vec::new(),
        Some(order) => {
            match order_repository::list_today_by_phone(pool, order.branch_id, &view.phone).await {
                Ok(orders) => orders
                    .iter()
                    .filter(|o| o.id != order.id)
                    .map(|o| PhoneOrderView {
                        pickup_number: o.pickup_number.clone().unwrap_or_default(),
                        status_label: status_label(&o.status, en).to_string(),
                        total_text: display_price(o.total_yen),
                    })
                    .collect(),
                Err(e) => return Err(server_error("takeout phone history load failed", &e, en)),
            }
        }
    };
    let wait_line = match &order {
        Some(order) => {
            crate::services::takeout_wait::wait_line(
                pool,
                order.branch_id,
                &order.status,
                &texts(en),
            )
            .await
        }
        None => None,
    };
    Ok(TakeoutStatusTemplate {
        asset_version: crate::asset_fingerprint().to_string(),
        en,
        t: texts(en),
        cart_count: i64::from(count),
        chrome: super::customer_chrome(pool, en).await,
        found: order.as_ref().map(|order| {
            (
                order.pickup_number.clone().unwrap_or_default(),
                status_label(&order.status, en).to_string(),
                display_price(order.total_yen),
            )
        }),
        error: view
            .error
            .as_deref()
            .map(|message| localize_message(message, en)),
        found_order_id: order.as_ref().map(|order| order.id),
        found_status: order.as_ref().map(|order| order.status.clone()),
        wait_line,
        phone_orders,
        phone_value: view.phone.clone(),
        pickup_value: view.pickup.clone(),
    })
}

/// GET /takeout/status — the lookup form, with the pickup number
/// of a link filled in. Right after the language toggle (or a
/// refused Order again) it shows the last lookup's outcome; any
/// other visit starts afresh and forgets it.
pub async fn status_page(
    State(pool): State<PgPool>,
    session: Session,
    Query(query): Query<DoneQuery>,
) -> Response {
    let en = is_en(&session).await;
    let keep = session
        .remove::<bool>(STATUS_KEEP_KEY)
        .await
        .ok()
        .flatten()
        .unwrap_or(false);
    let kept = if keep {
        session
            .get::<StatusView>(STATUS_VIEW_KEY)
            .await
            .ok()
            .flatten()
    } else {
        let _ = session.remove::<StatusView>(STATUS_VIEW_KEY).await;
        None
    };
    let view = kept.unwrap_or_else(|| StatusView {
        pickup: query
            .pickup
            .as_deref()
            .map(typed_pickup)
            .unwrap_or_default(),
        ..StatusView::default()
    });
    match status_template(&pool, &session, en, &view).await {
        Ok(template) => render(template),
        Err(response) => response,
    }
}

/// The status lookup form.
#[derive(Deserialize)]
pub struct StatusForm {
    /// Pickup number (T-012).
    pub pickup: String,
    /// Phone digits used at checkout.
    pub phone: String,
}

/// POST /takeout/status — the lookup.
pub async fn status_lookup(
    State(pool): State<PgPool>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    session: Session,
    Form(form): Form<StatusForm>,
) -> Response {
    let en = is_en(&session).await;
    let pickup = typed_pickup(&form.pickup);
    // DV-5: the lookup searches the phone's takeout branch
    // only; pickup numbers are per branch.
    let status_branch = match takeout_branch(&pool, &session).await {
        Ok((branch, _)) => branch,
        Err(e) => return server_error("takeout branch resolution failed", &e, en),
    };
    // S2: keyed on the effective client IP (the guard's
    // derivation), not the raw tunnel peer.
    let ip = crate::staff_ip_guard::throttle_source(&addr, &headers);
    // The pickup number + phone pair is the only credential
    // here, and pickup numbers are sequential within a day:
    // failed lookups are throttled per phone + IP, on the
    // same counters as the staff login.
    let view = match normalise_phone(&form.phone) {
        // No lookup ran, so nothing is counted against the phone.
        None => StatusView {
            order_id: None,
            error: Some(CUSTOMER_PHONE_INVALID_MESSAGE.to_string()),
            pickup,
            phone: form.phone.chars().take(40).collect(),
        },
        Some(phone) if crate::auth_throttle::lookup_is_blocked(&phone, &ip) => StatusView {
            order_id: None,
            error: Some(CUSTOMER_STATUS_THROTTLED_MESSAGE.to_string()),
            pickup,
            phone,
        },
        Some(phone) => {
            let found = match order_repository::find_takeout_for_status(
                &pool,
                status_branch,
                &pickup,
                &phone,
            )
            .await
            {
                Ok(order) => order,
                Err(e) => return server_error("takeout status lookup failed", &e, en),
            };
            if found.is_some() {
                crate::auth_throttle::lookup_record_success(&phone, &ip);
            } else {
                crate::auth_throttle::lookup_record_failure(&phone, &ip);
            }
            StatusView {
                order_id: found.as_ref().map(|order| order.id),
                error: found
                    .is_none()
                    .then(|| CUSTOMER_STATUS_NOT_FOUND_MESSAGE.to_string()),
                pickup,
                phone,
            }
        }
    };
    let _ = session.insert(STATUS_VIEW_KEY, view.clone()).await;
    let template = match status_template(&pool, &session, en, &view).await {
        Ok(template) => template,
        Err(response) => return response,
    };
    if is_hx(&headers) {
        fragment_response(fragment(StatusResultTemplate::from_page(&template)))
    } else {
        render(template)
    }
}

/// The reorder form: the pickup number and phone of the
/// status lookup (the same credential pair). The menu rail
/// submits them empty and relies on the phone-session
/// ownership instead.
#[derive(Deserialize)]
pub struct ReorderForm {
    /// Pickup number shown by the status lookup.
    #[serde(default)]
    pub pickup: String,
    /// Phone digits used at checkout.
    #[serde(default)]
    pub phone: String,
}

/// POST /takeout/reorder/{id} - order-again for takeout:
/// allowed for the phone session's own order, or for an
/// order whose pickup number AND phone were proven at the
/// status lookup, through the lookup throttle (app review
/// M2: a phone number alone never loads anyone's order). A
/// cancelled order can be ordered again like any other. Lands on
/// the cart, which says what went in and what was left out.
pub async fn reorder(
    State(pool): State<PgPool>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    session: Session,
    Path(order_id): Path<i64>,
    Form(form): Form<ReorderForm>,
) -> Response {
    let en = is_en(&session).await;
    let order = match order_repository::find(&pool, order_id).await {
        Ok(Some(order)) if order.kind == "takeout" && order.status != "awaiting_payment" => order,
        Ok(_) => {
            set_flash_message(
                &session,
                localize_message(CUSTOMER_STATUS_NOT_FOUND_MESSAGE, en),
            )
            .await;
            return Redirect::to("/takeout").into_response();
        }
        Err(e) => return server_error("takeout reorder load failed", &e, en),
    };
    let own = session
        .get::<i64>(crate::session::SESSION_TAKEOUT_ORDER_ID)
        .await
        .ok()
        .flatten()
        == Some(order_id);
    if !own {
        let phone = normalise_phone(&form.phone).unwrap_or_default();
        let pickup = typed_pickup(&form.pickup);
        let ip = crate::staff_ip_guard::throttle_source(&addr, &headers);
        if crate::auth_throttle::lookup_is_blocked(&phone, &ip) {
            return status_refusal(&session, CUSTOMER_STATUS_THROTTLED_MESSAGE, pickup, phone)
                .await;
        }
        let proven = !phone.is_empty()
            && !pickup.is_empty()
            && order.customer_phone.as_deref() == Some(phone.as_str())
            && order.pickup_number.as_deref() == Some(pickup.as_str());
        if !proven {
            crate::auth_throttle::lookup_record_failure(&phone, &ip);
            return status_refusal(&session, CUSTOMER_STATUS_NOT_FOUND_MESSAGE, pickup, phone)
                .await;
        }
    }
    // DV-5: an order from another branch cannot be reordered
    // into this branch's cart.
    match takeout_branch(&pool, &session).await {
        Ok((branch, _)) if branch == order.branch_id => {}
        Ok(_) => {
            set_flash_message(&session, texts(en).reorder_other_branch.to_string()).await;
            return Redirect::to("/takeout").into_response();
        }
        Err(e) => return server_error("takeout branch resolution failed", &e, en),
    }
    let key = cart_key(&pool, &session).await;
    let lines = match order_repository::list_items(&pool, order.id).await {
        Ok(lines) => lines,
        Err(e) => return server_error("takeout reorder lines load failed", &e, en),
    };
    match reorder_lines(&pool, &CartOwner::Key(key), &lines).await {
        Ok(outcome) => {
            let message = outcome.message(en);
            if !message.is_empty() {
                set_flash_message(&session, message).await;
            }
            Redirect::to("/takeout/cart").into_response()
        }
        Err(e) => server_error("takeout reorder failed", &e, en),
    }
}
