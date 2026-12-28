//! Dine-in customer flow: QR entry, menu, item/option
//! picker, the shared cart, placement and the sitting's
//! order history. Japanese by default; the session toggle
//! switches the UI text and item names to English.

use axum::Form;
use axum::extract::{Path, Query, State};
use axum::http::HeaderMap;
use axum::response::{IntoResponse, Redirect, Response};
use serde::Deserialize;
use sqlx::PgPool;
use tower_sessions::Session;

use super::access::{self, Attempt, Right};
use super::{
    TableContext, error_response_chrome, fragment, fragment_response, is_en, is_hx, reorder_lines,
    set_flash_message, table_view_context, take_flash_message, tax_summary_rows, toggle_return,
};
use crate::controllers::render;
use crate::customer_text::{
    UiText, dine_in_status_label, display_description, display_name, localize_message,
    status_label, tax_note, texts,
};
use crate::error::AppError;
use crate::image_paths;
use crate::messages::{
    CUSTOMER_NO_TABLE_SESSION_MESSAGE, CUSTOMER_SESSION_FROZEN_MESSAGE,
    CUSTOMER_VISIT_ENDED_MESSAGE,
};
use crate::pricing::display_price;
use crate::repositories::cart_repository::{self, CartOwner};
use crate::repositories::table_phone_repository::{self as phones, RefusedKind};
use crate::repositories::table_session_repository;
use crate::repositories::{
    menu_repository, options_repository, order_repository, staff_call_repository,
};
use crate::services::ordering_service::{self, cart_signature, cart_totals};
use crate::services::tables_admin::token_hash;
use crate::session::{
    SESSION_LANG, SESSION_TABLE_PHONE_ID, SESSION_TABLE_SESSION_ID, SESSION_TABLE_TOKEN_HASH,
};
use crate::views::customer::FrozenBanner;
use crate::views::customer::dinein::{
    CallStaffBlockTemplate, CartBadgeTemplate, CartBarTemplate, CartBarView, CartLineView,
    CartLinesTemplate, CartSummaryTemplate, CartTemplate, CartToastTemplate, ItemTagsView,
    ItemTemplate, MenuFiltersView, MenuGroup, MenuListItem, MenuTemplate, OptionGroupView,
    OptionValueView, OrdersRoundsTemplate, OrdersTemplate, RecentOrderView, RoundStep, RoundView,
};
use crate::views::jst_text;

/// The QR entry point: resolves the token, opens or joins
/// the table's session, binds it to this phone, and goes to
/// the menu. A bad or inactive table gets the polite refusal.
/// The binding records the scanned token's fingerprint
/// beside the session ID (RP-06), so a later regeneration
/// evicts this phone at its next request.
///
/// KR-1 (spec §15.4): a phone whose visit to this table ended
/// earlier on the business date neither opens nor joins a visit
/// here (C-04c, a `join_refused` event), and a phone staff removed
/// from the open visit stays out of it. Every other phone joins as
/// the visit's next Phone n (or keeps its number on a rescan).
pub async fn entry(
    State(pool): State<PgPool>,
    session: Session,
    Path(token): Path<String>,
) -> Response {
    let table = match ordering_service::resolve_table(&pool, &token).await {
        Ok(table) => table,
        Err(AppError::Conflict(message)) => {
            return error_response_chrome(
                &pool,
                message,
                is_en(&session).await,
                axum::http::StatusCode::OK,
            )
            .await;
        }
        Err(e) => return server_error("table resolution failed", &e, is_en(&session).await),
    };
    match entry_refused(&pool, &session, &table).await {
        Ok(false) => {}
        Ok(true) => return Redirect::to(access::VISIT_ENDED_PATH).into_response(),
        Err(e) => return super::context_failed(&session, &e).await,
    }
    let table_session = match ordering_service::open_table_session(&pool, table.id).await {
        Ok(table_session) => table_session,
        Err(e) => return server_error("table session open failed", &e, is_en(&session).await),
    };
    let phone = match access::phone_for(&pool, &session, &table_session).await {
        Ok(phone) => phone,
        Err(e) => return server_error("table phone join failed", &e, is_en(&session).await),
    };
    let _ = session
        .insert(SESSION_TABLE_SESSION_ID, table_session.id)
        .await;
    let _ = session
        .insert(SESSION_TABLE_TOKEN_HASH, token_hash(&token))
        .await;
    let _ = session.insert(SESSION_TABLE_PHONE_ID, phone.id).await;
    Redirect::to("/menu").into_response()
}

/// The entry's refusal (KR-1): true, with the refusal recorded,
/// when this phone's visit to the table ended today (TQ-1 (a)) or
/// staff removed it from the table's open visit. Nothing is opened
/// or joined.
async fn entry_refused(
    pool: &PgPool,
    session: &Session,
    table: &crate::models::table::DiningTable,
) -> Result<bool, AppError> {
    access::note_closed_binding(pool, session).await?;
    let live = table_session_repository::find_live_by_table(pool, table.id).await?;
    let refused = access::ended_today(pool, session, table).await?
        || match &live {
            Some(open) => access::removed_from(pool, session, open).await?,
            None => false,
        };
    if refused {
        phones::record_refused(
            pool,
            table.branch_id,
            table.id,
            live.as_ref().map(|open| open.id),
            RefusedKind::Join,
        )
        .await;
    }
    Ok(refused)
}

/// GET /visit-ended (C-04c, KR-1): where a phone lands once its
/// right to the table's visit ended. A plain page: it needs no
/// binding and changes nothing.
pub async fn visit_ended(State(pool): State<PgPool>, session: Session) -> Response {
    let en = is_en(&session).await;
    let chrome = super::customer_chrome(&pool, en).await;
    render(crate::views::customer::dinein::VisitEndedTemplate {
        asset_version: crate::asset_fingerprint().to_string(),
        en,
        t: texts(en),
        shop_name: chrome.shop_name,
        takeout_on: chrome.takeout_on,
    })
}

/// The language toggle form.
#[derive(Deserialize)]
pub struct LangForm {
    /// "ja" or "en".
    pub lang: String,
    /// The page to return to (C-05): the layouts' script
    /// fills it with the current path; validated against
    /// the front's own pages before use, never trusted.
    pub next: Option<String>,
}

/// Sets the guest language (remembered for a year in the
/// `guest_lang` cookie, UX-G10) and returns to the
/// page the customer was on (C-05; the menu when the
/// return path is missing or not one of this front's
/// pages - see toggle_return).
pub async fn set_lang(session: Session, Form(form): Form<LangForm>) -> Response {
    let lang = if form.lang == "en" { "en" } else { "ja" };
    let _ = session.insert(SESSION_LANG, lang).await;
    let mut response = Redirect::to(&toggle_return(form.next.as_deref(), false)).into_response();
    crate::guest_lang::remember(&mut response, lang == "en");
    response
}

/// The phone-right check of a changing handler (KR-1): the
/// context while this phone holds its right to the bound, unclosed
/// visit; otherwise the answer to send — C-04c once the right
/// ended (the visit closed, or staff removed the phone), the
/// rescan refusal when there is no usable binding.
#[allow(clippy::result_large_err)]
async fn guarded(
    pool: &PgPool,
    session: &Session,
    attempt: Attempt,
    hx: bool,
) -> Result<TableContext, Response> {
    match access::table_right(pool, session, attempt).await {
        Ok(Right::Allowed(ctx)) => Ok(*ctx),
        Ok(Right::Ended) => Err(access::ended_response(hx)),
        Ok(Right::Rescan) => Err(no_context_response(pool, session).await),
        Err(e) => Err(super::context_failed(session, &e).await),
    }
}

/// The refusal response for a phone with no table binding.
async fn no_context_response(pool: &PgPool, session: &Session) -> Response {
    error_response_chrome(
        pool,
        CUSTOMER_NO_TABLE_SESSION_MESSAGE.to_string(),
        is_en(session).await,
        axum::http::StatusCode::OK,
    )
    .await
}

/// The shared cart's lines and totals for the layout badge
/// and pages.
async fn cart_lines(
    pool: &PgPool,
    ctx: &TableContext,
) -> Result<Vec<crate::models::ordering::CartLineWithOptions>, AppError> {
    cart_repository::list_lines(pool, &CartOwner::TableSession(ctx.table_session.id)).await
}

/// Builds one menu card (shared with the takeout front,
/// which passes the Japanese texts): image, tax note,
/// options flag and highlight badge. `mode` is where the
/// page's orders are consumed, so the tax note shows the
/// rate the item will actually be taxed at.
pub fn menu_card(
    item: &crate::models::menu::MenuItem,
    en: bool,
    t: &UiText,
    mode: &str,
    option_item_ids: &[i64],
    unavailable: bool,
) -> MenuListItem {
    MenuListItem {
        id: item.id,
        name: display_name(&item.name, &item.name_en, en).to_string(),
        search_name: match item.name_en.as_deref() {
            Some(en_name) if !en_name.trim().is_empty() => {
                format!("{} {}", item.name, en_name)
            }
            _ => item.name.clone(),
        },
        description: display_description(&item.description, &item.description_en, en).to_string(),
        price_text: display_price(item.price_yen),
        sold_out: item.effectively_sold_out(),
        unavailable,
        image_src: match &item.image_path {
            Some(path) => image_paths::thumb_path(path),
            None => "/assets/images/no-image.svg".to_string(),
        },
        image_srcset: item
            .image_path
            .as_deref()
            .map(crate::services::image_upload::card_srcset)
            .unwrap_or_default(),
        tax_note: tax_note(item.effective_rate(mode), t),
        card_tax_text: crate::customer_text::card_tax(item.effective_rate(mode), t),
        has_options: option_item_ids.contains(&item.id),
        highlight_label: match item.highlight.as_str() {
            "popular" => t.popular.to_string(),
            "recommended" => t.recommended.to_string(),
            _ => String::new(),
        },
        tags_attr: crate::models::menu::ordered_tags(&item.diet_tags).join(" "),
        allergens_checked: item.allergens_checked,
        tag_icons: card_icons(item, t).into_iter().take(CARD_ICONS).collect(),
        tag_more: card_icons(item, t).len().saturating_sub(CARD_ICONS),
    }
}

/// Icons a card shows before "+n" (README §1.7).
const CARD_ICONS: usize = 4;

/// A card's icons in the fixed order (UX-G2). An item whose
/// allergens are not checked shows no allergen icon: the card
/// says "ask staff" instead (UQ5-6); its dietary icons stay.
fn card_icons(item: &crate::models::menu::MenuItem, t: &UiText) -> Vec<(String, String)> {
    crate::models::menu::ordered_tags(&item.diet_tags)
        .into_iter()
        .filter(|code| item.allergens_checked || !crate::models::menu::is_allergen(code))
        .map(|code| {
            let label = t.tag_label(&code).to_string();
            (code, label)
        })
        .collect()
}

/// The menu's chip row and legend (UX-G2, UQ5-7 (a)): a
/// Vegetarian chip when any item is vegetarian, then one
/// "No {allergen}" chip per allergen present on the menu, in
/// the fixed order. No spicy chip.
pub fn menu_filters(items: &[crate::models::menu::MenuItem], t: &UiText) -> MenuFiltersView {
    use crate::models::menu::{ALLERGEN_TAGS, DIETARY_TAGS};
    let has = |code: &str| {
        items
            .iter()
            .any(|item| item.diet_tags.iter().any(|tag| tag == code))
    };
    let mut chips = Vec::new();
    if has("vegetarian") {
        chips.push(("vegetarian".to_string(), t.tag_vegetarian.to_string()));
    }
    for code in ALLERGEN_TAGS.iter().filter(|code| has(code)) {
        chips.push((
            format!("no-{code}"),
            t.tags_chip_no.replacen("{}", t.tag_label(code), 1),
        ));
    }
    MenuFiltersView {
        show: items.iter().any(|item| !item.diet_tags.is_empty()),
        chips,
        legend: ALLERGEN_TAGS
            .iter()
            .chain(DIETARY_TAGS.iter())
            .map(|code| (code.to_string(), t.tag_label(code).to_string()))
            .collect(),
    }
}

/// The item page's tag list (UX-G2, C06-A6). Allergens show
/// only once checked (UQ5-6).
pub fn item_tags(item: &crate::models::menu::MenuItem, t: &UiText) -> ItemTagsView {
    let rows = card_icons(item, t);
    ItemTagsView {
        has_allergen: rows
            .iter()
            .any(|(code, _)| crate::models::menu::is_allergen(code)),
        rows,
        checked: item.allergens_checked,
    }
}

/// The bottom cart bar's data (shared with takeout).
pub fn cart_bar(count: i32, total: i64, href: &str, t: &UiText) -> CartBarView {
    CartBarView {
        count,
        total_text: display_price(total),
        href: href.to_string(),
        view_label: t.view_cart.to_string(),
        signature: String::new(),
    }
}

/// The dine-in cart bar: [`cart_bar`] carrying the shared
/// cart's signature (UX-G5), so an answer to this phone's own
/// change updates what the refresh compares against.
fn table_cart_bar(
    lines: &[crate::models::ordering::CartLineWithOptions],
    t: &UiText,
) -> CartBarView {
    let (count, total) = cart_totals(lines);
    let mut bar = cart_bar(count, total, "/cart", t);
    bar.signature = cart_signature(lines);
    bar
}

/// The quick-add answer for htmx submits: an out-of-band
/// toast when the cart grew, plus the badge and bottom-bar
/// swaps. A refused add (`refusal`, GBUG-4) answers with the
/// reason in the toast's refusal form and the
/// `HX-Trigger: cart-refused` header, so the item modal
/// stays open and shows it; the badge and bar still swap,
/// unchanged.
async fn add_answer(
    pool: &PgPool,
    ctx: &TableContext,
    en: bool,
    item_id: i64,
    prev_count: i32,
    refusal: Option<&str>,
) -> Response {
    let added = refusal.is_none();
    let lines = match cart_lines(pool, ctx).await {
        Ok(lines) => lines,
        Err(e) => return server_error("cart load failed", &e, en),
    };
    let (count, _) = cart_totals(&lines);
    let t = texts(en);
    let mut body = String::new();
    if added && count > prev_count {
        let name = match menu_repository::find_item(pool, item_id).await {
            Ok(Some(item)) => display_name(&item.name, &item.name_en, en).to_string(),
            _ => String::new(),
        };
        body.push_str(&fragment(CartToastTemplate {
            close_label: t.close_label.to_string(),
            message: t.added_to_cart.replace("{}", &name),
            refused: false,
        }));
    }
    if let Some(message) = refusal {
        body.push_str(&fragment(CartToastTemplate {
            close_label: t.close_label.to_string(),
            message: localize_message(message, en).to_string(),
            refused: true,
        }));
    }
    body.push_str(&fragment(CartBadgeTemplate { count, oob: true }));
    body.push_str(&fragment(CartBarTemplate {
        bar: table_cart_bar(&lines, &t),
        oob: true,
    }));
    super::refused_add_header(fragment_response(body), refusal.is_some())
}

/// Builds the item pages' option-group views (W5
/// selection rules), shared by the dine-in and takeout
/// fronts: single groups render radios (with a pre-checked
/// first value when required, or a "None" radio when
/// optional), multi groups render checkboxes bounded by
/// the group's limits with a hint line. A refused add's
/// echo keeps the customer's picks on every kind.
pub fn option_group_views(
    groups: Vec<crate::models::options::OptionGroupWithValues>,
    en: bool,
    echo: Option<&super::ItemEcho>,
) -> Vec<OptionGroupView> {
    let t = texts(en);
    groups
        .into_iter()
        .filter(|g| !g.values.is_empty())
        .map(|group| {
            let (min, max) = group.group.effective_bounds(group.is_required);
            let multi = group.group.is_multi();
            let chosen_here: Vec<i64> = group
                .values
                .iter()
                .map(|v| v.id)
                .filter(|id| echo.is_some_and(|e| e.chosen.contains(id)))
                .collect();
            OptionGroupView {
                id: group.group.id,
                name: display_name(&group.group.name, &group.group.name_en, en).to_string(),
                multi,
                required: group.is_required,
                marker: if group.is_required {
                    t.option_required.to_string()
                } else {
                    t.option_optional.to_string()
                },
                hint: if multi {
                    crate::customer_text::option_bounds_hint(en, min, max)
                } else {
                    String::new()
                },
                none_checked: !multi && !group.is_required && chosen_here.is_empty(),
                values: group
                    .values
                    .iter()
                    .enumerate()
                    .map(|(idx, value)| OptionValueView {
                        id: value.id,
                        name: display_name(&value.name, &value.name_en, en).to_string(),
                        delta_yen: value.price_delta_yen,
                        delta_text: if value.price_delta_yen > 0 {
                            format!("+{}", display_price(value.price_delta_yen))
                        } else if value.price_delta_yen < 0 {
                            format!("\u{2212}{}", display_price(-value.price_delta_yen))
                        } else {
                            String::new()
                        },
                        checked: if multi {
                            chosen_here.contains(&value.id)
                        } else if chosen_here.is_empty() {
                            group.is_required && idx == 0
                        } else {
                            chosen_here.contains(&value.id)
                        },
                    })
                    .collect(),
            }
        })
        .collect()
}

/// Whether an item is outside its availability window at
/// JST now (W5), resolved against its category and parent
/// category from the already-loaded category list.
pub fn item_unavailable(
    item: &crate::models::menu::MenuItem,
    categories: &[crate::models::menu::MenuCategory],
    now: chrono::DateTime<chrono::FixedOffset>,
) -> bool {
    let Some(category) = categories.iter().find(|c| c.id == item.category_id) else {
        return false;
    };
    let parent = category
        .parent_id
        .and_then(|pid| categories.iter().find(|c| c.id == pid));
    menu_repository::availability_at(item, category, parent, now)
        == menu_repository::Availability::OutOfWindow
}

/// The menu page: active categories and items in order,
/// sold-out items shown but not orderable.
pub async fn menu(State(pool): State<PgPool>, session: Session) -> Response {
    let Some(ctx) = (match table_view_context(&pool, &session).await {
        Ok(ctx) => ctx,
        Err(e) => return super::context_failed(&session, &e).await,
    }) else {
        return no_context_response(&pool, &session).await;
    };
    let en = is_en(&session).await;
    let categories =
        match menu_repository::list_categories(&pool, ctx.table_session.branch_id).await {
            Ok(categories) => categories,
            Err(e) => return server_error("menu category load failed", &e, en),
        };
    let items = match menu_repository::list_active_items(&pool, ctx.table_session.branch_id).await {
        Ok(items) => items,
        Err(e) => return server_error("menu item load failed", &e, en),
    };
    let lines = match cart_lines(&pool, &ctx).await {
        Ok(lines) => lines,
        Err(e) => return server_error("cart load failed", &e, en),
    };
    let (cart_count, _) = cart_totals(&lines);
    let t = texts(en);
    let option_item_ids = match options_repository::item_ids_with_options(&pool).await {
        Ok(ids) => ids,
        Err(e) => return server_error("menu option index load failed", &e, en),
    };

    // Hierarchy (W5): top-level sections carry their own
    // items first, then one subsection per subcategory.
    // A subcategory whose parent is inactive never
    // appears: the parent's state hides the subtree.
    let now = crate::models::jst::jst_now();
    let mut groups: Vec<MenuGroup> = Vec::new();
    for category in categories
        .iter()
        .filter(|c| c.is_active && c.parent_id.is_none())
    {
        let group_items: Vec<MenuListItem> = items
            .iter()
            .filter(|i| i.category_id == category.id)
            .map(|item| {
                menu_card(
                    item,
                    en,
                    &t,
                    crate::models::tax::MODE_EAT_IN,
                    &option_item_ids,
                    item_unavailable(item, &categories, now),
                )
            })
            .collect();
        let mut subgroups: Vec<MenuGroup> = Vec::new();
        for child in categories
            .iter()
            .filter(|c| c.is_active && c.parent_id == Some(category.id))
        {
            let child_items: Vec<MenuListItem> = items
                .iter()
                .filter(|i| i.category_id == child.id)
                .map(|item| {
                    menu_card(
                        item,
                        en,
                        &t,
                        crate::models::tax::MODE_EAT_IN,
                        &option_item_ids,
                        item_unavailable(item, &categories, now),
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
        if !group_items.is_empty() || !subgroups.is_empty() {
            groups.push(MenuGroup {
                id: category.id,
                name: display_name(&category.name, &category.name_en, en).to_string(),
                items: group_items,
                subgroups,
            });
        }
    }

    // The popular rail: the menu's highlight-flagged
    // items (popular first, then recommended, in menu
    // order), as cards above the category groups.
    let mut popular_items: Vec<MenuListItem> = Vec::new();
    for flag in ["popular", "recommended"] {
        for item in items.iter().filter(|i| i.highlight == flag) {
            popular_items.push(menu_card(
                item,
                en,
                &t,
                crate::models::tax::MODE_EAT_IN,
                &option_item_ids,
                item_unavailable(item, &categories, now),
            ));
        }
    }

    // The recently-ordered rail: this sitting's own rounds,
    // newest items first, only items still on the menu.
    // One query (D7) brings the session's ordered item IDs
    // in rail order; the menu list filters and names them.
    let mut recent_orders: Vec<RecentOrderView> = Vec::new();
    if let Ok(item_ids) = order_repository::recent_item_ids(&pool, ctx.table_session.id).await {
        for item_id in item_ids {
            if let Some(item) = items.iter().find(|i| i.id == item_id) {
                recent_orders.push(RecentOrderView {
                    id: item_id,
                    name: display_name(&item.name, &item.name_en, en).to_string(),
                });
            }
        }
    }
    recent_orders.truncate(8);
    let call_reasons = staff_call_repository::open_call_reasons(&pool, ctx.table_session.id)
        .await
        .unwrap_or(None);
    let call_active = call_reasons.is_some();
    let call_reasons = call_reasons.unwrap_or_default();

    let bar = table_cart_bar(&lines, &t);
    let banner = FrozenBanner::for_session(
        &ctx.table_session.status,
        ctx.table_session.bill_started_by,
        &t,
    );
    let filters = menu_filters(&items, &t);
    render(MenuTemplate {
        filters,
        asset_version: crate::asset_fingerprint().to_string(),
        en,
        t,
        table_label: ctx.table.label.clone(),
        cart_count,
        groups,
        notices: super::menu_notices(&pool, en).await,
        chrome: super::customer_chrome(&pool, en).await,
        recent_orders,
        popular_items,
        bar,
        call_active,
        call_reasons: call_reasons.clone(),
        flash: take_flash_message(&session).await,
        // PD-1: a requested bill freezes ordering; the menu
        // says so instead of offering add buttons that would
        // only be refused.
        frozen: ctx.table_session.status != "open",
        banner,
    })
}

/// Renders the item page (shared by the GET and a refused
/// add, which keeps the customer's place).
async fn render_item(
    pool: &PgPool,
    ctx: &TableContext,
    item_id: i64,
    en: bool,
    error: Option<String>,
    echo: Option<super::ItemEcho>,
) -> Response {
    let item = match menu_repository::find_item(pool, item_id).await {
        // An item of another branch is not on this
        // table's menu (W1).
        Ok(Some(item)) if item.is_active && item.branch_id == ctx.table_session.branch_id => item,
        Ok(_) => {
            return error_response_chrome(
                pool,
                crate::messages::CUSTOMER_ITEM_UNAVAILABLE_MESSAGE.to_string(),
                en,
                axum::http::StatusCode::OK,
            )
            .await;
        }
        Err(e) => return server_error("item load failed", &e, en),
    };
    let groups = match options_repository::list_for_item(pool, item_id, true).await {
        Ok(groups) => groups,
        Err(e) => return server_error("item options load failed", &e, en),
    };
    let lines = match cart_lines(pool, ctx).await {
        Ok(lines) => lines,
        Err(e) => return server_error("cart load failed", &e, en),
    };
    let (cart_count, _) = cart_totals(&lines);
    let option_groups = option_group_views(groups, en, echo.as_ref());
    let category = menu_repository::find_category(pool, item.category_id)
        .await
        .ok()
        .flatten();
    let category_name = match &category {
        Some(category) => display_name(&category.name, &category.name_en, en).to_string(),
        None => String::new(),
    };
    // W5: an out-of-window item page shows the badge and
    // no form, exactly like sold out.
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
    let call_reasons = staff_call_repository::open_call_reasons(pool, ctx.table_session.id)
        .await
        .unwrap_or(None);
    let call_active = call_reasons.is_some();
    let call_reasons = call_reasons.unwrap_or_default();
    let rate = item.effective_rate(crate::models::tax::MODE_EAT_IN);
    let tax_amount = crate::models::tax::tax_from_inclusive(
        item.price_yen,
        rate,
        crate::models::tax::TaxRounding::configured(),
    );
    let highlight_label = match item.highlight.as_str() {
        "popular" => texts(en).popular.to_string(),
        "recommended" => texts(en).recommended.to_string(),
        _ => String::new(),
    };
    render(ItemTemplate {
        asset_version: crate::asset_fingerprint().to_string(),
        en,
        t: texts(en),
        table_label: ctx.table.label.clone(),
        cart_count,
        chrome: super::customer_chrome(pool, en).await,
        item_id: item.id,
        name: display_name(&item.name, &item.name_en, en).to_string(),
        description: display_description(&item.description, &item.description_en, en).to_string(),
        price_text: display_price(item.price_yen),
        sold_out: item.effectively_sold_out(),
        unavailable,
        option_groups,
        quantity_value: echo.as_ref().map(|e| e.quantity).unwrap_or(1),
        note_value: echo.as_ref().map(|e| e.note.clone()).unwrap_or_default(),
        error: error.map(|message| localize_message(&message, en)),
        image_src: match &item.image_path {
            Some(path) => image_paths::medium_path(path),
            None => "/assets/images/no-image.svg".to_string(),
        },
        highlight_label,
        price_yen: item.price_yen,
        tax_note: tax_note(rate, &texts(en)),
        tax_amount_text: display_price(tax_amount),
        category_id: item.category_id,
        category_name,
        bar: table_cart_bar(&lines, &texts(en)),
        call_active,
        call_reasons: call_reasons.clone(),
        tags: item_tags(&item, &texts(en)),
        banner: FrozenBanner::for_session(
            &ctx.table_session.status,
            ctx.table_session.bill_started_by,
            &texts(en),
        ),
    })
}

/// The item detail / option picker page.
pub async fn item_page(
    State(pool): State<PgPool>,
    session: Session,
    Path(item_id): Path<i64>,
) -> Response {
    let Some(ctx) = (match table_view_context(&pool, &session).await {
        Ok(ctx) => ctx,
        Err(e) => return super::context_failed(&session, &e).await,
    }) else {
        return no_context_response(&pool, &session).await;
    };
    let en = is_en(&session).await;
    render_item(&pool, &ctx, item_id, en, None, None).await
}

/// Adds one item (with its chosen options) to the shared
/// cart. The form is a map: option radios are named
/// `opt_<group_id>` and cannot be a static struct.
pub async fn add_to_cart(
    State(pool): State<PgPool>,
    session: Session,
    headers: HeaderMap,
    Path(item_id): Path<i64>,
    body: axum::body::Bytes,
) -> Response {
    // Pair-preserving parse (W5): multi-select option
    // groups repeat the opt_<group_id> field, which a
    // HashMap form would collapse.
    let form = crate::form_pairs::FormPairs::parse(&body);
    let ctx = match guarded(&pool, &session, Attempt::Add, is_hx(&headers)).await {
        Ok(ctx) => ctx,
        Err(response) => return response,
    };
    let en = is_en(&session).await;
    // A non-numeric quantity is a validation error, never a
    // silent 1: parsing to 0 drops into the service's range
    // check, which answers with the standard quantity
    // message. A missing field defaults to 1.
    let quantity: i32 = match form.get("quantity") {
        None => 1,
        Some(v) => v.parse().unwrap_or(0),
    };
    let chosen: Vec<i64> = form.option_value_ids();
    let note = form.get("note");
    // The echo a refused add hands back to the page (U8).
    let echo = super::ItemEcho {
        quantity,
        note: note.unwrap_or_default().to_string(),
        chosen: chosen.clone(),
    };
    if ctx.table_session.status != "open" {
        if is_hx(&headers) {
            return super::refused_add_header(
                fragment(CartToastTemplate {
                    close_label: texts(en).close_label.to_string(),
                    message: localize_message(CUSTOMER_SESSION_FROZEN_MESSAGE, en).to_string(),
                    refused: true,
                })
                .into_response(),
                true,
            );
        }
        return render_item(
            &pool,
            &ctx,
            item_id,
            en,
            Some(CUSTOMER_SESSION_FROZEN_MESSAGE.to_string()),
            Some(echo),
        )
        .await;
    }
    let prev_count = cart_lines(&pool, &ctx)
        .await
        .map(|lines| cart_totals(&lines).0)
        .unwrap_or(0);
    match ordering_service::add_to_cart(
        &pool,
        &CartOwner::TableSession(ctx.table_session.id),
        item_id,
        quantity,
        note,
        &chosen,
    )
    .await
    {
        Ok(()) => {
            if is_hx(&headers) {
                add_answer(&pool, &ctx, en, item_id, prev_count, None).await
            } else {
                let name = match menu_repository::find_item(&pool, item_id).await {
                    Ok(Some(item)) => display_name(&item.name, &item.name_en, en).to_string(),
                    _ => String::new(),
                };
                set_flash_message(&session, texts(en).added_to_cart.replace("{}", &name)).await;
                Redirect::to("/menu").into_response()
            }
        }
        Err(AppError::Conflict(message)) => {
            if is_hx(&headers) {
                add_answer(&pool, &ctx, en, item_id, prev_count, Some(&message)).await
            } else {
                render_item(&pool, &ctx, item_id, en, Some(message), Some(echo)).await
            }
        }
        Err(e) => server_error("add to cart failed", &e, en),
    }
}

/// Builds the cart page (shared by the GET and a refused
/// placement).
#[allow(clippy::result_large_err)]
async fn build_cart(
    pool: &PgPool,
    ctx: &TableContext,
    en: bool,
    error: Option<String>,
) -> Result<CartTemplate, Response> {
    let lines = match cart_lines(pool, ctx).await {
        Ok(lines) => lines,
        Err(e) => return Err(server_error("cart load failed", &e, en)),
    };
    let (cart_count, total) = cart_totals(&lines);
    let views = lines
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
        })
        .collect();
    let frozen = ctx.table_session.status != "open";
    let t = texts(en);
    let review_title = if cart_count == 1 {
        t.review_title_one.to_string()
    } else {
        t.review_title_many
            .replacen("{}", &cart_count.to_string(), 1)
    };
    Ok(CartTemplate {
        asset_version: crate::asset_fingerprint().to_string(),
        en,
        t: texts(en),
        table_label: ctx.table.label.clone(),
        cart_count,
        chrome: super::customer_chrome(pool, en).await,
        lines: views,
        total_text: display_price(total),
        tax_rows: tax_summary_rows(&lines),
        error: error.map(|message| localize_message(&message, en)),
        frozen,
        banner: FrozenBanner::for_session(
            &ctx.table_session.status,
            ctx.table_session.bill_started_by,
            &t,
        ),
        signature: cart_signature(&lines),
        review_title,
    })
}

/// Renders the cart page.
async fn render_cart(
    pool: &PgPool,
    ctx: &TableContext,
    en: bool,
    error: Option<String>,
) -> Response {
    match build_cart(pool, ctx, en, error).await {
        Ok(template) => render(template),
        Err(response) => response,
    }
}

/// The HX answer for a cart line update (the postback
/// build): the rebuilt lines region plus the header
/// badge and the cart bar, refreshed out of band in the
/// add-to-cart answer's composition.
async fn cart_lines_answer(
    pool: &PgPool,
    ctx: &TableContext,
    en: bool,
    error: Option<String>,
) -> Response {
    match build_cart(pool, ctx, en, error).await {
        Ok(template) => {
            let t = texts(en);
            let (count, _) = (template.cart_count, ());
            let lines = cart_lines(pool, ctx).await.unwrap_or_default();
            let mut body = fragment(CartLinesTemplate::from_page(&template));
            body.push_str(&fragment(CartBadgeTemplate { count, oob: true }));
            body.push_str(&fragment(CartBarTemplate {
                bar: table_cart_bar(&lines, &t),
                oob: true,
            }));
            fragment_response(body)
        }
        Err(response) => response,
    }
}

/// The shared cart page.
pub async fn cart_page(State(pool): State<PgPool>, session: Session) -> Response {
    let Some(ctx) = (match table_view_context(&pool, &session).await {
        Ok(ctx) => ctx,
        Err(e) => return super::context_failed(&session, &e).await,
    }) else {
        return no_context_response(&pool, &session).await;
    };
    let en = is_en(&session).await;
    render_cart(&pool, &ctx, en, None).await
}

/// GET /cart/summary (UX-G5): the shared cart's bar and
/// signature for the 15 s refresh. Read-only, and bound to
/// the table session like `/cart` (a phone without one gets
/// the same refusal). A frozen session says so, and the
/// phone stops asking.
pub async fn cart_summary(State(pool): State<PgPool>, session: Session) -> Response {
    // The 15 s poll: once this phone's right ended, htmx's
    // stop-polling answer (KR-1), never a page swapped into the
    // bar; reads are never recorded as refused attempts.
    let ctx = match access::table_right(&pool, &session, Attempt::Read).await {
        Ok(Right::Allowed(ctx)) => *ctx,
        Ok(Right::Ended) => return access::stop_polling(),
        Ok(Right::Rescan) => return no_context_response(&pool, &session).await,
        Err(e) => return super::context_failed(&session, &e).await,
    };
    let en = is_en(&session).await;
    let lines = match cart_lines(&pool, &ctx).await {
        Ok(lines) => lines,
        Err(e) => return server_error("cart summary load failed", &e, en),
    };
    fragment_response(fragment(CartSummaryTemplate {
        bar: table_cart_bar(&lines, &texts(en)),
        frozen: ctx.table_session.status != "open",
    }))
}

/// The quantity-update form on the cart page.
#[derive(Deserialize)]
pub struct LineQuantityForm {
    /// The cart line to change.
    pub line_id: i64,
    /// The new quantity (0 removes the line).
    #[serde(default, deserialize_with = "super::empty_as_none_i32")]
    pub quantity: Option<i32>,
}

/// Changes one cart line's quantity (0 removes it) and
/// returns to the cart.
pub async fn update_line(
    State(pool): State<PgPool>,
    session: Session,
    headers: HeaderMap,
    Form(form): Form<LineQuantityForm>,
) -> Response {
    let hx = is_hx(&headers);
    let ctx = match guarded(&pool, &session, Attempt::Add, hx).await {
        Ok(ctx) => ctx,
        Err(response) => return response,
    };
    if ctx.table_session.status != "open" {
        let en = is_en(&session).await;
        if hx {
            return cart_lines_answer(
                &pool,
                &ctx,
                en,
                Some(CUSTOMER_SESSION_FROZEN_MESSAGE.to_string()),
            )
            .await;
        }
        return render_cart(
            &pool,
            &ctx,
            en,
            Some(CUSTOMER_SESSION_FROZEN_MESSAGE.to_string()),
        )
        .await;
    }
    let Some(quantity) = form.quantity else {
        return Redirect::to("/cart").into_response();
    };
    match cart_repository::set_quantity(
        &pool,
        &CartOwner::TableSession(ctx.table_session.id),
        form.line_id,
        quantity,
    )
    .await
    {
        Ok(()) => {
            if hx {
                let en = is_en(&session).await;
                cart_lines_answer(&pool, &ctx, en, None).await
            } else {
                Redirect::to("/cart").into_response()
            }
        }
        Err(e) => server_error("cart update failed", &e, is_en(&session).await),
    }
}

/// Places the order: the service transaction inserts the
/// order, its lines and its print jobs atomically. Success
/// lands on the history page with a confirmation banner.
/// The review sheet (UX-G4) sends the cart signature it was
/// rendered with; a cart changed since then places nothing
/// (UQ-3 (a)). A post without one (no JavaScript, the plain
/// Place order form) places the cart as it stands.
pub async fn place_order(
    State(pool): State<PgPool>,
    session: Session,
    body: axum::body::Bytes,
) -> Response {
    let form = crate::form_pairs::FormPairs::parse(&body);
    let expected = form
        .get("cart_signature")
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_string);
    let ctx = match guarded(&pool, &session, Attempt::Order, false).await {
        Ok(ctx) => ctx,
        Err(response) => return response,
    };
    match ordering_service::place_dine_in_order(
        &pool,
        ctx.table_session.id,
        None,
        ctx.phone.as_ref().map(|phone| phone.id),
        expected.as_deref(),
    )
    .await
    {
        Ok(order_id) => Redirect::to(&format!("/orders?placed={order_id}")).into_response(),
        // KR-1: staff removed this phone between the check and the
        // placement transaction; the removal wins.
        Err(AppError::Conflict(message)) if message == CUSTOMER_VISIT_ENDED_MESSAGE => {
            phones::record_refused(
                &pool,
                ctx.table_session.branch_id,
                ctx.table_session.table_id,
                Some(ctx.table_session.id),
                RefusedKind::Order,
            )
            .await;
            access::ended_response(false)
        }
        Err(AppError::Conflict(message)) => {
            let en = is_en(&session).await;
            render_cart(&pool, &ctx, en, Some(message)).await
        }
        Err(e) => server_error("order placement failed", &e, is_en(&session).await),
    }
}

/// Query of the history page: the just-placed order, if any.
#[derive(Deserialize)]
pub struct OrdersQuery {
    /// Present as ?placed=ID right after a placement.
    #[serde(default, deserialize_with = "super::empty_as_none_i64")]
    pub placed: Option<i64>,
    /// Present as ?reorder=added|partial after a reorder.
    pub reorder: Option<String>,
}

/// The sitting's order history with live statuses.
pub async fn orders_page(
    State(pool): State<PgPool>,
    session: Session,
    headers: axum::http::HeaderMap,
    Query(query): Query<OrdersQuery>,
) -> Response {
    let ctx = match access::table_right(&pool, &session, Attempt::Read).await {
        Ok(Right::Allowed(ctx)) => *ctx,
        Ok(Right::Ended) => return access::ended_response(is_hx(&headers)),
        Ok(Right::Rescan) => {
            if is_hx(&headers) {
                return super::hx_navigate("/orders");
            }
            return no_context_response(&pool, &session).await;
        }
        Err(e) => return super::context_failed(&session, &e).await,
    };
    let en = is_en(&session).await;
    let orders = match order_repository::list_for_table_session(&pool, ctx.table_session.id).await {
        Ok(orders) => orders,
        Err(e) => return server_error("order history load failed", &e, en),
    };
    let lines = match cart_lines(&pool, &ctx).await {
        Ok(lines) => lines,
        Err(e) => return server_error("cart load failed", &e, en),
    };
    let (cart_count, _) = cart_totals(&lines);
    // Every round's lines in one batch load (D9; was one
    // list_items per order).
    let order_ids: Vec<i64> = orders.iter().map(|order| order.id).collect();
    let mut items_by_order = match order_repository::list_items_for_orders(&pool, &order_ids).await
    {
        Ok(map) => map,
        Err(e) => return server_error("order lines load failed", &e, en),
    };
    // KR-1 (TQ-3): each round says who placed it.
    let order_ids: Vec<i64> = orders.iter().map(|order| order.id).collect();
    let round_phones = match phones::round_phones(&pool, &order_ids).await {
        Ok(map) => map,
        Err(e) => return server_error("round phones load failed", &e, en),
    };
    let t = texts(en);
    let mut rounds: Vec<RoundView> = Vec::new();
    let mut grand_total: i64 = 0;
    for order in &orders {
        if order.status != "cancelled" {
            grand_total += order.total_yen;
        }
        let items = items_by_order.remove(&order.id).unwrap_or_default();
        // The progression stepper: the four kitchen
        // stages, marked done/current/todo from the
        // round's status. Terminal off-path statuses
        // (cancelled, voided, awaiting payment) get no
        // stepper — their label already says it.
        let stage: Option<usize> = match order.status.as_str() {
            "placed" => Some(0),
            "cooking" | "ready" => Some(1),
            "served" | "picked_up" => Some(2),
            _ => None,
        };
        let steps: Vec<RoundStep> = match stage {
            Some(stage) => ["placed", "cooking", "served"]
                .iter()
                .enumerate()
                .map(|(index, key)| RoundStep {
                    label: status_label(key, en).to_string(),
                    state: if index < stage {
                        "done".to_string()
                    } else if index == stage {
                        "current".to_string()
                    } else {
                        "todo".to_string()
                    },
                })
                .collect(),
            None => Vec::new(),
        };
        let who_text = if order.entered_by_staff_id.is_some() {
            Some(t.round_staff_entry.to_string())
        } else {
            round_phones
                .get(&order.id)
                .copied()
                .flatten()
                .map(|n| t.fill1(t.round_phone, n))
        };
        rounds.push(RoundView {
            who_text,
            id: order.id,
            status_label: dine_in_status_label(&order.status, en).to_string(),
            time_text: jst_text(order.created_at),
            lines: items
                .iter()
                .map(|line| {
                    format!(
                        "{} ×{} — {}",
                        display_name(&line.item.name, &line.item.name_en, en),
                        line.item.quantity,
                        display_price(line.item.line_total_yen)
                    )
                })
                .collect(),
            total_text: display_price(order.total_yen),
            steps,
            reorderable: ctx.table_session.status == "open" && order.status != "cancelled",
        });
    }
    let call_reasons = staff_call_repository::open_call_reasons(&pool, ctx.table_session.id)
        .await
        .unwrap_or(None);
    let call_active = call_reasons.is_some();
    let call_reasons = call_reasons.unwrap_or_default();
    let template = OrdersTemplate {
        asset_version: crate::asset_fingerprint().to_string(),
        en,
        t: texts(en),
        table_label: ctx.table.label.clone(),
        cart_count,
        call_active,
        call_reasons: call_reasons.clone(),
        chrome: super::customer_chrome(&pool, en).await,
        placed_id: query.placed,
        reorder_notice: query.reorder.as_deref().map(|key| {
            if key == "partial" {
                texts(en).reorder_skipped.to_string()
            } else {
                texts(en).reorder_notice.to_string()
            }
        }),
        rounds,
        grand_total_text: display_price(grand_total),
    };
    if is_hx(&headers) {
        return fragment_response(fragment(OrdersRoundsTemplate::from_page(&template)));
    }
    render(template)
}

/// A plain 500 for customer-surface failures: details to the
/// log only.
fn server_error(context: &str, err: &AppError, en: bool) -> Response {
    tracing::error!("{context}: {err}");
    super::error_response(
        crate::messages::CUSTOMER_SERVER_ERROR_MESSAGE.to_string(),
        en,
        axum::http::StatusCode::INTERNAL_SERVER_ERROR,
    )
}

/// POST /orders/{id}/reorder - order-again: puts one past
/// round's lines back into the shared cart. Lines that no
/// longer resolve are skipped and reported on the history
/// page (the ?reorder=partial notice).
pub async fn reorder(
    State(pool): State<PgPool>,
    session: Session,
    Path(order_id): Path<i64>,
) -> Response {
    let ctx = match guarded(&pool, &session, Attempt::Add, false).await {
        Ok(ctx) => ctx,
        Err(response) => return response,
    };
    let order = match order_repository::find(&pool, order_id).await {
        Ok(Some(order))
            if order.table_session_id == Some(ctx.table_session.id)
                && order.kind == "dine_in"
                && order.status != "cancelled" =>
        {
            order
        }
        Ok(_) => {
            return error_response_chrome(
                &pool,
                crate::messages::CUSTOMER_ITEM_UNAVAILABLE_MESSAGE.to_string(),
                is_en(&session).await,
                axum::http::StatusCode::OK,
            )
            .await;
        }
        Err(e) => return server_error("reorder load failed", &e, is_en(&session).await),
    };
    let lines = match order_repository::list_items(&pool, order.id).await {
        Ok(lines) => lines,
        Err(e) => return server_error("reorder lines load failed", &e, is_en(&session).await),
    };
    match reorder_lines(
        &pool,
        &CartOwner::TableSession(ctx.table_session.id),
        &lines,
    )
    .await
    {
        Ok(skipped) => Redirect::to(if skipped {
            "/orders?reorder=partial"
        } else {
            "/orders?reorder=added"
        })
        .into_response(),
        Err(e) => server_error("reorder failed", &e, is_en(&session).await),
    }
}

/// The call-staff form (UX-G3): the reason button pressed.
#[derive(Deserialize)]
pub struct CallStaffForm {
    /// One of the fixed reason codes; absent on a page cached
    /// from before reasons existed (stored as `other`).
    pub reason: Option<String>,
}

/// POST /call-staff - the table-side staff call with a reason
/// (UX-G3): one open call per table session; a further reason
/// while it is open is appended to it (UQ5-5). The floor screen
/// lists it until a staff member resolves it. A reason outside
/// the fixed four is refused (400) and creates nothing.
pub async fn call_staff(
    State(pool): State<PgPool>,
    session: Session,
    headers: HeaderMap,
    Form(form): Form<CallStaffForm>,
) -> Response {
    let hx = is_hx(&headers);
    let ctx = match guarded(&pool, &session, Attempt::Action, hx).await {
        Ok(ctx) => ctx,
        Err(response) => return response,
    };
    let reason = form.reason.as_deref().map(str::trim).unwrap_or("other");
    let reason = if reason.is_empty() { "other" } else { reason };
    if !staff_call_repository::is_reason(reason) {
        let en = is_en(&session).await;
        return super::error_response(
            texts(en).call_reason_invalid.to_string(),
            en,
            axum::http::StatusCode::BAD_REQUEST,
        );
    }
    match staff_call_repository::open_call(&pool, ctx.table_session.id, reason).await {
        Ok(_) => {
            if hx {
                // The postback build (B1-17): the call is
                // placed and the block swaps to its waiting
                // state where the customer stands — no more
                // bounce to the menu from the history or
                // item pages — with the toast confirming.
                let en = is_en(&session).await;
                let t = texts(en);
                let call_reasons =
                    staff_call_repository::open_call_reasons(&pool, ctx.table_session.id)
                        .await
                        .unwrap_or(None)
                        .unwrap_or_else(|| vec![reason.to_string()]);
                let mut body = fragment(CallStaffBlockTemplate {
                    t: t.clone(),
                    call_active: true,
                    call_reasons,
                    call_oob: true,
                });
                body.push_str(&fragment(CartToastTemplate {
                    close_label: t.close_label.to_string(),
                    refused: false,
                    message: t.call_staff_waiting_reasons.replacen(
                        "{}",
                        t.call_reason_label(reason),
                        1,
                    ),
                }));
                fragment_response(body)
            } else {
                Redirect::to("/menu").into_response()
            }
        }
        Err(e) => server_error("staff call failed", &e, is_en(&session).await),
    }
}
