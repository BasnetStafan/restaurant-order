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
use crate::repositories::table_repository;
use crate::services::form_ticket_service;
use crate::services::tables_admin::{self, LabelForm, TableForm};
use crate::session::CurrentStaff;
use crate::validation::FieldError;
use crate::views::staff::jst_text;
use crate::views::staff::tables::{TableFlashView, TableListTemplate, TableQrTemplate, TableRow};

/// Query of the list page: the pager position.
#[derive(Deserialize)]
pub struct ListQuery {
    /// The list page (1-based; clamped by the pager).
    #[serde(default, deserialize_with = "super::empty_as_none_i64")]
    pub page: Option<i64>,
}

/// The activate/deactivate form.
#[derive(Deserialize)]
pub struct ActiveForm {
    /// The state to set: "true" or "false".
    pub active: String,
    /// The list page the row was on, so the redirect
    /// returns there (RP-17).
    #[serde(default, deserialize_with = "super::empty_as_none_i64")]
    pub page: Option<i64>,
}

/// The regenerate form: it carries only the list page
/// the row was on (RP-17).
#[derive(Deserialize)]
pub struct PageForm {
    /// The list page (1-based).
    #[serde(default, deserialize_with = "super::empty_as_none_i64")]
    pub page: Option<i64>,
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

/// Renders the table page from explicit pieces: the list
/// itself plus whichever notices the caller carries.
#[allow(clippy::too_many_arguments)]
async fn render_list(
    pool: &PgPool,
    staff: &StaffIdentity,
    session: &Session,
    flash: Option<TableFlashView>,
    page_error: Option<String>,
    form_label: String,
    errors: Vec<FieldError>,
    rename_echo: Option<(i64, String)>,
    page: i64,
) -> Response {
    // One page of tables (RP-17): the unpaginated list
    // outgrew the CSRF middleware's HTML rewrite cap at
    // ~790 tables and the fallback served the page
    // without injected tokens, silently killing every
    // form on it. The window is bounded by the shared
    // staff page size, like the items/orders/billing
    // lists.
    let (branch_id, branches) = crate::session::branch_context(pool, session, staff).await;
    let per_page = crate::config::CONFIG.staff_per_page;
    let total = match table_repository::count_tables(pool, branch_id).await {
        Ok(total) => total,
        Err(e) => return super::server_error("table count failed", &e),
    };
    let (limit, offset) = crate::pagination::page_window(page, total, per_page);
    let tables = match table_repository::list_tables_paged(pool, branch_id, limit, offset).await {
        Ok(tables) => tables,
        Err(e) => return super::server_error("table list load failed", &e),
    };
    let pager =
        crate::pagination::pager(page, total, per_page, |p| format!("/admin/tables?page={p}"));
    let current_page = page.clamp(1, crate::pagination::total_pages(total, per_page).max(1));
    // One form ticket per row's rename form
    // (docs/LOCKING_INVENTORY.md).
    let mut rows = Vec::new();
    for table in tables {
        let form_ticket = form_ticket_service::issue(
            session,
            &format!("table:{}", table.id),
            table.updated_at.timestamp_micros(),
        )
        .await;
        rows.push(TableRow {
            rename_value: match &rename_echo {
                Some((echo_id, typed)) if *echo_id == table.id => typed.clone(),
                _ => table.label.clone(),
            },
            id: table.id,
            label: table.label,
            is_active: table.is_active,
            status_label: if table.is_active {
                "Active"
            } else {
                "Inactive"
            }
            .to_string(),
            state_class: if table.is_active {
                "status-public"
            } else {
                "status-archived"
            },
            updated_text: jst_text(table.updated_at),
            form_ticket,
        });
    }
    render(TableListTemplate {
        asset_version: crate::asset_fingerprint().to_string(),
        text: crate::session::staff_text(session).await,
        staff_name: staff.display_name.clone(),
        can_counter_entry: staff.has_permission(crate::models::staff::PERMISSION_ORDER_UPDATE),
        can_settings: staff.has_permission(crate::models::staff::PERMISSION_SETTINGS),
        nav_access: crate::views::staff::NavAccess::from_identity(staff),
        nav: "tables",
        branch_id,
        branches,
        flash,
        page_error,
        form_label,
        errors,
        rows,
        pager,
        current_page,
    })
}

/// The table page.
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
            "Table management is not permitted",
            "Your staff account does not hold the tables & QR permission, \
             which these screens require. It can be granted by an account \
             that holds the settings permission (Staff Accounts \u{2192} Edit \u{2192} Permissions).",
        )),
        Err(e) => Some(super::server_error("permission check failed", &e)),
    }
}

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
    let flash = super::peek_flash_table_url(&session)
        .await
        .map(|flash| TableFlashView {
            qr_svg: qr_svg(&flash.url),
            url: flash.url,
            label: flash.label,
        });
    render_list(
        &pool,
        &staff,
        &session,
        flash,
        None,
        String::new(),
        Vec::new(),
        None,
        query.page.unwrap_or(1),
    )
    .await
}

/// Creates one table and shows its one-time ordering URL.
pub async fn create(
    State(pool): State<PgPool>,
    CurrentStaff(staff): CurrentStaff,
    session: Session,
    Form(form): Form<TableForm>,
) -> Response {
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
            super::set_flash_table_url(
                &session,
                super::TableUrlFlash {
                    url: created.order_url,
                    label: form.label.trim().to_string(),
                },
            )
            .await;
            Redirect::to("/admin/tables").into_response()
        }
        Err(AppError::Validation(errors)) => {
            render_list(
                &pool, &staff, &session, None, None, form.label, errors, None, 1,
            )
            .await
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
    Path(id): Path<i64>,
    Form(form): Form<LabelForm>,
) -> Response {
    if let Some(response) = gate(&pool, staff.id).await {
        return response;
    }
    // Spend the row's form ticket first
    // (docs/LOCKING_INVENTORY.md): a stale list tab is
    // refused with the explanation at the top of the
    // freshly rendered list.
    let Some(expected) =
        form_ticket_service::consume(&session, &format!("table:{id}"), &form.form_ticket).await
    else {
        return render_list(
            &pool,
            &staff,
            &session,
            None,
            Some(crate::messages::STALE_FORM_MESSAGE.to_string()),
            String::new(),
            Vec::new(),
            None,
            form.page.unwrap_or(1),
        )
        .await;
    };
    let (branch_id, _b) = crate::session::branch_context(&pool, &session, &staff).await;
    match tables_admin::rename_table(&pool, branch_id, id, &form, staff.id, Some(expected)).await {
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
            Redirect::to(&list_href(form.page)).into_response()
        }
        Err(AppError::Validation(errors)) => {
            let message = errors
                .into_iter()
                .next()
                .map(|error| error.message)
                .unwrap_or_default();
            render_list(
                &pool,
                &staff,
                &session,
                None,
                Some(message),
                String::new(),
                Vec::new(),
                Some((id, form.label.clone())),
                form.page.unwrap_or(1),
            )
            .await
        }
        Err(AppError::Conflict(_)) => {
            render_list(
                &pool,
                &staff,
                &session,
                None,
                Some(crate::messages::STALE_FORM_MESSAGE.to_string()),
                String::new(),
                Vec::new(),
                None,
                form.page.unwrap_or(1),
            )
            .await
        }
        Err(AppError::NotFound) => super::not_found(),
        Err(e) => super::server_error("table rename failed", &e),
    }
}

/// Regenerates one table's token and shows the new one-time
/// ordering URL. Every previously printed QR for the table
/// stops working at this moment.
pub async fn regenerate(
    State(pool): State<PgPool>,
    CurrentStaff(staff): CurrentStaff,
    session: Session,
    Path(id): Path<i64>,
    Form(form): Form<PageForm>,
) -> Response {
    if let Some(response) = gate(&pool, staff.id).await {
        return response;
    }
    let (branch_id, _b) = crate::session::branch_context(&pool, &session, &staff).await;
    match tables_admin::regenerate_token(&pool, branch_id, id, staff.id).await {
        Ok(order_url) => {
            super::audit(
                &pool,
                Some(staff.id),
                "table.token_regenerate",
                Some("dining_table"),
                Some(id),
                None,
            )
            .await;
            let label = match table_repository::find_table(&pool, id).await {
                Ok(Some(table)) => table.label,
                _ => String::new(),
            };
            super::set_flash_table_url(
                &session,
                super::TableUrlFlash {
                    url: order_url,
                    label,
                },
            )
            .await;
            Redirect::to(&list_href(form.page)).into_response()
        }
        Err(AppError::NotFound) => super::not_found(),
        Err(e) => super::server_error("token regeneration failed", &e),
    }
}

/// Activates or deactivates one table.
pub async fn set_active(
    State(pool): State<PgPool>,
    session: Session,
    CurrentStaff(staff): CurrentStaff,
    Path(id): Path<i64>,
    Form(form): Form<ActiveForm>,
) -> Response {
    if let Some(response) = gate(&pool, staff.id).await {
        return response;
    }
    let (branch_id, _b) = crate::session::branch_context(&pool, &session, &staff).await;
    match table_repository::find_table(&pool, id).await {
        Ok(Some(table)) if table.branch_id == branch_id => {}
        Ok(_) => return super::not_found(),
        Err(e) => return super::server_error("table activation load failed", &e),
    }
    let active = form.active == "true";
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
    Redirect::to(&list_href(form.page)).into_response()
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
    let Some(flash) = super::take_flash_table_url(&session).await else {
        return Redirect::to("/admin/tables").into_response();
    };
    let (branch_id, branches) = crate::session::branch_context(&pool, &session, &staff).await;
    // The branch name joins the sheet only in a
    // multi-branch shop (W1, workbook D12): the table
    // was just created or regenerated in the working
    // branch.
    let branch_name = if branches.len() > 1 {
        branches
            .iter()
            .find(|branch| branch.id == branch_id)
            .map(|branch| branch.name.clone())
            .unwrap_or_default()
    } else {
        String::new()
    };
    render(TableQrTemplate {
        asset_version: crate::asset_fingerprint().to_string(),
        text: crate::session::staff_text(&session).await,
        staff_name: staff.display_name.clone(),
        can_counter_entry: staff.has_permission(crate::models::staff::PERMISSION_ORDER_UPDATE),
        can_settings: staff.has_permission(crate::models::staff::PERMISSION_SETTINGS),
        nav_access: crate::views::staff::NavAccess::from_identity(&staff),
        nav: "tables",
        branch_id,
        branches,
        branch_name,
        qr_svg: qr_svg(&flash.url),
        label: flash.label,
        url: flash.url,
    })
}
