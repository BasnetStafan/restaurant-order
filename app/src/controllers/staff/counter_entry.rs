//! Counter order entry (the register): staff enter a
//! verbally placed order for a dine-in table or a
//! takeout customer — Basnet's 2026-11-20 reversal of
//! the phone-only rule.
//!
//! The register is a thin staff skin over the phone
//! flow's own machinery, never a fork of it: a dine-in
//! entry works on the table session's shared cart
//! (CartOwner::TableSession — the same cart the
//! customer's phone sees, opened with
//! `open_table_session`'s QR semantics) and places with
//! `place_dine_in_order`; a takeout entry uses a
//! per-staff transient cart key and places with
//! `place_takeout_order` at prepay=false. Pricing, tax,
//! sold-out and bill-freeze rules are therefore the
//! phone flow's by construction, including the freeze:
//! a session whose bill was requested refuses staff
//! adds and placements exactly as it refuses the
//! phone's (the service enforces it; this module only
//! rephrases the refusal for staff).
//!
//! Every handler passes the permission gate first: the
//! `order_update` permission is read fresh from the
//! account row on EVERY request (never cached in the
//! session), so a revocation closes the register on
//! the very next request.

use std::collections::HashMap;

use axum::Form;
use axum::extract::{Path, Query, State};
use axum::response::{IntoResponse, Redirect, Response};
use serde::Deserialize;
use sqlx::PgPool;

use super::urlencoding_component;
use crate::controllers::render;
use crate::error::AppError;
use crate::messages::{
    CUSTOMER_CART_EMPTY_MESSAGE, CUSTOMER_ITEM_UNAVAILABLE_MESSAGE,
    CUSTOMER_OPTION_REQUIRED_MESSAGE, CUSTOMER_QUANTITY_RANGE_MESSAGE,
    CUSTOMER_SESSION_FROZEN_MESSAGE, CUSTOMER_TABLE_INACTIVE_MESSAGE,
    CUSTOMER_TABLE_NOT_FOUND_MESSAGE,
};
use crate::models::staff::PERMISSION_ORDER_UPDATE;
use crate::pricing::display_price;
use crate::repositories::cart_repository::CartOwner;
use crate::repositories::{cart_repository, menu_repository, options_repository, table_repository};
use crate::services::ordering_service;
use crate::session::CurrentStaff;
use crate::views::staff::counter_entry::{
    CounterEntryItemTemplate, CounterEntryTemplate, RegisterCategory, RegisterItem, RegisterLine,
    RegisterOptionGroup, RegisterOptionValue,
};
use crate::views::staff::items::SelectOption;

/// The register's gate: the signed-in staff member must
/// currently hold the order_update permission. Answered
/// before any other work, on every handler.
async fn gate(pool: &PgPool, staff_id: i64) -> Option<Response> {
    match crate::services::staff_auth::has_permission(pool, staff_id, PERMISSION_ORDER_UPDATE).await
    {
        Ok(true) => None,
        Ok(false) => Some(super::forbidden(
            "Counter entry is not permitted",
            "Your staff account does not hold the counter order entry permission. \
             It can be granted on your account page (Staff Accounts → Edit → Permissions).",
        )),
        Err(e) => Some(super::server_error("permission check failed", &e)),
    }
}

/// The takeout register cart's key: one transient cart
/// per staff member, the phone flow's Key owner with a
/// staff-scoped key.
fn takeout_key(staff_id: i64) -> String {
    format!("staff-entry-{staff_id}")
}

/// Rephrases the shared pipeline's customer-facing
/// refusals for the staff reader. The RULE is the phone
/// flow's in every case; only the wording changes.
fn staff_message(message: &str) -> String {
    if message == CUSTOMER_SESSION_FROZEN_MESSAGE {
        "This table's bill has been requested, so the session is frozen. \
         Unlock the bill on the Billing screen to enter orders again."
            .to_string()
    } else if message.contains(CUSTOMER_ITEM_UNAVAILABLE_MESSAGE) {
        "That item is not available (sold out or inactive).".to_string()
    } else if message == CUSTOMER_OPTION_REQUIRED_MESSAGE {
        "Choose one option in every option group.".to_string()
    } else if message == CUSTOMER_QUANTITY_RANGE_MESSAGE {
        "Quantity must be between 1 and 20.".to_string()
    } else if message == CUSTOMER_CART_EMPTY_MESSAGE {
        "The order is empty — add at least one item first.".to_string()
    } else if message == CUSTOMER_TABLE_INACTIVE_MESSAGE {
        "That table is not in use — choose another table.".to_string()
    } else if message == CUSTOMER_TABLE_NOT_FOUND_MESSAGE {
        "That table no longer exists — choose another table.".to_string()
    } else {
        message.to_string()
    }
}

/// The register context a request carries: the mode and,
/// for dine-in, the table. Carried in query strings and
/// hidden fields so the register is stateless — the
/// carts and sessions live in the database, as the
/// phone flow keeps them.
#[derive(Debug, Deserialize)]
pub struct ContextQuery {
    /// "dine_in" (default) or "takeout".
    pub mode: Option<String>,
    /// The dine-in table being served.
    pub table_id: Option<i64>,
    /// A notice to show (a mapped refusal).
    pub msg: Option<String>,
    /// The just-placed order's ID (the success line).
    pub placed: Option<i64>,
    /// The cart line just added (F-6): the register
    /// returns to the cart with this line highlighted.
    pub added: Option<i64>,
    /// The just-placed takeout pickup number.
    pub pickup: Option<String>,
    /// The takeout customer's stated name, carried back
    /// after a refused placement so the typed values are
    /// not lost (CR-24).
    pub name: Option<String>,
    /// The takeout customer's stated phone number,
    /// carried back the same way.
    pub phone: Option<String>,
}

/// Resolves a register table ID to a table the
/// register may work on: the phone flow's own rule
/// (CR-12, CR-19) — the table must exist and be active,
/// exactly as `ordering_service::resolve_table` rules a
/// scanned token. A crafted or stale table_id is
/// refused here, as a staff message, instead of
/// reaching the session insert (a missing table was a
/// foreign-key 500; an inactive one silently took real,
/// printing orders).
async fn register_table(pool: &PgPool, table_id: i64) -> Result<(), AppError> {
    match table_repository::find_by_id(pool, table_id).await? {
        Some(table) if table.is_active => Ok(()),
        Some(_) => Err(AppError::Conflict(
            CUSTOMER_TABLE_INACTIVE_MESSAGE.to_string(),
        )),
        None => Err(AppError::Conflict(
            CUSTOMER_TABLE_NOT_FOUND_MESSAGE.to_string(),
        )),
    }
}

/// Resolves the request's cart owner and, for dine-in,
/// the session behind the chosen table (opened with
/// the QR flow's semantics: join the live session, or
/// start one).
async fn resolve_owner(
    pool: &PgPool,
    staff_id: i64,
    mode: &str,
    table_id: Option<i64>,
) -> Result<Option<(CartOwner, Option<crate::models::ordering::TableSession>)>, AppError> {
    if mode == "takeout" {
        return Ok(Some((CartOwner::Key(takeout_key(staff_id)), None)));
    }
    match table_id {
        Some(table_id) => {
            register_table(pool, table_id).await?;
            let session = ordering_service::open_table_session(pool, table_id).await?;
            Ok(Some((CartOwner::TableSession(session.id), Some(session))))
        }
        // Dine-in before a table is chosen has no cart:
        // the register shows the picker and the menu
        // only.
        None => Ok(None),
    }
}

/// Builds the register's menu: active categories with
/// their active items (sold-out items stay visible and
/// marked, as on the customer's menu).
async fn register_menu(pool: &PgPool) -> Result<Vec<RegisterCategory>, AppError> {
    let categories = menu_repository::list_categories(pool).await?;
    let items = menu_repository::list_active_items(pool).await?;
    let mut grouped: Vec<RegisterCategory> = Vec::new();
    for category in categories.iter().filter(|c| c.is_active) {
        let rows: Vec<RegisterItem> = items
            .iter()
            .filter(|item| item.category_id == category.id)
            .map(|item| RegisterItem {
                id: item.id,
                name: item.name.clone(),
                price_text: display_price(item.price_yen),
                sold_out: item.is_sold_out,
            })
            .collect();
        if !rows.is_empty() {
            grouped.push(RegisterCategory {
                name: category.name.clone(),
                items: rows,
            });
        }
    }
    Ok(grouped)
}

/// GET /admin/counter-entry — the register page.
pub async fn home(
    State(pool): State<PgPool>,
    CurrentStaff(staff): CurrentStaff,
    Query(query): Query<ContextQuery>,
) -> Response {
    if let Some(response) = gate(&pool, staff.id).await {
        return response;
    }
    let mode = if query.mode.as_deref() == Some("takeout") {
        "takeout"
    } else {
        "dine_in"
    };
    let resolved = match resolve_owner(&pool, staff.id, mode, query.table_id).await {
        Ok(pair) => pair,
        Err(AppError::Conflict(message)) => {
            return Redirect::to(&home_href(
                mode,
                None,
                Some(&staff_message(&message)),
                None,
                None,
            ))
            .into_response();
        }
        Err(e) => return super::server_error("register load failed", &e),
    };
    let (owner, session) = match resolved {
        Some((owner, session)) => (Some(owner), session),
        None => (None, None),
    };
    let lines = match &owner {
        Some(owner) => match cart_repository::list_lines(&pool, owner).await {
            Ok(lines) => lines,
            Err(e) => return super::server_error("register cart load failed", &e),
        },
        None => Vec::new(),
    };
    let categories = match register_menu(&pool).await {
        Ok(categories) => categories,
        Err(e) => return super::server_error("register menu load failed", &e),
    };
    let tables = match table_repository::list_tables(&pool).await {
        Ok(tables) => tables,
        Err(e) => return super::server_error("register tables load failed", &e),
    };
    let table_options = tables
        .iter()
        .filter(|table| table.is_active)
        .map(|table| SelectOption {
            value: table.id.to_string(),
            label: format!("Table {}", table.label),
            selected: query.table_id == Some(table.id),
        })
        .collect();
    let (_, total) = ordering_service::cart_totals(&lines);
    let placed_text = query.placed.map(|id| match &query.pickup {
        Some(pickup) => format!(
            "Takeout order #{id} placed — pickup number {pickup}. It is on the orders board."
        ),
        None => format!("Order #{id} placed. It is on the orders board."),
    });
    render(CounterEntryTemplate {
        asset_version: crate::asset_fingerprint().to_string(),
        staff_name: staff.display_name.clone(),
        nav: "counter_entry",
        can_counter_entry: true,
        can_settings: staff.has_permission(crate::models::staff::PERMISSION_SETTINGS),
        mode: mode.to_string(),
        is_takeout: mode == "takeout",
        message: query.msg.clone(),
        placed_text,
        table_options,
        table_id: query.table_id,
        session_state: session.as_ref().map(|s| match s.status.as_str() {
            "open" => "Open".to_string(),
            "bill_requested" => "Bill requested (frozen)".to_string(),
            other => other.to_string(),
        }),
        session_frozen: session
            .as_ref()
            .map(|s| s.status != "open")
            .unwrap_or(false),
        categories,
        lines: lines
            .iter()
            .map(|line| RegisterLine {
                id: line.line.id,
                name: line.line.item_name.clone(),
                options_text: if line.options.is_empty() {
                    None
                } else {
                    Some(
                        line.options
                            .iter()
                            .map(|o| format!("{}: {}", o.option_name, o.value_name))
                            .collect::<Vec<_>>()
                            .join(", "),
                    )
                },
                note: line.line.note.clone(),
                quantity: line.line.quantity,
                line_total_text: display_price(line.line_total_yen()),
                just_added: query.added == Some(line.line.id),
            })
            .collect(),
        cart_empty: lines.is_empty(),
        total_text: display_price(total),
        tax_rows: crate::controllers::customer::tax_summary_rows(&lines),
        name_value: query.name.clone().unwrap_or_default(),
        phone_value: query.phone.clone().unwrap_or_default(),
    })
}

/// The register URL for a context, with an optional
/// notice — the PRG target of every register action.
fn home_href(
    mode: &str,
    table_id: Option<i64>,
    msg: Option<&str>,
    placed: Option<i64>,
    pickup: Option<&str>,
) -> String {
    let mut params: Vec<String> = vec![format!("mode={mode}")];
    if let Some(table_id) = table_id {
        params.push(format!("table_id={table_id}"));
    }
    if let Some(msg) = msg {
        params.push(format!("msg={}", urlencoding_component(msg)));
    }
    if let Some(placed) = placed {
        params.push(format!("placed={placed}"));
    }
    if let Some(pickup) = pickup {
        params.push(format!("pickup={pickup}"));
    }
    format!("/admin/counter-entry?{}", params.join("&"))
}

/// The register URL after a refused takeout
/// placement: the notice plus the typed name and phone
/// (CR-24), so a refusal costs a correction, not a
/// retype.
fn takeout_retry_href(msg: &str, name: &str, phone: &str) -> String {
    format!(
        "{}&name={}&phone={}",
        home_href("takeout", None, Some(msg), None, None),
        urlencoding_component(name),
        urlencoding_component(phone)
    )
}

/// GET /admin/counter-entry/item/{id} — one item's
/// options, quantity and note, mirroring the customer's
/// item page.
pub async fn item_page(
    State(pool): State<PgPool>,
    CurrentStaff(staff): CurrentStaff,
    Path(item_id): Path<i64>,
    Query(query): Query<ContextQuery>,
) -> Response {
    if let Some(response) = gate(&pool, staff.id).await {
        return response;
    }
    let mode = if query.mode.as_deref() == Some("takeout") {
        "takeout"
    } else {
        "dine_in"
    };
    let item = match menu_repository::find_item(&pool, item_id).await {
        Ok(Some(item)) if item.is_active => item,
        Ok(_) => return super::not_found(),
        Err(e) => return super::server_error("register item load failed", &e),
    };
    let groups = match options_repository::list_for_item(&pool, item_id, true).await {
        Ok(groups) => groups,
        Err(e) => return super::server_error("register options load failed", &e),
    };
    render(CounterEntryItemTemplate {
        asset_version: crate::asset_fingerprint().to_string(),
        staff_name: staff.display_name.clone(),
        nav: "counter_entry",
        can_counter_entry: true,
        can_settings: staff.has_permission(crate::models::staff::PERMISSION_SETTINGS),
        mode: mode.to_string(),
        table_id: query.table_id,
        item_id: item.id,
        name: item.name.clone(),
        price_text: display_price(item.price_yen),
        description: item.description.clone().unwrap_or_default(),
        sold_out: item.is_sold_out,
        option_groups: groups
            .iter()
            .map(|group| RegisterOptionGroup {
                id: group.group.id,
                name: group.group.name.clone(),
                values: group
                    .values
                    .iter()
                    .enumerate()
                    .map(|(index, value)| RegisterOptionValue {
                        id: value.id,
                        name: value.name.clone(),
                        delta_text: if value.price_delta_yen == 0 {
                            String::new()
                        } else if value.price_delta_yen > 0 {
                            format!("+{}", display_price(value.price_delta_yen))
                        } else {
                            format!("-{}", display_price(-value.price_delta_yen))
                        },
                        checked: index == 0,
                    })
                    .collect(),
            })
            .collect(),
        message: query.msg.clone(),
        back_href: home_href(mode, query.table_id, None, None, None),
    })
}

/// POST /admin/counter-entry/item/{id}/add — adds one
/// item (with its chosen options) to the working cart,
/// through the phone flow's own add_to_cart.
pub async fn add(
    State(pool): State<PgPool>,
    CurrentStaff(staff): CurrentStaff,
    Path(item_id): Path<i64>,
    Form(form): Form<HashMap<String, String>>,
) -> Response {
    if let Some(response) = gate(&pool, staff.id).await {
        return response;
    }
    let mode = if form.get("mode").map(String::as_str) == Some("takeout") {
        "takeout"
    } else {
        "dine_in"
    };
    let table_id: Option<i64> = form.get("table_id").and_then(|value| value.parse().ok());
    let (owner, _session) = match resolve_owner(&pool, staff.id, mode, table_id).await {
        Ok(Some(pair)) => pair,
        Ok(None) => {
            return Redirect::to(&home_href(
                mode,
                None,
                Some("Choose a table first."),
                None,
                None,
            ))
            .into_response();
        }
        Err(AppError::Conflict(message)) => {
            return Redirect::to(&home_href(
                mode,
                None,
                Some(&staff_message(&message)),
                None,
                None,
            ))
            .into_response();
        }
        Err(e) => return super::server_error("register session load failed", &e),
    };
    // The customer's own parsing rule: a non-numeric
    // quantity becomes 0 and the service's range check
    // refuses it; a missing field defaults to 1.
    let quantity: i32 = match form.get("quantity") {
        None => 1,
        Some(value) => value.parse().unwrap_or(0),
    };
    let chosen: Vec<i64> = form
        .iter()
        .filter(|(key, _)| key.starts_with("opt_"))
        .filter_map(|(_, value)| value.parse().ok())
        .collect();
    let note = form.get("note").map(String::as_str);
    match ordering_service::add_to_cart(&pool, &owner, item_id, quantity, note, &chosen).await {
        Ok(()) => {
            // The add either merged into the line carrying
            // the same (item, note, options) triple or
            // created it, so re-listing the cart and
            // matching that triple finds exactly the line
            // the cashier just touched. The redirect lands
            // on the cart (`#current-order`) with it marked;
            // if the lookup fails, the plain register return
            // still happens (the marker is a nicety, never
            // the flow).
            let note_norm = note.map(str::trim).filter(|n| !n.is_empty());
            let chosen_set: std::collections::BTreeSet<i64> = chosen.iter().copied().collect();
            let added_line = cart_repository::list_lines(&pool, &owner)
                .await
                .ok()
                .and_then(|lines| {
                    lines
                        .iter()
                        .find(|line| {
                            line.line.item_id == item_id
                                && line.line.note.as_deref() == note_norm
                                && line
                                    .options
                                    .iter()
                                    .map(|o| o.option_value_id)
                                    .collect::<std::collections::BTreeSet<_>>()
                                    == chosen_set
                        })
                        .map(|line| line.line.id)
                });
            let mut href = home_href(mode, table_id, None, None, None);
            if let Some(line_id) = added_line {
                href.push_str(&format!("&added={line_id}#current-order"));
            }
            Redirect::to(&href).into_response()
        }
        Err(AppError::Conflict(message)) => Redirect::to(&home_href(
            mode,
            table_id,
            Some(&staff_message(&message)),
            None,
            None,
        ))
        .into_response(),
        Err(e) => super::server_error("register add failed", &e),
    }
}

/// The placement form.
#[derive(Debug, Deserialize)]
pub struct PlaceForm {
    /// "dine_in" or "takeout".
    pub mode: String,
    /// The dine-in table (dine-in mode).
    pub table_id: Option<i64>,
    /// The takeout customer's stated name.
    pub name: Option<String>,
    /// The takeout customer's stated phone number.
    pub phone: Option<String>,
}

/// POST /admin/counter-entry/place — places the working
/// cart as an order, stamped with the entering staff
/// member.
pub async fn place(
    State(pool): State<PgPool>,
    CurrentStaff(staff): CurrentStaff,
    Form(form): Form<PlaceForm>,
) -> Response {
    if let Some(response) = gate(&pool, staff.id).await {
        return response;
    }
    if form.mode == "takeout" {
        let typed_name = form.name.as_deref().unwrap_or("");
        let typed_phone = form.phone.as_deref().unwrap_or("");
        let name = typed_name.trim().to_string();
        if name.is_empty() || name.chars().count() > 50 {
            return Redirect::to(&takeout_retry_href(
                "Enter the customer's name (up to 50 characters).",
                typed_name,
                typed_phone,
            ))
            .into_response();
        }
        let Some(phone) = crate::controllers::customer::takeout::normalise_phone(typed_phone)
        else {
            return Redirect::to(&takeout_retry_href(
                "Enter a valid phone number (10–11 digits, starting with 0).",
                typed_name,
                typed_phone,
            ))
            .into_response();
        };
        return match ordering_service::place_takeout_order(
            &pool,
            &takeout_key(staff.id),
            &name,
            &phone,
            false,
            Some(staff.id),
        )
        .await
        {
            Ok((order_id, pickup_number)) => {
                super::audit(
                    &pool,
                    Some(staff.id),
                    "counter_entry.place",
                    Some("order"),
                    Some(order_id),
                    Some("takeout (counter entry)"),
                )
                .await;
                Redirect::to(&home_href(
                    "takeout",
                    None,
                    None,
                    Some(order_id),
                    Some(&pickup_number),
                ))
                .into_response()
            }
            Err(AppError::Conflict(message)) => Redirect::to(&takeout_retry_href(
                &staff_message(&message),
                typed_name,
                typed_phone,
            ))
            .into_response(),
            Err(e) => super::server_error("counter entry placement failed", &e),
        };
    }
    // Dine-in: the session behind the chosen table.
    let Some(table_id) = form.table_id else {
        return Redirect::to(&home_href(
            "dine_in",
            None,
            Some("Choose a table first."),
            None,
            None,
        ))
        .into_response();
    };
    match register_table(&pool, table_id).await {
        Ok(()) => {}
        Err(AppError::Conflict(message)) => {
            return Redirect::to(&home_href(
                "dine_in",
                None,
                Some(&staff_message(&message)),
                None,
                None,
            ))
            .into_response();
        }
        Err(e) => return super::server_error("register table load failed", &e),
    }
    let session = match ordering_service::open_table_session(&pool, table_id).await {
        Ok(session) => session,
        Err(e) => return super::server_error("register session load failed", &e),
    };
    match ordering_service::place_dine_in_order(&pool, session.id, Some(staff.id)).await {
        Ok(order_id) => {
            super::audit(
                &pool,
                Some(staff.id),
                "counter_entry.place",
                Some("order"),
                Some(order_id),
                Some("dine-in (counter entry)"),
            )
            .await;
            Redirect::to(&home_href(
                "dine_in",
                Some(table_id),
                None,
                Some(order_id),
                None,
            ))
            .into_response()
        }
        Err(AppError::Conflict(message)) => Redirect::to(&home_href(
            "dine_in",
            Some(table_id),
            Some(&staff_message(&message)),
            None,
            None,
        ))
        .into_response(),
        Err(e) => super::server_error("counter entry placement failed", &e),
    }
}

/// The register's line-edit form (RP-10): one cart
/// line's new quantity; 0 removes the line.
#[derive(Debug, Deserialize)]
pub struct LineForm {
    /// "dine_in" or "takeout".
    pub mode: String,
    /// The dine-in table (dine-in mode).
    pub table_id: Option<i64>,
    /// The cart line to change.
    pub line_id: i64,
    /// The new quantity (0 removes the line).
    pub quantity: i32,
}

/// POST /admin/counter-entry/line — changes one working
/// cart line's quantity, or removes the line at
/// quantity 0 (RP-10). The write is the customer cart's
/// own: `cart_repository::set_quantity` under the owner
/// predicate, with the shared 20 cap — the same rule
/// the phone's /cart/line applies. A frozen dine-in
/// session refuses, exactly like Discard (CR-23): the
/// cart is shared with the customer's phone behind a
/// requested bill.
pub async fn update_line(
    State(pool): State<PgPool>,
    CurrentStaff(staff): CurrentStaff,
    Form(form): Form<LineForm>,
) -> Response {
    if let Some(response) = gate(&pool, staff.id).await {
        return response;
    }
    let mode = if form.mode == "takeout" {
        "takeout"
    } else {
        "dine_in"
    };
    let (owner, session) = match resolve_owner(&pool, staff.id, mode, form.table_id).await {
        Ok(Some(pair)) => pair,
        Ok(None) => {
            return Redirect::to(&home_href(
                mode,
                None,
                Some("Choose a table first."),
                None,
                None,
            ))
            .into_response();
        }
        Err(AppError::Conflict(message)) => {
            return Redirect::to(&home_href(
                mode,
                None,
                Some(&staff_message(&message)),
                None,
                None,
            ))
            .into_response();
        }
        Err(e) => return super::server_error("register session load failed", &e),
    };
    if let Some(session) = &session
        && session.status != "open"
    {
        return Redirect::to(&home_href(
            mode,
            form.table_id,
            Some(&staff_message(CUSTOMER_SESSION_FROZEN_MESSAGE)),
            None,
            None,
        ))
        .into_response();
    }
    match cart_repository::set_quantity(&pool, &owner, form.line_id, form.quantity).await {
        Ok(()) => Redirect::to(&home_href(mode, form.table_id, None, None, None)).into_response(),
        Err(e) => super::server_error("register line update failed", &e),
    }
}

/// POST /admin/counter-entry/discard — empties the
/// working cart without placing anything.
pub async fn discard(
    State(pool): State<PgPool>,
    CurrentStaff(staff): CurrentStaff,
    Form(form): Form<PlaceForm>,
) -> Response {
    if let Some(response) = gate(&pool, staff.id).await {
        return response;
    }
    let mode = if form.mode == "takeout" {
        "takeout"
    } else {
        "dine_in"
    };
    let (owner, session) = match resolve_owner(&pool, staff.id, mode, form.table_id).await {
        Ok(Some(pair)) => pair,
        Ok(None) => {
            return Redirect::to(&home_href(mode, None, None, None, None)).into_response();
        }
        Err(AppError::Conflict(message)) => {
            return Redirect::to(&home_href(
                mode,
                None,
                Some(&staff_message(&message)),
                None,
                None,
            ))
            .into_response();
        }
        Err(e) => return super::server_error("register session load failed", &e),
    };
    // A frozen session's cart is shared with the
    // customer's phone (CR-23): discarding it from the
    // register would empty the cart behind a bill that
    // was already requested. The register refuses, with
    // the frozen refusal's staff wording; the template
    // also hides the button while frozen.
    if let Some(session) = &session
        && session.status != "open"
    {
        return Redirect::to(&home_href(
            mode,
            form.table_id,
            Some(&staff_message(CUSTOMER_SESSION_FROZEN_MESSAGE)),
            None,
            None,
        ))
        .into_response();
    }
    match cart_repository::clear(&pool, &owner).await {
        Ok(()) => Redirect::to(&home_href(mode, form.table_id, None, None, None)).into_response(),
        Err(e) => super::server_error("register discard failed", &e),
    }
}
