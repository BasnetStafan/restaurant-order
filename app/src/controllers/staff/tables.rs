//! Staff dining-table screen: create (with the one-time QR
//! token URL), rename, token regeneration and activation.
//!
//! The raw token is shown exactly once, through the session
//! flash slot: after the redirect that follows creation or
//! regeneration, and never again — only its hash is stored.

use axum::Form;
use axum::extract::{Path, Query, State};
use axum::response::{IntoResponse, Redirect, Response};
use serde::Deserialize;
use sqlx::PgPool;
use tower_sessions::Session;

use crate::controllers::render;
use crate::error::AppError;
use crate::models::staff::StaffIdentity;
use crate::repositories::{table_repository, table_session_repository};
use crate::services::form_ticket_service;
use crate::services::table_qr_print::QrPrintRefusal;
use crate::services::tables_admin::{self, DeleteOutcome, LabelForm, TableForm};
use crate::session::CurrentStaff;
use crate::validation::FieldError;
use crate::views::staff::tables::{
    QrPage, RegenAllView, TableFlashView, TableListTemplate, TableQrAllTemplate, TableQrTemplate,
    TableRow, TablesBodyTemplate,
};
use crate::views::staff::{StaffPage, jst_text};

/// Query of the list page: the pager position.
#[derive(Deserialize)]
pub struct ListQuery {
    /// The list page (1-based; clamped by the pager).
    #[serde(default, deserialize_with = "super::empty_as_none_i64")]
    pub page: Option<i64>,
    /// "1" after a new QR whose slip could not be sent.
    #[serde(default)]
    pub unprinted: String,
}

/// The activate/deactivate form.
#[derive(Deserialize)]
pub struct ActiveForm {
    /// The state to set: "true" or "false".
    pub active: String,
    /// The open visit the question named (its session ID; empty
    /// for none). Absent in a post without the question.
    #[serde(default)]
    pub visit: Option<String>,
    /// The list page the row was on, so the redirect
    /// returns there (RP-17).
    #[serde(default, deserialize_with = "super::empty_as_none_i64")]
    pub page: Option<i64>,
}

/// What a refused rename puts back into its row.
struct RowRefusal {
    /// The table's ID.
    id: i64,
    /// The label, as typed.
    label: String,
    /// The seats, as typed; None when the post had no field.
    seats: Option<String>,
    /// The stamp the next save is held to; None for the current
    /// one (after a stale notice).
    stamp: Option<i64>,
    /// The messages shown on the row.
    messages: Vec<String>,
}

/// The visit still open on a table: its session ID and what is
/// left to pay. A visit without orders does not count, as on
/// the Billing screen.
async fn open_visit(pool: &PgPool, table_id: i64) -> Result<Option<(i64, i64)>, AppError> {
    let Some(session) = table_session_repository::find_live_by_table(pool, table_id).await? else {
        return Ok(None);
    };
    let bill = crate::services::billing_service::compute_bill(pool, session.id).await?;
    Ok((!bill.orders.is_empty()).then_some((session.id, bill.remaining)))
}

/// One list row, from the record, its open visit and any
/// refused rename.
fn table_row(
    table: crate::models::table::DiningTable,
    form_ticket: String,
    visit: Option<(i64, i64)>,
    seated: bool,
    refused: Option<&RowRefusal>,
) -> TableRow {
    let text = crate::staff_text::current();
    let seats = table.seats.map(|n| n.to_string()).unwrap_or_default();
    TableRow {
        rename_value: refused.map_or_else(|| table.label.clone(), |r| r.label.clone()),
        seats_value: refused.and_then(|r| r.seats.clone()).unwrap_or(seats),
        errors: refused.map(|r| r.messages.clone()).unwrap_or_default(),
        deactivate_detail: match visit {
            Some((_, remaining)) => text.fill1(
                text.confirm_table_deactivate_visit,
                crate::pricing::display_price(remaining),
            ),
            None => text.confirm_table_deactivate_detail.to_string(),
        },
        visit: visit.map(|(id, _)| id.to_string()).unwrap_or_default(),
        id: table.id,
        label: table.label,
        is_active: table.is_active,
        qr_used: table.qr_retired_at.is_some(),
        seated,
        status_label: if table.is_active {
            text.msg_active
        } else {
            text.msg_inactive
        }
        .to_string(),
        state_class: if table.is_active {
            "status-public"
        } else {
            "status-archived"
        },
        updated_text: jst_text(table.updated_at),
        form_ticket,
        seats_text: crate::staff_text::seats_text(&text, table.seats)
            .unwrap_or_else(|| "—".to_string()),
        seats_label: text.table_seats_label,
        save_label: text.table_save,
    }
}

/// The delete form: it carries only the list page the row was
/// on (RP-17).
#[derive(Deserialize)]
pub struct PageForm {
    /// The list page (1-based).
    #[serde(default, deserialize_with = "super::empty_as_none_i64")]
    pub page: Option<i64>,
}

/// The Print QR form of a table row and of a Billing tile.
#[derive(Deserialize)]
pub struct NewQrForm {
    /// The list page (1-based).
    #[serde(default, deserialize_with = "super::empty_as_none_i64")]
    pub page: Option<i64>,
    /// "billing" from the Billing floor.
    #[serde(default)]
    pub from: String,
}

/// The list URL for a page: page 1 keeps the bare URL
/// (the create flow's redirect target since before
/// pagination).
fn list_href(page: Option<i64>) -> String {
    match page {
        Some(page) if page > 1 => format!("/admin/tables?page={page}"),
        _ => "/admin/tables".to_string(),
    }
}

/// Renders one ordering URL as an SVG QR code (F-7):
/// server-side via the qrcode crate, so the staff surface
/// needs no script and no external asset for it.
fn qr_svg(url: &str) -> String {
    match qrcode::QrCode::new(url.as_bytes()) {
        Ok(code) => code
            .render::<qrcode::render::svg::Color>()
            .min_dimensions(220, 220)
            .build(),
        Err(_) => String::new(),
    }
}

/// The one-time link as an absolute URL on the shop's public
/// address (DV-21, `request_base_url`), so the QR shown,
/// sheeted and printed from it opens on a phone.
fn browsed_link(headers: &axum::http::HeaderMap, path: &str) -> String {
    crate::services::table_qr_print::absolute_url(
        &crate::services::table_qr_print::request_base_url(headers),
        path,
    )
}

/// The session key of the latest QR print ticket: the key
/// into the in-memory link hold (services::table_qr_print),
/// never a link itself.
const QR_PRINT_TICKET: &str = "table_qr_print_ticket";

/// Holds freshly shown links for printing and remembers the
/// ticket in the session; returns the ticket.
async fn remember_print_ticket(
    session: &Session,
    branch_id: i64,
    links: Vec<(String, String)>,
) -> String {
    let ticket = crate::services::table_qr_print::hold_links(branch_id, links);
    let _ = session.insert(QR_PRINT_TICKET, ticket.clone()).await;
    ticket
}

/// The session's latest QR print ticket ("" when none).
async fn print_ticket(session: &Session) -> String {
    session
        .get::<String>(QR_PRINT_TICKET)
        .await
        .ok()
        .flatten()
        .unwrap_or_default()
}

/// Keeps a table's new one-time link for this session, on the
/// page and for printing, and returns it as the page shows it.
async fn show_link(
    session: &Session,
    headers: &axum::http::HeaderMap,
    branch_id: i64,
    label: String,
    path: &str,
) -> TableFlashView {
    let url = browsed_link(headers, path);
    let flash = super::TableUrlFlash { url, label };
    super::set_flash_table_url(session, flash.clone()).await;
    let link = (flash.label.clone(), flash.url.clone());
    let ticket = remember_print_ticket(session, branch_id, vec![link]).await;
    flash_view(flash, ticket)
}

/// A one-time link as the page shows it.
fn flash_view(flash: super::TableUrlFlash, print_ticket: String) -> TableFlashView {
    TableFlashView {
        qr_svg: qr_svg(&flash.url),
        url: flash.url,
        label: flash.label,
        print_ticket,
        printed: false,
    }
}

/// What the table page carries besides the list itself.
#[derive(Default)]
struct Notices {
    /// The one-time link just made.
    flash: Option<TableFlashView>,
    /// The message at the top of the page.
    page_error: Option<String>,
    /// The create form as typed, and its messages.
    form_label: String,
    form_seats: String,
    errors: Vec<FieldError>,
    /// A refused rename, on its row.
    refused: Option<RowRefusal>,
}

impl Notices {
    fn error(message: impl Into<String>) -> Self {
        Notices {
            page_error: Some(message.into()),
            ..Notices::default()
        }
    }
}

/// Builds the table page: the list itself plus whichever
/// notices the caller carries. The fragment answers reuse the
/// same build.
#[allow(clippy::result_large_err)]
async fn build_list_template(
    pool: &PgPool,
    staff: &StaffIdentity,
    session: &Session,
    page: i64,
    notices: Notices,
) -> Result<TableListTemplate, Response> {
    // One page of tables (RP-17): the unpaginated list
    // outgrew the CSRF middleware's HTML rewrite cap at
    // ~790 tables and the fallback served the page
    // without injected tokens, silently killing every
    // form on it. The window is bounded by the shared
    // staff page size, like the items/orders/billing
    // lists.
    let (branch_id, branches) = crate::session::branch_context(pool, session, staff).await;
    let text = crate::session::staff_text(session).await;
    let per_page = crate::config::CONFIG.staff_per_page;
    let total = table_repository::count_tables(pool, branch_id)
        .await
        .map_err(|e| super::server_error("table count failed", &e))?;
    let (limit, offset) = crate::pagination::page_window(page, total, per_page);
    let tables = table_repository::list_tables_paged(pool, branch_id, limit, offset)
        .await
        .map_err(|e| super::server_error("table list load failed", &e))?;
    let pager =
        crate::pagination::pager(page, total, per_page, |p| format!("/admin/tables?page={p}"));
    let current_page = page.clamp(1, crate::pagination::total_pages(total, per_page).max(1));
    // One form ticket per row's rename form
    // (docs/LOCKING_INVENTORY.md).
    let live = table_session_repository::live_table_ids(pool, branch_id)
        .await
        .map_err(|e| super::server_error("table visits load failed", &e))?;
    let mut rows = Vec::new();
    for table in tables {
        let refused = notices
            .refused
            .as_ref()
            .filter(|refusal| refusal.id == table.id);
        let form_ticket = form_ticket_service::issue(
            session,
            &format!("table:{}", table.id),
            refused
                .and_then(|refusal| refusal.stamp)
                .unwrap_or_else(|| table.updated_at.timestamp_micros()),
        )
        .await;
        let seated = live.contains(&table.id);
        let visit = if seated {
            open_visit(pool, table.id)
                .await
                .map_err(|e| super::server_error("table visit load failed", &e))?
        } else {
            None
        };
        rows.push(table_row(table, form_ticket, visit, seated, refused));
    }
    // UX-M7: the regenerate-all panel, only for an account
    // holding `qr_reset` as well (this page is `tables`-gated).
    let regen_all = if staff.has_permission(crate::models::staff::PERMISSION_QR_RESET) {
        let branch_name = crate::repositories::branch_repository::find_branch(pool, branch_id)
            .await
            .ok()
            .flatten()
            .map(|branch| {
                text.own_name(&branch.name, Some(&branch.name_en))
                    .to_string()
            })
            .unwrap_or_default();
        let open = table_repository::count_tables_with_open_session(pool, branch_id)
            .await
            .unwrap_or(0);
        Some(RegenAllView {
            warning_text: text.qr_all_warning.replacen("{}", &branch_name, 1),
            counts_text: text.fill2(text.qr_all_counts, total, open),
            form_ticket: form_ticket_service::issue(session, &regen_all_scope(branch_id), 0).await,
            branch_name,
        })
    } else {
        None
    };
    Ok(TableListTemplate {
        regen_all,
        page: StaffPage::new(staff, text, "tables", (branch_id, branches)),
        flash: notices.flash,
        page_error: notices.page_error,
        form_label: notices.form_label,
        form_seats: notices.form_seats,
        errors: notices.errors,
        rows,
        pager,
        current_page,
    })
}

/// Renders the table page.
async fn render_list(
    pool: &PgPool,
    staff: &StaffIdentity,
    session: &Session,
    page: i64,
    notices: Notices,
) -> Response {
    match build_list_template(pool, staff, session, page, notices).await {
        Ok(template) => render(template),
        Err(response) => response,
    }
}

/// Whether a visit is open on the table, with orders or not.
#[allow(clippy::result_large_err)]
async fn is_seated(pool: &PgPool, table_id: i64) -> Result<bool, Response> {
    table_session_repository::find_live_by_table(pool, table_id)
        .await
        .map(|visit| visit.is_some())
        .map_err(|e| super::server_error("table visit load failed", &e))
}

/// Rebuilds one table's row (a fresh rename ticket
/// included), for the per-row fragment answers.
#[allow(clippy::result_large_err)]
async fn row_view(
    pool: &PgPool,
    session: &Session,
    branch_id: i64,
    id: i64,
    refused: Option<RowRefusal>,
) -> Result<TableRow, Response> {
    let table = match table_repository::find_listed_table(pool, branch_id, id).await {
        Ok(Some(table)) => table,
        Ok(None) => return Err(super::not_found()),
        Err(e) => return Err(super::server_error("table row load failed", &e)),
    };
    let visit = open_visit(pool, id)
        .await
        .map_err(|e| super::server_error("table visit load failed", &e))?;
    let seated = is_seated(pool, id).await?;
    let form_ticket = form_ticket_service::issue(
        session,
        &format!("table:{}", table.id),
        refused
            .as_ref()
            .and_then(|refusal| refusal.stamp)
            .unwrap_or_else(|| table.updated_at.timestamp_micros()),
    )
    .await;
    Ok(table_row(
        table,
        form_ticket,
        visit,
        seated,
        refused.as_ref(),
    ))
}

/// The HX answer for a per-row action: the rebuilt row (with
/// the message of a refused rename on it) and, after a
/// regeneration, the one-time URL block. The page's flash line
/// is emptied, so an earlier message never outlives the action.
async fn row_answer(
    pool: &PgPool,
    session: &Session,
    branch_id: i64,
    id: i64,
    page: i64,
    refused: Option<RowRefusal>,
    url_flash: Option<TableFlashView>,
) -> Response {
    let row = match row_view(pool, session, branch_id, id, refused).await {
        Ok(row) => row,
        Err(response) => return super::hx_full_redirect(response),
    };
    let mut html = super::fragment(crate::views::staff::tables::TableRowTemplate {
        text: crate::session::staff_text(session).await,
        row,
        current_page: page,
    });
    html.push_str(
        &url_flash
            .as_ref()
            .map_or_else(super::oob_flash_clear, |flash| {
                let text = crate::staff_text::current();
                let message = if flash.printed {
                    text.table_qr_sent
                } else {
                    text.table_qr_not_sent
                };
                super::oob_flash(&text.fill1(message, &flash.label), !flash.printed)
            }),
    );
    if let Some(flash) = url_flash {
        // The answer opens with a bare `<tr>`, so what follows
        // it is parsed by table rules, which close a `<form>`
        // the moment it opens: the print form would lose its
        // fields and its button. A `<template>` is parsed on
        // its own, and htmx swaps the block out of it.
        html.push_str(&format!(
            "<template><div id=\"table-flash\" hx-swap-oob=\"innerHTML\">{}</div></template>",
            super::fragment(crate::views::staff::tables::TableFlashTemplate {
                text: crate::staff_text::current(),
                flash,
            })
        ));
    }
    super::fragment_response(html)
}

/// The HX answer for a deactivation asked about an earlier
/// state: the row as it is now, with the message on it.
async fn table_message_answer(
    pool: &PgPool,
    session: &Session,
    branch_id: i64,
    id: i64,
    page: i64,
    message: String,
) -> Response {
    let mut row = match row_view(pool, session, branch_id, id, None).await {
        Ok(row) => row,
        Err(response) => return super::hx_full_redirect(response),
    };
    row.errors.push(message);
    super::fragment_response(super::fragment(
        crate::views::staff::tables::TableRowTemplate {
            text: crate::session::staff_text(session).await,
            row,
            current_page: page,
        },
    ))
}

/// The surface's gate (W2): these screens require the
/// tables & QR permission, read fresh from the account row
/// on every request — no grant: no page, no save. The
/// account screens' pattern (RP-02).
async fn gate(pool: &PgPool, staff_id: i64) -> Option<Response> {
    match crate::services::staff_auth::has_permission(
        pool,
        staff_id,
        crate::models::staff::PERMISSION_TABLES,
    )
    .await
    {
        Ok(true) => None,
        Ok(false) => Some(super::forbidden(
            crate::staff_text::current().msg_table_management_is_not_permitted,
            &crate::staff_text::current().no_permission(crate::models::staff::PERMISSION_TABLES),
        )),
        Err(e) => Some(super::server_error("permission check failed", &e)),
    }
}

/// The table page.
pub async fn list(
    State(pool): State<PgPool>,
    CurrentStaff(staff): CurrentStaff,
    session: Session,
    Query(query): Query<ListQuery>,
) -> Response {
    if let Some(response) = gate(&pool, staff.id).await {
        return response;
    }
    // Peeked, not taken (F-7): the URL and its QR code stay
    // on this page until the printable QR sheet is opened
    // (which consumes the flash) or another table's URL
    // replaces it.
    let ticket = print_ticket(&session).await;
    let flash = super::peek_flash_table_url(&session)
        .await
        .map(|flash| flash_view(flash, ticket));
    let page_error = flash
        .as_ref()
        .filter(|_| query.unprinted == "1")
        .map(|flash| {
            let text = crate::staff_text::current();
            text.fill1(text.table_qr_not_sent, &flash.label)
        });
    render_list(
        &pool,
        &staff,
        &session,
        query.page.unwrap_or(1),
        Notices {
            flash,
            page_error,
            ..Notices::default()
        },
    )
    .await
}

/// Creates one table and shows its one-time ordering URL.
pub async fn create(
    State(pool): State<PgPool>,
    CurrentStaff(staff): CurrentStaff,
    session: Session,
    headers: axum::http::HeaderMap,
    Form(form): Form<TableForm>,
) -> Response {
    let hx = super::is_hx(&headers);
    if let Some(response) = gate(&pool, staff.id).await {
        return response;
    }
    let (branch_id, _b) = crate::session::branch_context(&pool, &session, &staff).await;
    match tables_admin::create_table(&pool, branch_id, &form, staff.id).await {
        Ok(created) => {
            super::audit(
                &pool,
                Some(staff.id),
                "table.create",
                Some("dining_table"),
                Some(created.id),
                Some(form.label.trim()),
            )
            .await;
            let label = form.label.trim().to_string();
            let flash = show_link(&session, &headers, branch_id, label, &created.order_url).await;
            if !hx {
                return Redirect::to("/admin/tables").into_response();
            }
            // The rebuilt body region: the one-time link, the
            // reset create form and the list.
            let notices = Notices {
                flash: Some(flash),
                ..Notices::default()
            };
            match build_list_template(&pool, &staff, &session, 1, notices).await {
                Ok(template) => {
                    let mut html = super::fragment(TablesBodyTemplate(template));
                    html.push_str(&super::oob_flash_clear());
                    super::fragment_response(html)
                }
                Err(response) => super::hx_full_redirect(response),
            }
        }
        Err(AppError::Validation(mut errors)) => {
            let text = crate::session::staff_text(&session).await;
            for error in &mut errors {
                if error.field == "seats" {
                    error.message = text.table_seats_error.to_string();
                }
            }
            let notices = Notices {
                form_label: form.label,
                form_seats: form.seats.unwrap_or_default(),
                errors,
                ..Notices::default()
            };
            match build_list_template(&pool, &staff, &session, 1, notices).await {
                Ok(template) if hx => {
                    super::fragment_response(super::fragment(TablesBodyTemplate(template)))
                }
                Ok(template) => render(template),
                Err(response) => response,
            }
        }
        Err(e) => super::server_error("table create failed", &e),
    }
}

/// Renames one table. A validation failure re-renders the
/// page with the message at the top: the row forms are too
/// small to carry per-field errors.
pub async fn rename(
    State(pool): State<PgPool>,
    CurrentStaff(staff): CurrentStaff,
    session: Session,
    headers: axum::http::HeaderMap,
    Path(id): Path<i64>,
    Form(form): Form<LabelForm>,
) -> Response {
    let hx = super::is_hx(&headers);
    if let Some(response) = gate(&pool, staff.id).await {
        return response;
    }
    let (branch_id, _b) = crate::session::branch_context(&pool, &session, &staff).await;
    // Spend the row's form ticket first
    // (docs/LOCKING_INVENTORY.md).
    let expected =
        form_ticket_service::consume(&session, &format!("table:{id}"), &form.form_ticket).await;
    let saved = match expected {
        Some(_) => {
            tables_admin::rename_table(&pool, branch_id, id, &form, staff.id, expected).await
        }
        None => Err(form_ticket_service::stale_conflict()),
    };
    match saved {
        Ok(()) => {
            super::audit(
                &pool,
                Some(staff.id),
                "table.rename",
                Some("dining_table"),
                Some(id),
                Some(form.label.trim()),
            )
            .await;
            if hx {
                let page = form.page.unwrap_or(1);
                return row_answer(&pool, &session, branch_id, id, page, None, None).await;
            }
            Redirect::to(&list_href(form.page)).into_response()
        }
        Err(AppError::NotFound) => super::not_found(),
        Err(error) => {
            // A refusal stays on the row, with the label and the
            // seats as typed.
            let (errors, stale) = match form_ticket_service::refused_form(error) {
                Ok(refused) => refused,
                Err(e) => return super::server_error("table rename failed", &e),
            };
            let mut messages: Vec<String> = errors
                .into_iter()
                .map(|error| {
                    if error.field == "seats" {
                        crate::staff_text::current().table_seats_error.to_string()
                    } else {
                        error.message
                    }
                })
                .collect();
            let stamp = if let Some(message) = stale {
                messages.push(message);
                if let Ok(Some(table)) = table_repository::find_table(&pool, id).await {
                    let text = crate::staff_text::current();
                    let mut now = table.label;
                    if let Some(seats) = crate::staff_text::seats_text(&text, table.seats) {
                        now.push_str(&format!(" / {seats}"));
                    }
                    messages.push(text.fill1(text.stale_saved_now, now));
                }
                None
            } else {
                expected
            };
            let refused = Some(RowRefusal {
                id,
                label: form.label.clone(),
                seats: form.seats.clone(),
                stamp,
                messages,
            });
            let page = form.page.unwrap_or(1);
            if hx {
                row_answer(&pool, &session, branch_id, id, page, refused, None).await
            } else {
                render_list(
                    &pool,
                    &staff,
                    &session,
                    page,
                    Notices {
                        refused,
                        ..Notices::default()
                    },
                )
                .await
            }
        }
    }
}

/// Print QR: gives the table a new token and sends its slip to
/// the receipt printer. Every earlier QR of the table, and every
/// phone on it, stops at this moment, so a table with guests on
/// it is refused.
pub async fn regenerate(
    State(pool): State<PgPool>,
    CurrentStaff(staff): CurrentStaff,
    session: Session,
    headers: axum::http::HeaderMap,
    Path(id): Path<i64>,
    Form(form): Form<NewQrForm>,
) -> Response {
    let hx = super::is_hx(&headers);
    if let Some(response) = gate(&pool, staff.id).await {
        return response;
    }
    let (branch_id, _b) = crate::session::branch_context(&pool, &session, &staff).await;
    let text = crate::session::staff_text(&session).await;
    let billing = form.from == "billing";
    let page = form.page.unwrap_or(1);
    let label = match table_repository::find_listed_table(&pool, branch_id, id).await {
        Ok(Some(table)) => table.label,
        Ok(None) => return super::not_found(),
        Err(e) => return super::server_error("table load failed", &e),
    };
    match is_seated(&pool, id).await {
        Ok(false) => {}
        Ok(true) => {
            let message = text.fill1(text.table_qr_seated, &label);
            if billing {
                return super::billing::floor_answer(&pool, &session, &staff, hx, &message, true)
                    .await;
            }
            if hx {
                return table_message_answer(&pool, &session, branch_id, id, page, message).await;
            }
            return render_list(&pool, &staff, &session, page, Notices::error(message)).await;
        }
        Err(response) => return response,
    }
    let order_url = match tables_admin::regenerate_token(&pool, branch_id, id, staff.id).await {
        Ok(order_url) => order_url,
        Err(AppError::NotFound) => return super::not_found(),
        Err(e) => return super::server_error("token regeneration failed", &e),
    };
    super::audit(
        &pool,
        Some(staff.id),
        "table.token_regenerate",
        Some("dining_table"),
        Some(id),
        None,
    )
    .await;
    let mut flash = show_link(&session, &headers, branch_id, label, &order_url).await;
    // The token has changed either way: a slip that cannot be
    // queued leaves the QR on the Tables page to print from.
    flash.printed = match queue_slips(
        &pool,
        staff.id,
        branch_id,
        &flash.print_ticket,
        "counter",
        None,
    )
    .await
    {
        Ok(queued) => queued.is_ok(),
        Err(e) => {
            tracing::error!(error = %e, "table QR print failed");
            false
        }
    };
    if billing && flash.printed {
        let message = text.fill1(text.table_qr_sent, &flash.label);
        return super::billing::floor_answer(&pool, &session, &staff, hx, &message, false).await;
    }
    if hx && !billing {
        return row_answer(&pool, &session, branch_id, id, page, None, Some(flash)).await;
    }
    let target = if flash.printed {
        list_href(form.page)
    } else {
        "/admin/tables?unprinted=1".to_string()
    };
    let response = Redirect::to(&target).into_response();
    if hx {
        super::hx_full_redirect(response)
    } else {
        response
    }
}

/// Activates or deactivates one table.
pub async fn set_active(
    State(pool): State<PgPool>,
    session: Session,
    CurrentStaff(staff): CurrentStaff,
    headers: axum::http::HeaderMap,
    Path(id): Path<i64>,
    Form(form): Form<ActiveForm>,
) -> Response {
    let hx = super::is_hx(&headers);
    if let Some(response) = gate(&pool, staff.id).await {
        return response;
    }
    let (branch_id, _b) = crate::session::branch_context(&pool, &session, &staff).await;
    match table_repository::find_listed_table(&pool, branch_id, id).await {
        Ok(Some(_)) => {}
        Ok(None) => return super::not_found(),
        Err(e) => return super::server_error("table activation load failed", &e),
    }
    let active = form.active == "true";
    // The question names the visit still open on the table. When
    // that changed since the page was shown, ask again with the
    // current state instead of acting on the old question.
    if !active && let Some(asked) = form.visit.as_deref() {
        let visit = match open_visit(&pool, id).await {
            Ok(visit) => visit,
            Err(e) => return super::server_error("table visit load failed", &e),
        };
        let now = visit
            .map(|(session_id, _)| session_id.to_string())
            .unwrap_or_default();
        if now != asked.trim() && !now.is_empty() {
            let message = crate::staff_text::current().table_visit_changed.to_string();
            let page = form.page.unwrap_or(1);
            if hx {
                return table_message_answer(&pool, &session, branch_id, id, page, message).await;
            }
            return render_list(&pool, &staff, &session, page, Notices::error(message)).await;
        }
    }
    if let Err(e) = table_repository::set_table_active(&pool, branch_id, id, active, staff.id).await
    {
        return super::server_error("table activation failed", &e);
    }
    super::audit(
        &pool,
        Some(staff.id),
        if active {
            "table.activate"
        } else {
            "table.deactivate"
        },
        Some("dining_table"),
        Some(id),
        None,
    )
    .await;
    if hx {
        let page = form.page.unwrap_or(1);
        return row_answer(&pool, &session, branch_id, id, page, None, None).await;
    }
    Redirect::to(&list_href(form.page)).into_response()
}

/// POST /admin/tables/{id}/delete: deletes one inactive table
/// (WORKBOOK_TABLE_DELETE). A refusal stays on the row.
pub async fn delete(
    State(pool): State<PgPool>,
    CurrentStaff(staff): CurrentStaff,
    session: Session,
    headers: axum::http::HeaderMap,
    Path(id): Path<i64>,
    Form(form): Form<PageForm>,
) -> Response {
    let hx = super::is_hx(&headers);
    if let Some(response) = gate(&pool, staff.id).await {
        return response;
    }
    let (branch_id, _b) = crate::session::branch_context(&pool, &session, &staff).await;
    let text = crate::session::staff_text(&session).await;
    let outcome = match tables_admin::delete_table(&pool, branch_id, id, staff.id).await {
        Ok(outcome) => outcome,
        Err(AppError::NotFound) => return super::not_found(),
        Err(e) => return super::server_error("table delete failed", &e),
    };
    let (deleted, refusal) = match outcome {
        DeleteOutcome::Deleted(label) => (Some(label), None),
        DeleteOutcome::Active => (None, Some(text.table_delete_active)),
        DeleteOutcome::VisitOpen => (None, Some(text.table_delete_visit_open)),
    };
    // The one-time link of a deleted table no longer opens
    // anything: it leaves the page with the table.
    let mut link_gone = false;
    if let Some(label) = &deleted {
        super::audit(
            &pool,
            Some(staff.id),
            "table.delete",
            Some("dining_table"),
            Some(id),
            Some(label),
        )
        .await;
        link_gone = super::peek_flash_table_url(&session)
            .await
            .is_some_and(|flash| &flash.label == label);
        if link_gone {
            super::take_flash_table_url(&session).await;
        }
        if !hx {
            return Redirect::to(&list_href(form.page)).into_response();
        }
    }
    let mut template = match build_list_template(
        &pool,
        &staff,
        &session,
        form.page.unwrap_or(1),
        Notices::default(),
    )
    .await
    {
        Ok(template) => template,
        Err(response) if hx => return super::hx_full_redirect(response),
        Err(response) => return response,
    };
    if let Some(message) = refusal
        && let Some(row) = template.rows.iter_mut().find(|row| row.id == id)
    {
        row.errors.push(message.to_string());
    }
    if !hx {
        return render(template);
    }
    let mut html = super::fragment(crate::views::staff::tables::TablesListTemplate(template));
    html.push_str(&match &deleted {
        Some(label) => super::oob_flash(&text.fill1(text.table_deleted, label), false),
        None => super::oob_flash_clear(),
    });
    if link_gone {
        html.push_str("<div id=\"table-flash\" hx-swap-oob=\"innerHTML\"></div>");
    }
    super::fragment_response(html)
}

/// The regenerate-all form ticket's scope (UX-M7).
fn regen_all_scope(branch_id: i64) -> String {
    format!("tables-regenerate-all:{branch_id}")
}

/// The regenerate-all form (UX-M7).
#[derive(Deserialize)]
pub struct RegenAllForm {
    /// The one-time form ticket.
    #[serde(default)]
    pub form_ticket: String,
    /// The branch name as typed.
    #[serde(default)]
    pub confirm_name: String,
}

/// POST /admin/tables/regenerate-all (UX-M7): regenerates
/// every table of the working branch in one transaction and
/// opens the all-tables sheet. Needs `tables` and `qr_reset`
/// (UQ5-9), read fresh from the account row; a non-holder
/// gets 403 and the refusal is audited. The typed branch name
/// must match (trimmed); a double submit runs once.
pub async fn regenerate_all(
    State(pool): State<PgPool>,
    CurrentStaff(staff): CurrentStaff,
    session: Session,
    headers: axum::http::HeaderMap,
    Form(form): Form<RegenAllForm>,
) -> Response {
    if let Some(response) = gate(&pool, staff.id).await {
        return response;
    }
    let (branch_id, _b) = crate::session::branch_context(&pool, &session, &staff).await;
    let text = crate::session::staff_text(&session).await;
    match crate::services::staff_auth::has_permission(
        &pool,
        staff.id,
        crate::models::staff::PERMISSION_QR_RESET,
    )
    .await
    {
        Ok(true) => {}
        Ok(false) => {
            super::audit(
                &pool,
                Some(staff.id),
                "tables.regenerate_all_refused",
                Some("branch"),
                Some(branch_id),
                None,
            )
            .await;
            return super::forbidden(
                text.qr_all_not_permitted,
                &text.no_permission(crate::models::staff::PERMISSION_QR_RESET),
            );
        }
        Err(e) => return super::server_error("permission check failed", &e),
    }
    if form_ticket_service::consume(&session, &regen_all_scope(branch_id), &form.form_ticket)
        .await
        .is_none()
    {
        return render_list(
            &pool,
            &staff,
            &session,
            1,
            Notices::error(text.qr_all_stale),
        )
        .await;
    }
    // The page shows the name in the reader's language; either
    // registered name confirms.
    let branch_names =
        match crate::repositories::branch_repository::find_branch(&pool, branch_id).await {
            Ok(Some(branch)) => [branch.name, branch.name_en],
            Ok(None) => return super::not_found(),
            Err(e) => return super::server_error("branch load failed", &e),
        };
    let typed_name = form.confirm_name.trim();
    if typed_name.is_empty() || !branch_names.iter().any(|name| name.trim() == typed_name) {
        return render_list(
            &pool,
            &staff,
            &session,
            1,
            Notices::error(text.qr_all_mismatch),
        )
        .await;
    }
    let urls = match tables_admin::regenerate_all(&pool, branch_id, staff.id).await {
        Ok(urls) => urls
            .into_iter()
            .map(|(label, url)| (label, browsed_link(&headers, &url)))
            .collect::<Vec<_>>(),
        Err(e) => return super::server_error("regenerate all failed", &e),
    };
    // A2: the audit row carries the count only, never a link.
    super::audit(
        &pool,
        Some(staff.id),
        "tables.regenerate_all",
        Some("branch"),
        Some(branch_id),
        Some(&urls.len().to_string()),
    )
    .await;
    remember_print_ticket(&session, branch_id, urls.clone()).await;
    super::set_flash_table_urls(
        &session,
        urls.into_iter()
            .map(|(label, url)| super::TableUrlFlash { url, label })
            .collect(),
    )
    .await;
    Redirect::to("/admin/tables/qr").into_response()
}

/// The branch name a QR sheet carries: only in a multi-branch
/// shop (W1, workbook D12). The table was just created or
/// regenerated in the working branch.
fn sheet_branch(branches: &[crate::models::branch::BranchOption], branch_id: i64) -> String {
    branches
        .iter()
        .find(|branch| branches.len() > 1 && branch.id == branch_id)
        .map(|branch| branch.name.clone())
        .unwrap_or_default()
}

/// GET /admin/tables/qr — the printable QR sheet for the
/// one-time table URL (F-7). Opening the sheet CONSUMES
/// the flash: the URL's one-time display ends here. With
/// no flash live there is nothing to show, so the sheet
/// returns to the list.
pub async fn qr_sheet(
    State(pool): State<PgPool>,
    CurrentStaff(staff): CurrentStaff,
    session: Session,
) -> Response {
    if let Some(response) = gate(&pool, staff.id).await {
        return response;
    }
    // UX-M7: the all-tables slot, when a regenerate-all run
    // filled it, is taken first; opening it uses it up.
    if let Some(flashes) = super::take_flash_table_urls(&session).await {
        let (branch_id, branches) = crate::session::branch_context(&pool, &session, &staff).await;
        let branch_name = sheet_branch(&branches, branch_id);
        let text = crate::session::staff_text(&session).await;
        return render(TableQrAllTemplate {
            head_text: text
                .qr_all_sheet_head
                .replacen("{}", &flashes.len().to_string(), 1),
            page: StaffPage::new(&staff, text, "tables", (branch_id, branches)),
            branch_name,
            pages: flashes
                .into_iter()
                .map(|flash| QrPage {
                    qr_svg: qr_svg(&flash.url),
                    url: flash.url,
                    label: flash.label,
                })
                .collect(),
            scan_ja: crate::staff_text::QR_SCAN_LINE_JA,
            scan_en: crate::staff_text::QR_SCAN_LINE_EN,
            print_ticket: print_ticket(&session).await,
        });
    }
    let Some(flash) = super::take_flash_table_url(&session).await else {
        return Redirect::to("/admin/tables").into_response();
    };
    let (branch_id, branches) = crate::session::branch_context(&pool, &session, &staff).await;
    let branch_name = sheet_branch(&branches, branch_id);
    render(TableQrTemplate {
        page: StaffPage::new(
            &staff,
            crate::session::staff_text(&session).await,
            "tables",
            (branch_id, branches),
        ),
        branch_name,
        qr_svg: qr_svg(&flash.url),
        scan_ja: crate::staff_text::QR_SCAN_LINE_JA,
        scan_en: crate::staff_text::QR_SCAN_LINE_EN,
        label: flash.label,
        url: flash.url,
        print_ticket: print_ticket(&session).await,
    })
}

/// The print-on-printer form of the one-time panel and the
/// QR sheets.
#[derive(Deserialize)]
pub struct PrintQrForm {
    /// The print ticket the page carried.
    pub ticket: String,
    /// "counter" (the receipt printer, the default) or
    /// "kitchen".
    #[serde(default)]
    pub station: String,
    /// One table only: its position on the all-tables sheet
    /// (absent: every table the ticket holds).
    #[serde(default, deserialize_with = "super::empty_as_none_i64")]
    pub only: Option<i64>,
}

/// Queues the slips of a print ticket at a station and records
/// it: the count and the station, never a link (A2). Returns how
/// many were queued.
async fn queue_slips(
    pool: &PgPool,
    staff_id: i64,
    branch_id: i64,
    ticket: &str,
    station: &str,
    only: Option<usize>,
) -> Result<Result<usize, QrPrintRefusal>, AppError> {
    let queued =
        crate::services::table_qr_print::queue_print(pool, branch_id, ticket, station, only)
            .await?
            .map(|ids| ids.len());
    if let Ok(count) = queued {
        super::audit(
            pool,
            Some(staff_id),
            "tables.print_qr",
            Some("branch"),
            Some(branch_id),
            Some(&format!("{count} to {station}")),
        )
        .await;
    }
    Ok(queued)
}

/// POST /admin/tables/print-qr — prints the shown QR(s) on
/// a shop printer: one `table_qr` slip per held link of the
/// ticket, at the receipt printer unless the kitchen was
/// chosen. The links come from the in-memory hold, never
/// from the form or the database.
pub async fn print_qr(
    State(pool): State<PgPool>,
    CurrentStaff(staff): CurrentStaff,
    session: Session,
    headers: axum::http::HeaderMap,
    Form(form): Form<PrintQrForm>,
) -> Response {
    let hx = super::is_hx(&headers);
    if let Some(response) = gate(&pool, staff.id).await {
        return response;
    }
    let (branch_id, _b) = crate::session::branch_context(&pool, &session, &staff).await;
    let text = crate::session::staff_text(&session).await;
    let station = match form.station.trim() {
        "" => "counter",
        other => other,
    };
    let only = match form.only {
        Some(index) => match usize::try_from(index) {
            Ok(index) => Some(index),
            Err(_) => return super::not_found(),
        },
        None => None,
    };
    let (message, is_error) = match queue_slips(
        &pool,
        staff.id,
        branch_id,
        form.ticket.trim(),
        station,
        only,
    )
    .await
    {
        Ok(Ok(count)) => (text.fill1(text.msg_qr_print_queued, count), false),
        Ok(Err(QrPrintRefusal::NotHeld)) => (text.msg_qr_link_not_held.to_string(), true),
        Ok(Err(QrPrintRefusal::NoPrinter | QrPrintRefusal::UnknownStation)) => {
            (text.msg_station_printer_not_set_up.to_string(), true)
        }
        Err(e) => return super::server_error("table QR print failed", &e),
    };
    if hx {
        return super::fragment_response(super::oob_flash(&message, is_error));
    }
    // Without htmx: a refusal shows on the list page; a
    // queued print returns to the list.
    if is_error {
        return render_list(&pool, &staff, &session, 1, Notices::error(message)).await;
    }
    Redirect::to("/admin/tables").into_response()
}
