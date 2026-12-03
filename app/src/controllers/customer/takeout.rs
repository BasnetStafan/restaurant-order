//! The takeout front (Session 4): menu, item, phone-session
//! cart, checkout (name + phone), confirmation with the
//! pickup number, and the status lookup. No table binding —
//! the cart is keyed by the phone session. Bilingual like
//! the dine-in front: Japanese by default, English when the
//! phone session's toggle says so (one session key, shared
//! with dine-in, so a choice on either front covers both).
//!
//! Payment choice: pay at pickup. Session 5 adds the KOMOJU
//! prepay radio (the checkout already carries the
//! payment_method field; `prepay_available` gates the radio).

use std::net::SocketAddr;

use axum::Form;
use axum::extract::{ConnectInfo, Path, Query, State};
use axum::http::HeaderMap;
use axum::response::{IntoResponse, Redirect, Response};
use serde::Deserialize;
use sqlx::PgPool;
use tower_sessions::Session;

use super::dine_in::{LangForm, cart_bar, menu_card, option_group_views};
use super::{
    error_response_chrome, fragment, is_en, is_hx, reorder_lines, set_flash_message,
    take_flash_message, tax_summary_rows, toggle_return,
};
use crate::controllers::render;
use crate::customer_text::{
    display_description, display_name, localize_message, status_label, tax_note, texts,
};
use crate::error::AppError;
use crate::messages::{
    CUSTOMER_ITEM_UNAVAILABLE_MESSAGE, CUSTOMER_NAME_REQUIRED_MESSAGE,
    CUSTOMER_PAYMENT_INCOMPLETE_MESSAGE, CUSTOMER_PAYMENT_METHOD_INVALID_MESSAGE,
    CUSTOMER_PHONE_INVALID_MESSAGE, CUSTOMER_STATUS_NOT_FOUND_MESSAGE,
    CUSTOMER_STATUS_THROTTLED_MESSAGE,
};
use crate::pricing::display_price;
use crate::repositories::cart_repository::{self, CartOwner};
use crate::repositories::{menu_repository, options_repository, order_repository};
use crate::services::ordering_service;
use crate::session::{SESSION_CART_KEY, SESSION_LANG};
use crate::views::customer::dinein::{
    CartBadgeTemplate, CartBarTemplate, CartLineView, CartToastTemplate, MenuGroup,
};
use crate::views::customer::takeout::{
    LastOrderView, PhoneOrderView, StatusResultTemplate, TakeoutCartLinesTemplate,
    TakeoutCartTemplate, TakeoutDoneTemplate, TakeoutItemTemplate, TakeoutMenuTemplate,
    TakeoutStatusTemplate,
};

/// Whether the KOMOJU prepay choice is offered. Session 5
/// turns this on when the KOMOJU keys are configured.
pub fn prepay_available() -> bool {
    crate::config::CONFIG.komoju_configured()
}

/// A generic 500 page (customer-facing, session language).
fn server_error(context: &str, error: &AppError, en: bool) -> Response {
    tracing::error!("{context}: {error}");
    super::error_response(
        crate::messages::CUSTOMER_SERVER_ERROR_MESSAGE.to_string(),
        en,
        axum::http::StatusCode::INTERNAL_SERVER_ERROR,
    )
}

/// Returns the phone-session cart key, minting and storing
/// one on first use.
async fn cart_key(session: &Session) -> String {
    if let Ok(Some(key)) = session.get::<String>(SESSION_CART_KEY).await
        && !key.is_empty()
    {
        return key;
    }
    let key = uuid::Uuid::new_v4().to_string();
    let _ = session.insert(SESSION_CART_KEY, key.clone()).await;
    key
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
async fn menu_groups(pool: &PgPool, session: &Session) -> Result<Vec<MenuGroup>, AppError> {
    let en = is_en(session).await;
    // The public takeout menu is the default branch's
    // (W1, workbook D5).
    let branch_id = crate::repositories::branch_repository::default_branch_id(pool).await?;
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
    Ok(groups)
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
    let key = cart_key(&session).await;
    let lines = cart_repository::list_lines(&pool, &CartOwner::Key(key))
        .await
        .unwrap_or_default();
    let (count, total) = ordering_service::cart_totals(&lines);
    let last_order = last_order_view(&pool, &session).await;
    match menu_groups(&pool, &session).await {
        Ok(groups) => render(TakeoutMenuTemplate {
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
    Redirect::to(&toggle_return(form.next.as_deref(), true)).into_response()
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
    // The public takeout item page serves the default
    // branch's menu only (W1).
    let default_branch = crate::repositories::branch_repository::default_branch_id(pool)
        .await
        .unwrap_or(1);
    let item = match menu_repository::find_item(pool, id).await {
        Ok(Some(item)) if item.is_active && item.branch_id == default_branch => item,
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
    let key = cart_key(session).await;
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
    let tax_amount = crate::models::tax::tax_from_inclusive(
        item.price_yen,
        item.tax_rate,
        crate::models::tax::TaxRounding::configured(),
    );
    let image_src = match &item.image_path {
        Some(path) => crate::image_paths::medium_path(path),
        None => "/assets/images/no-image.svg".to_string(),
    };
    let category_id = item.category_id;
    let tax_note = tax_note(item.tax_rate, &t);
    let bar = cart_bar(count, total, "/takeout/cart", &t);
    render(TakeoutItemTemplate {
        asset_version: crate::asset_fingerprint().to_string(),
        en,
        t,
        cart_count: i64::from(count),
        chrome: super::customer_chrome(pool, en).await,
        item_id: item.id,
        name: display_name(&item.name, &item.name_en, en).to_string(),
        description: display_description(&item.description, &item.description_en, en).to_string(),
        price_text: display_price(item.price_yen),
        sold_out: item.effectively_sold_out(),
        unavailable,
        groups,
        error,
        quantity_value: echo.as_ref().map(|e| e.quantity).unwrap_or(1),
        note_value: echo.as_ref().map(|e| e.note.clone()).unwrap_or_default(),
        image_src,
        tax_note,
        tax_amount_text: display_price(tax_amount),
        category_id,
        category_name,
        bar,
    })
}

/// The quick-add answer for htmx submits (the EC
/// pattern, shared with dine-in): toast on growth, badge
/// and bottom-bar swaps.
async fn add_answer(
    pool: &PgPool,
    key: &str,
    item_id: i64,
    prev_count: i32,
    added: bool,
    en: bool,
) -> Response {
    let lines = cart_repository::list_lines(pool, &CartOwner::Key(key.to_string()))
        .await
        .unwrap_or_default();
    let (count, total) = ordering_service::cart_totals(&lines);
    let t = texts(en);
    let mut body = String::new();
    if added
        && count > prev_count
        && let Ok(Some(item)) = menu_repository::find_item(pool, item_id).await
    {
        body.push_str(&fragment(CartToastTemplate {
            close_label: t.close_label.to_string(),
            message: t
                .added_to_cart
                .replace("{}", display_name(&item.name, &item.name_en, en)),
        }));
    }
    body.push_str(&fragment(CartBadgeTemplate { count, oob: true }));
    body.push_str(&fragment(CartBarTemplate {
        bar: cart_bar(count, total, "/takeout/cart", &t),
        oob: true,
    }));
    body.into_response()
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
    let key = cart_key(&session).await;
    // A non-numeric quantity is a validation error, never a
    // silent 1: parsing to 0 drops into the service's range
    // check, which answers with the standard quantity
    // message. A missing field defaults to 1.
    let quantity: i32 = match form.get("quantity") {
        None => 1,
        Some(v) => v.parse().unwrap_or(0),
    };
    let note = form.get("note");
    let choices: Vec<i64> = form.option_value_ids();
    // The echo a refused add hands back to the page (U8).
    let echo = super::ItemEcho {
        quantity,
        note: note.unwrap_or_default().to_string(),
        chosen: choices.clone(),
    };
    let prev_count = cart_count(&pool, &key).await;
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
        Ok(()) => {
            if is_hx(&headers) {
                add_answer(&pool, &key, id, prev_count, true, en).await
            } else {
                // Basnet's call, same as dine-in: the detail-page
                // add returns to the item cards, not the cart;
                // the confirmation rides the flash slot.
                let name = match menu_repository::find_item(&pool, id).await {
                    Ok(Some(item)) => display_name(&item.name, &item.name_en, en).to_string(),
                    _ => String::new(),
                };
                set_flash_message(&session, texts(en).added_to_cart.replace("{}", &name)).await;
                Redirect::to("/takeout").into_response()
            }
        }
        Err(AppError::Conflict(message)) => {
            if is_hx(&headers) {
                add_answer(&pool, &key, id, prev_count, false, en).await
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
    let key = cart_key(&session).await;
    render_cart(
        &pool,
        &key,
        String::new(),
        String::new(),
        None,
        en,
        "pickup",
    )
    .await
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
    payment_method: &str,
) -> Result<TakeoutCartTemplate, Response> {
    let error = error.map(|message| localize_message(&message, en));
    let lines = match cart_repository::list_lines(pool, &CartOwner::Key(key.to_string())).await {
        Ok(lines) => lines,
        Err(e) => return Err(server_error("takeout cart load failed", &e, en)),
    };
    let (count, total) = ordering_service::cart_totals(&lines);
    let views: Vec<CartLineView> = lines
        .iter()
        .map(|line| CartLineView {
            line_id: line.line.id,
            name: display_name(&line.line.item_name, &line.line.item_name_en, en).to_string(),
            options_text: line
                .options
                .iter()
                .map(|o| format!("{}: {}", o.option_name, o.value_name))
                .collect::<Vec<_>>()
                .join(" / "),
            unit_price_text: display_price(line.unit_price_yen()),
            quantity: line.line.quantity,
            line_total_text: display_price(line.line_total_yen()),
            note: line.line.note.clone().unwrap_or_default(),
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
        tax_rows: tax_summary_rows(&lines),
        name_value,
        payment_method: payment_method.to_string(),
        phone_value,
        error,
        prepay_available: prepay_available(),
    })
}

/// Renders the cart page.
#[allow(clippy::too_many_arguments)]
async fn render_cart(
    pool: &PgPool,
    key: &str,
    name_value: String,
    phone_value: String,
    error: Option<String>,
    en: bool,
    payment_method: &str,
) -> Response {
    match build_cart(
        pool,
        key,
        name_value,
        phone_value,
        error,
        en,
        payment_method,
    )
    .await
    {
        Ok(template) => render(template),
        Err(response) => response,
    }
}

/// The HX answer for a takeout cart line update (the
/// postback build): the rebuilt lines region plus the
/// header badge and cart bar out of band. The checkout
/// form is NOT part of the swap (its typed name/phone
/// survive); when the update empties the cart, the
/// checkout block is cleared out of band instead.
async fn takeout_lines_answer(pool: &PgPool, key: &str, en: bool) -> Response {
    match build_cart(
        pool,
        key,
        String::new(),
        String::new(),
        None,
        en,
        "pickup",
    )
    .await
    {
        Ok(template) => {
            let t = texts(en);
            let lines = match cart_repository::list_lines(
                pool,
                &CartOwner::Key(key.to_string()),
            )
            .await
            {
                Ok(lines) => lines,
                Err(_) => Vec::new(),
            };
            let (count, total) = ordering_service::cart_totals(&lines);
            let mut body = fragment(TakeoutCartLinesTemplate::from_page(&template));
            body.push_str(&fragment(CartBadgeTemplate {
                count,
                oob: true,
            }));
            body.push_str(&fragment(CartBarTemplate {
                bar: super::dine_in::cart_bar(count, total, "/takeout/cart", &t),
                oob: true,
            }));
            if !template.has_lines {
                body.push_str(
                    "<div id=\"takeout-checkout\" hx-swap-oob=\"innerHTML\"></div>",
                );
            }
            body.into_response()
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
    #[serde(default, deserialize_with = "super::empty_as_none_i32")]
    pub quantity: Option<i32>,
}

/// POST /takeout/cart/line.
pub async fn update_line(
    State(pool): State<PgPool>,
    session: Session,
    headers: HeaderMap,
    Form(form): Form<LineForm>,
) -> Response {
    let hx = is_hx(&headers);
    let en = is_en(&session).await;
    let key = cart_key(&session).await;
    let Some(quantity) = form.quantity else {
        return Redirect::to("/takeout/cart").into_response();
    };
    if let Err(e) = cart_repository::set_quantity(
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
    /// Customer phone (hyphens allowed; stored as digits).
    pub phone: String,
    /// pickup (Session 4) / komoju (Session 5).
    #[serde(default = "default_payment")]
    pub payment_method: String,
}

fn default_payment() -> String {
    "pickup".to_string()
}

/// Normalises a phone number to digits; None when the shape
/// is not a plausible Japanese number (0…, 10–11 digits).
pub fn normalise_phone(raw: &str) -> Option<String> {
    let digits: String = raw.chars().filter(char::is_ascii_digit).collect();
    if (10..=11).contains(&digits.len()) && digits.starts_with('0') {
        Some(digits)
    } else {
        None
    }
}

/// POST /takeout/checkout: validates and places the order.
pub async fn checkout(
    State(pool): State<PgPool>,
    session: Session,
    Form(form): Form<CheckoutForm>,
) -> Response {
    let en = is_en(&session).await;
    let key = cart_key(&session).await;
    let name = form.name.trim().to_string();
    if name.is_empty() || name.chars().count() > 50 {
        return render_cart(
            &pool,
            &key,
            name,
            form.phone.clone(),
            Some(CUSTOMER_NAME_REQUIRED_MESSAGE.to_string()),
            en,
            &form.payment_method,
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
            &form.payment_method,
        )
        .await;
    };
    // An unknown payment method is a validation error, not
    // a silent pay-at-pickup: the customer must get the
    // payment flow they actually chose.
    let prepay = match form.payment_method.as_str() {
        "pickup" => false,
        "komoju" if prepay_available() => true,
        _ => {
            return render_cart(
                &pool,
                &key,
                name,
                form.phone.clone(),
                Some(CUSTOMER_PAYMENT_METHOD_INVALID_MESSAGE.to_string()),
                en,
                "pickup",
            )
            .await;
        }
    };
    match ordering_service::place_takeout_order(&pool, &key, &name, &phone, prepay, None).await {
        Ok((order_id, pickup_number)) => {
            // Remember the order as this phone's own: the
            // prepay pages check ownership by it, and the
            // menu shows it as the previous-order rail.
            let _ = session
                .insert(crate::session::SESSION_TAKEOUT_ORDER_ID, order_id)
                .await;
            if prepay {
                Redirect::to(&format!("/takeout/pay/{order_id}")).into_response()
            } else {
                Redirect::to(&format!("/takeout/done?pickup={pickup_number}")).into_response()
            }
        }
        Err(AppError::Conflict(message)) => {
            render_cart(
                &pool,
                &key,
                name,
                form.phone.clone(),
                Some(message),
                en,
                &form.payment_method,
            )
            .await
        }
        Err(e) => server_error("takeout placement failed", &e, en),
    }
}

/// The confirmation query.
#[derive(Deserialize)]
pub struct DoneQuery {
    /// The pickup number just issued.
    pub pickup: Option<String>,
}

/// GET /takeout/done — the confirmation. The page is
/// earned, not addressable (RP-04): it renders only for
/// the order THIS phone just placed — the order ID the
/// checkout stored in the phone session, the same
/// ownership the pay pages check — and only when the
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
    })
}

/// GET /takeout/status — the lookup form.
pub async fn status_page(State(pool): State<PgPool>, session: Session) -> Response {
    let en = is_en(&session).await;
    let key = cart_key(&session).await;
    let count = cart_count(&pool, &key).await;
    render(TakeoutStatusTemplate {
        asset_version: crate::asset_fingerprint().to_string(),
        en,
        t: texts(en),
        cart_count: i64::from(count),
        chrome: super::customer_chrome(&pool, en).await,
        found: None,
        error: None,
        found_order_id: None,
        phone_orders: Vec::new(),
        phone_value: String::new(),
        pickup_value: String::new(),
    })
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
    let key = cart_key(&session).await;
    let count = cart_count(&pool, &key).await;
    let pickup = form.pickup.trim().to_uppercase();
    let phone = normalise_phone(&form.phone).unwrap_or_default();
    // S2: keyed on the effective client IP (the guard's
    // derivation), not the raw tunnel peer.
    let ip = crate::staff_ip_guard::effective_ip(&addr, &headers)
        .map(|ip| ip.to_string())
        .unwrap_or_else(|| addr.ip().to_string());
    // The pickup number + phone pair is the only credential
    // here, and pickup numbers are sequential within a day:
    // failed lookups are throttled per phone + IP, on the
    // same counters as the staff login.
    let throttled = crate::auth_throttle::lookup_is_blocked(&phone, &ip);
    let found_order = if throttled {
        None
    } else {
        match order_repository::find_takeout_for_status(
            &pool,
            crate::repositories::branch_repository::default_branch_id(&pool)
                .await
                .unwrap_or(1),
            &pickup,
            &phone,
        )
        .await
        {
            Ok(order) => {
                if order.is_some() {
                    crate::auth_throttle::lookup_record_success(&phone, &ip);
                } else {
                    crate::auth_throttle::lookup_record_failure(&phone, &ip);
                }
                order
            }
            Err(e) => return server_error("takeout status lookup failed", &e, en),
        }
    };
    let (found, found_order_id) = match &found_order {
        Some(order) => (
            Some((
                order.pickup_number.clone().unwrap_or_default(),
                status_label(&order.status, en).to_string(),
                display_price(order.total_yen),
            )),
            Some(order.id),
        ),
        None => (None, None),
    };
    // The returning regular's history: today's other
    // orders under the same phone number. Shown ONLY after
    // the pair matched: a phone number alone must never
    // disclose today's orders - their pickup numbers are
    // the other half of the credential.
    let phone_orders = if found_order.is_none() {
        Vec::new()
    } else {
        match order_repository::list_today_by_phone(
            &pool,
            crate::repositories::branch_repository::default_branch_id(&pool)
                .await
                .unwrap_or(1),
            &phone,
        )
        .await
        {
            Ok(orders) => orders
                .iter()
                .filter(|o| Some(o.id) != found_order_id)
                .map(|o| PhoneOrderView {
                    pickup_number: o.pickup_number.clone().unwrap_or_default(),
                    status_label: status_label(&o.status, en).to_string(),
                    total_text: display_price(o.total_yen),
                })
                .collect(),
            Err(e) => return server_error("takeout phone history load failed", &e, en),
        }
    };
    let template = TakeoutStatusTemplate {
        asset_version: crate::asset_fingerprint().to_string(),
        en,
        t: texts(en),
        cart_count: i64::from(count),
        chrome: super::customer_chrome(&pool, en).await,
        error: if throttled {
            Some(localize_message(CUSTOMER_STATUS_THROTTLED_MESSAGE, en))
        } else if found.is_none() {
            Some(localize_message(CUSTOMER_STATUS_NOT_FOUND_MESSAGE, en))
        } else {
            None
        },
        found,
        found_order_id,
        phone_orders,
        phone_value: phone,
        pickup_value: pickup,
    };
    if is_hx(&headers) {
        fragment(StatusResultTemplate::from_page(&template)).into_response()
    } else {
        render(template)
    }
}

// ---------------------------------------------------------------------
// Takeout prepay (Session 5): the order exists in
// awaiting_payment; paying flips it to placed (billing
// service, on a verified capture) and only then does it
// print. The phone must own the order — the checkout stored
// its ID in the phone session.

use crate::repositories::payment_repository;
use crate::services::billing_service::{self, CaptureOutcome};
use crate::session::SESSION_TAKEOUT_ORDER_ID;
use crate::views::customer::takeout::TakeoutPayTemplate;

/// Loads the phone's own awaiting-payment order.
async fn own_prepay_order(
    pool: &PgPool,
    session: &Session,
    order_id: i64,
) -> Option<crate::models::ordering::Order> {
    let stored = session
        .get::<i64>(SESSION_TAKEOUT_ORDER_ID)
        .await
        .ok()
        .flatten()?;
    if stored != order_id {
        return None;
    }
    let order = order_repository::find(pool, order_id)
        .await
        .ok()
        .flatten()?;
    if order.kind == "takeout" && order.status == "awaiting_payment" {
        Some(order)
    } else {
        None
    }
}

/// GET /takeout/pay/{order_id} — the prepay start page.
/// Its notice arrives by the one-shot session flash
/// (C-14), set by the pay handlers below in the session
/// language - never by a ?error= query string.
pub async fn pay_page(
    State(pool): State<PgPool>,
    session: Session,
    Path(order_id): Path<i64>,
) -> Response {
    let en = is_en(&session).await;
    let key = cart_key(&session).await;
    let count = cart_count(&pool, &key).await;
    match own_prepay_order(&pool, &session, order_id).await {
        Some(order) => render(TakeoutPayTemplate {
            asset_version: crate::asset_fingerprint().to_string(),
            en,
            t: texts(en),
            cart_count: i64::from(count),
            chrome: super::customer_chrome(&pool, en).await,
            order_id,
            pickup_number: order.pickup_number.unwrap_or_default(),
            total_text: display_price(order.total_yen),
            error: take_flash_message(&session).await,
        }),
        None => Redirect::to("/takeout").into_response(),
    }
}

/// POST /takeout/pay/{order_id} — starts the KOMOJU payment.
pub async fn pay_start(
    State(pool): State<PgPool>,
    session: Session,
    Path(order_id): Path<i64>,
) -> Response {
    let en = is_en(&session).await;
    let Some(order) = own_prepay_order(&pool, &session, order_id).await else {
        return Redirect::to("/takeout").into_response();
    };
    match billing_service::start_komoju_payment(
        &pool,
        None,
        Some(order_id),
        order.total_yen,
        &format!("/takeout/pay/{order_id}/return"),
        &format!("/takeout/pay/{order_id}"),
    )
    .await
    {
        Ok(session_url) => Redirect::to(&session_url).into_response(),
        Err(AppError::Conflict(message)) => {
            // The refusal rides the session flash (C-14),
            // localised here like the confirmation page's
            // own flash, so it renders once, in the
            // session language, and only when the app
            // itself generated it.
            set_flash_message(&session, localize_message(&message, en)).await;
            Redirect::to(&format!("/takeout/pay/{order_id}")).into_response()
        }
        Err(e) => server_error("takeout payment start failed", &e, en),
    }
}

/// The prepay return query.
#[derive(Deserialize)]
pub struct PayReturnQuery {
    /// Our payment ID.
    #[serde(default, deserialize_with = "super::empty_as_none_i64")]
    pub payment: Option<i64>,
}

/// GET /takeout/pay/{order_id}/return — the re-check: never
/// trust the redirect; fetch the session server-side.
pub async fn pay_return(
    State(pool): State<PgPool>,
    session: Session,
    Path(order_id): Path<i64>,
    Query(query): Query<PayReturnQuery>,
) -> Response {
    let Some(order) = own_prepay_order(&pool, &session, order_id).await else {
        // The order may have just flipped to placed by this
        // very return (or the webhook): then it is done.
        let stored = session
            .get::<i64>(SESSION_TAKEOUT_ORDER_ID)
            .await
            .ok()
            .flatten();
        if stored == Some(order_id)
            && let Ok(Some(order)) = order_repository::find(&pool, order_id).await
            && order.status != "awaiting_payment"
        {
            return Redirect::to(&format!(
                "/takeout/done?pickup={}",
                order.pickup_number.unwrap_or_default()
            ))
            .into_response();
        }
        return Redirect::to("/takeout").into_response();
    };
    let en = is_en(&session).await;
    let Some(payment_id) = query.payment else {
        return Redirect::to(&format!("/takeout/pay/{order_id}")).into_response();
    };
    match payment_repository::find(&pool, payment_id).await {
        Ok(Some(payment)) if payment.order_id == Some(order_id) => {}
        Ok(_) => return Redirect::to(&format!("/takeout/pay/{order_id}")).into_response(),
        Err(e) => return server_error("payment load failed", &e, en),
    }
    match billing_service::recheck_payment(&pool, payment_id).await {
        Ok(CaptureOutcome::Captured) | Ok(CaptureOutcome::AlreadyCaptured) => {
            Redirect::to(&format!(
                "/takeout/done?pickup={}",
                order.pickup_number.unwrap_or_default()
            ))
            .into_response()
        }
        Ok(CaptureOutcome::NotCaptured) => {
            set_flash_message(
                &session,
                localize_message(CUSTOMER_PAYMENT_INCOMPLETE_MESSAGE, en),
            )
            .await;
            Redirect::to(&format!("/takeout/pay/{order_id}")).into_response()
        }
        Err(e) => server_error("takeout payment re-check failed", &e, en),
    }
}

/// The reorder form: the phone typed at the status
/// lookup (verification). The menu rail submits it empty
/// and relies on the phone-session ownership instead.
#[derive(Deserialize)]
pub struct ReorderForm {
    /// Phone digits used at checkout.
    #[serde(default)]
    pub phone: String,
}

/// POST /takeout/reorder/{id} - order-again for takeout:
/// allowed for the phone session's own order, or for any
/// of today's orders under the phone number typed at the
/// status lookup. Lands on the cart with what resolved.
pub async fn reorder(
    State(pool): State<PgPool>,
    session: Session,
    Path(order_id): Path<i64>,
    Form(form): Form<ReorderForm>,
) -> Response {
    let en = is_en(&session).await;
    let _ = en;
    let order = match order_repository::find(&pool, order_id).await {
        Ok(Some(order))
            if order.kind == "takeout"
                && order.status != "cancelled"
                && order.status != "awaiting_payment" =>
        {
            order
        }
        Ok(_) => return Redirect::to("/takeout").into_response(),
        Err(e) => return server_error("takeout reorder load failed", &e, en),
    };
    let own = session
        .get::<i64>(crate::session::SESSION_TAKEOUT_ORDER_ID)
        .await
        .ok()
        .flatten()
        == Some(order_id);
    let phone_ok = normalise_phone(&form.phone)
        .map(|digits| order.customer_phone.as_deref() == Some(digits.as_str()))
        .unwrap_or(false);
    if !own && !phone_ok {
        return Redirect::to("/takeout/status").into_response();
    }
    let key = cart_key(&session).await;
    let lines = match order_repository::list_items(&pool, order.id).await {
        Ok(lines) => lines,
        Err(e) => return server_error("takeout reorder lines load failed", &e, en),
    };
    match reorder_lines(&pool, &CartOwner::Key(key), &lines).await {
        Ok(_) => Redirect::to("/takeout/cart").into_response(),
        Err(e) => server_error("takeout reorder failed", &e, en),
    }
}
