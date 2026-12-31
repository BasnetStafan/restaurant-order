//! Register cash and closing screens (register programme
//! Phases 4-5, design sections 4 and 5).
//!
//! Every handler passes the register_admin gate first: the
//! permission is read fresh from the account row on EVERY
//! request (never cached in the session), so a revocation
//! closes these screens on the very next request — the
//! counter-entry gate's pattern. Mutations redirect back
//! to their own page (PRG) with a notice; the service
//! phrases refusals, this module only carries them.

use axum::Form;
use axum::extract::{Path, Query, State};
use axum::response::{IntoResponse, Redirect, Response};
use chrono::NaiveDate;
use serde::Deserialize;
use sqlx::PgPool;
use tower_sessions::Session;

use super::urlencoding_component;
use crate::controllers::render;
use crate::error::AppError;
use crate::models::staff::{PERMISSION_REGISTER_ADMIN, StaffIdentity};
use crate::pricing::display_price;
use crate::repositories::register_repository;
use crate::services::register_service;
use crate::session::CurrentStaff;
use crate::views::staff::register::{
    CashMovementRow, ClosingRow, DenominationRow, OpenBillRowView, RegisterCashTemplate,
    RegisterClosingTemplate,
};

/// The register gate: the signed-in staff member must
/// currently hold the register_admin permission.
async fn gate(pool: &PgPool, session: &Session, staff: &StaffIdentity) -> Option<Response> {
    match crate::services::staff_auth::has_permission(pool, staff.id, PERMISSION_REGISTER_ADMIN)
        .await
    {
        Ok(true) => None,
        Ok(false) => Some(
            super::forbidden_in_shell(
                pool,
                session,
                staff,
                PERMISSION_REGISTER_ADMIN,
                crate::staff_text::current().msg_register_administration_is_not_permitted,
                &crate::staff_text::current()
                    .no_permission(crate::models::staff::PERMISSION_REGISTER_ADMIN),
            )
            .await,
        ),
        Err(e) => Some(super::server_error("permission check failed", &e)),
    }
}

/// The page query: a notice carried by a PRG redirect, and
/// (closing page) the date being viewed.
#[derive(Debug, Deserialize)]
pub struct RegisterQuery {
    /// A notice to show, from a completed or refused action.
    pub notice: Option<String>,
    /// The business date to view (closing page).
    pub date: Option<String>,
}

/// Layout fields every register page shares.
fn layout(staff: &StaffIdentity) -> (String, String, bool, bool) {
    (
        crate::asset_fingerprint().to_string(),
        staff.display_name.clone(),
        staff.has_permission(crate::models::staff::PERMISSION_ORDER_UPDATE),
        staff.has_permission(crate::models::staff::PERMISSION_SETTINGS),
    )
}

/// Redirects back to a register page with a notice.
fn back_to(page: &str, notice: &str) -> Response {
    Redirect::to(&format!("{page}?notice={}", urlencoding_component(notice))).into_response()
}

/// Parses a typed yen amount by the shared number rule;
/// empty or unreadable input reads as the refusal message.
fn parse_amount(raw: &str) -> Result<i64, String> {
    crate::validation::whole_number(raw).ok_or_else(|| {
        crate::staff_text::current()
            .msg_enter_the_amount_as_a
            .to_string()
    })
}

/// Maps a service outcome to the page's PRG redirect: the
/// success notice, or the refusal's own wording.
fn outcome(page: &str, result: Result<i64, AppError>, success: &str) -> Response {
    match result {
        Ok(_) => back_to(page, success),
        Err(AppError::Validation(errors)) => back_to(
            page,
            &errors
                .first()
                .map(|e| e.message.clone())
                .unwrap_or_else(|| {
                    crate::staff_text::current()
                        .msg_the_input_was_refused
                        .to_string()
                }),
        ),
        Err(AppError::Conflict(message)) => back_to(page, &message),
        Err(e) => super::server_error("register action failed", &e),
    }
}

// --- Register cash (section 4) ---

/// GET /admin/register/cash — today's float, in/out forms,
/// movement list and the live expected-drawer figure.
pub async fn cash_page(
    State(pool): State<PgPool>,
    session: Session,
    CurrentStaff(staff): CurrentStaff,
    headers: axum::http::HeaderMap,
    Query(query): Query<RegisterQuery>,
) -> Response {
    if let Some(response) = gate(&pool, &session, &staff).await {
        return response;
    }
    match build_cash(&pool, &session, &staff, query.notice).await {
        Ok(template) => {
            if super::is_hx(&headers) {
                super::fragment_response(cash_fragments(&template, None, false))
            } else {
                render(template)
            }
        }
        Err(response) => super::hx_full_redirect(response),
    }
}

/// The cash page builder (the full page and the HX
/// fragment answers share it).
/// The catalogue wording of a carry-forward float (app
/// review M7): a float recorded before its own business day
/// began was carried forward by the previous day's Z-close.
/// Rows of either era read the same, whatever their stored
/// note says.
fn carried_forward_text(
    movement: &register_repository::CashMovement,
    cutoff: chrono::NaiveTime,
) -> Option<String> {
    let recorded_on = crate::models::jst::business_date_of(movement.created_at, cutoff);
    (movement.kind == "float" && recorded_on < movement.business_date).then(|| {
        let text = crate::staff_text::current();
        text.fill1(
            text.msg_carried_forward_from,
            recorded_on.format("%Y/%m/%d"),
        )
    })
}

#[allow(clippy::result_large_err)]
async fn build_cash(
    pool: &PgPool,
    session: &Session,
    staff: &StaffIdentity,
    notice: Option<String>,
) -> Result<RegisterCashTemplate, Response> {
    let (branch_id, branches) = crate::session::branch_context(pool, session, staff).await;
    let (date, cutoff) = match register_service::current_business_date(pool, branch_id).await {
        Ok(pair) => pair,
        Err(e) => return Err(super::server_error("business date load failed", &e)),
    };
    let summary = match register_service::daily_summary(pool, branch_id, date).await {
        Ok(summary) => summary,
        Err(e) => return Err(super::server_error("register summary load failed", &e)),
    };
    let movements = match register_repository::list_movements(pool, branch_id, date).await {
        Ok(rows) => rows,
        Err(e) => return Err(super::server_error("movement list load failed", &e)),
    };
    let is_closed = match register_repository::exists_close(pool, branch_id, date).await {
        Ok(closed) => closed,
        Err(e) => return Err(super::server_error("close check failed", &e)),
    };
    let (asset_version, staff_name, can_counter_entry, can_settings) = layout(staff);
    Ok(RegisterCashTemplate {
        text: crate::session::staff_text(session).await,
        asset_version,
        staff_name,
        can_counter_entry,
        can_settings,
        nav_access: crate::views::staff::NavAccess::from_identity(staff),
        nav: "register_cash",
        branch_id,
        branches,
        business_date_text: date.format("%Y/%m/%d").to_string(),
        is_closed,
        notice,
        float_text: if summary.float_set {
            display_price(summary.float_yen)
        } else {
            crate::staff_text::current().msg_not_set.to_string()
        },
        float_set: summary.float_set,
        cash_sales_text: display_price(summary.cash_sales_yen),
        cash_in_text: display_price(summary.cash_in_yen),
        cash_out_text: display_price(summary.cash_out_yen),
        cash_refunds_text: display_price(summary.cash_refunds_yen),
        expected_text: display_price(summary.expected_yen),
        movements: movements
            .into_iter()
            .map(|movement| CashMovementRow {
                id: movement.id,
                kind_label: match movement.kind.as_str() {
                    "float" => crate::staff_text::current().msg_float.to_string(),
                    "in" => crate::staff_text::current().msg_cash_in.to_string(),
                    "out" => crate::staff_text::current().msg_cash_out.to_string(),
                    _ => movement.kind.clone(),
                },
                amount_text: display_price(if movement.kind == "out" {
                    -movement.amount_yen
                } else {
                    movement.amount_yen
                }),
                reason_text: carried_forward_text(&movement, cutoff).unwrap_or_else(|| {
                    movement
                        .reason
                        .clone()
                        .filter(|reason| !reason.trim().is_empty())
                        .unwrap_or_else(|| "—".to_string())
                }),
                staff_name: movement.staff_name.unwrap_or_default(),
                time_text: crate::views::staff::jst_text(movement.created_at),
            })
            .collect(),
    })
}

/// The HX fragment body for the cash page: the movements
/// list (the swap target), the figures out-of-band, and
/// an optional flash line out-of-band.
fn cash_fragments(
    template: &RegisterCashTemplate,
    flash: Option<String>,
    is_error: bool,
) -> String {
    use crate::views::staff::register::{CashFiguresTemplate, CashMovementsTemplate};
    let mut html = super::fragment(CashMovementsTemplate {
        text: template.text.clone(),
        movements: template.movements.clone(),
    });
    html.push_str(&super::fragment(CashFiguresTemplate {
        text: template.text.clone(),
        float_text: template.float_text.clone(),
        cash_sales_text: template.cash_sales_text.clone(),
        cash_in_text: template.cash_in_text.clone(),
        cash_out_text: template.cash_out_text.clone(),
        cash_refunds_text: template.cash_refunds_text.clone(),
        expected_text: template.expected_text.clone(),
    }));
    // The "no float yet" line goes once a float is set.
    let float_note = if template.float_set {
        String::new()
    } else {
        format!(
            "<p class=\"admin-note\">{}</p>",
            super::escape_html_text(template.text.ui_no_float_has_been_set)
        )
    };
    html.push_str(&format!(
        "<div id=\"float-note\" hx-swap-oob=\"true\">{float_note}</div>"
    ));
    if let Some(message) = flash {
        html.push_str(&super::oob_flash(&message, is_error));
    }
    html
}

/// The HX answer for a cash mutation: rebuild the page
/// and answer with its fragments, carrying the outcome's
/// own wording as the flash.
async fn cash_outcome(
    pool: &PgPool,
    session: &Session,
    staff: &StaffIdentity,
    result: Result<i64, AppError>,
    success: &str,
) -> Response {
    let (flash, is_error) = match &result {
        Ok(_) => (success.to_string(), false),
        Err(AppError::Validation(errors)) => (
            errors
                .first()
                .map(|e| e.message.clone())
                .unwrap_or_else(|| {
                    crate::staff_text::current()
                        .msg_the_input_was_refused
                        .to_string()
                }),
            true,
        ),
        Err(AppError::Conflict(message)) => (message.clone(), true),
        Err(e) => return super::server_error("register action failed", e),
    };
    match build_cash(pool, session, staff, None).await {
        Ok(template) => {
            let mut response =
                super::fragment_response(cash_fragments(&template, Some(flash), is_error));
            if !is_error {
                // admin.js empties the form that was recorded; a
                // refused one keeps what was typed.
                response.headers_mut().insert(
                    "HX-Trigger",
                    axum::http::HeaderValue::from_static("cash-recorded"),
                );
            }
            response
        }
        Err(response) => super::hx_full_redirect(response),
    }
}

/// The float form.
#[derive(Debug, Deserialize)]
pub struct FloatForm {
    /// The float amount in yen, as typed.
    pub amount_yen: String,
}

/// The in/out form.
#[derive(Debug, Deserialize)]
pub struct MovementForm {
    /// The amount in yen, as typed.
    pub amount_yen: String,
    /// The mandatory reason.
    pub reason: String,
}

/// POST /admin/register/cash/float — set/replace the float.
pub async fn cash_float(
    State(pool): State<PgPool>,
    session: Session,
    CurrentStaff(staff): CurrentStaff,
    headers: axum::http::HeaderMap,
    Form(form): Form<FloatForm>,
) -> Response {
    if let Some(response) = gate(&pool, &session, &staff).await {
        return response;
    }
    let (branch_id, _branches) = crate::session::branch_context(&pool, &session, &staff).await;
    let result = match parse_amount(&form.amount_yen) {
        Ok(amount) => register_service::set_float(&pool, branch_id, staff.id, amount).await,
        Err(message) => Err(AppError::Conflict(message)),
    };
    if super::is_hx(&headers) {
        cash_outcome(
            &pool,
            &session,
            &staff,
            result,
            crate::staff_text::current().msg_float_saved,
        )
        .await
    } else {
        outcome(
            "/admin/register/cash",
            result,
            crate::staff_text::current().msg_float_saved,
        )
    }
}

/// POST /admin/register/cash/in — record a cash-in.
pub async fn cash_in(
    State(pool): State<PgPool>,
    session: Session,
    CurrentStaff(staff): CurrentStaff,
    headers: axum::http::HeaderMap,
    Form(form): Form<MovementForm>,
) -> Response {
    if let Some(response) = gate(&pool, &session, &staff).await {
        return response;
    }
    let (branch_id, _branches) = crate::session::branch_context(&pool, &session, &staff).await;
    let result = match parse_amount(&form.amount_yen) {
        Ok(amount) => {
            register_service::cash_in(&pool, branch_id, staff.id, amount, &form.reason).await
        }
        Err(message) => Err(AppError::Conflict(message)),
    };
    if super::is_hx(&headers) {
        cash_outcome(
            &pool,
            &session,
            &staff,
            result,
            crate::staff_text::current().msg_cash_in_recorded,
        )
        .await
    } else {
        outcome(
            "/admin/register/cash",
            result,
            crate::staff_text::current().msg_cash_in_recorded,
        )
    }
}

/// POST /admin/register/cash/out — record a cash-out.
pub async fn cash_out(
    State(pool): State<PgPool>,
    session: Session,
    CurrentStaff(staff): CurrentStaff,
    headers: axum::http::HeaderMap,
    Form(form): Form<MovementForm>,
) -> Response {
    if let Some(response) = gate(&pool, &session, &staff).await {
        return response;
    }
    let (branch_id, _branches) = crate::session::branch_context(&pool, &session, &staff).await;
    let result = match parse_amount(&form.amount_yen) {
        Ok(amount) => {
            register_service::cash_out(&pool, branch_id, staff.id, amount, &form.reason).await
        }
        Err(message) => Err(AppError::Conflict(message)),
    };
    if super::is_hx(&headers) {
        cash_outcome(
            &pool,
            &session,
            &staff,
            result,
            crate::staff_text::current().msg_cash_out_recorded,
        )
        .await
    } else {
        outcome(
            "/admin/register/cash",
            result,
            crate::staff_text::current().msg_cash_out_recorded,
        )
    }
}

/// POST /admin/register/cash/drawer — queue a drawer kick.
pub async fn cash_drawer(
    State(pool): State<PgPool>,
    session: Session,
    CurrentStaff(staff): CurrentStaff,
    headers: axum::http::HeaderMap,
) -> Response {
    if let Some(response) = gate(&pool, &session, &staff).await {
        return response;
    }
    let (branch_id, _branches) = crate::session::branch_context(&pool, &session, &staff).await;
    let result = register_service::open_drawer(&pool, branch_id, staff.id).await;
    if super::is_hx(&headers) {
        cash_outcome(
            &pool,
            &session,
            &staff,
            result,
            crate::staff_text::current().msg_drawer_kick_queued,
        )
        .await
    } else {
        outcome(
            "/admin/register/cash",
            result,
            crate::staff_text::current().msg_drawer_kick_queued,
        )
    }
}

// --- Day closing (section 5) ---

/// The check/close form: denomination counts OR a single
/// counted total, an optional note, and (close only) the
/// carry-forward choice.
#[derive(Debug, Deserialize)]
pub struct ClosingForm {
    /// The business date being checked/closed (hidden field).
    pub business_date: String,
    /// Single-total count entry; blank when counting by
    /// denomination.
    #[serde(default)]
    pub counted_total: String,
    /// Denomination counts, as typed (blank = not counted
    /// by denomination).
    #[serde(default)]
    pub count_10000: String,
    /// Denomination count (5000).
    #[serde(default)]
    pub count_5000: String,
    /// Denomination count (2000).
    #[serde(default)]
    pub count_2000: String,
    /// Denomination count (1000).
    #[serde(default)]
    pub count_1000: String,
    /// Denomination count (500).
    #[serde(default)]
    pub count_500: String,
    /// Denomination count (100).
    #[serde(default)]
    pub count_100: String,
    /// Denomination count (50).
    #[serde(default)]
    pub count_50: String,
    /// Denomination count (10).
    #[serde(default)]
    pub count_10: String,
    /// Denomination count (5).
    #[serde(default)]
    pub count_5: String,
    /// Denomination count (1).
    #[serde(default)]
    pub count_1: String,
    /// Optional note stored on the closing row.
    #[serde(default)]
    pub note: String,
    /// Carry-forward checkbox (close only).
    pub carry_forward: Option<String>,
    /// "I have checked the open bills" (DV-6; close only).
    pub open_bills_checked: Option<String>,
    /// UX-M4: why the drawer was not counted (close only): a
    /// close with no count needs one (W4-40, W4-41).
    #[serde(default)]
    pub no_count_reason: String,
}

impl ClosingForm {
    /// The form's denomination fields, in display order.
    fn counts(&self) -> Vec<(i64, &str)> {
        vec![
            (10000, &self.count_10000),
            (5000, &self.count_5000),
            (2000, &self.count_2000),
            (1000, &self.count_1000),
            (500, &self.count_500),
            (100, &self.count_100),
            (50, &self.count_50),
            (10, &self.count_10),
            (5, &self.count_5),
            (1, &self.count_1),
        ]
    }

    /// Resolves the counted amount: denomination counts win
    /// when any denomination field was filled; otherwise the
    /// single total. Returns (counted, denominations JSON).
    fn counted(&self) -> Result<(i64, Option<serde_json::Value>), String> {
        let raw = self.counts();
        if raw.iter().any(|(_, text)| !text.trim().is_empty()) {
            let mut counts = Vec::new();
            for (denom, text) in raw {
                let count: i64 = if text.trim().is_empty() {
                    0
                } else {
                    crate::validation::whole_number(text).ok_or_else(|| {
                        crate::staff_text::current()
                            .msg_denomination_counts_must_be_whole
                            .to_string()
                    })?
                };
                if count < 0 {
                    return Err(crate::staff_text::current()
                        .msg_denomination_counts_cannot_be_negative
                        .to_string());
                }
                counts.push((denom, count));
            }
            let counted = register_service::counted_from_denominations(&counts);
            Ok((counted, Some(register_service::denominations_json(&counts))))
        } else if !self.counted_total.trim().is_empty() {
            Ok((parse_amount(&self.counted_total)?, None))
        } else {
            Err(crate::staff_text::current()
                .msg_enter_the_counted_amount_by
                .to_string())
        }
    }

    /// UX-M4: whether any count was typed (a denomination or
    /// the single total).
    fn has_count(&self) -> bool {
        !self.counted_total.trim().is_empty()
            || self
                .counts()
                .iter()
                .any(|(_, text)| !text.trim().is_empty())
    }

    /// UX-M4: the "not counted" reason, trimmed and capped.
    fn no_count_reason(&self) -> Option<String> {
        let reason: String = self.no_count_reason.trim().chars().take(200).collect();
        if reason.is_empty() {
            None
        } else {
            Some(reason)
        }
    }

    /// The form's business date.
    fn date(&self) -> Result<NaiveDate, String> {
        NaiveDate::parse_from_str(self.business_date.trim(), "%Y-%m-%d").map_err(|_| {
            crate::staff_text::current()
                .msg_the_business_date_is_invalid
                .to_string()
        })
    }

    /// The optional note, trimmed.
    fn note(&self) -> Option<String> {
        let note = self.note.trim().to_string();
        if note.is_empty() { None } else { Some(note) }
    }
}

/// GET /admin/register/closing — the closing page. The
/// business date defaults to the current business date;
/// past dates render read-only.
pub async fn closing_page(
    State(pool): State<PgPool>,
    session: Session,
    CurrentStaff(staff): CurrentStaff,
    Query(query): Query<RegisterQuery>,
) -> Response {
    if let Some(response) = gate(&pool, &session, &staff).await {
        return response;
    }
    let (branch_id, branches) = crate::session::branch_context(&pool, &session, &staff).await;
    let (current, _) = match register_service::current_business_date(&pool, branch_id).await {
        Ok(pair) => pair,
        Err(e) => return super::server_error("business date load failed", &e),
    };
    let date = query
        .date
        .as_deref()
        .and_then(|text| NaiveDate::parse_from_str(text.trim(), "%Y-%m-%d").ok())
        .unwrap_or(current);
    match build_closing(
        &pool,
        &session,
        &staff,
        branch_id,
        branches,
        date,
        current,
        query.notice,
    )
    .await
    {
        Ok(template) => render(template),
        Err(response) => response,
    }
}

/// A catalogue line with its `{}` filled by a count.
fn text_count(template: &str, count: i64) -> String {
    template.replacen("{}", &count.to_string(), 1)
}

/// Builds the closing page for one business date (the
/// gate and the date resolution stay with the callers).
#[allow(clippy::result_large_err)]
#[allow(clippy::too_many_arguments)]
async fn build_closing(
    pool: &PgPool,
    session: &Session,
    staff: &StaffIdentity,
    branch_id: i64,
    branches: Vec<crate::models::branch::BranchOption>,
    date: chrono::NaiveDate,
    current: chrono::NaiveDate,
    notice: Option<String>,
) -> Result<RegisterClosingTemplate, Response> {
    let mut summary = match register_service::daily_summary(pool, branch_id, date).await {
        Ok(summary) => summary,
        Err(e) => return Err(super::server_error("register summary load failed", &e)),
    };
    let closings = match register_repository::list_closings(pool, branch_id, date).await {
        Ok(rows) => rows,
        Err(e) => return Err(super::server_error("closing list load failed", &e)),
    };
    // DV-22: the Voids line is shown unless the date was closed
    // before the change (its certified refunds include voids).
    let live_returns_yen = summary.refunds_yen;
    // WQ-3: a Z-closed date shows the figures its close
    // certified, never a recalculation.
    if let Some(close) = closings.iter().find(|closing| closing.kind == "close") {
        match register_service::closing_tax_rows(pool, close).await {
            Ok(rows) => summary.tax_rows = rows,
            Err(e) => return Err(super::server_error("closing tax rows load failed", &e)),
        }
        summary.float_yen = close.float_yen;
        summary.cash_sales_yen = close.cash_sales_yen;
        summary.card_sales_yen = close.card_sales_yen;
        summary.komoju_sales_yen = close.komoju_sales_yen;
        summary.square_sales_yen = close.square_sales_yen;
        summary.cash_in_yen = close.cash_in_yen;
        summary.cash_out_yen = close.cash_out_yen;
        summary.cash_refunds_yen = close.cash_refunds_yen;
        summary.gross_sales_yen = close.gross_sales_yen;
        summary.refunds_yen = close.refunds_yen;
        summary.net_sales_yen = close.net_sales_yen;
        summary.expected_yen = close.expected_yen;
    }
    let open_sessions = register_repository::count_open_sessions(pool, branch_id)
        .await
        .unwrap_or(0);
    let open_bills = match register_service::open_bills(pool, branch_id).await {
        Ok(bills) => bills,
        Err(e) => return Err(super::server_error("open bills load failed", &e)),
    };
    let open_drafts = register_repository::count_open_drafts(pool, branch_id)
        .await
        .unwrap_or(0);
    let text = crate::session::staff_text(session).await;
    let open_empty_sessions = open_sessions - open_bills.len() as i64;
    let open_empty_text = text_count(text.closing_open_empty_sessions, open_empty_sessions);
    let open_drafts_text = text_count(text.closing_open_drafts, open_drafts);
    let voids = crate::views::staff::reports::voids_line(
        &text,
        summary.voids_yen,
        summary.void_count,
        summary.refunds_yen == live_returns_yen,
    );
    let business_date_text =
        crate::staff_text::format_date(crate::session::staff_locale(session).await, date);
    let cutoff = match register_repository::business_day_start(pool, branch_id).await {
        Ok(cutoff) => cutoff,
        Err(e) => return Err(super::server_error("business day start load failed", &e)),
    };
    let close_confirm_text = text.fill1(text.closing_close_confirm, &business_date_text);
    let after_midnight_text =
        (date == current && crate::models::jst::jst_today() != date).then(|| {
            text.fill2(
                text.closing_after_midnight,
                cutoff.format("%H:%M"),
                &business_date_text,
            )
        });
    let (asset_version, staff_name, can_counter_entry, can_settings) = layout(staff);
    Ok(RegisterClosingTemplate {
        text,
        asset_version,
        staff_name,
        can_counter_entry,
        can_settings,
        nav_access: crate::views::staff::NavAccess::from_identity(staff),
        nav: "register_closing",
        branch_id,
        branches,
        business_date: date.format("%Y-%m-%d").to_string(),
        close_confirm_text,
        after_midnight_text,
        business_date_text,
        is_current: date == current,
        is_closed: closings.iter().any(|closing| closing.kind == "close"),
        has_check: closings.iter().any(|closing| closing.kind == "check"),
        notice,
        float_missing: !summary.float_set,
        float_text: display_price(summary.float_yen),
        cash_sales_text: display_price(summary.cash_sales_yen),
        cash_in_text: display_price(summary.cash_in_yen),
        cash_out_text: display_price(summary.cash_out_yen),
        cash_refunds_text: display_price(summary.cash_refunds_yen),
        card_sales_text: display_price(summary.card_sales_yen),
        komoju_sales_text: (summary.komoju_sales_yen != 0)
            .then(|| display_price(summary.komoju_sales_yen)),
        square_sales_text: (summary.square_sales_yen != 0)
            .then(|| display_price(summary.square_sales_yen)),
        gross_text: display_price(summary.gross_sales_yen),
        refunds_text: display_price(summary.refunds_yen),
        voids,
        net_text: display_price(summary.net_sales_yen),
        expected_text: display_price(summary.expected_yen),
        expected_yen: summary.expected_yen,
        orders_text: {
            let text = crate::staff_text::current();
            [
                summary.dine_in_count,
                summary.takeout_count,
                summary.counter_count,
            ]
            .iter()
            .fold(
                text.fill1(text.register_orders_summary, summary.order_count),
                |line, n| text.fill1(&line, n),
            )
        },
        tax_rows: summary
            .tax_rows
            .iter()
            .map(|row| {
                (
                    format!("{}%", row.rate_percent),
                    display_price(row.base_yen),
                    display_price(row.tax_yen),
                )
            })
            .collect(),
        // Live sessions without a live order: the rest of
        // the live count, listed apart from the bills.
        open_empty_sessions,
        open_empty_text,
        open_drafts_text,
        open_bills: open_bills
            .iter()
            .map(|bill| OpenBillRowView {
                session_id: bill.session_id,
                table_label: bill.table_label.clone(),
                opened_text: crate::models::jst::jst_datetime_label(bill.opened_at),
                total_text: display_price(bill.total_yen),
                remaining_text: display_price(bill.remaining_yen),
            })
            .collect(),
        open_drafts,
        denominations: register_service::DENOMINATIONS
            .iter()
            .map(|denom| DenominationRow {
                denom: *denom,
                label: display_price(*denom),
            })
            .collect(),
        closings: closings
            .into_iter()
            .map(|closing| {
                let denominations = register_service::denominations_of(&closing);
                ClosingRow {
                    id: closing.id,
                    kind_label: if closing.kind == "close" {
                        crate::staff_text::current().msg_close_z.to_string()
                    } else {
                        crate::staff_text::current().msg_check_x.to_string()
                    },
                    time_text: crate::views::staff::jst_text(closing.created_at),
                    staff_name: closing.staff_name.clone().unwrap_or_default(),
                    expected_text: display_price(closing.expected_yen),
                    counted_text: display_price(closing.counted_yen),
                    difference_text: display_price(closing.difference_yen),
                    denominations_text: if denominations.is_empty() {
                        String::new()
                    } else {
                        denominations
                            .iter()
                            .map(|(denom, count)| format!("{} × {}", display_price(*denom), count))
                            .collect::<Vec<_>>()
                            .join(", ")
                    },
                    note_text: closing.note.clone().unwrap_or_else(|| "—".to_string()),
                }
            })
            .collect(),
    })
}

/// A flash-only HX answer: nothing on the page changes
/// except the confirmation line, swapped out-of-band into
/// the page's `#hx-flash` slot. Used by the feedback-only
/// actions (closing report print).
fn flash_only(message: &str, is_error: bool) -> Response {
    super::fragment_response(super::oob_flash(message, is_error))
}

/// The HX answer after a recorded check: the rebuilt day
/// summary (the swap target), the rebuilt history
/// (out-of-band) and the result line (out-of-band). The
/// denomination form is never part of the answer — the
/// operator's count entry stays exactly as it stands.
/// The HX answer for a refused check: the summary
/// region rebuilt (the check button swaps into it, so
/// a flash-only answer would empty the region) plus
/// the refusal line out-of-band. The counted amounts
/// the operator typed live in the page-level form,
/// outside the swap target, and survive.
async fn closing_refusal(
    pool: &PgPool,
    session: &Session,
    staff: &StaffIdentity,
    branch_id: i64,
    branches: Vec<crate::models::branch::BranchOption>,
    date: Option<NaiveDate>,
    message: String,
) -> Response {
    let current = match register_service::current_business_date(pool, branch_id).await {
        Ok((current, _)) => current,
        Err(_) => date.unwrap_or_default(),
    };
    match build_closing(
        pool,
        session,
        staff,
        branch_id,
        branches,
        date.unwrap_or(current),
        current,
        None,
    )
    .await
    {
        Ok(template) => super::fragment_response(closing_fragments(&template, Some(message), true)),
        Err(response) => super::hx_full_redirect(response),
    }
}

fn closing_fragments(
    template: &RegisterClosingTemplate,
    flash: Option<String>,
    is_error: bool,
) -> String {
    use crate::views::staff::register::{ClosingHistoryTemplate, ClosingSummaryTemplate};
    let mut html = super::fragment(ClosingSummaryTemplate::from_page(template));
    html.push_str(&super::fragment(
        crate::views::staff::register::ClosingStepsTemplate::from_page(template),
    ));
    html.push_str(&super::fragment(ClosingHistoryTemplate::from_page(
        template,
    )));
    if let Some(message) = flash {
        html.push_str(&super::oob_flash(&message, is_error));
    }
    html
}

/// POST /admin/register/closing/check — record an X-check.
pub async fn closing_check(
    State(pool): State<PgPool>,
    session: Session,
    CurrentStaff(staff): CurrentStaff,
    headers: axum::http::HeaderMap,
    Form(form): Form<ClosingForm>,
) -> Response {
    let hx = super::is_hx(&headers);
    if let Some(response) = gate(&pool, &session, &staff).await {
        return response;
    }
    let (branch_id, branches) = crate::session::branch_context(&pool, &session, &staff).await;
    let page = "/admin/register/closing";
    let (date, counted) = match form.date().and_then(|date| {
        form.counted()
            .map(|(counted, denominations)| (date, (counted, denominations)))
    }) {
        Ok(pair) => pair,
        Err(message) => {
            if hx {
                return closing_refusal(
                    &pool,
                    &session,
                    &staff,
                    branch_id,
                    branches,
                    form.date().ok(),
                    message,
                )
                .await;
            }
            return back_to(page, &message);
        }
    };
    let (counted_yen, denominations) = counted;
    match register_service::record_check(
        &pool,
        branch_id,
        staff.id,
        date,
        counted_yen,
        denominations,
        form.note(),
    )
    .await
    {
        Ok(closing) => {
            let text = crate::staff_text::current();
            let message = text.fill3(
                text.msg_check_recorded_expected_counted_difference,
                display_price(closing.expected_yen),
                display_price(closing.counted_yen),
                display_price(closing.difference_yen),
            );
            if hx {
                match build_closing(
                    &pool, &session, &staff, branch_id, branches, date, date, None,
                )
                .await
                {
                    Ok(template) => {
                        return super::fragment_response(closing_fragments(
                            &template,
                            Some(message),
                            false,
                        ));
                    }
                    Err(response) => return super::hx_full_redirect(response),
                }
            }
            back_to(page, &message)
        }
        Err(AppError::Conflict(message)) => {
            if hx {
                closing_refusal(
                    &pool,
                    &session,
                    &staff,
                    branch_id,
                    branches,
                    Some(date),
                    message,
                )
                .await
            } else {
                back_to(page, &message)
            }
        }
        Err(e) => super::server_error("check failed", &e),
    }
}

/// POST /admin/register/closing/close — record the Z-close.
pub async fn closing_close(
    State(pool): State<PgPool>,
    session: Session,
    CurrentStaff(staff): CurrentStaff,
    Form(form): Form<ClosingForm>,
) -> Response {
    if let Some(response) = gate(&pool, &session, &staff).await {
        return response;
    }
    let (branch_id, _branches) = crate::session::branch_context(&pool, &session, &staff).await;
    let page = "/admin/register/closing";
    // UX-M4 (W4-R8): a Z needs the drawer counted, unless a
    // reason is recorded; then it closes with ¥0 counted (as a
    // typed 0 does) and the reason rides in the closing's note
    // and in its own audit entry.
    let uncounted = if form.has_count() {
        None
    } else {
        match form.no_count_reason() {
            Some(reason) => Some(reason),
            None => {
                let text = crate::session::staff_text(&session).await;
                return back_to(page, text.closing_count_or_reason);
            }
        }
    };
    let date = match form.date() {
        Ok(date) => date,
        Err(message) => return back_to(page, &message),
    };
    let (counted_yen, denominations, note) = match &uncounted {
        None => match form.counted() {
            Ok((counted, denominations)) => (counted, denominations, form.note()),
            Err(message) => return back_to(page, &message),
        },
        Some(reason) => {
            let text = crate::session::staff_text(&session).await;
            let mut note = text.fill1(text.closing_uncounted_note, reason);
            if let Some(extra) = form.note() {
                note = format!("{note} / {extra}");
            }
            (0, None, Some(note))
        }
    };
    match register_service::record_close(
        &pool,
        branch_id,
        staff.id,
        date,
        counted_yen,
        denominations,
        note,
        form.carry_forward.is_some(),
        form.open_bills_checked.is_some(),
        uncounted.as_deref(),
    )
    .await
    {
        Ok(register_service::CloseOutcome::NeedsConfirmation) => {
            let text = crate::session::staff_text(&session).await;
            back_to(page, text.closing_open_bills_unconfirmed)
        }
        Ok(register_service::CloseOutcome::Closed(closing)) => back_to(
            page,
            &crate::staff_text::current().fill3(
                crate::staff_text::current().msg_day_closed_expected_counted_difference,
                display_price(closing.expected_yen),
                display_price(closing.counted_yen),
                display_price(closing.difference_yen),
            ),
        ),
        Err(AppError::Conflict(message)) => back_to(page, &message),
        Err(e) => super::server_error("close failed", &e),
    }
}

/// POST /admin/register/closing/{id}/print — queue the
/// closing's report （精算レシート） at the counter printer.
pub async fn closing_print(
    State(pool): State<PgPool>,
    session: Session,
    CurrentStaff(staff): CurrentStaff,
    headers: axum::http::HeaderMap,
    Path(id): Path<i64>,
) -> Response {
    let hx = super::is_hx(&headers);
    if let Some(response) = gate(&pool, &session, &staff).await {
        return response;
    }
    let (branch_id, _branches) = crate::session::branch_context(&pool, &session, &staff).await;
    match register_service::queue_report(&pool, branch_id, staff.id, id).await {
        // A closing of another branch reads as absent
        // (W1).
        Err(AppError::NotFound) => {
            if hx {
                flash_only(
                    crate::staff_text::current().msg_that_closing_record_is_not,
                    true,
                )
            } else {
                super::not_found()
            }
        }
        result => {
            if hx {
                match result {
                    Ok(_) => {
                        flash_only(crate::staff_text::current().msg_report_print_queued, false)
                    }
                    Err(AppError::Validation(errors)) => flash_only(
                        &errors
                            .first()
                            .map(|e| e.message.clone())
                            .unwrap_or_else(|| {
                                crate::staff_text::current()
                                    .msg_the_input_was_refused
                                    .to_string()
                            }),
                        true,
                    ),
                    Err(AppError::Conflict(message)) => flash_only(&message, true),
                    Err(e) => super::server_error("register action failed", &e),
                }
            } else {
                outcome(
                    "/admin/register/closing",
                    result,
                    crate::staff_text::current().msg_report_print_queued,
                )
            }
        }
    }
}
