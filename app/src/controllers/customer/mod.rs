//! Customer-surface controllers: dine-in ordering here,
//! takeout in Session 4.

pub mod access;
pub mod billing;
pub mod dine_in;
pub mod info;
pub mod takeout;

use axum::http::HeaderMap;
use axum::response::{IntoResponse, Response};
use sqlx::PgPool;
use tower_sessions::Session;

use crate::controllers::render;
use crate::error::AppError;
use crate::models::ordering::{CartLineWithOptions, OrderItemWithOptions, TableSession};
use crate::models::table::DiningTable;
use crate::repositories::{cms_repository, table_repository, table_session_repository};
use crate::session::{SESSION_LANG, SESSION_TABLE_SESSION_ID, SESSION_TABLE_TOKEN_HASH};
use crate::views::customer::dinein::TableErrorTemplate;
use crate::views::customer::{CustomerChrome, InfoLink, NoticeBand};

/// Session key for the one-shot customer flash message: set
/// by a POST that redirects to a board page (the detail-page
/// add landing back on the menu), taken by that page's next
/// render so the confirmation shows exactly once - the staff
/// surface's flash-slot pattern, carried over.
const FLASH_MESSAGE: &str = "flash_message";

/// Stores the one-shot flash message for the next render.
pub async fn set_flash_message(session: &Session, message: String) {
    let _ = session.insert(FLASH_MESSAGE, message).await;
}

/// Takes the one-shot flash message, clearing it so it is
/// shown exactly once.
pub async fn take_flash_message(session: &Session) -> Option<String> {
    let value = session.get::<String>(FLASH_MESSAGE).await.ok().flatten();
    if value.is_some() {
        let _ = session.remove::<String>(FLASH_MESSAGE).await;
    }
    value
}

/// Whether the guest page is in English (UX-G10): the language
/// resolved for this request by `guest_lang::scope` (remembered
/// choice, then the browser's language); outside that scope, the
/// phone session's toggle.
pub async fn is_en(session: &Session) -> bool {
    if let Some(en) = crate::guest_lang::current() {
        return en;
    }
    session
        .get::<String>(SESSION_LANG)
        .await
        .ok()
        .flatten()
        .as_deref()
        == Some("en")
}

/// The table binding of this phone: the table and its live
/// session, resolved from the phone session's stored table
/// session ID.
pub struct TableContext {
    /// The bound dining table.
    pub table: DiningTable,
    /// The table's live session.
    pub table_session: TableSession,
    /// This phone's row of the visit (KR-1), when the context came
    /// from the right check; None on the read-only page paths.
    pub phone: Option<crate::repositories::table_phone_repository::Phone>,
}

/// Whether the phone's binding still belongs to the
/// table's current token (RP-06): the binding stores the
/// scanned token's SHA-256 fingerprint, and regeneration
/// replaces the table's stored hash — a phone bound under
/// the old token stops resolving here, while a fresh scan
/// of the new QR rejoins the same sitting. A binding with
/// no fingerprint (bound before RP-06) does not resolve:
/// the phone scans again, once.
pub async fn binding_token_current(pool: &PgPool, session: &Session, table_id: i64) -> bool {
    match binding_token_check(pool, session, table_id).await {
        Ok(current) => current,
        Err(e) => {
            tracing::error!("table token check failed: {e}");
            false
        }
    }
}

/// [`binding_token_current`] with the database failure kept
/// apart from "not current" (app review L3).
pub async fn binding_token_check(
    pool: &PgPool,
    session: &Session,
    table_id: i64,
) -> Result<bool, AppError> {
    let Ok(Some(stored)) = session.get::<String>(SESSION_TABLE_TOKEN_HASH).await else {
        return Ok(false);
    };
    Ok(table_repository::token_hash_of(pool, table_id).await? == Some(stored))
}

/// The customer surface's server-error page when the table
/// binding could not be loaded (app review L3): a database
/// outage is logged and shown as an error, never as "please
/// rescan the QR".
pub async fn context_failed(session: &Session, err: &AppError) -> Response {
    tracing::error!("table binding load failed: {err}");
    error_response(
        crate::messages::CUSTOMER_SERVER_ERROR_MESSAGE.to_string(),
        is_en(session).await,
        axum::http::StatusCode::INTERNAL_SERVER_ERROR,
    )
}

/// Loads the table binding, or None when the phone never
/// scanned a QR (or the sitting has closed). The binding
/// also dies with the table's token and while the table
/// is inactive (RP-06): the documented incident response
/// to a leaked QR — regenerate the token, or deactivate
/// the table — now evicts phones that scanned earlier,
/// not just new entries.
pub async fn table_context(
    pool: &PgPool,
    session: &Session,
) -> Result<Option<TableContext>, AppError> {
    bound_context(pool, session, false).await
}

/// [`table_context`] for the read-only menu, item and cart
/// pages (UX-G1): a closed sitting still resolves, so the
/// phone shows the "bill complete" banner instead of the
/// rescan refusal. Every post keeps [`table_context`], so a
/// closed sitting still refuses adds and placements. The
/// token and active-table checks apply unchanged (RP-06).
pub async fn table_view_context(
    pool: &PgPool,
    session: &Session,
) -> Result<Option<TableContext>, AppError> {
    bound_context(pool, session, true).await
}

async fn bound_context(
    pool: &PgPool,
    session: &Session,
    allow_closed: bool,
) -> Result<Option<TableContext>, AppError> {
    let Some(ts_id) = session
        .get::<i64>(SESSION_TABLE_SESSION_ID)
        .await
        .ok()
        .flatten()
    else {
        return Ok(None);
    };
    let Some(table_session) = table_session_repository::find_by_id(pool, ts_id).await? else {
        return Ok(None);
    };
    if table_session.status == "closed" && !allow_closed {
        return Ok(None);
    }
    let Some(table) = table_repository::find_table(pool, table_session.table_id).await? else {
        return Ok(None);
    };
    if !table.is_active || !binding_token_check(pool, session, table.id).await? {
        return Ok(None);
    }
    Ok(Some(TableContext {
        table,
        table_session,
        phone: None,
    }))
}

/// Renders the polite refusal page with a messages.rs
/// text, localized for the phone session's language (U2).
/// What a refused add hands back to the item page (U8):
/// the quantity, note and chosen option values as typed,
/// so the re-render keeps the customer's input instead of
/// resetting the form.
/// Deserialises an optional numeric field: an empty
/// submitted value reads as None (unset) — never as a
/// parse failure that rejects the whole request with a
/// raw framework error page. A typed number reads by the
/// shared rule ([`crate::validation::whole_number`]).
pub fn empty_as_none_i64<'de, D>(deserializer: D) -> Result<Option<i64>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    use serde::Deserialize;
    use serde::de::Error as _;
    let raw = Option::<String>::deserialize(deserializer)?;
    match raw {
        None => Ok(None),
        Some(text) if text.trim().is_empty() => Ok(None),
        Some(text) => crate::validation::whole_number(&text)
            .map(Some)
            .ok_or_else(|| D::Error::custom("not a whole number")),
    }
}
/// Deserialises an optional numeric field: an empty
/// submitted value reads as None (unset) — never as a
/// parse failure that rejects the whole request with a
/// raw framework error page. A typed number reads by the
/// shared rule ([`crate::validation::whole_number`]).
pub fn empty_as_none_i32<'de, D>(deserializer: D) -> Result<Option<i32>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    use serde::Deserialize;
    use serde::de::Error as _;
    let raw = Option::<String>::deserialize(deserializer)?;
    match raw {
        None => Ok(None),
        Some(text) if text.trim().is_empty() => Ok(None),
        Some(text) => crate::validation::whole_number(&text)
            .and_then(|value| i32::try_from(value).ok())
            .map(Some)
            .ok_or_else(|| D::Error::custom("not a whole number")),
    }
}

pub struct ItemEcho {
    /// Quantity as typed.
    pub quantity: i32,
    /// Note as typed.
    pub note: String,
    /// Chosen option value IDs.
    pub chosen: Vec<i64>,
}

pub fn error_page(message: String, en: bool) -> Response {
    error_response(message, en, axum::http::StatusCode::OK)
}

/// Where the language toggle returns to (C-05): the page the
/// customer was on, when the posted `next` names a page of the
/// SAME front (or a shared info page, or the top page); the
/// front's menu otherwise. The answer to a post (a refused add, a
/// refused order) stands at an address that only takes posts, so
/// it maps to the page the post was sent from. The posted value is
/// never sent back: each page's address is rebuilt from its known
/// parts, so an external URL, a protocol-relative path or a
/// cross-front target falls back exactly like a missing one and
/// the toggle can never become an open redirect. The one query
/// kept is the takeout pickup number, which its two pages need.
pub fn toggle_return(next: Option<&str>, takeout: bool) -> String {
    next.and_then(|raw| known_page(raw, takeout))
        .unwrap_or_else(|| if takeout { "/takeout" } else { "/menu" }.to_string())
}

/// The page of this front a posted address belongs to.
fn known_page(raw: &str, takeout: bool) -> Option<String> {
    let raw = raw.split('#').next().unwrap_or("");
    let (path, query) = raw.split_once('?').unwrap_or((raw, ""));
    let is_id = |text: &str| {
        (1..=18).contains(&text.len()) && text.bytes().all(|byte| byte.is_ascii_digit())
    };
    let parts: Vec<&str> = path.strip_prefix('/')?.split('/').collect();
    let page = match (takeout, parts.as_slice()) {
        (_, [""]) => "/".to_string(),
        (_, ["info", slug]) if crate::validation::is_valid_slug(slug) => format!("/info/{slug}"),
        (false, [page @ ("menu" | "cart" | "orders" | "bill" | "visit-ended" | "scan-again")]) => {
            format!("/{page}")
        }
        (false, ["item", id] | ["item", id, "add"]) if is_id(id) => format!("/item/{id}"),
        (false, ["order"] | ["cart", "line"]) => "/cart".to_string(),
        (false, ["orders", id, "reorder"]) if is_id(id) => "/orders".to_string(),
        (false, ["bill", "request" | "pay-at-register"]) => "/bill".to_string(),
        (true, ["takeout"]) => "/takeout".to_string(),
        (true, ["takeout", "item", id] | ["takeout", "item", id, "add"]) if is_id(id) => {
            format!("/takeout/item/{id}")
        }
        (true, ["takeout", "cart" | "checkout"] | ["takeout", "cart", "line"]) => {
            "/takeout/cart".to_string()
        }
        (true, ["takeout", page @ ("done" | "status")]) => match pickup_query(query) {
            Some(pickup) => format!("/takeout/{page}?pickup={pickup}"),
            None => format!("/takeout/{page}"),
        },
        _ => return None,
    };
    Some(page)
}

/// The pickup number in a takeout page's query, when it looks like
/// one (letters, digits and hyphens only, so it needs no escaping).
fn pickup_query(query: &str) -> Option<String> {
    form_urlencoded::parse(query.as_bytes())
        .find(|(name, _)| name == "pickup")
        .map(|(_, value)| value.into_owned())
        .filter(|value| {
            (1..=20).contains(&value.len())
                && value
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
        })
}

/// The shop's own name as last read from the shop settings, for
/// the error pages built without a database ([`error_response`]):
/// a guest who has seen the shop's name must not meet another one.
static KNOWN_SHOP_NAME: std::sync::RwLock<Option<String>> = std::sync::RwLock::new(None);

/// Keeps the name for [`known_shop_name`].
fn remember_shop_name(name: &str) {
    let same = KNOWN_SHOP_NAME
        .read()
        .is_ok_and(|known| known.as_deref() == Some(name));
    if !same && let Ok(mut known) = KNOWN_SHOP_NAME.write() {
        *known = Some(name.to_string());
    }
}

/// The remembered shop name; the configured one until the settings
/// have been read once.
fn known_shop_name() -> String {
    KNOWN_SHOP_NAME
        .read()
        .ok()
        .and_then(|known| known.clone())
        .unwrap_or_else(|| crate::config::CONFIG.shop_name.clone())
}

/// Reads the shop's name once at start, so the first error page
/// after a restart already carries it.
pub async fn warm_shop_name(pool: PgPool) {
    if let Ok(branch_id) = crate::repositories::branch_repository::default_branch_id(&pool).await
        && let Ok(profile) = cms_repository::get_profile(&pool, branch_id).await
        && !profile.shop_name.trim().is_empty()
    {
        remember_shop_name(&profile.shop_name);
    }
}

/// The customer error page with an explicit status (U12):
/// one styled, localized template for the surface's
/// refusals, misses and failures.
pub fn error_response(message: String, en: bool, status: axum::http::StatusCode) -> Response {
    let mut response = render(TableErrorTemplate {
        asset_version: crate::asset_fingerprint().to_string(),
        en,
        t: crate::customer_text::texts(en),
        message: crate::customer_text::localize_message(&message, en),
        shop_name: known_shop_name(),
        // A failure path may not reach the database: no
        // takeout link rather than one that may lead nowhere.
        takeout_on: false,
    });
    *response.status_mut() = status;
    response
}

/// The refusal page with the shop's real name (C-07):
/// the chrome-aware sibling of error_response for
/// refusal paths whose callers hold the pool (a lost
/// binding, an unavailable item, an unknown info page).
/// The plain error_response remains for the failure
/// paths where the database itself may be the problem -
/// there the name is the last one read from the settings.
pub async fn error_response_chrome(
    pool: &PgPool,
    message: String,
    en: bool,
    status: axum::http::StatusCode,
) -> Response {
    let chrome = customer_chrome(pool, en).await;
    let mut response = render(TableErrorTemplate {
        asset_version: crate::asset_fingerprint().to_string(),
        en,
        t: crate::customer_text::texts(en),
        message: crate::customer_text::localize_message(&message, en),
        shop_name: chrome.shop_name,
        takeout_on: chrome.takeout_on,
    });
    *response.status_mut() = status;
    response
}

/// Picks the display text for a bilingual field: the
/// English text when English is active and an English
/// text is registered, else the Japanese text (the JA
/// fallback the customer surface guarantees).
pub fn pick_text<'a>(ja: &'a str, en_text: Option<&'a str>, en: bool) -> &'a str {
    if en
        && let Some(text) = en_text
        && !text.trim().is_empty()
    {
        return text;
    }
    ja
}

/// Loads the customer chrome (layout footer data): the DB
/// shop profile (Phase B; the config shop name is the
/// fallback when the profile name is blank) and the
/// published content-page links. Profile/page load
/// failures degrade to the config name and no links —
/// the footer must never take a page down.
pub async fn customer_chrome(pool: &PgPool, en: bool) -> CustomerChrome {
    let default_branch = crate::repositories::branch_repository::default_branch_id(pool)
        .await
        .unwrap_or(1);
    let profile = cms_repository::get_profile(pool, default_branch).await.ok();
    let takeout_on = cms_repository::takeout_enabled(pool, default_branch).await;
    let info_links = cms_repository::published_pages(pool)
        .await
        .unwrap_or_default()
        .iter()
        .map(|page| InfoLink {
            href: format!("/info/{}", page.slug),
            label: pick_text(&page.title, page.title_en.as_deref(), en).to_string(),
        })
        .collect();
    match profile {
        Some(profile) => CustomerChrome {
            shop_name: if profile.shop_name.trim().is_empty() {
                crate::config::CONFIG.shop_name.clone()
            } else {
                remember_shop_name(&profile.shop_name);
                profile.shop_name
            },
            phone: profile.phone,
            address: profile.address,
            opening_hours: profile.opening_hours,
            info_links,
            takeout_on,
        },
        None => CustomerChrome {
            shop_name: known_shop_name(),
            phone: String::new(),
            address: String::new(),
            opening_hours: String::new(),
            info_links,
            takeout_on,
        },
    }
}

/// The menu notice band: the published DB notices in
/// display order, language-resolved. The config
/// announcement survives as a single fallback entry only
/// when no notice is published (Phase B brief).
pub async fn menu_notices(pool: &PgPool, en: bool) -> Vec<NoticeBand> {
    let notices = cms_repository::published_notices(pool)
        .await
        .unwrap_or_default();
    if notices.is_empty() {
        let fallback = crate::config::CONFIG.customer_notice.trim();
        if fallback.is_empty() {
            return Vec::new();
        }
        return vec![NoticeBand {
            title: String::new(),
            body: fallback.to_string(),
        }];
    }
    notices
        .iter()
        .map(|notice| NoticeBand {
            title: pick_text(&notice.title, notice.title_en.as_deref(), en).to_string(),
            body: pick_text(&notice.body, notice.body_en.as_deref(), en).to_string(),
        })
        .collect()
}

/// Whether the request came from htmx (the add-to-cart
/// answer switches to fragments then, the EC pattern).
pub fn is_hx(headers: &HeaderMap) -> bool {
    headers
        .get("hx-request")
        .and_then(|value| value.to_str().ok())
        == Some("true")
}

/// Answers an HX request whose page context is gone
/// (the verification build): an `hx-redirect` header
/// makes the client navigate in full to the page's own
/// address, where the plain load renders the proper
/// refusal page — instead of a whole page being
/// swapped into a fragment region.
pub fn hx_navigate(path: &str) -> axum::response::Response {
    let mut response = axum::response::Response::new(axum::body::Body::empty());
    if let Ok(value) = axum::http::HeaderValue::from_str(path) {
        response.headers_mut().insert("hx-redirect", value);
    }
    response
}

/// The page that tells a phone without a table to scan the QR
/// code again.
pub const SCAN_AGAIN_PATH: &str = "/scan-again";

/// The answer to an action of a phone that lost its table (staff
/// reset the phones, the QR code was made anew, or the table was
/// taken out of use): the scan-again page, in full. An htmx
/// request is sent there, so the notice never lands inside
/// another page and the tap never goes unanswered.
pub async fn scan_again(pool: &PgPool, session: &Session, hx: bool) -> Response {
    if hx {
        return hx_navigate(SCAN_AGAIN_PATH);
    }
    let en = is_en(session).await;
    let chrome = customer_chrome(pool, en).await;
    render(crate::views::customer::dinein::ScanAgainTemplate {
        asset_version: crate::asset_fingerprint().to_string(),
        en,
        t: crate::customer_text::texts(en),
        message: crate::customer_text::localize_message(
            crate::messages::CUSTOMER_NO_TABLE_SESSION_MESSAGE,
            en,
        ),
        shop_name: chrome.shop_name,
        takeout_on: chrome.takeout_on,
    })
}

/// Renders one Askama template to a string (the fragment
/// answers for htmx swaps). Templates are compile-time
/// checked; a render failure is logged and yields an
/// empty fragment rather than failing the request.
pub fn fragment<T: askama::Template>(view: T) -> String {
    match view.render() {
        Ok(html) => html,
        Err(error) => {
            tracing::error!("fragment render failed: {error}");
            String::new()
        }
    }
}

/// Wraps a rendered fragment as an HTML response. The
/// content type is load-bearing: the CSRF middleware only
/// injects form tokens into text/html answers, so a
/// fragment returned as a bare String (text/plain) reaches
/// the browser with tokenless forms, and every follow-up
/// submit from the swapped region fails with 403 (usage
/// audit 2026-12-04: a second cart quantity change, and
/// checkout after any quantity change, both died this way).
pub fn fragment_response(html: String) -> Response {
    axum::response::Html(html).into_response()
}

/// Marks a refused add-to-cart answer (GBUG-4): the
/// `HX-Trigger: cart-refused` header tells the item modal's
/// script the add did not happen, whatever fragments the
/// body carries, so the modal stays open with the reason.
pub fn refused_add_header(mut response: Response, refused: bool) -> Response {
    if refused {
        response.headers_mut().insert(
            "HX-Trigger",
            axum::http::HeaderValue::from_static("cart-refused"),
        );
    }
    response
}

/// The per-tax-class summary rows of a cart: (rate label,
/// class subtotal, tax included in it) - the EC cart's
/// tax-inclusion presentation, the tax computed once per
/// class per the shared tax model.
pub fn tax_summary_rows(lines: &[CartLineWithOptions]) -> Vec<(String, String, String)> {
    let mode = crate::models::tax::TaxRounding::configured();
    let mut classes: Vec<(i32, i64)> = Vec::new();
    for line in lines {
        let subtotal = line.line_total_yen();
        match classes
            .iter_mut()
            .find(|(rate, _)| *rate == line.effective_tax_rate())
        {
            Some(entry) => entry.1 += subtotal,
            None => classes.push((line.effective_tax_rate(), subtotal)),
        }
    }
    classes.sort_by_key(|(rate, _)| std::cmp::Reverse(*rate));
    classes
        .into_iter()
        .map(|(rate, subtotal)| {
            let tax = crate::models::tax::tax_from_inclusive(subtotal, rate, mode);
            (
                format!("{rate}%"),
                crate::pricing::display_price(subtotal),
                crate::pricing::display_price(tax),
            )
        })
        .collect()
}

/// What "Order again" did with a past order's lines.
#[derive(Debug, Default)]
pub struct Reordered {
    /// How many dishes went into the cart.
    pub added: i32,
    /// The dishes left out, each name once: (registered, English).
    pub left_out: Vec<(String, Option<String>)>,
    /// Whether a line stopped at the quantity limit.
    pub limited: bool,
    /// Whether the bill was being settled, so nothing more went in.
    pub frozen: bool,
}

impl Reordered {
    /// The outcome in one word, for the page address.
    pub fn outcome(&self) -> &'static str {
        if self.frozen {
            "frozen"
        } else if self.added == 0 {
            "none"
        } else if self.left_out.is_empty() && !self.limited {
            "added"
        } else {
            "partial"
        }
    }

    /// What to tell the guest: what was left out by name, and why.
    pub fn message(&self, en: bool) -> String {
        let t = crate::customer_text::texts(en);
        if self.frozen {
            return crate::customer_text::localize_message(
                crate::messages::CUSTOMER_SESSION_FROZEN_MESSAGE,
                en,
            );
        }
        let mut sentences: Vec<String> = Vec::new();
        if !self.left_out.is_empty() {
            let names = self
                .left_out
                .iter()
                .map(|(name, name_en)| crate::customer_text::display_name(name, name_en, en))
                .collect::<Vec<_>>()
                .join(t.name_separator);
            let template = if self.added == 0 {
                t.reorder_none
            } else {
                t.reorder_left_out
            };
            sentences.push(template.replacen("{}", &names, 1));
        } else if self.added > 0 {
            sentences.push(t.reorder_notice.to_string());
        }
        if self.limited {
            sentences.push(t.reorder_limit_note.to_string());
        }
        sentences.join(if en { " " } else { "" })
    }

    fn leave_out(&mut self, line: &OrderItemWithOptions) {
        if !self
            .left_out
            .iter()
            .any(|(name, _)| *name == line.item.name)
        {
            self.left_out
                .push((line.item.name.clone(), line.item.name_en.clone()));
        }
    }
}

/// Puts a placed order's lines back into a cart (the
/// session-based reorder: the restaurant form of the EC
/// reorder-from-history, without an account). Each choice the
/// guest made then is looked up by name in the item's current
/// option groups; an optional group left unchosen stays
/// unchosen. A line is left out when the dish is gone or sold
/// out, when a choice made then no longer exists, or when a
/// choice that is required now was not made then. The answer
/// names what was left out, and the caller must show it.
pub async fn reorder_lines(
    pool: &PgPool,
    owner: &crate::repositories::cart_repository::CartOwner,
    lines: &[OrderItemWithOptions],
) -> Result<Reordered, AppError> {
    let mut outcome = Reordered::default();
    for line in lines {
        let Some(item_id) = line.item.item_id else {
            outcome.leave_out(line);
            continue;
        };
        let groups =
            crate::repositories::options_repository::list_for_item(pool, item_id, true).await?;
        let chosen: Option<Vec<i64>> = line
            .options
            .iter()
            .map(|snapshot| {
                groups
                    .iter()
                    .filter(|group| group.group.name == snapshot.option_name)
                    .flat_map(|group| &group.values)
                    .find(|value| value.name == snapshot.value_name)
                    .map(|value| value.id)
            })
            .collect();
        let Some(chosen) = chosen else {
            outcome.leave_out(line);
            continue;
        };
        match crate::services::ordering_service::add_to_cart(
            pool,
            owner,
            item_id,
            line.item.quantity,
            line.item.note.as_deref(),
            &chosen,
        )
        .await
        {
            Ok(done) => {
                outcome.added += done.added;
                outcome.limited |= done.added < done.requested;
            }
            Err(AppError::Conflict(message))
                if message == crate::messages::CUSTOMER_SESSION_FROZEN_MESSAGE =>
            {
                outcome.frozen = true;
                break;
            }
            Err(AppError::Conflict(_)) => outcome.leave_out(line),
            Err(error) => return Err(error),
        }
    }
    Ok(outcome)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn language_toggle_returns_to_a_page_that_can_be_opened() {
        for (next, back) in [
            ("/menu", "/menu"),
            ("/item/12", "/item/12"),
            ("/item/12/add", "/item/12"),
            ("/order", "/cart"),
            ("/cart/line", "/cart"),
            ("/orders/7/reorder", "/orders"),
            ("/orders?placed=7", "/orders"),
            ("/bill/request", "/bill"),
            ("/info/about-us", "/info/about-us"),
            ("/", "/"),
        ] {
            assert_eq!(toggle_return(Some(next), false), back, "{next}");
        }
        for (next, back) in [
            ("/takeout/item/3/add", "/takeout/item/3"),
            ("/takeout/checkout", "/takeout/cart"),
            ("/takeout/done?pickup=T-012", "/takeout/done?pickup=T-012"),
            (
                "/takeout/done?x=1&pickup=T-012#a",
                "/takeout/done?pickup=T-012",
            ),
            ("/takeout/status", "/takeout/status"),
        ] {
            assert_eq!(toggle_return(Some(next), true), back, "{next}");
        }
    }

    #[test]
    fn language_toggle_never_leaves_the_front() {
        for next in [
            "https://example.com",
            "//example.com",
            "/\\example.com",
            "/menu/../admin",
            "/item/12/../../admin",
            "/item/abc",
            "/admin",
            "/takeout/cart",
            "",
        ] {
            assert_eq!(toggle_return(Some(next), false), "/menu", "{next}");
        }
        assert_eq!(toggle_return(None, true), "/takeout");
        assert_eq!(toggle_return(Some("/cart"), true), "/takeout");
        assert_eq!(
            toggle_return(Some("/takeout/done?pickup=T-1%0d%0aX:1"), true),
            "/takeout/done"
        );
    }

    #[test]
    fn reorder_says_what_was_left_out() {
        let mut outcome = Reordered {
            added: 2,
            ..Reordered::default()
        };
        assert_eq!(outcome.outcome(), "added");
        outcome.left_out = vec![("クルフィ".to_string(), Some("Kulfi".to_string()))];
        assert_eq!(outcome.outcome(), "partial");
        assert!(outcome.message(true).contains("Kulfi"));
        assert!(outcome.message(false).contains("クルフィ"));
        outcome.added = 0;
        assert_eq!(outcome.outcome(), "none");
        outcome.frozen = true;
        assert_eq!(outcome.outcome(), "frozen");
    }
}
