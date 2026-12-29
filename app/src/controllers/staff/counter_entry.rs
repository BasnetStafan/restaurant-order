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
//! `place_dine_in_order`; a takeout entry works on a
//! register draft receipt (register hold/recall, design
//! section 1.2 — CartOwner::Draft) and places with
//! `place_takeout_order_for_owner`.
//! Pricing, tax, sold-out and bill-freeze rules are
//! therefore the phone flow's by construction, including
//! the freeze: a session whose bill was requested refuses
//! staff adds and placements exactly as it refuses the
//! phone's (the service enforces it; this module only
//! rephrases the refusal for staff).
//!
//! Every handler passes the permission gate first: the
//! `order_update` permission is read fresh from the
//! account row on EVERY request (never cached in the
//! session), so a revocation closes the register on
//! the very next request.

use crate::models::ordering::PaymentStatus;
use std::collections::HashMap;

use axum::Form;
use axum::extract::{Path, Query, State};
use axum::response::{IntoResponse, Redirect, Response};
use serde::Deserialize;
use sqlx::PgPool;
use tower_sessions::Session;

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
    BillQuoteView, CounterEntryItemTemplate, CounterEntryTemplate, DraftsTemplate, HeldDraft,
    ItemSheetTemplate, PlaceFields, PosActionbarTemplate, PosQuoteAnswerTemplate, RegisterCategory,
    RegisterItem, RegisterLine, RegisterOptionGroup, RegisterOptionValue, SlipTemplate,
};
use crate::views::staff::items::SelectOption;
use crate::views::staff::jst_text;

/// The register's gate: the signed-in staff member must
/// currently hold the order_update permission. Answered
/// before any other work, on every handler.
async fn gate(pool: &PgPool, staff_id: i64) -> Option<Response> {
    match crate::services::staff_auth::has_permission(pool, staff_id, PERMISSION_ORDER_UPDATE).await
    {
        Ok(true) => None,
        Ok(false) => Some(super::forbidden(
            crate::staff_text::current().msg_counter_entry_is_not_permitted,
            &crate::staff_text::current()
                .no_permission(crate::models::staff::PERMISSION_ORDER_UPDATE),
        )),
        Err(e) => Some(super::server_error("permission check failed", &e)),
    }
}

/// The legacy takeout register cart's key: one transient
/// cart per staff member. Retired by the draft model —
/// lines still sitting under it are converted into a
/// draft on the staff member's next register load.
fn takeout_key(staff_id: i64) -> String {
    format!("staff-entry-{staff_id}")
}

/// Rephrases the shared pipeline's customer-facing
/// refusals for the staff reader. The RULE is the phone
/// flow's in every case; only the wording changes.
/// A Pay-now refusal from the placement (DV-19), worded from
/// the catalogue; None for any other message.
fn pay_now_message(text: &crate::staff_text::StaffText, message: &str) -> Option<String> {
    if message == ordering_service::PAY_NOW_TENDERED_MISSING {
        Some(text.pos_pay_tendered_missing.to_string())
    } else if message == ordering_service::PAY_NOW_MISMATCH
        || message == ordering_service::PAY_NOW_METHOD
    {
        Some(text.pos_pay_mismatch.to_string())
    } else if message == ordering_service::PAY_NOW_DAY_CLOSED {
        Some(text.pos_pay_day_closed.to_string())
    } else if let Some(rest) = message.strip_prefix(ordering_service::PAY_NOW_SHORT_PREFIX) {
        let (tendered, total) = rest.split_once(':')?;
        let tendered: i64 = tendered.parse().ok()?;
        let total: i64 = total.parse().ok()?;
        Some(
            text.pos_pay_short
                .replacen("{}", &crate::pricing::display_price(tendered), 1)
                .replacen("{}", &crate::pricing::display_price(total), 1),
        )
    } else {
        None
    }
}

fn staff_message(message: &str) -> String {
    if message == CUSTOMER_SESSION_FROZEN_MESSAGE {
        crate::staff_text::current().pos_session_frozen.to_string()
    } else if message.contains(CUSTOMER_ITEM_UNAVAILABLE_MESSAGE) {
        crate::staff_text::current()
            .msg_that_item_is_not_available
            .to_string()
    } else if message == CUSTOMER_OPTION_REQUIRED_MESSAGE
        || crate::messages::parse_option_missing_message(message).is_some()
    {
        crate::staff_text::current()
            .msg_choose_one_option_in_every
            .to_string()
    } else if let Some((names, bound, kind)) = crate::messages::parse_option_limit_message(message)
    {
        // W5: the composed multi-select limit refusals,
        // restated in staff wording with the group name.
        let name = crate::messages::pick_name(names, !crate::staff_text::current_locale().is_ja());
        match kind {
            crate::messages::OptionLimitKind::Min => {
                let text = crate::staff_text::current();
                text.fill2(text.msg_choose_at_least_options_in, bound, name)
            }
            crate::messages::OptionLimitKind::Max => {
                let text = crate::staff_text::current();
                text.fill2(text.msg_choose_no_more_than_options, bound, name)
            }
        }
    } else if message == CUSTOMER_QUANTITY_RANGE_MESSAGE {
        crate::staff_text::current()
            .msg_quantity_must_be_between_1
            .to_string()
    } else if message == CUSTOMER_CART_EMPTY_MESSAGE {
        crate::staff_text::current()
            .msg_the_order_is_empty_add
            .to_string()
    } else if message == CUSTOMER_TABLE_INACTIVE_MESSAGE {
        crate::staff_text::current()
            .msg_that_table_is_not_in
            .to_string()
    } else if message == CUSTOMER_TABLE_NOT_FOUND_MESSAGE {
        crate::staff_text::current()
            .msg_that_table_no_longer_exists
            .to_string()
    } else {
        message.to_string()
    }
}

/// The register context a request carries: the mode and,
/// for dine-in, the table. Carried in query strings and
/// hidden fields so the register is stateless — the
/// carts and sessions live in the database, as the
/// phone flow keeps them.
#[derive(Debug, Default, Deserialize)]
pub struct ContextQuery {
    /// "dine_in" (default) or "takeout".
    pub mode: Option<String>,
    /// The dine-in table being served.
    #[serde(default, deserialize_with = "super::empty_as_none_i64")]
    pub table_id: Option<i64>,
    /// The takeout draft being worked on.
    #[serde(default, deserialize_with = "super::empty_as_none_i64")]
    pub draft_id: Option<i64>,
    /// A notice to show (a mapped refusal).
    pub msg: Option<String>,
    /// The just-placed order's ID (the success line).
    #[serde(default, deserialize_with = "super::empty_as_none_i64")]
    pub placed: Option<i64>,
    /// The cart line just added (F-6): the register
    /// returns to the cart with this line highlighted.
    #[serde(default, deserialize_with = "super::empty_as_none_i64")]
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
    /// The slip's tax context for new lines, chosen with
    /// the slip-panel selector ("eat_in" / "takeout");
    /// absent leaves new lines in the cart's default mode.
    pub tax_context: Option<String>,
    /// The rest of the takeout placement form as typed, carried
    /// back after a refusal like the name and the phone: the bill
    /// discount's kind.
    pub bill_discount_kind: Option<String>,
    /// The bill discount's value, as typed.
    pub bill_discount_value: Option<String>,
    /// The bill discount's receipt label.
    pub bill_discount_label: Option<String>,
    /// The payment choice ("now" / "pickup").
    pub pay: Option<String>,
    /// The Pay-now method.
    pub pay_method: Option<String>,
    /// The amount received, as typed.
    pub tendered_yen: Option<String>,
    /// The form field a refusal is about, marked on the slip.
    pub fix: Option<String>,
}

/// A bill discount as typed, read once for the quote and for
/// the placement.
type TypedDiscount = Option<(&'static str, i64)>;

/// Why a typed bill discount cannot be used.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DiscountProblem {
    /// A kind is chosen but no value is typed yet.
    Empty,
    /// The percentage is not a whole number from 1 to 100.
    Percent,
    /// The amount is not a whole number of yen over 0.
    Value,
}

impl DiscountProblem {
    fn message(self) -> &'static str {
        let text = crate::staff_text::current();
        match self {
            Self::Percent => text.msg_a_percent_discount_must_be,
            Self::Empty | Self::Value => text.msg_enter_a_discount_value_over,
        }
    }
}

/// Reads a typed bill discount. No kind means no discount,
/// whatever stands in the value field.
fn typed_bill_discount(
    kind: Option<&str>,
    value: Option<&str>,
) -> Result<TypedDiscount, DiscountProblem> {
    let kind = match kind.map(str::trim) {
        None | Some("") => return Ok(None),
        Some("yen") => "yen",
        Some("percent") => "percent",
        Some(_) => return Err(DiscountProblem::Value),
    };
    let raw = value.map(str::trim).unwrap_or("");
    if raw.is_empty() {
        return Err(DiscountProblem::Empty);
    }
    if kind == "percent" {
        crate::validation::percent_number(raw)
            .filter(|value| (1..=100).contains(value))
            .map(|value| Some((kind, value)))
            .ok_or(DiscountProblem::Percent)
    } else {
        crate::validation::whole_number(raw)
            .filter(|value| *value > 0)
            .map(|value| Some((kind, value)))
            .ok_or(DiscountProblem::Value)
    }
}

/// What a takeout order of these lines would be recorded at with
/// this bill discount: (total after it, the discount). The
/// placement's own arithmetic, so the amount the screen asks for
/// is the amount that is recorded.
fn bill_quote(
    lines: &[crate::models::ordering::CartLineWithOptions],
    discount: TypedDiscount,
) -> (i64, i64) {
    let mut by_rate: std::collections::BTreeMap<i32, i64> = std::collections::BTreeMap::new();
    for line in lines {
        *by_rate.entry(line.effective_tax_rate()).or_default() += line.line_total_yen();
    }
    let groups: Vec<(i32, i64)> = by_rate.into_iter().collect();
    let total: i64 = groups.iter().map(|(_, subtotal)| subtotal).sum();
    let (_, resolved) = crate::services::billing_service::distribute_bill_discount(
        &groups,
        discount.map(|(kind, _)| kind),
        discount.map(|(_, value)| value),
    );
    (total - resolved, resolved)
}

/// The quote as the slip shows it, from the discount as typed.
fn quote_view(
    text: &crate::staff_text::StaffText,
    lines: &[crate::models::ordering::CartLineWithOptions],
    query: &ContextQuery,
) -> BillQuoteView {
    let typed = typed_bill_discount(
        query.bill_discount_kind.as_deref(),
        query.bill_discount_value.as_deref(),
    );
    let (total, discount) = bill_quote(lines, typed.unwrap_or_default());
    BillQuoteView {
        error: match typed {
            Err(DiscountProblem::Empty) | Ok(_) => None,
            Err(problem) => Some(problem.message().to_string()),
        },
        after_text: (discount > 0).then(|| {
            text.fill2(
                text.pos_quote_after,
                display_price(total),
                display_price(discount),
            )
        }),
        collect_yen: total,
        collect_text: display_price(total),
    }
}

/// GET /admin/counter-entry/quote — the takeout slip's amount to
/// collect with the bill discount typed so far. Reads only.
pub async fn quote(
    State(pool): State<PgPool>,
    session: Session,
    CurrentStaff(staff): CurrentStaff,
    Query(query): Query<ContextQuery>,
) -> Response {
    if let Some(response) = gate(&pool, staff.id).await {
        return response;
    }
    let (branch_id, _branches) = crate::session::branch_context(&pool, &session, &staff).await;
    let text = crate::session::staff_text(&session).await;
    let lines = async {
        match find_takeout_draft(&pool, branch_id, staff.id, query.draft_id).await? {
            Some(id) => cart_repository::list_lines(&pool, &CartOwner::Draft(id)).await,
            None => Ok(Vec::new()),
        }
    };
    match lines.await {
        Ok(lines) => {
            let quote = quote_view(&text, &lines, &query);
            super::fragment_response(super::fragment(PosQuoteAnswerTemplate { text, quote }))
        }
        Err(e) => super::server_error("register quote failed", &e),
    }
}

/// Gives cart options stored before their English names were kept
/// the English names of the registry, for display only: the
/// stored line is untouched.
async fn fill_english_options(
    pool: &PgPool,
    lines: &mut [crate::models::ordering::CartLineWithOptions],
) -> Result<(), AppError> {
    let missing: Vec<i64> = lines
        .iter()
        .flat_map(|line| &line.options)
        .filter(|o| o.option_name_en.is_none() || o.value_name_en.is_none())
        .map(|o| o.option_value_id)
        .collect();
    if missing.is_empty() {
        return Ok(());
    }
    let names = options_repository::english_names(pool, &missing).await?;
    for option in lines.iter_mut().flat_map(|line| &mut line.options) {
        if let Some((group_en, value_en)) = names.get(&option.option_value_id) {
            if option.option_name_en.is_none() {
                option.option_name_en.clone_from(group_en);
            }
            if option.value_name_en.is_none() {
                option.value_name_en.clone_from(value_en);
            }
        }
    }
    Ok(())
}

/// A table's name on the register. A label that carries the
/// Japanese word for a table reads with the English one for an
/// English reader; any other label stays as registered.
fn table_text(text: &crate::staff_text::StaffText, label: &str) -> String {
    let number = label
        .trim()
        .strip_prefix("テーブル")
        .map(|rest| rest.trim_start_matches(['-', '\u{2010}', ' ', '\u{3000}']));
    match number {
        Some(number) if !text.ja && !number.is_empty() => text.table_name(number),
        _ => text.table_name(label),
    }
}

/// A category's name on the register: its English name for an
/// English reader when it has one, else its short or full name.
fn category_name<'a>(
    text: &crate::staff_text::StaffText,
    category: &'a crate::models::menu::MenuCategory,
) -> &'a str {
    text.own_name(category.display_name(), category.name_en.as_deref())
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
async fn register_table(pool: &PgPool, branch_id: i64, table_id: i64) -> Result<(), AppError> {
    match table_repository::find_by_id(pool, table_id).await? {
        // A table of another branch is not this
        // register's table (W1): it reads as missing.
        Some(table) if table.is_active && table.branch_id == branch_id => Ok(()),
        Some(_) => Err(AppError::Conflict(
            CUSTOMER_TABLE_INACTIVE_MESSAGE.to_string(),
        )),
        None => Err(AppError::Conflict(
            CUSTOMER_TABLE_NOT_FOUND_MESSAGE.to_string(),
        )),
    }
}

/// Finds the takeout working draft without writing
/// anything (BUG-1: a page view never creates a draft or
/// touches one): the requested draft when it belongs to
/// the working branch, else the staff member's latest.
/// `None` when neither exists; the first add creates it.
async fn find_takeout_draft(
    pool: &PgPool,
    branch_id: i64,
    staff_id: i64,
    requested: Option<i64>,
) -> Result<Option<i64>, AppError> {
    if let Some(draft_id) = requested
        && let Some(draft) = cart_repository::find_draft(pool, draft_id).await?
        && draft.branch_id == branch_id
    {
        return Ok(Some(draft_id));
    }
    Ok(
        cart_repository::latest_draft_for_staff(pool, branch_id, staff_id)
            .await?
            .map(|draft| draft.id),
    )
}

/// Resolves the takeout working draft (design section
/// 1.2) for a write: an explicit draft_id recalls that
/// draft (any staff member may recall any draft); without
/// one, the signed-in staff member's most recent draft is
/// the working receipt, created when none exists. Lines
/// left under the retired per-staff cart key are converted
/// into a fresh draft first (the one-off lazy conversion).
async fn resolve_takeout_draft(
    pool: &PgPool,
    branch_id: i64,
    staff_id: i64,
    requested: Option<i64>,
) -> Result<i64, AppError> {
    let key = takeout_key(staff_id);
    if cart_repository::count_key_lines(pool, &key).await? > 0 {
        let draft_id = cart_repository::create_draft(pool, branch_id, staff_id).await?;
        cart_repository::move_key_lines_to_draft(pool, &key, draft_id).await?;
        if requested.is_none() {
            return Ok(draft_id);
        }
    }
    // A recalled draft must belong to the working
    // branch (W1): a foreign draft id falls through to
    // this branch's own latest draft.
    if let Some(draft_id) = requested
        && let Some(draft) = cart_repository::find_draft(pool, draft_id).await?
        && draft.branch_id == branch_id
    {
        cart_repository::touch_draft(pool, draft_id).await?;
        return Ok(draft_id);
    }
    if let Some(draft) = cart_repository::latest_draft_for_staff(pool, branch_id, staff_id).await? {
        return Ok(draft.id);
    }
    cart_repository::create_draft(pool, branch_id, staff_id).await
}

/// Resolves the request's cart owner and, for dine-in,
/// the session behind the chosen table (opened with
/// the QR flow's semantics: join the live session, or
/// start one). The third element is the working draft's
/// ID in takeout mode.
///
/// `create` is true only on the write paths (BUG-1): a GET
/// passes false and resolves read-only — a free table's
/// session and a missing draft stay unopened (`None`), so
/// looking at a table never opens a sitting.
async fn resolve_owner(
    pool: &PgPool,
    branch_id: i64,
    staff_id: i64,
    mode: &str,
    table_id: Option<i64>,
    draft_id: Option<i64>,
    create: bool,
) -> Result<
    Option<(
        CartOwner,
        Option<crate::models::ordering::TableSession>,
        Option<i64>,
    )>,
    AppError,
> {
    if mode == "takeout" {
        if !create {
            return Ok(find_takeout_draft(pool, branch_id, staff_id, draft_id)
                .await?
                .map(|draft_id| (CartOwner::Draft(draft_id), None, Some(draft_id))));
        }
        let draft_id = resolve_takeout_draft(pool, branch_id, staff_id, draft_id).await?;
        return Ok(Some((CartOwner::Draft(draft_id), None, Some(draft_id))));
    }
    match table_id {
        Some(table_id) => {
            register_table(pool, branch_id, table_id).await?;
            if !create {
                return Ok(
                    crate::repositories::table_session_repository::find_live_by_table(
                        pool, table_id,
                    )
                    .await?
                    .map(|session| (CartOwner::TableSession(session.id), Some(session), None)),
                );
            }
            let session = ordering_service::open_table_session(pool, table_id).await?;
            Ok(Some((
                CartOwner::TableSession(session.id),
                Some(session),
                None,
            )))
        }
        // Dine-in before a table is chosen has no cart:
        // the register shows the picker and the menu
        // only.
        None => Ok(None),
    }
}

/// The register's Popular today row (UX-C6): today's best
/// sellers that the register could add now (on the menu, not
/// sold out, inside their window), at most 8.
async fn popular_today(
    pool: &PgPool,
    branch_id: i64,
    categories: &[RegisterCategory],
) -> Result<Vec<RegisterItem>, AppError> {
    let ids =
        crate::repositories::report_repository::popular_item_ids_today(pool, branch_id, 40).await?;
    let addable: HashMap<i64, &RegisterItem> = categories
        .iter()
        .flat_map(|category| category.items.iter())
        .filter(|item| !item.sold_out && !item.unavailable)
        .map(|item| (item.id, item))
        .collect();
    Ok(ids
        .iter()
        .filter_map(|id| addable.get(id).map(|item| (*item).clone()))
        .take(8)
        .collect())
}

/// Builds the register's menu: active categories with
/// their active items (sold-out items stay visible and
/// marked, as on the customer's menu).
async fn register_menu(
    pool: &PgPool,
    branch_id: i64,
    text: &crate::staff_text::StaffText,
) -> Result<Vec<RegisterCategory>, AppError> {
    let categories = menu_repository::list_categories(pool, branch_id).await?;
    let items = menu_repository::list_active_items(pool, branch_id).await?;
    let with_options: std::collections::HashSet<i64> =
        options_repository::item_ids_with_options(pool)
            .await?
            .into_iter()
            .collect();
    // Hierarchy (W5): a subcategory's items ride in
    // their own row named "Parent \u{203a} Child", in the
    // parent's colour slot, directly under the parent's
    // row. Out-of-window items carry the Unavailable
    // badge and cannot be added, like the phone menu.
    let now = crate::models::jst::jst_now();
    let rows_for = |category: &crate::models::menu::MenuCategory,
                    parent: Option<&crate::models::menu::MenuCategory>|
     -> Vec<RegisterItem> {
        items
            .iter()
            .filter(|item| item.category_id == category.id)
            .map(|item| RegisterItem {
                id: item.id,
                name: text
                    .own_name(&item.name, item.name_en.as_deref())
                    .to_string(),
                search_text: match item.name_en.as_deref() {
                    Some(name_en) => format!("{} {}", item.name, name_en.trim()),
                    None => item.name.clone(),
                },
                price_text: display_price(item.price_yen),
                sold_out: item.effectively_sold_out(),
                unavailable: menu_repository::availability_at(item, category, parent, now)
                    == menu_repository::Availability::OutOfWindow,
                has_options: with_options.contains(&item.id),
                barcode: item
                    .barcode
                    .as_deref()
                    .map(str::trim)
                    .unwrap_or("")
                    .to_string(),
            })
            .collect()
    };
    let mut grouped: Vec<RegisterCategory> = Vec::new();
    let mut top_rank = 0_usize;
    for category in categories
        .iter()
        .filter(|c| c.is_active && c.parent_id.is_none())
    {
        let own = rows_for(category, None);
        let mut child_blocks: Vec<(String, Vec<RegisterItem>)> = Vec::new();
        for child in categories
            .iter()
            .filter(|c| c.is_active && c.parent_id == Some(category.id))
        {
            let rows = rows_for(child, Some(category));
            if !rows.is_empty() {
                child_blocks.push((
                    format!(
                        "{} \u{203a} {}",
                        category_name(text, category),
                        category_name(text, child)
                    ),
                    rows,
                ));
            }
        }
        if own.is_empty() && child_blocks.is_empty() {
            continue;
        }
        // The stored colour wins (reskin build); the
        // rotation is only the fallback for categories
        // that never picked one.
        let color_index = category.effective_color(top_rank);
        top_rank += 1;
        grouped.push(RegisterCategory {
            name: category_name(text, category).to_string(),
            color_index,
            items: own,
        });
        for (name, rows) in child_blocks {
            grouped.push(RegisterCategory {
                name,
                color_index,
                items: rows,
            });
        }
    }
    Ok(grouped)
}

/// The held-draft summaries shared by the register home's
/// strip and the drafts page: label or auto-label,
/// creator, line count, live total and age. A draft without
/// lines holds nothing and is not a held receipt.
async fn held_draft_views(
    pool: &PgPool,
    branch_id: i64,
    current: Option<i64>,
) -> Result<Vec<HeldDraft>, AppError> {
    let drafts = cart_repository::list_drafts(pool, branch_id).await?;
    let mut views: Vec<HeldDraft> = Vec::new();
    for draft in drafts {
        let lines = cart_repository::list_lines(pool, &CartOwner::Draft(draft.id)).await?;
        let Some(first) = lines.first() else {
            continue;
        };
        let (_, total) = ordering_service::cart_totals(&lines);
        let label_text = match draft
            .label
            .as_deref()
            .map(str::trim)
            .filter(|label| !label.is_empty())
        {
            Some(label) => label.to_string(),
            None => format!(
                "{} · {}",
                jst_text(draft.created_at),
                crate::staff_text::current()
                    .own_name(&first.line.item_name, first.line.item_name_en.as_deref())
            ),
        };
        views.push(HeldDraft {
            id: draft.id,
            label_text,
            creator_name: draft.staff_name.clone(),
            line_count: lines.len(),
            total_text: display_price(total),
            age_text: {
                let text = crate::staff_text::current();
                text.fill2(
                    text.msg_draft_age,
                    jst_text(draft.created_at),
                    jst_text(draft.updated_at),
                )
            },
            is_current: current == Some(draft.id),
        });
    }
    Ok(views)
}

/// The register page's data, built once for both
/// answers: the full page (the no-JavaScript fallback
/// and the suites' path) and the slip fragment (the
/// HTMX answer). An early refusal rides Err as the
/// response the full-page path would have returned.
#[allow(clippy::result_large_err)]
async fn build_home(
    pool: &PgPool,
    session: &Session,
    staff: &crate::models::staff::StaffIdentity,
    query: &ContextQuery,
) -> Result<CounterEntryTemplate, Response> {
    if let Some(response) = gate(pool, staff.id).await {
        return Err(response);
    }
    let (branch_id, branches) = crate::session::branch_context(pool, session, staff).await;
    let staff_text = crate::session::staff_text(session).await;
    let mode = if query.mode.as_deref() == Some("takeout") {
        "takeout"
    } else {
        "dine_in"
    };
    let resolved = match resolve_owner(
        pool,
        branch_id,
        staff.id,
        mode,
        query.table_id,
        query.draft_id,
        false,
    )
    .await
    {
        Ok(pair) => pair,
        Err(AppError::Conflict(message)) => {
            return Err(Redirect::to(&home_href(
                mode,
                None,
                Some(&staff_message(&message)),
                None,
                None,
            ))
            .into_response());
        }
        Err(e) => return Err(super::server_error("register load failed", &e)),
    };
    let (owner, session, draft_id) = match resolved {
        Some((owner, session, draft_id)) => (Some(owner), session, draft_id),
        None => (None, None, None),
    };
    let mut lines = match &owner {
        Some(owner) => match cart_repository::list_lines(pool, owner).await {
            Ok(lines) => lines,
            Err(e) => return Err(super::server_error("register cart load failed", &e)),
        },
        None => Vec::new(),
    };
    if !staff_text.ja
        && let Err(e) = fill_english_options(pool, &mut lines).await
    {
        return Err(super::server_error("register option names load failed", &e));
    }
    let categories = match register_menu(pool, branch_id, &staff_text).await {
        Ok(categories) => categories,
        Err(e) => return Err(super::server_error("register menu load failed", &e)),
    };
    let popular = match popular_today(pool, branch_id, &categories).await {
        Ok(popular) => popular,
        Err(e) => return Err(super::server_error("register popular load failed", &e)),
    };
    let tables = match table_repository::list_tables(pool, branch_id).await {
        Ok(tables) => tables,
        Err(e) => return Err(super::server_error("register tables load failed", &e)),
    };
    let table_options = tables
        .iter()
        .filter(|table| table.is_active)
        .map(|table| SelectOption {
            value: table.id.to_string(),
            label: table_text(&staff_text, &table.label),
            selected: query.table_id == Some(table.id),
        })
        .collect();
    let held_drafts = if mode == "takeout" {
        match held_draft_views(pool, branch_id, draft_id).await {
            Ok(views) => views,
            Err(e) => return Err(super::server_error("register drafts load failed", &e)),
        }
    } else {
        Vec::new()
    };
    let tax_context = valid_tax_context(query.tax_context.as_deref());
    let (item_count, total) = ordering_service::cart_totals(&lines);
    let receipts_count = held_drafts.len();
    let draft_label_text = held_drafts
        .iter()
        .find(|draft| draft.is_current)
        .map(|draft| draft.label_text.clone());
    let table_label = query.table_id.and_then(|table_id| {
        tables
            .iter()
            .find(|table| table.id == table_id)
            .map(|table| table_text(&staff_text, &table.label))
    });
    let billing_href = session
        .as_ref()
        .map(|session| format!("/admin/billing/{}", session.id));
    let session_opened_text = session.as_ref().map(|session| jst_text(session.opened_at));
    let mut placed_text = query.placed.map(|id| match &query.pickup {
        Some(pickup) => crate::staff_text::current().fill2(
            crate::staff_text::current().msg_takeout_order_placed_pickup_number,
            id,
            pickup,
        ),
        None => crate::staff_text::current()
            .fill1(crate::staff_text::current().msg_order_placed_it_is_on, id),
    });
    // DV-19: a Pay-now order says what was taken and the
    // change to hand back; a cash one also shows the change
    // card (UX-C2) from the recorded payment.
    let mut change_card: Option<String> = None;
    if let (Some(text_line), Some(order_id)) = (placed_text.as_mut(), query.placed) {
        let paid = crate::repositories::payment_repository::list_for_order(pool, order_id)
            .await
            .unwrap_or_default()
            .into_iter()
            .find(|p| p.status == PaymentStatus::Captured);
        if let Some(payment) = paid {
            change_card =
                crate::views::staff::ChangeCardTemplate::for_payment(&staff_text, &payment)
                    .map(super::fragment);
            text_line.push(' ');
            text_line.push_str(
                &staff_text
                    .pos_paid_notice
                    .replacen("{}", &display_price(payment.amount_yen), 1)
                    .replacen("{}", &display_price(payment.change_yen.unwrap_or(0)), 1),
            );
        }
    }
    let branch_name = branches
        .iter()
        .find(|branch| branch.id == branch_id)
        .map(|branch| branch.name.clone())
        .unwrap_or_default();
    let branch_name =
        match crate::repositories::branch_repository::find_branch(pool, branch_id).await {
            Ok(Some(branch)) => staff_text
                .own_name(&branch.name, Some(&branch.name_en))
                .to_string(),
            _ => branch_name,
        };
    let mut rate_counts: Vec<(i32, usize)> = Vec::new();
    for line in &lines {
        let rate = line.effective_tax_rate();
        match rate_counts.iter_mut().find(|(r, _)| *r == rate) {
            Some((_, count)) => *count += 1,
            None => rate_counts.push((rate, 1)),
        }
    }
    let tax_summary_text = rate_counts
        .iter()
        .map(|(rate, count)| staff_text.fill2(staff_text.pos_lines_at_rate, count, rate))
        .collect::<Vec<_>>()
        .join(" · ");
    let fix = query.fix.clone().unwrap_or_default();
    let place = PlaceFields {
        bill_discount_kind: query.bill_discount_kind.clone().unwrap_or_default(),
        bill_discount_value: query.bill_discount_value.clone().unwrap_or_default(),
        bill_discount_label: query.bill_discount_label.clone().unwrap_or_default(),
        pay_now: query.pay.as_deref() == Some("now"),
        pay_card: query.pay_method.as_deref() == Some("card_external"),
        tendered_yen: query.tendered_yen.clone().unwrap_or_default(),
        fix,
    };
    let quote = quote_view(&staff_text, &lines, query);
    Ok(CounterEntryTemplate {
        asset_version: crate::asset_fingerprint().to_string(),
        change_card,
        place,
        quote,
        text: staff_text,
        staff_name: staff.display_name.clone(),
        nav: "counter_entry",
        branch_id,
        branches,
        can_counter_entry: true,
        can_settings: staff.has_permission(crate::models::staff::PERMISSION_SETTINGS),
        nav_access: crate::views::staff::NavAccess::from_identity(staff),
        mode: mode.to_string(),
        is_takeout: mode == "takeout",
        takeout_on: crate::repositories::cms_repository::takeout_enabled(pool, branch_id).await,
        message: query.msg.clone(),
        placed_text,
        table_options,
        table_id: query.table_id,
        session_state: session.as_ref().map(|s| match s.status.as_str() {
            "open" => crate::staff_text::current().msg_open.to_string(),
            "bill_requested" => crate::staff_text::current()
                .msg_bill_requested_frozen
                .to_string(),
            other => other.to_string(),
        }),
        session_frozen: session
            .as_ref()
            .map(|s| s.status != "open")
            .unwrap_or(false),
        categories,
        popular,
        lines: lines
            .iter()
            .map(|line| RegisterLine {
                id: line.line.id,
                name: crate::staff_text::current()
                    .own_name(&line.line.item_name, line.line.item_name_en.as_deref())
                    .to_string(),
                options_text: if line.options.is_empty() {
                    None
                } else {
                    Some(
                        line.options
                            .iter()
                            .map(|o| {
                                let text = crate::staff_text::current();
                                format!(
                                    "{}: {}",
                                    text.own_name(&o.option_name, o.option_name_en.as_deref()),
                                    text.own_name(&o.value_name, o.value_name_en.as_deref())
                                )
                            })
                            .collect::<Vec<_>>()
                            .join(", "),
                    )
                },
                note: line.line.note.clone(),
                quantity: line.line.quantity,
                line_total_text: display_price(line.line_total_yen()),
                just_added: query.added == Some(line.line.id),
                unavailable: line.is_unavailable(),
                discount_text: if line.line.discount_yen > 0 {
                    Some(match line.line.discount_kind.as_deref() {
                        Some("percent") => crate::staff_text::current().fill2(
                            crate::staff_text::current().pos_line_percent_off,
                            line.line.discount_value.unwrap_or_default(),
                            display_price(line.line.discount_yen),
                        ),
                        _ => crate::staff_text::current().fill1(
                            crate::staff_text::current().msg_discount,
                            display_price(line.line.discount_yen),
                        ),
                    })
                } else {
                    None
                },
                discount_kind: line.line.discount_kind.clone().unwrap_or_default(),
                discount_value: line
                    .line
                    .discount_value
                    .map(|value| value.to_string())
                    .unwrap_or_default(),
                discount_error: None,
                unit_price_text: display_price(line.unit_price_yen()),
                is_custom: line.is_custom(),
                tax_kind: line.line.mode.clone(),
                tax_note: match line.effective_tax_rate() {
                    8 => crate::staff_text::current()
                        .msg_reduced_rate_8_applies
                        .to_string(),
                    10 => crate::staff_text::current()
                        .msg_standard_rate_10
                        .to_string(),
                    _ => String::new(),
                },
                created_text: line
                    .line
                    .created_at
                    .with_timezone(
                        &chrono::FixedOffset::east_opt(9 * 3600)
                            .expect("the JST offset is a valid fixed offset"),
                    )
                    .format("%H:%M")
                    .to_string(),
            })
            .collect(),
        cart_empty: lines.is_empty(),
        total_text: display_price(total),
        total_yen: total,
        item_count,
        receipts_count,
        table_label,
        billing_href,
        session_opened_text,
        draft_label_text,
        tax_rows: crate::controllers::customer::tax_summary_rows(&lines),
        name_value: query.name.clone().unwrap_or_default(),
        phone_value: query.phone.clone().unwrap_or_default(),
        draft_id,
        held_drafts,
        tax_context: tax_context.map(str::to_string),
        branch_name,
        tax_summary_text,
    })
}

/// GET /admin/counter-entry — the register page. An
/// htmx request (the tax-context switch) gets the slip
/// fragment; anything else gets the full page.
pub async fn home(
    State(pool): State<PgPool>,
    session: Session,
    CurrentStaff(staff): CurrentStaff,
    headers: axum::http::HeaderMap,
    Query(query): Query<ContextQuery>,
) -> Response {
    match build_home(&pool, &session, &staff, &query).await {
        Ok(template) => {
            if super::is_hx(&headers) {
                super::fragment_response(slip_html(&template, None))
            } else {
                render(template)
            }
        }
        Err(response) => {
            if super::is_hx(&headers) {
                super::hx_full_redirect(response)
            } else {
                response
            }
        }
    }
}

/// The slip fragment for a built register page, with
/// the out-of-band companions every slip swap needs:
/// the action bar (its buttons depend on the cart),
/// the item sheet cleared (an add closes it), and the flash
/// region: the action's own line, or nothing, so an earlier
/// message never outlives the next action.
fn slip_html(template: &CounterEntryTemplate, msg: Option<&str>) -> String {
    let mut html = slip_html_keeping_sheet(template, msg);
    html.push_str("<div id=\"item-sheet\" hx-swap-oob=\"innerHTML\"></div>");
    html
}

/// [`slip_html`] without closing the item sheet: a refused add
/// leaves the chosen options, quantity and note to correct.
fn slip_html_keeping_sheet(template: &CounterEntryTemplate, msg: Option<&str>) -> String {
    let slip = SlipTemplate {
        mode: template.mode.clone(),
        is_takeout: template.is_takeout,
        table_id: template.table_id,
        draft_id: template.draft_id,
        tax_context: template.tax_context.clone(),
        session_state: template.session_state.clone(),
        session_frozen: template.session_frozen,
        draft_label_text: template.draft_label_text.clone(),
        table_label: template.table_label.clone(),
        session_opened_text: template.session_opened_text.clone(),
        staff_name: template.staff_name.clone(),
        lines: template.lines.clone(),
        cart_empty: template.cart_empty,
        tax_rows: template.tax_rows.clone(),
        item_count: template.item_count,
        total_text: template.total_text.clone(),
        total_yen: template.total_yen,
        billing_href: template.billing_href.clone(),
        name_value: template.name_value.clone(),
        phone_value: template.phone_value.clone(),
        branch_name: template.branch_name.clone(),
        tax_summary_text: template.tax_summary_text.clone(),
        place: template.place.clone(),
        quote: template.quote.clone(),
        text: template.text.clone(),
    };
    let actionbar = PosActionbarTemplate {
        text: template.text.clone(),
        cart_empty: template.cart_empty,
        session_frozen: template.session_frozen,
        is_takeout: template.is_takeout,
        billing_href: template.billing_href.clone(),
        table_id: template.table_id,
        item_count: template.item_count,
        total_text: template.total_text.clone(),
    };
    let mut html = super::fragment(slip);
    html.push_str(&super::fragment(actionbar));
    let line = msg
        .map(|msg| format!("<p class=\"admin-flash\">{}</p>", escape_fragment_text(msg)))
        .unwrap_or_default();
    html.push_str(&format!(
        "<div id=\"hx-flash\" hx-swap-oob=\"innerHTML\">{line}</div>"
    ));
    html
}

/// Minimal HTML escaping for the one place a fragment
/// answer interpolates a message string by hand (the
/// out-of-band flash); everything else renders through
/// Askama's own escaping.
fn escape_fragment_text(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// The register mutation handlers' HX answer: rebuild
/// the slip for the context the action worked on and
/// swap it in, with the refusal line when the action
/// was refused after the cart was resolved. Falls back
/// to the full-page redirect when the slip cannot be
/// built (the gate, a vanished table).
#[allow(clippy::too_many_arguments)]
async fn slip_answer(
    pool: &PgPool,
    session: &Session,
    staff: &crate::models::staff::StaffIdentity,
    mode: &str,
    table_id: Option<i64>,
    draft_id: Option<i64>,
    tax_context: Option<&str>,
    msg: Option<String>,
    added: Option<i64>,
    fallback_href: String,
) -> Response {
    let query = ContextQuery {
        mode: Some(mode.to_string()),
        table_id,
        draft_id,
        added,
        tax_context: tax_context.map(str::to_string),
        ..ContextQuery::default()
    };
    match build_home(pool, session, staff, &query).await {
        Ok(template) => super::fragment_response(slip_html(&template, msg.as_deref())),
        Err(_) => super::hx_full_redirect(Redirect::to(&fallback_href).into_response()),
    }
}

/// A register refusal from before the cart was
/// resolved (no table chosen, a vanished table): the
/// full-page redirect for plain posts, an HX-Redirect
/// for htmx posts — there is no slip to swap yet.
fn refuse_answer(hx: bool, href: String) -> Response {
    let response = Redirect::to(&href).into_response();
    if hx {
        super::hx_full_redirect(response)
    } else {
        response
    }
}

/// GET /admin/counter-entry/drafts — the held-receipts
/// list (design section 1.2): every open draft, shared
/// across staff, each recallable into the register.
pub async fn drafts(
    State(pool): State<PgPool>,
    session: Session,
    CurrentStaff(staff): CurrentStaff,
    Query(query): Query<ContextQuery>,
) -> Response {
    if let Some(response) = gate(&pool, staff.id).await {
        return response;
    }
    let (branch_id, branches) = crate::session::branch_context(&pool, &session, &staff).await;
    let views = match held_draft_views(&pool, branch_id, None).await {
        Ok(views) => views,
        Err(e) => return super::server_error("drafts load failed", &e),
    };
    render(DraftsTemplate {
        asset_version: crate::asset_fingerprint().to_string(),
        text: crate::session::staff_text(&session).await,
        staff_name: staff.display_name.clone(),
        nav: "counter_entry",
        branch_id,
        branches,
        can_counter_entry: true,
        can_settings: staff.has_permission(crate::models::staff::PERMISSION_SETTINGS),
        nav_access: crate::views::staff::NavAccess::from_identity(&staff),
        message: query.msg.clone(),
        drafts: views,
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
    home_href_d(mode, table_id, None, msg, placed, pickup)
}

/// [`home_href`] carrying the working draft (takeout).
fn home_href_d(
    mode: &str,
    table_id: Option<i64>,
    draft_id: Option<i64>,
    msg: Option<&str>,
    placed: Option<i64>,
    pickup: Option<&str>,
) -> String {
    let mut params: Vec<String> = vec![format!("mode={mode}")];
    if let Some(table_id) = table_id {
        params.push(format!("table_id={table_id}"));
    }
    if let Some(draft_id) = draft_id {
        params.push(format!("draft_id={draft_id}"));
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

/// A submitted tax context, validated: only the two
/// kinds exist; anything else is no context at all.
fn valid_tax_context(value: Option<&str>) -> Option<&str> {
    match value {
        Some("eat_in") => Some("eat_in"),
        Some("takeout") => Some("takeout"),
        _ => None,
    }
}

/// Appends the slip's tax context to a register URL:
/// the context rides the query string like the mode,
/// the table and the draft do.
fn with_tax_context(mut href: String, tax_context: Option<&str>) -> String {
    if let Some(context) = tax_context {
        href.push_str(&format!("&tax_context={context}"));
    }
    href
}

/// GET /admin/counter-entry/item/{id} — one item's
/// options, quantity and note, mirroring the customer's
/// item page.
pub async fn item_page(
    State(pool): State<PgPool>,
    session: Session,
    CurrentStaff(staff): CurrentStaff,
    headers: axum::http::HeaderMap,
    Path(item_id): Path<i64>,
    Query(query): Query<ContextQuery>,
) -> Response {
    if let Some(response) = gate(&pool, staff.id).await {
        return response;
    }
    let (branch_id, branches) = crate::session::branch_context(&pool, &session, &staff).await;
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
    let tax_context = valid_tax_context(query.tax_context.as_deref());
    let groups = match options_repository::list_for_item(&pool, item_id, true).await {
        Ok(groups) => groups,
        Err(e) => return super::server_error("register options load failed", &e),
    };
    // W5: the register item page honours the same
    // availability predicate as the phone menu.
    let text = crate::session::staff_text(&session).await;
    let category = menu_repository::find_category(&pool, item.category_id)
        .await
        .ok()
        .flatten();
    let unavailable = match &category {
        Some(category) => {
            let parent = match category.parent_id {
                Some(parent_id) => menu_repository::find_category(&pool, parent_id)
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
    let page = CounterEntryItemTemplate {
        asset_version: crate::asset_fingerprint().to_string(),
        text: crate::session::staff_text(&session).await,
        staff_name: staff.display_name.clone(),
        nav: "counter_entry",
        branch_id,
        branches,
        can_counter_entry: true,
        can_settings: staff.has_permission(crate::models::staff::PERMISSION_SETTINGS),
        nav_access: crate::views::staff::NavAccess::from_identity(&staff),
        mode: mode.to_string(),
        table_id: query.table_id,
        draft_id: query.draft_id,
        item_id: item.id,
        name: text
            .own_name(&item.name, item.name_en.as_deref())
            .to_string(),
        price_text: display_price(item.price_yen),
        price_yen: item.price_yen,
        description: crate::customer_text::display_description(
            &item.description,
            &item.description_en,
            !text.ja,
        )
        .to_string(),
        sold_out: item.effectively_sold_out(),
        unavailable,
        option_groups: groups
            .iter()
            .map(|group| {
                let (min, max) = group.group.effective_bounds(group.is_required);
                let multi = group.group.is_multi();
                RegisterOptionGroup {
                    id: group.group.id,
                    name: text
                        .own_name(&group.group.name, group.group.name_en.as_deref())
                        .to_string(),
                    multi,
                    required: group.is_required,
                    hint: if multi {
                        crate::customer_text::option_bounds_hint(!text.ja, min, max)
                    } else {
                        String::new()
                    },
                    none_checked: !multi && !group.is_required,
                    values: group
                        .values
                        .iter()
                        .enumerate()
                        .map(|(index, value)| RegisterOptionValue {
                            id: value.id,
                            name: text
                                .own_name(&value.name, value.name_en.as_deref())
                                .to_string(),
                            delta_text: if value.price_delta_yen == 0 {
                                String::new()
                            } else if value.price_delta_yen > 0 {
                                format!("+{}", display_price(value.price_delta_yen))
                            } else {
                                format!("-{}", display_price(-value.price_delta_yen))
                            },
                            delta_yen: value.price_delta_yen,
                            checked: !multi && group.is_required && index == 0,
                        })
                        .collect(),
                }
            })
            .collect(),
        message: query.msg.clone(),
        tax_context: tax_context.map(str::to_string),
        back_href: with_tax_context(
            home_href_d(mode, query.table_id, query.draft_id, None, None, None),
            tax_context,
        ),
    };
    if super::is_hx(&headers) {
        // The sheet shows how many of this item the
        // working slip already carries (audit §3.2).
        let on_slip_text = match resolve_owner(
            &pool,
            branch_id,
            staff.id,
            mode,
            query.table_id,
            query.draft_id,
            false,
        )
        .await
        {
            Ok(Some((owner, _, _))) => cart_repository::list_lines(&pool, &owner)
                .await
                .ok()
                .map(|lines| {
                    lines
                        .iter()
                        .filter(|line| line.line.item_id == Some(item_id))
                        .map(|line| line.line.quantity)
                        .sum::<i32>()
                })
                .filter(|count| *count > 0)
                .map(|count| {
                    crate::staff_text::current()
                        .fill1(crate::staff_text::current().msg_already_on_this_slip, count)
                }),
            _ => None,
        };
        return super::fragment_response(super::fragment(ItemSheetTemplate {
            text: page.text.clone(),
            mode: page.mode.clone(),
            table_id: page.table_id,
            draft_id: page.draft_id,
            item_id: page.item_id,
            name: page.name.clone(),
            price_text: page.price_text.clone(),
            price_yen: page.price_yen,
            description: page.description.clone(),
            sold_out: page.sold_out,
            unavailable: page.unavailable,
            option_groups: page.option_groups.clone(),
            message: page.message.clone(),
            tax_context: page.tax_context.clone(),
            back_href: page.back_href.clone(),
            on_slip_text,
        }));
    }
    render(page)
}

/// POST /admin/counter-entry/item/{id}/add — adds one
/// item (with its chosen options) to the working cart,
/// through the phone flow's own add_to_cart.
pub async fn add(
    State(pool): State<PgPool>,
    session: Session,
    CurrentStaff(staff): CurrentStaff,
    headers: axum::http::HeaderMap,
    Path(item_id): Path<i64>,
    body: axum::body::Bytes,
) -> Response {
    if let Some(response) = gate(&pool, staff.id).await {
        return response;
    }
    let hx = super::is_hx(&headers);
    // The tower session, kept under its own name: the
    // resolve below shadows `session` with the table
    // session in most of these handlers.
    let tower_session = session.clone();
    // Pair-preserving parse (W5), as on the customer adds.
    let form = crate::form_pairs::FormPairs::parse(&body);
    let (branch_id, _branches) = crate::session::branch_context(&pool, &session, &staff).await;
    let mode = if form.get("mode") == Some("takeout") {
        "takeout"
    } else {
        "dine_in"
    };
    let table_id: Option<i64> = form.get("table_id").and_then(|value| value.parse().ok());
    let draft_param: Option<i64> = form.get("draft_id").and_then(|value| value.parse().ok());
    let tax_context = valid_tax_context(form.get("tax_context"));
    let (owner, _session, draft_id) = match resolve_owner(
        &pool,
        branch_id,
        staff.id,
        mode,
        table_id,
        draft_param,
        true,
    )
    .await
    {
        Ok(Some(pair)) => pair,
        Ok(None) => {
            return refuse_answer(
                hx,
                home_href(
                    mode,
                    None,
                    Some(crate::staff_text::current().pos_choose_table),
                    None,
                    None,
                ),
            );
        }
        Err(AppError::Conflict(message)) => {
            return refuse_answer(
                hx,
                home_href(mode, None, Some(&staff_message(&message)), None, None),
            );
        }
        Err(e) => return super::server_error("register session load failed", &e),
    };
    // The shared number rule: an unreadable quantity becomes
    // 0 and the service's range check refuses it; a missing
    // field defaults to 1.
    let quantity: i32 = match form.get("quantity") {
        None => 1,
        Some(value) => typed_quantity(value).unwrap_or(0),
    };
    let chosen: Vec<i64> = form.option_value_ids();
    let note = form.get("note");
    // The slip's tax context: when the cashier has
    // explicitly switched the slip's context, a line
    // this add CREATES is stamped with it (below). The
    // pre-add line set is what tells creation from
    // merger — a merge into an existing line (the
    // phone's, or one added before the switch) is
    // never re-rated (the CE-10 rule). Without a
    // context, no snapshot is taken and nothing is
    // stamped, exactly as the register has behaved
    // since W0.
    let mut pre_line_ids: std::collections::HashSet<i64> = std::collections::HashSet::new();
    let mut stamp_armed = false;
    if tax_context.is_some() {
        match cart_repository::list_lines(&pool, &owner).await {
            Ok(lines) => {
                pre_line_ids = lines.iter().map(|line| line.line.id).collect();
                stamp_armed = true;
            }
            Err(_) => {
                stamp_armed = false;
            }
        }
    }
    match ordering_service::add_to_cart(&pool, &owner, item_id, quantity, note, &chosen).await {
        Ok(done) => {
            // A line stops at its limit: say what went in.
            let capped = (done.added < done.requested).then(|| {
                let text = crate::staff_text::current();
                if done.added == 0 {
                    text.pos_add_full.to_string()
                } else {
                    text.fill1(text.pos_add_partly, done.added)
                }
            });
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
                            line.line.item_id == Some(item_id)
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
            // The line's tax toggle is stamped ONLY from
            // an explicit slip context, and only on the
            // line this add created: an add without a
            // context leaves tax_kind as it was (NULL on
            // a fresh line = the cart's default mode: eat-in
            // at a table, takeout on a draft), and a merge
            // into an existing line
            // never re-rates it (CE-10). The per-line
            // toggle (line_tax_kind below) stays the
            // deliberate way to move one line.
            if stamp_armed
                && let Some(line_id) = added_line
                && !pre_line_ids.contains(&line_id)
            {
                match cart_repository::set_line_tax_kind(&pool, &owner, line_id, tax_context).await
                {
                    Ok(()) => {
                        super::audit(
                            &pool,
                            Some(staff.id),
                            "order.tax_kind",
                            Some("cart_line"),
                            Some(line_id),
                            Some(&format!(
                                "line tax kind -> {} (slip context)",
                                tax_context.unwrap_or_default()
                            )),
                        )
                        .await;
                    }
                    Err(e) => {
                        return super::server_error("register add tax context failed", &e);
                    }
                }
            }
            let mut href = with_tax_context(
                home_href_d(mode, table_id, draft_id, capped.as_deref(), None, None),
                tax_context,
            );
            if let Some(line_id) = added_line {
                href.push_str(&format!("&added={line_id}#current-order"));
            }
            if hx {
                return slip_answer(
                    &pool,
                    &tower_session,
                    &staff,
                    mode,
                    table_id,
                    draft_id,
                    tax_context,
                    capped,
                    added_line,
                    href,
                )
                .await;
            }
            Redirect::to(&href).into_response()
        }
        Err(AppError::Conflict(message)) => {
            let message = staff_message(&message);
            let href = with_tax_context(
                home_href_d(mode, table_id, draft_id, Some(&message), None, None),
                tax_context,
            );
            if hx {
                let query = ContextQuery {
                    mode: Some(mode.to_string()),
                    table_id,
                    draft_id,
                    tax_context: tax_context.map(str::to_string),
                    ..ContextQuery::default()
                };
                match build_home(&pool, &tower_session, &staff, &query).await {
                    Ok(template) => {
                        super::fragment_response(slip_html_keeping_sheet(&template, Some(&message)))
                    }
                    Err(_) => super::hx_full_redirect(Redirect::to(&href).into_response()),
                }
            } else {
                Redirect::to(&href).into_response()
            }
        }
        Err(e) => super::server_error("register add failed", &e),
    }
}

/// The placement form.
#[derive(Debug, Deserialize)]
pub struct PlaceForm {
    /// "dine_in" or "takeout".
    pub mode: String,
    /// The dine-in table (dine-in mode).
    #[serde(default, deserialize_with = "super::empty_as_none_i64")]
    pub table_id: Option<i64>,
    /// The takeout working draft.
    #[serde(default, deserialize_with = "super::empty_as_none_i64")]
    pub draft_id: Option<i64>,
    /// The takeout customer's stated name.
    pub name: Option<String>,
    /// The takeout customer's stated phone number.
    pub phone: Option<String>,
    /// Bill discount kind ('yen'/'percent'/empty).
    pub bill_discount_kind: Option<String>,
    /// Bill discount value, as typed: read with its kind.
    pub bill_discount_value: Option<String>,
    /// Bill discount receipt label.
    pub bill_discount_label: Option<String>,
    /// Takeout payment choice (DV-19): "now" pays at the
    /// counter before placing; anything else is Pay at
    /// pickup (today's path).
    pub pay: Option<String>,
    /// Pay-now method: cash / card_external.
    pub pay_method: Option<String>,
    /// Pay-now cash tendered, as typed.
    pub tendered_yen: Option<String>,
    /// The amount the Pay now panel showed. Never trusted: it
    /// must equal the total being recorded or nothing is.
    pub amount_yen: Option<String>,
}

/// The place post's HX answer (the postback build,
/// B2-13): the register rebuilt for the outcome — the
/// new slip, the action bar, the held strip and the
/// receipts count — with the outcome line in the flash
/// region. The money path is untouched: the placement
/// itself is the same service call either way, and the
/// plain post keeps its redirect.
async fn place_answer(
    pool: &PgPool,
    session: &Session,
    staff: &crate::models::staff::StaffIdentity,
    query: ContextQuery,
    msg: Option<String>,
    fallback_href: String,
) -> Response {
    match build_home(pool, session, staff, &query).await {
        Ok(template) => {
            let placed = template.placed_text.clone();
            let mut html = slip_html(&template, msg.as_deref().or(placed.as_deref()));
            if template.is_takeout {
                html.push_str(&super::fragment(
                    crate::views::staff::counter_entry::HeldStripTemplate::from_page(&template),
                ));
                html.push_str(&format!(
                    "<a id=\"receipts-link\" hx-swap-oob=\"true\" href=\"/admin/counter-entry/drafts\">{}</a>",
                    escape_fragment_text(
                        &template
                            .text
                            .fill1(template.text.ui_receipts, template.receipts_count)
                    )
                ));
            }
            // UX-C2: a cash Pay now answers with the change
            // card, out of band into the layout's slot.
            if let Some(card) = &template.change_card {
                html.push_str(&format!(
                    "<div id=\"change-card-slot\" hx-swap-oob=\"true\">{card}</div>"
                ));
            }
            super::fragment_response(html)
        }
        Err(_) => super::hx_full_redirect(Redirect::to(&fallback_href).into_response()),
    }
}

/// A refused takeout placement: the slip again with everything
/// typed still there (CR-24), so a refusal costs a correction,
/// not a retype. `fix` names the form field to correct, empty
/// when the refusal is not about one.
#[allow(clippy::too_many_arguments)]
async fn takeout_refused(
    pool: &PgPool,
    session: &Session,
    staff: &crate::models::staff::StaffIdentity,
    hx: bool,
    form: &PlaceForm,
    draft_id: Option<i64>,
    fix: &'static str,
    msg: String,
) -> Response {
    let query = ContextQuery {
        mode: Some("takeout".to_string()),
        draft_id,
        name: form.name.clone(),
        phone: form.phone.clone(),
        bill_discount_kind: form.bill_discount_kind.clone(),
        bill_discount_value: form.bill_discount_value.clone(),
        bill_discount_label: form.bill_discount_label.clone(),
        pay: form.pay.clone(),
        pay_method: form.pay_method.clone(),
        tendered_yen: form.tendered_yen.clone(),
        fix: Some(fix.to_string()),
        ..ContextQuery::default()
    };
    let mut href = home_href_d("takeout", None, draft_id, Some(&msg), None, None);
    for (key, value) in [
        ("name", &query.name),
        ("phone", &query.phone),
        ("bill_discount_kind", &query.bill_discount_kind),
        ("bill_discount_value", &query.bill_discount_value),
        ("bill_discount_label", &query.bill_discount_label),
        ("pay", &query.pay),
        ("pay_method", &query.pay_method),
        ("tendered_yen", &query.tendered_yen),
        ("fix", &query.fix),
    ] {
        if let Some(value) = value.as_deref().filter(|value| !value.is_empty()) {
            href.push_str(&format!("&{key}={}", urlencoding_component(value)));
        }
    }
    if hx {
        place_answer(pool, session, staff, query, Some(msg), href).await
    } else {
        Redirect::to(&href).into_response()
    }
}

/// POST /admin/counter-entry/place — places the working
/// cart as an order, stamped with the entering staff
/// member.
pub async fn place(
    State(pool): State<PgPool>,
    session: Session,
    CurrentStaff(staff): CurrentStaff,
    headers: axum::http::HeaderMap,
    Form(form): Form<PlaceForm>,
) -> Response {
    let hx = super::is_hx(&headers);
    if let Some(response) = gate(&pool, staff.id).await {
        return response;
    }
    let (branch_id, _branches) = crate::session::branch_context(&pool, &session, &staff).await;
    if form.mode == "takeout" {
        let text = crate::session::staff_text(&session).await;
        let name = form.name.as_deref().unwrap_or("").trim().to_string();
        if name.is_empty() || name.chars().count() > 50 {
            let msg = text.msg_enter_the_customer_s_name.to_string();
            return takeout_refused(
                &pool,
                &session,
                &staff,
                hx,
                &form,
                form.draft_id,
                "name",
                msg,
            )
            .await;
        }
        let Some(phone) = crate::controllers::customer::takeout::normalise_phone(
            form.phone.as_deref().unwrap_or(""),
        ) else {
            let msg = text.msg_enter_a_valid_phone_number.to_string();
            return takeout_refused(
                &pool,
                &session,
                &staff,
                hx,
                &form,
                form.draft_id,
                "phone",
                msg,
            )
            .await;
        };
        // The working draft: an explicit draft_id recalls
        // it; without one the staff member's current draft
        // is placed.
        let draft_id = match resolve_takeout_draft(&pool, branch_id, staff.id, form.draft_id).await
        {
            Ok(id) => id,
            Err(e) => return super::server_error("register draft load failed", &e),
        };
        let owner = CartOwner::Draft(draft_id);
        // The bill discount as entered (design section
        // 3.2): validated here, resolved by the placement
        // against the cart's rate groups.
        let typed_discount = match typed_bill_discount(
            form.bill_discount_kind.as_deref(),
            form.bill_discount_value.as_deref(),
        ) {
            Ok(typed) => typed,
            Err(problem) => {
                return takeout_refused(
                    &pool,
                    &session,
                    &staff,
                    hx,
                    &form,
                    Some(draft_id),
                    "bill_discount_value",
                    problem.message().to_string(),
                )
                .await;
            }
        };
        let bill_discount = typed_discount.map(|(kind, value)| {
            crate::services::billing_service::BillDiscountInput {
                kind: kind.to_string(),
                value,
                label: form
                    .bill_discount_label
                    .as_deref()
                    .map(str::trim)
                    .filter(|label| !label.is_empty())
                    .map(str::to_string),
            }
        });
        // DV-19 Pay now: the tender rides into the placement
        // transaction. A malformed number is refused here,
        // before anything is written. An unreadable shown
        // amount can match no total, so it is refused there.
        let tender = if form.pay.as_deref() == Some("now") {
            let method = form.pay_method.clone().unwrap_or_default();
            let typed = |raw: &Option<String>| {
                raw.as_deref()
                    .map(str::trim)
                    .filter(|raw| !raw.is_empty())
                    .map(crate::validation::whole_number)
            };
            let tendered_yen = match typed(&form.tendered_yen) {
                Some(None) if method == "cash" => {
                    return takeout_refused(
                        &pool,
                        &session,
                        &staff,
                        hx,
                        &form,
                        Some(draft_id),
                        "tendered_yen",
                        text.pos_pay_tendered_unreadable.to_string(),
                    )
                    .await;
                }
                tendered => tendered.flatten(),
            };
            Some(ordering_service::CounterTender {
                method,
                tendered_yen,
                claimed_amount_yen: typed(&form.amount_yen).map(|amount| amount.unwrap_or(-1)),
            })
        } else {
            None
        };
        return match ordering_service::place_takeout_order_for_owner(
            &pool,
            &owner,
            &name,
            &phone,
            Some(staff.id),
            bill_discount.as_ref(),
            tender.as_ref(),
            &ordering_service::Confirmed::Staff { total_yen: None },
        )
        .await
        {
            Ok((order_id, pickup_number, resolved_discount)) => {
                super::audit(
                    &pool,
                    Some(staff.id),
                    "counter_entry.place",
                    Some("order"),
                    Some(order_id),
                    Some(if tender.is_some() {
                        "takeout (counter entry, paid now)"
                    } else {
                        "takeout (counter entry)"
                    }),
                )
                .await;
                if let Some(input) = &bill_discount
                    && resolved_discount > 0
                {
                    super::audit(
                        &pool,
                        Some(staff.id),
                        "order.discount",
                        Some("order"),
                        Some(order_id),
                        Some(&format!(
                            "bill {} {} -> {} yen",
                            input.kind, input.value, resolved_discount
                        )),
                    )
                    .await;
                }
                if hx {
                    let query = ContextQuery {
                        mode: Some("takeout".to_string()),
                        placed: Some(order_id),
                        pickup: Some(pickup_number.clone()),
                        ..ContextQuery::default()
                    };
                    return place_answer(
                        &pool,
                        &session,
                        &staff,
                        query,
                        None,
                        home_href("takeout", None, None, Some(order_id), Some(&pickup_number)),
                    )
                    .await;
                }
                Redirect::to(&home_href(
                    "takeout",
                    None,
                    None,
                    Some(order_id),
                    Some(&pickup_number),
                ))
                .into_response()
            }
            Err(AppError::Conflict(message)) => {
                let fix = if message == ordering_service::PAY_NOW_TENDERED_MISSING
                    || message.starts_with(ordering_service::PAY_NOW_SHORT_PREFIX)
                {
                    "tendered_yen"
                } else {
                    ""
                };
                let msg = if message == ordering_service::PAY_NOW_MISMATCH {
                    // Names the total as it is now; the slip
                    // below asks for the same amount.
                    match cart_repository::list_lines(&pool, &owner).await {
                        Ok(lines) => text.fill1(
                            text.pos_pay_total_changed,
                            display_price(bill_quote(&lines, typed_discount).0),
                        ),
                        Err(e) => {
                            return super::server_error("register cart load failed", &e);
                        }
                    }
                } else {
                    pay_now_message(&text, &message).unwrap_or_else(|| staff_message(&message))
                };
                takeout_refused(&pool, &session, &staff, hx, &form, Some(draft_id), fix, msg).await
            }
            Err(e) => super::server_error("counter entry placement failed", &e),
        };
    }
    // Dine-in: the session behind the chosen table.
    let Some(table_id) = form.table_id else {
        return refuse_answer(
            hx,
            home_href(
                "dine_in",
                None,
                Some(crate::staff_text::current().pos_choose_table),
                None,
                None,
            ),
        );
    };
    match register_table(&pool, branch_id, table_id).await {
        Ok(()) => {}
        Err(AppError::Conflict(message)) => {
            return refuse_answer(
                hx,
                home_href("dine_in", None, Some(&staff_message(&message)), None, None),
            );
        }
        Err(e) => return super::server_error("register table load failed", &e),
    }
    let place_session = session.clone();
    let session = match ordering_service::open_table_session(&pool, table_id).await {
        Ok(session) => session,
        Err(e) => return super::server_error("register session load failed", &e),
    };
    match ordering_service::place_dine_in_order(
        &pool,
        session.id,
        Some(staff.id),
        None,
        &ordering_service::Confirmed::Staff { total_yen: None },
    )
    .await
    {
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
            if hx {
                let query = ContextQuery {
                    mode: Some("dine_in".to_string()),
                    table_id: Some(table_id),
                    placed: Some(order_id),
                    ..ContextQuery::default()
                };
                return place_answer(
                    &pool,
                    &place_session,
                    &staff,
                    query,
                    None,
                    home_href("dine_in", Some(table_id), None, Some(order_id), None),
                )
                .await;
            }
            Redirect::to(&home_href(
                "dine_in",
                Some(table_id),
                None,
                Some(order_id),
                None,
            ))
            .into_response()
        }
        Err(AppError::Conflict(message)) => {
            let msg = staff_message(&message);
            if hx {
                return place_answer(
                    &pool,
                    &place_session,
                    &staff,
                    ContextQuery {
                        mode: Some("dine_in".to_string()),
                        table_id: Some(table_id),
                        ..ContextQuery::default()
                    },
                    Some(msg.clone()),
                    home_href("dine_in", Some(table_id), Some(&msg), None, None),
                )
                .await;
            }
            Redirect::to(&home_href(
                "dine_in",
                Some(table_id),
                Some(&msg),
                None,
                None,
            ))
            .into_response()
        }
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
    #[serde(default, deserialize_with = "super::empty_as_none_i64")]
    pub table_id: Option<i64>,
    /// The takeout working draft.
    #[serde(default, deserialize_with = "super::empty_as_none_i64")]
    pub draft_id: Option<i64>,
    /// The cart line to change.
    pub line_id: i64,
    /// The new quantity, as typed (0 removes the line).
    pub quantity: Option<String>,
    /// The slip's tax context for new lines, carried so
    /// the return to the register keeps it.
    pub tax_context: Option<String>,
}

/// A typed quantity by the shared number rule; None when it
/// cannot be read.
fn typed_quantity(raw: &str) -> Option<i32> {
    crate::validation::whole_number(raw).and_then(|value| i32::try_from(value).ok())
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
    session: Session,
    CurrentStaff(staff): CurrentStaff,
    headers: axum::http::HeaderMap,
    Form(form): Form<LineForm>,
) -> Response {
    if let Some(response) = gate(&pool, staff.id).await {
        return response;
    }
    let hx = super::is_hx(&headers);
    // The tower session, kept under its own name: the
    // resolve below shadows `session` with the table
    // session in most of these handlers.
    let tower_session = session.clone();
    let (branch_id, _branches) = crate::session::branch_context(&pool, &session, &staff).await;
    let mode = if form.mode == "takeout" {
        "takeout"
    } else {
        "dine_in"
    };
    let (owner, session, draft_id) = match resolve_owner(
        &pool,
        branch_id,
        staff.id,
        mode,
        form.table_id,
        form.draft_id,
        true,
    )
    .await
    {
        Ok(Some(pair)) => pair,
        Ok(None) => {
            return refuse_answer(
                hx,
                home_href(
                    mode,
                    None,
                    Some(crate::staff_text::current().pos_choose_table),
                    None,
                    None,
                ),
            );
        }
        Err(AppError::Conflict(message)) => {
            return refuse_answer(
                hx,
                home_href(mode, None, Some(&staff_message(&message)), None, None),
            );
        }
        Err(e) => return super::server_error("register session load failed", &e),
    };
    if let Some(session) = &session
        && session.status != "open"
    {
        let message = staff_message(CUSTOMER_SESSION_FROZEN_MESSAGE);
        let href = home_href(mode, form.table_id, Some(&message), None, None);
        if hx {
            return slip_answer(
                &pool,
                &tower_session,
                &staff,
                mode,
                form.table_id,
                draft_id,
                valid_tax_context(form.tax_context.as_deref()),
                Some(message),
                None,
                href,
            )
            .await;
        }
        return Redirect::to(&href).into_response();
    }
    // An unreadable or negative quantity changes nothing: only a
    // typed 0 removes the line.
    let Some(quantity) = form
        .quantity
        .as_deref()
        .and_then(typed_quantity)
        .filter(|quantity| *quantity >= 0)
    else {
        let message = crate::staff_text::current()
            .msg_quantity_must_be_between_1
            .to_string();
        let tax_context = valid_tax_context(form.tax_context.as_deref());
        let href = with_tax_context(
            home_href_d(mode, form.table_id, draft_id, Some(&message), None, None),
            tax_context,
        );
        if hx {
            return slip_answer(
                &pool,
                &tower_session,
                &staff,
                mode,
                form.table_id,
                draft_id,
                tax_context,
                Some(message),
                None,
                href,
            )
            .await;
        }
        return Redirect::to(&href).into_response();
    };
    if quantity == 0 {
        // UX-C8: a removal is answered with the Undo toast.
        let tax_context = valid_tax_context(form.tax_context.as_deref());
        let href = with_tax_context(
            home_href_d(mode, form.table_id, draft_id, None, None, None),
            tax_context,
        );
        return match remove_with_undo(&pool, &tower_session, &owner, &[form.line_id]).await {
            Ok(removed) if hx => {
                slip_answer_undo(
                    &pool,
                    &tower_session,
                    &staff,
                    UndoContext {
                        mode,
                        table_id: form.table_id,
                        draft_id,
                        tax_context,
                    },
                    removed,
                    href,
                )
                .await
            }
            Ok(_) => Redirect::to(&href).into_response(),
            Err(e) => super::server_error("register line remove failed", &e),
        };
    }
    match cart_repository::set_quantity(&pool, &owner, form.line_id, quantity).await {
        Ok(()) => {
            let href = with_tax_context(
                home_href_d(mode, form.table_id, draft_id, None, None, None),
                valid_tax_context(form.tax_context.as_deref()),
            );
            if hx {
                slip_answer(
                    &pool,
                    &tower_session,
                    &staff,
                    mode,
                    form.table_id,
                    draft_id,
                    valid_tax_context(form.tax_context.as_deref()),
                    None,
                    None,
                    href,
                )
                .await
            } else {
                Redirect::to(&href).into_response()
            }
        }
        Err(e) => super::server_error("register line update failed", &e),
    }
}

/// The line discount form (design section 3.2): one cart
/// line's discount kind and entered value; an empty kind
/// clears the discount.
#[derive(Debug, Deserialize)]
pub struct LineDiscountForm {
    /// "dine_in" or "takeout".
    pub mode: String,
    /// The dine-in table (dine-in mode).
    #[serde(default, deserialize_with = "super::empty_as_none_i64")]
    pub table_id: Option<i64>,
    /// The takeout working draft.
    #[serde(default, deserialize_with = "super::empty_as_none_i64")]
    pub draft_id: Option<i64>,
    /// The cart line to discount.
    pub line_id: i64,
    /// 'yen', 'percent', or empty to clear.
    pub discount_kind: Option<String>,
    /// The value (yen or whole percent), as typed.
    pub discount_value: Option<String>,
    /// The slip's tax context for new lines, carried so
    /// the return to the register keeps it.
    pub tax_context: Option<String>,
}

/// POST /admin/counter-entry/line-discount — sets or
/// clears one working cart line's item discount. The
/// resolved yen is computed from the line's current
/// gross here (design section 3.3) and stored with the
/// entered form; the audit row carries both.
pub async fn line_discount(
    State(pool): State<PgPool>,
    session: Session,
    CurrentStaff(staff): CurrentStaff,
    headers: axum::http::HeaderMap,
    Form(form): Form<LineDiscountForm>,
) -> Response {
    if let Some(response) = gate(&pool, staff.id).await {
        return response;
    }
    let hx = super::is_hx(&headers);
    // The tower session, kept under its own name: the
    // resolve below shadows `session` with the table
    // session in most of these handlers.
    let tower_session = session.clone();
    let (branch_id, _branches) = crate::session::branch_context(&pool, &session, &staff).await;
    let mode = if form.mode == "takeout" {
        "takeout"
    } else {
        "dine_in"
    };
    let (owner, session, draft_id) = match resolve_owner(
        &pool,
        branch_id,
        staff.id,
        mode,
        form.table_id,
        form.draft_id,
        true,
    )
    .await
    {
        Ok(Some(pair)) => pair,
        Ok(None) => {
            return refuse_answer(
                hx,
                home_href(
                    mode,
                    None,
                    Some(crate::staff_text::current().pos_choose_table),
                    None,
                    None,
                ),
            );
        }
        Err(AppError::Conflict(message)) => {
            return refuse_answer(
                hx,
                home_href(mode, None, Some(&staff_message(&message)), None, None),
            );
        }
        Err(e) => return super::server_error("register session load failed", &e),
    };
    if let Some(session) = &session
        && session.status != "open"
    {
        let message = staff_message(CUSTOMER_SESSION_FROZEN_MESSAGE);
        let href = home_href(mode, form.table_id, Some(&message), None, None);
        if hx {
            return slip_answer(
                &pool,
                &tower_session,
                &staff,
                mode,
                form.table_id,
                draft_id,
                valid_tax_context(form.tax_context.as_deref()),
                Some(message),
                None,
                href,
            )
            .await;
        }
        return Redirect::to(&href).into_response();
    }
    let lines = match cart_repository::list_lines(&pool, &owner).await {
        Ok(lines) => lines,
        Err(e) => return super::server_error("register cart load failed", &e),
    };
    let Some(line) = lines.iter().find(|line| line.line.id == form.line_id) else {
        {
            let href = home_href_d(
                mode,
                form.table_id,
                draft_id,
                Some(crate::staff_text::current().msg_that_line_is_no_longer),
                None,
                None,
            );
            if hx {
                return slip_answer(
                    &pool,
                    &tower_session,
                    &staff,
                    mode,
                    form.table_id,
                    draft_id,
                    valid_tax_context(form.tax_context.as_deref()),
                    Some(
                        crate::staff_text::current()
                            .msg_that_line_is_no_longer
                            .to_string(),
                    ),
                    None,
                    href,
                )
                .await;
            }
            return Redirect::to(&href).into_response();
        }
    };
    let kind = form
        .discount_kind
        .as_deref()
        .map(str::trim)
        .filter(|kind| !kind.is_empty());
    let (kind, value, resolved) = match kind {
        None => (None, None, 0),
        Some(kind) => {
            let raw = form.discount_value.as_deref().unwrap_or("");
            let gross = line.gross_line_total_yen();
            let text = crate::staff_text::current();
            let read = match kind {
                "yen" => crate::validation::whole_number(raw)
                    .filter(|value| *value > 0)
                    .map(|value| ("yen", value, value.min(gross)))
                    .ok_or(text.msg_enter_a_yen_discount_over),
                "percent" => crate::validation::percent_number(raw)
                    .filter(|value| (1..=100).contains(value))
                    .map(|value| ("percent", value, gross * value / 100))
                    .ok_or(text.msg_enter_a_percent_discount_between),
                _ => Err(text.msg_unknown_discount_kind),
            };
            match read {
                Ok((kind, value, resolved)) => (Some(kind), Some(value), resolved),
                Err(message) => {
                    let tax_context = valid_tax_context(form.tax_context.as_deref());
                    let href = with_tax_context(
                        home_href_d(mode, form.table_id, draft_id, Some(message), None, None),
                        tax_context,
                    );
                    if !hx {
                        return Redirect::to(&href).into_response();
                    }
                    // The refusal stands beside its field, which
                    // keeps what was typed.
                    let query = ContextQuery {
                        mode: Some(mode.to_string()),
                        table_id: form.table_id,
                        draft_id,
                        tax_context: tax_context.map(str::to_string),
                        ..ContextQuery::default()
                    };
                    return match build_home(&pool, &tower_session, &staff, &query).await {
                        Ok(mut template) => {
                            if let Some(shown) =
                                template.lines.iter_mut().find(|l| l.id == form.line_id)
                            {
                                shown.discount_kind = kind.to_string();
                                shown.discount_value = raw.to_string();
                                shown.discount_error = Some(message.to_string());
                            }
                            super::fragment_response(slip_html(&template, None))
                        }
                        Err(_) => super::hx_full_redirect(Redirect::to(&href).into_response()),
                    };
                }
            }
        }
    };
    match cart_repository::set_line_discount(&pool, &owner, form.line_id, kind, value, resolved)
        .await
    {
        Ok(()) => {
            super::audit(
                &pool,
                Some(staff.id),
                "order.discount",
                Some("cart_line"),
                Some(form.line_id),
                Some(&match (kind, value) {
                    (Some(kind), Some(value)) => {
                        format!("line {kind} {value} -> {resolved} yen")
                    }
                    _ => "line discount cleared".to_string(),
                }),
            )
            .await;
            let href = with_tax_context(
                home_href_d(mode, form.table_id, draft_id, None, None, None),
                valid_tax_context(form.tax_context.as_deref()),
            );
            if hx {
                slip_answer(
                    &pool,
                    &tower_session,
                    &staff,
                    mode,
                    form.table_id,
                    draft_id,
                    valid_tax_context(form.tax_context.as_deref()),
                    None,
                    None,
                    href,
                )
                .await
            } else {
                Redirect::to(&href).into_response()
            }
        }
        Err(e) => super::server_error("register line discount failed", &e),
    }
}

/// The hold form (design section 1.2).
#[derive(Debug, Deserialize)]
pub struct HoldForm {
    /// The takeout working draft to hold.
    #[serde(default, deserialize_with = "super::empty_as_none_i64")]
    pub draft_id: Option<i64>,
    /// The optional memo saved on the held draft.
    pub label: Option<String>,
}

/// POST /admin/counter-entry/hold — holds the working
/// takeout draft and returns to a fresh empty draft.
/// The lines already hang off the draft row, so holding
/// moves nothing; an empty draft is a no-op.
pub async fn hold(
    State(pool): State<PgPool>,
    session: Session,
    CurrentStaff(staff): CurrentStaff,
    Form(form): Form<HoldForm>,
) -> Response {
    if let Some(response) = gate(&pool, staff.id).await {
        return response;
    }
    let (branch_id, _branches) = crate::session::branch_context(&pool, &session, &staff).await;
    let text = crate::session::staff_text(&session).await;
    // DV-10: an empty receipt is refused before anything is
    // resolved, so the refusal never creates a draft row.
    let requested_lines = match form.draft_id {
        Some(id) => match cart_repository::list_lines(&pool, &CartOwner::Draft(id)).await {
            Ok(lines) => lines.len(),
            Err(e) => return super::server_error("register cart load failed", &e),
        },
        None => 0,
    };
    let key_lines = match cart_repository::count_key_lines(&pool, &takeout_key(staff.id)).await {
        Ok(count) => count,
        Err(e) => return super::server_error("register cart load failed", &e),
    };
    if requested_lines == 0 && key_lines == 0 {
        return Redirect::to(&home_href_d(
            "takeout",
            None,
            form.draft_id,
            Some(text.counter_hold_empty),
            None,
            None,
        ))
        .into_response();
    }
    let draft_id = match resolve_takeout_draft(&pool, branch_id, staff.id, form.draft_id).await {
        Ok(id) => id,
        Err(e) => return super::server_error("register draft load failed", &e),
    };
    let lines = match cart_repository::list_lines(&pool, &CartOwner::Draft(draft_id)).await {
        Ok(lines) => lines,
        Err(e) => return super::server_error("register cart load failed", &e),
    };
    if lines.is_empty() {
        return Redirect::to(&home_href_d(
            "takeout",
            None,
            Some(draft_id),
            Some(text.counter_hold_empty),
            None,
            None,
        ))
        .into_response();
    }
    let label = form
        .label
        .as_deref()
        .map(str::trim)
        .filter(|label| !label.is_empty());
    if let Err(e) = cart_repository::set_draft_label(&pool, draft_id, label).await {
        return super::server_error("register hold failed", &e);
    }
    super::audit(
        &pool,
        Some(staff.id),
        "counter_entry.hold",
        Some("register_draft"),
        Some(draft_id),
        label,
    )
    .await;
    match cart_repository::create_draft(&pool, branch_id, staff.id).await {
        Ok(fresh) => Redirect::to(&home_href_d("takeout", None, Some(fresh), None, None, None))
            .into_response(),
        Err(e) => super::server_error("register draft create failed", &e),
    }
}

/// POST /admin/counter-entry/drafts/{id}/delete — deletes
/// one held receipt from the held-receipts page (PD-11).
/// A receipt of another branch reads as absent (W1). Held
/// receipts are never money: payment happens only at
/// placement. Audited.
pub async fn delete_draft(
    State(pool): State<PgPool>,
    session: Session,
    CurrentStaff(staff): CurrentStaff,
    Path(id): Path<i64>,
) -> Response {
    if let Some(response) = gate(&pool, staff.id).await {
        return response;
    }
    let (branch_id, _branches) = crate::session::branch_context(&pool, &session, &staff).await;
    match cart_repository::find_draft(&pool, id).await {
        Ok(Some(draft)) if draft.branch_id == branch_id => {}
        Ok(_) => return super::not_found(),
        Err(e) => return super::server_error("held receipt load failed", &e),
    }
    if let Err(e) = cart_repository::delete_draft(&pool, id).await {
        return super::server_error("held receipt delete failed", &e);
    }
    super::audit(
        &pool,
        Some(staff.id),
        "counter_entry.draft_delete",
        Some("register_draft"),
        Some(id),
        None,
    )
    .await;
    let text = crate::session::staff_text(&session).await;
    Redirect::to(&format!(
        "/admin/counter-entry/drafts?msg={}",
        super::urlencoding_component(text.drafts_deleted)
    ))
    .into_response()
}

/// POST /admin/counter-entry/discard — empties the
/// working cart without placing anything. In takeout
/// mode the draft row itself is deleted (design section
/// 1.2) and the register returns to a fresh draft.
pub async fn discard(
    State(pool): State<PgPool>,
    session: Session,
    CurrentStaff(staff): CurrentStaff,
    Form(form): Form<PlaceForm>,
) -> Response {
    if let Some(response) = gate(&pool, staff.id).await {
        return response;
    }
    let (branch_id, _branches) = crate::session::branch_context(&pool, &session, &staff).await;
    let mode = if form.mode == "takeout" {
        "takeout"
    } else {
        "dine_in"
    };
    let (owner, session, draft_id) = match resolve_owner(
        &pool,
        branch_id,
        staff.id,
        mode,
        form.table_id,
        form.draft_id,
        true,
    )
    .await
    {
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
    if mode == "takeout"
        && let Some(draft_id) = draft_id
    {
        return match cart_repository::delete_draft(&pool, draft_id).await {
            Ok(()) => Redirect::to(&home_href("takeout", None, None, None, None)).into_response(),
            Err(e) => super::server_error("register discard failed", &e),
        };
    }
    match cart_repository::clear(&pool, &owner).await {
        Ok(()) => Redirect::to(&home_href(mode, form.table_id, None, None, None)).into_response(),
        Err(e) => super::server_error("register discard failed", &e),
    }
}

/// The line tax-toggle form (the reference slip's per-line
/// eat-in / takeout switch): one cart line's new tax kind.
#[derive(Debug, Deserialize)]
pub struct LineTaxKindForm {
    /// "dine_in" or "takeout".
    pub mode: String,
    /// The dine-in table (dine-in mode).
    #[serde(default, deserialize_with = "super::empty_as_none_i64")]
    pub table_id: Option<i64>,
    /// The takeout working draft.
    #[serde(default, deserialize_with = "super::empty_as_none_i64")]
    pub draft_id: Option<i64>,
    /// The cart line to retoggle.
    pub line_id: i64,
    /// 'eat_in' or 'takeout'.
    pub tax_kind: String,
    /// The slip's tax context for new lines, carried so
    /// the return to the register keeps it.
    pub tax_context: Option<String>,
}

/// POST /admin/counter-entry/line-tax-kind -- flips one
/// working cart line's eat-in / takeout tax toggle. The
/// toggle moves only the line's tax breakdown (prices are
/// tax-inclusive): a reduced-rate (8%) line set to eat-in
/// is taxed at the standard 10% from placement on. A frozen
/// dine-in session refuses, exactly like every other line
/// mutation (the cart is shared with the customer's phone).
pub async fn line_tax_kind(
    State(pool): State<PgPool>,
    session: Session,
    CurrentStaff(staff): CurrentStaff,
    headers: axum::http::HeaderMap,
    Form(form): Form<LineTaxKindForm>,
) -> Response {
    if let Some(response) = gate(&pool, staff.id).await {
        return response;
    }
    let hx = super::is_hx(&headers);
    // The tower session, kept under its own name: the
    // resolve below shadows `session` with the table
    // session in most of these handlers.
    let tower_session = session.clone();
    let (branch_id, _branches) = crate::session::branch_context(&pool, &session, &staff).await;
    let mode = if form.mode == "takeout" {
        "takeout"
    } else {
        "dine_in"
    };
    if form.tax_kind != "eat_in" && form.tax_kind != "takeout" {
        return refuse_answer(
            hx,
            home_href_d(
                mode,
                form.table_id,
                form.draft_id,
                Some(crate::staff_text::current().msg_unknown_tax_kind),
                None,
                None,
            ),
        );
    }
    let (owner, session, draft_id) = match resolve_owner(
        &pool,
        branch_id,
        staff.id,
        mode,
        form.table_id,
        form.draft_id,
        true,
    )
    .await
    {
        Ok(Some(pair)) => pair,
        Ok(None) => {
            return refuse_answer(
                hx,
                home_href(
                    mode,
                    None,
                    Some(crate::staff_text::current().pos_choose_table),
                    None,
                    None,
                ),
            );
        }
        Err(AppError::Conflict(message)) => {
            return refuse_answer(
                hx,
                home_href(mode, None, Some(&staff_message(&message)), None, None),
            );
        }
        Err(e) => return super::server_error("register session load failed", &e),
    };
    if let Some(session) = &session
        && session.status != "open"
    {
        let message = staff_message(CUSTOMER_SESSION_FROZEN_MESSAGE);
        let href = home_href(mode, form.table_id, Some(&message), None, None);
        if hx {
            return slip_answer(
                &pool,
                &tower_session,
                &staff,
                mode,
                form.table_id,
                draft_id,
                valid_tax_context(form.tax_context.as_deref()),
                Some(message),
                None,
                href,
            )
            .await;
        }
        return Redirect::to(&href).into_response();
    }
    match cart_repository::set_line_tax_kind(&pool, &owner, form.line_id, Some(&form.tax_kind))
        .await
    {
        Ok(()) => {
            super::audit(
                &pool,
                Some(staff.id),
                "order.tax_kind",
                Some("cart_line"),
                Some(form.line_id),
                Some(&format!("line tax kind -> {}", form.tax_kind)),
            )
            .await;
            let href = with_tax_context(
                home_href_d(mode, form.table_id, draft_id, None, None, None),
                valid_tax_context(form.tax_context.as_deref()),
            );
            if hx {
                slip_answer(
                    &pool,
                    &tower_session,
                    &staff,
                    mode,
                    form.table_id,
                    draft_id,
                    valid_tax_context(form.tax_context.as_deref()),
                    None,
                    None,
                    href,
                )
                .await
            } else {
                Redirect::to(&href).into_response()
            }
        }
        Err(e) => super::server_error("register line tax kind failed", &e),
    }
}

/// The custom-item form (the reference register's custom
/// product key): a name, a tax-inclusive price and a tax
/// rate keyed in at the counter, with a quantity.
#[derive(Debug, Deserialize)]
pub struct CustomItemForm {
    /// "dine_in" or "takeout".
    pub mode: String,
    /// The dine-in table (dine-in mode).
    #[serde(default, deserialize_with = "super::empty_as_none_i64")]
    pub table_id: Option<i64>,
    /// The takeout working draft.
    #[serde(default, deserialize_with = "super::empty_as_none_i64")]
    pub draft_id: Option<i64>,
    /// The ad-hoc item's name as it prints.
    pub name: Option<String>,
    /// Tax-inclusive unit price in yen, as typed.
    pub price_yen: Option<String>,
    /// Tax class: 'standard' or 'reduced'. The rate is
    /// never posted; the server resolves it from the class
    /// and the line's eat-in / takeout mode.
    pub tax_class: Option<String>,
    /// How many (1-20, the shared line cap), as typed; empty
    /// is one.
    pub quantity: Option<String>,
    /// The slip's tax context for new lines, carried so
    /// the return to the register keeps it.
    pub tax_context: Option<String>,
}

/// A custom item as read from its form.
struct CustomItem<'a> {
    name: &'a str,
    price_yen: i64,
    tax_class: &'static str,
    quantity: i32,
}

/// Reads the custom-item form, or says which entry is wrong.
fn read_custom_item(form: &CustomItemForm) -> Result<CustomItem<'_>, &'static str> {
    let text = crate::staff_text::current();
    let name = form
        .name
        .as_deref()
        .map(str::trim)
        .filter(|name| !name.is_empty() && name.chars().count() <= 50)
        .ok_or(text.msg_enter_a_name_for_the)?;
    let price_yen = form
        .price_yen
        .as_deref()
        .and_then(crate::validation::whole_number)
        .filter(|price| (1..=999_999).contains(price))
        .ok_or(text.msg_enter_a_price_between_1)?;
    let tax_class = form
        .tax_class
        .as_deref()
        .and_then(crate::models::tax::parse_class)
        .ok_or(text.msg_choose_the_tax_class)?;
    let quantity = match form.quantity.as_deref().map(str::trim) {
        None | Some("") => Some(1),
        Some(raw) => typed_quantity(raw),
    }
    .filter(|quantity| (1..=cart_repository::MAX_LINE_QUANTITY).contains(quantity))
    .ok_or(text.msg_quantity_must_be_between_1)?;
    Ok(CustomItem {
        name,
        price_yen,
        tax_class,
        quantity,
    })
}

/// POST /admin/counter-entry/custom -- adds one custom
/// (ad-hoc) line to the working cart. The line carries its
/// own name, price and tax class; placement snapshots them onto
/// the order line like any menu item's. The tax toggle
/// starts at the register's context (eat-in at a table,
/// takeout at the counter) and can be flipped per line
/// afterwards, exactly like a menu line.
pub async fn custom_item(
    State(pool): State<PgPool>,
    session: Session,
    CurrentStaff(staff): CurrentStaff,
    headers: axum::http::HeaderMap,
    Form(form): Form<CustomItemForm>,
) -> Response {
    if let Some(response) = gate(&pool, staff.id).await {
        return response;
    }
    let hx = super::is_hx(&headers);
    // The tower session, kept under its own name: the
    // resolve below shadows `session` with the table
    // session in most of these handlers.
    let tower_session = session.clone();
    let (branch_id, _branches) = crate::session::branch_context(&pool, &session, &staff).await;
    let mode = if form.mode == "takeout" {
        "takeout"
    } else {
        "dine_in"
    };
    let tax_context = valid_tax_context(form.tax_context.as_deref());
    let CustomItem {
        name,
        price_yen,
        tax_class,
        quantity,
    } = match read_custom_item(&form) {
        Ok(item) => item,
        // The answer replaces the slip only, so the panel stays
        // open with everything typed.
        Err(message) => {
            let href = with_tax_context(
                home_href_d(
                    mode,
                    form.table_id,
                    form.draft_id,
                    Some(message),
                    None,
                    None,
                ),
                tax_context,
            );
            if hx {
                return slip_answer(
                    &pool,
                    &tower_session,
                    &staff,
                    mode,
                    form.table_id,
                    form.draft_id,
                    tax_context,
                    Some(message.to_string()),
                    None,
                    href,
                )
                .await;
            }
            return Redirect::to(&href).into_response();
        }
    };
    let (owner, session, draft_id) = match resolve_owner(
        &pool,
        branch_id,
        staff.id,
        mode,
        form.table_id,
        form.draft_id,
        true,
    )
    .await
    {
        Ok(Some(pair)) => pair,
        Ok(None) => {
            let message = crate::staff_text::current().pos_choose_table;
            let href = home_href(mode, None, Some(message), None, None);
            if hx {
                return slip_answer(
                    &pool,
                    &tower_session,
                    &staff,
                    mode,
                    None,
                    None,
                    tax_context,
                    Some(message.to_string()),
                    None,
                    href,
                )
                .await;
            }
            return Redirect::to(&href).into_response();
        }
        Err(AppError::Conflict(message)) => {
            return refuse_answer(
                hx,
                home_href(mode, None, Some(&staff_message(&message)), None, None),
            );
        }
        Err(e) => return super::server_error("register session load failed", &e),
    };
    if let Some(session) = &session
        && session.status != "open"
    {
        let message = staff_message(CUSTOMER_SESSION_FROZEN_MESSAGE);
        let href = home_href(mode, form.table_id, Some(&message), None, None);
        if hx {
            return slip_answer(
                &pool,
                &tower_session,
                &staff,
                mode,
                form.table_id,
                draft_id,
                valid_tax_context(form.tax_context.as_deref()),
                Some(message),
                None,
                href,
            )
            .await;
        }
        return Redirect::to(&href).into_response();
    }
    match cart_repository::insert_custom_line(
        &pool, &owner, name, price_yen, tax_class, quantity, None,
    )
    .await
    {
        Ok(line_id) => {
            super::audit(
                &pool,
                Some(staff.id),
                "counter_entry.custom_item",
                Some("cart_line"),
                Some(line_id),
                Some(&format!(
                    "custom '{name}' {price_yen} yen class {tax_class} x{quantity}"
                )),
            )
            .await;
            let mut href = with_tax_context(
                home_href_d(mode, form.table_id, draft_id, None, None, None),
                valid_tax_context(form.tax_context.as_deref()),
            );
            href.push_str(&format!("&added={line_id}#current-order"));
            if hx {
                return slip_answer(
                    &pool,
                    &tower_session,
                    &staff,
                    mode,
                    form.table_id,
                    draft_id,
                    valid_tax_context(form.tax_context.as_deref()),
                    None,
                    Some(line_id),
                    href,
                )
                .await;
            }
            Redirect::to(&href).into_response()
        }
        Err(e) => super::server_error("register custom item failed", &e),
    }
}

/// POST /admin/counter-entry/delete-selected -- removes
/// the slip's ticked lines at once (the reference slip's
/// Delete selected). The ticked line IDs ride in `sel_<id>`
/// fields, the register item page's own prefix-parsing
/// pattern. A frozen dine-in session refuses, as every
/// line mutation does.
pub async fn delete_selected(
    State(pool): State<PgPool>,
    session: Session,
    CurrentStaff(staff): CurrentStaff,
    headers: axum::http::HeaderMap,
    Form(form): Form<HashMap<String, String>>,
) -> Response {
    if let Some(response) = gate(&pool, staff.id).await {
        return response;
    }
    let hx = super::is_hx(&headers);
    // The tower session, kept under its own name: the
    // resolve below shadows `session` with the table
    // session in most of these handlers.
    let tower_session = session.clone();
    let (branch_id, _branches) = crate::session::branch_context(&pool, &session, &staff).await;
    let mode = if form.get("mode").map(String::as_str) == Some("takeout") {
        "takeout"
    } else {
        "dine_in"
    };
    let table_id: Option<i64> = form.get("table_id").and_then(|value| value.parse().ok());
    let draft_param: Option<i64> = form.get("draft_id").and_then(|value| value.parse().ok());
    let tax_context = valid_tax_context(form.get("tax_context").map(String::as_str));
    let (owner, session, draft_id) = match resolve_owner(
        &pool,
        branch_id,
        staff.id,
        mode,
        table_id,
        draft_param,
        true,
    )
    .await
    {
        Ok(Some(pair)) => pair,
        Ok(None) => {
            return refuse_answer(
                hx,
                home_href(
                    mode,
                    None,
                    Some(crate::staff_text::current().pos_choose_table),
                    None,
                    None,
                ),
            );
        }
        Err(AppError::Conflict(message)) => {
            return refuse_answer(
                hx,
                home_href(mode, None, Some(&staff_message(&message)), None, None),
            );
        }
        Err(e) => return super::server_error("register session load failed", &e),
    };
    if let Some(session) = &session
        && session.status != "open"
    {
        let message = staff_message(CUSTOMER_SESSION_FROZEN_MESSAGE);
        let href = home_href(mode, table_id, Some(&message), None, None);
        if hx {
            return slip_answer(
                &pool,
                &tower_session,
                &staff,
                mode,
                table_id,
                draft_id,
                tax_context,
                Some(message),
                None,
                href,
            )
            .await;
        }
        return Redirect::to(&href).into_response();
    }
    let line_ids: Vec<i64> = form
        .keys()
        .filter_map(|key| key.strip_prefix("sel_"))
        .filter_map(|suffix| suffix.parse().ok())
        .collect();
    // UX-C8: no confirm sheet; the removal answers with Undo.
    match remove_with_undo(&pool, &tower_session, &owner, &line_ids).await {
        Ok(removed) => {
            let href = with_tax_context(
                home_href_d(mode, table_id, draft_id, None, None, None),
                tax_context,
            );
            if hx {
                slip_answer_undo(
                    &pool,
                    &tower_session,
                    &staff,
                    UndoContext {
                        mode,
                        table_id,
                        draft_id,
                        tax_context,
                    },
                    removed,
                    href,
                )
                .await
            } else {
                Redirect::to(&href).into_response()
            }
        }
        Err(e) => super::server_error("register delete selected failed", &e),
    }
}

/* ---------------------------------------------------------
UX-C8 undo-safe line removal (W4-R3, UQ4-9). A removal
takes the lines out at once and keeps them, exactly as
stored, in the staff session for the Undo window; Undo
puts the same rows back. Only unplaced cart lines (a
draft's or a table's counter cart) are ever on the slip.
--------------------------------------------------------- */

/// The staff-session key of the last removal's snapshot.
const POS_UNDO_KEY: &str = "pos_undo";
/// How long the slip offers Undo (the toast's life).
const UNDO_WINDOW_MS: i64 = 5_000;
/// Server-side allowance past the window for the tap's
/// round trip; after it Undo is refused.
const UNDO_GRACE_MS: i64 = 2_000;

/// The last removal, kept for Undo.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
struct UndoSnapshot {
    /// The toast's token: Undo must name it.
    token: String,
    /// When the lines were removed, epoch milliseconds.
    at_ms: i64,
    /// Set once restored, so a repeated Undo is a no-op.
    restored: bool,
    /// The removed lines.
    lines: Vec<cart_repository::RemovedLine>,
}

/// What a removal answer needs to rebuild the slip.
struct UndoContext<'a> {
    mode: &'a str,
    table_id: Option<i64>,
    draft_id: Option<i64>,
    tax_context: Option<&'a str>,
}

/// The removal just made: how many lines and the token.
struct Removed {
    count: usize,
    token: String,
}

/// Removes the owner's lines and keeps them for Undo
/// (replacing any earlier snapshot: only the last removal
/// can be undone).
async fn remove_with_undo(
    pool: &PgPool,
    tower_session: &Session,
    owner: &CartOwner,
    line_ids: &[i64],
) -> Result<Removed, AppError> {
    let lines = cart_repository::take_lines(pool, owner, line_ids).await?;
    let token = uuid::Uuid::new_v4().simple().to_string();
    let count = lines.len();
    if count > 0 {
        let snapshot = UndoSnapshot {
            token: token.clone(),
            at_ms: chrono::Utc::now().timestamp_millis(),
            restored: false,
            lines,
        };
        if let Err(e) = tower_session.insert(POS_UNDO_KEY, snapshot).await {
            // The lines are gone either way; without the
            // snapshot an Undo answers "too late".
            tracing::warn!("counter undo snapshot not kept: {e}");
        }
    }
    Ok(Removed { count, token })
}

/// The toast fragment (swapped out of band into the slot
/// beside the slip, so slip refreshes never drop it).
fn undo_toast_html(
    text: &crate::staff_text::StaffText,
    ctx: &UndoContext<'_>,
    removed: &Removed,
) -> String {
    if removed.count == 0 {
        return "<div id=\"pos-undo\" hx-swap-oob=\"innerHTML\"></div>".to_string();
    }
    let message = if removed.count == 1 {
        text.pos_undo_removed_one.to_string()
    } else {
        text.pos_undo_removed_many
            .replacen("{}", &removed.count.to_string(), 1)
    };
    let mut hidden = format!(
        "<input type=\"hidden\" name=\"mode\" value=\"{}\"><input type=\"hidden\" name=\"token\" value=\"{}\">",
        escape_fragment_text(ctx.mode),
        escape_fragment_text(&removed.token)
    );
    if let Some(id) = ctx.table_id {
        hidden.push_str(&format!(
            "<input type=\"hidden\" name=\"table_id\" value=\"{id}\">"
        ));
    }
    if let Some(id) = ctx.draft_id {
        hidden.push_str(&format!(
            "<input type=\"hidden\" name=\"draft_id\" value=\"{id}\">"
        ));
    }
    if let Some(tax) = ctx.tax_context {
        hidden.push_str(&format!(
            "<input type=\"hidden\" name=\"tax_context\" value=\"{}\">",
            escape_fragment_text(tax)
        ));
    }
    format!(
        "<div id=\"pos-undo\" hx-swap-oob=\"innerHTML\"><div class=\"pos-undo\" role=\"status\" data-undo-toast data-undo-ms=\"{UNDO_WINDOW_MS}\">\
         <span class=\"pos-undo-text\">{}</span>\
         <form method=\"post\" action=\"/admin/counter-entry/undo\" class=\"pos-undo-form\" hx-post=\"/admin/counter-entry/undo\" hx-target=\"#current-order\" hx-swap=\"outerHTML\" hx-disabled-elt=\"button[type=submit]\">{hidden}\
         <button type=\"submit\" class=\"pos-undo-button\">{}</button></form></div></div>",
        escape_fragment_text(&message),
        escape_fragment_text(text.pos_undo_button)
    )
}

/// The slip answer after a removal: the slip, then the
/// Undo toast.
async fn slip_answer_undo(
    pool: &PgPool,
    session: &Session,
    staff: &crate::models::staff::StaffIdentity,
    ctx: UndoContext<'_>,
    removed: Removed,
    fallback_href: String,
) -> Response {
    let query = ContextQuery {
        mode: Some(ctx.mode.to_string()),
        table_id: ctx.table_id,
        draft_id: ctx.draft_id,
        tax_context: ctx.tax_context.map(str::to_string),
        ..ContextQuery::default()
    };
    match build_home(pool, session, staff, &query).await {
        Ok(template) => {
            let mut html = slip_html(&template, None);
            html.push_str(&undo_toast_html(&template.text, &ctx, &removed));
            super::fragment_response(html)
        }
        Err(_) => super::hx_full_redirect(Redirect::to(&fallback_href).into_response()),
    }
}

/// The Undo form.
#[derive(Debug, Deserialize)]
pub struct UndoForm {
    /// "dine_in" or "takeout".
    pub mode: String,
    /// The dine-in table (dine-in mode).
    #[serde(default, deserialize_with = "super::empty_as_none_i64")]
    pub table_id: Option<i64>,
    /// The takeout working draft.
    #[serde(default, deserialize_with = "super::empty_as_none_i64")]
    pub draft_id: Option<i64>,
    /// The slip's tax context, carried back.
    pub tax_context: Option<String>,
    /// The toast's token.
    #[serde(default)]
    pub token: String,
}

/// Why an Undo cannot run.
fn undo_refusal(
    snapshot: Option<&UndoSnapshot>,
    token: &str,
    owner: &CartOwner,
    now_ms: i64,
) -> Option<&'static str> {
    let Some(snapshot) = snapshot else {
        return Some("late");
    };
    if snapshot.token != token {
        return Some("late");
    }
    if snapshot.restored {
        return None;
    }
    if now_ms - snapshot.at_ms > UNDO_WINDOW_MS + UNDO_GRACE_MS {
        return Some("late");
    }
    let same_owner = snapshot.lines.iter().all(|line| match owner {
        CartOwner::TableSession(id) => line.table_session_id == Some(*id),
        CartOwner::Draft(id) => line.draft_id == Some(*id),
        CartOwner::Key(key) => line.cart_key.as_deref() == Some(key.as_str()),
    });
    if !same_owner {
        return Some("late");
    }
    None
}

/// POST /admin/counter-entry/undo — UX-C8: puts the last
/// removal's lines back exactly, within the window, while the
/// cart they came from is still open and unplaced. A repeated
/// Undo restores nothing more. Anything else is refused with
/// "Too late to undo".
pub async fn undo(
    State(pool): State<PgPool>,
    session: Session,
    CurrentStaff(staff): CurrentStaff,
    headers: axum::http::HeaderMap,
    Form(form): Form<UndoForm>,
) -> Response {
    if let Some(response) = gate(&pool, staff.id).await {
        return response;
    }
    let hx = super::is_hx(&headers);
    let tower_session = session.clone();
    let (branch_id, _branches) = crate::session::branch_context(&pool, &session, &staff).await;
    let mode = if form.mode == "takeout" {
        "takeout"
    } else {
        "dine_in"
    };
    let tax_context = valid_tax_context(form.tax_context.as_deref());
    let late = crate::staff_text::current().pos_undo_too_late.to_string();
    let href_with = |msg: Option<&str>, draft_id: Option<i64>| {
        with_tax_context(
            home_href_d(mode, form.table_id, draft_id, msg, None, None),
            tax_context,
        )
    };
    let (owner, table_session, draft_id) = match resolve_owner(
        &pool,
        branch_id,
        staff.id,
        mode,
        form.table_id,
        form.draft_id,
        true,
    )
    .await
    {
        Ok(Some(found)) => found,
        Ok(None) | Err(AppError::Conflict(_)) => {
            return refuse_answer(hx, href_with(Some(&late), form.draft_id));
        }
        Err(e) => return super::server_error("register session load failed", &e),
    };
    let snapshot: Option<UndoSnapshot> = tower_session.get(POS_UNDO_KEY).await.ok().flatten();
    let now_ms = chrono::Utc::now().timestamp_millis();
    let mut refusal =
        undo_refusal(snapshot.as_ref(), &form.token, &owner, now_ms).map(|_| late.clone());
    // The cart must still be the one the lines left: an open
    // table session with no order placed since, or a draft
    // that still exists (placing a draft removes it).
    if refusal.is_none()
        && let Some(snap) = &snapshot
        && !snap.restored
    {
        if let Some(ts) = &table_session {
            let since = chrono::DateTime::from_timestamp_millis(snap.at_ms)
                .unwrap_or_else(chrono::Utc::now);
            let placed =
                crate::repositories::order_repository::session_orders_since(&pool, ts.id, since)
                    .await
                    .unwrap_or(1);
            if ts.status != "open" || placed > 0 {
                refusal = Some(late.clone());
            }
        }
        if let CartOwner::Draft(id) = owner
            && !matches!(cart_repository::find_draft(&pool, id).await, Ok(Some(_)))
        {
            refusal = Some(late.clone());
        }
    }
    if refusal.is_none()
        && let Some(mut snap) = snapshot
        && !snap.restored
    {
        match cart_repository::restore_lines(&pool, &snap.lines).await {
            Ok(_) => {
                snap.restored = true;
                let _ = tower_session.insert(POS_UNDO_KEY, snap).await;
            }
            Err(e) => {
                tracing::error!("counter undo restore failed: {e}");
                refusal = Some(late.clone());
            }
        }
    }
    let href = href_with(refusal.as_deref(), draft_id);
    if !hx {
        return Redirect::to(&href).into_response();
    }
    let query = ContextQuery {
        mode: Some(mode.to_string()),
        table_id: form.table_id,
        draft_id,
        tax_context: tax_context.map(str::to_string),
        ..ContextQuery::default()
    };
    match build_home(&pool, &tower_session, &staff, &query).await {
        Ok(template) => {
            let mut html = slip_html(&template, refusal.as_deref());
            html.push_str("<div id=\"pos-undo\" hx-swap-oob=\"innerHTML\"></div>");
            super::fragment_response(html)
        }
        Err(_) => super::hx_full_redirect(Redirect::to(&href).into_response()),
    }
}
