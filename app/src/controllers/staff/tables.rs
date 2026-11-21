//! Staff dining-table screen: create (with the one-time QR
//! token URL), rename, token regeneration and activation.
//!
//! The raw token is shown exactly once, through the session
//! flash slot: after the redirect that follows creation or
//! regeneration, and never again — only its hash is stored.

use axum::Form;
use axum::extract::{Path, State};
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
use crate::views::staff::tables::{TableListTemplate, TableRow};

/// The activate/deactivate form.
#[derive(Deserialize)]
pub struct ActiveForm {
    /// The state to set: "true" or "false".
    pub active: String,
}

/// Renders the table page from explicit pieces: the list
/// itself plus whichever notices the caller carries.
#[allow(clippy::too_many_arguments)]
async fn render_list(
    pool: &PgPool,
    staff: &StaffIdentity,
    session: &Session,
    flash_url: Option<String>,
    page_error: Option<String>,
    form_label: String,
    errors: Vec<FieldError>,
    rename_echo: Option<(i64, String)>,
) -> Response {
    let tables = match table_repository::list_tables(pool).await {
        Ok(tables) => tables,
        Err(e) => return super::server_error("table list load failed", &e),
    };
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
        staff_name: staff.display_name.clone(),
        can_counter_entry: staff.has_permission(crate::models::staff::PERMISSION_ORDER_UPDATE),
        can_settings: staff.has_permission(crate::models::staff::PERMISSION_SETTINGS),
        nav: "tables",
        flash_url,
        page_error,
        form_label,
        errors,
        rows,
    })
}

/// The table page.
pub async fn list(
    State(pool): State<PgPool>,
    CurrentStaff(staff): CurrentStaff,
    session: Session,
) -> Response {
    let flash_url = super::take_flash_table_url(&session).await;
    render_list(
        &pool,
        &staff,
        &session,
        flash_url,
        None,
        String::new(),
        Vec::new(),
        None,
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
    match tables_admin::create_table(&pool, &form, staff.id).await {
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
            super::set_flash_table_url(&session, created.order_url).await;
            Redirect::to("/admin/tables").into_response()
        }
        Err(AppError::Validation(errors)) => {
            render_list(
                &pool, &staff, &session, None, None, form.label, errors, None,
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
        )
        .await;
    };
    match tables_admin::rename_table(&pool, id, &form, staff.id, Some(expected)).await {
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
            Redirect::to("/admin/tables").into_response()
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
) -> Response {
    match tables_admin::regenerate_token(&pool, id, staff.id).await {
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
            super::set_flash_table_url(&session, order_url).await;
            Redirect::to("/admin/tables").into_response()
        }
        Err(AppError::NotFound) => super::not_found(),
        Err(e) => super::server_error("token regeneration failed", &e),
    }
}

/// Activates or deactivates one table.
pub async fn set_active(
    State(pool): State<PgPool>,
    CurrentStaff(staff): CurrentStaff,
    Path(id): Path<i64>,
    Form(form): Form<ActiveForm>,
) -> Response {
    match table_repository::find_table(&pool, id).await {
        Ok(Some(_)) => {}
        Ok(None) => return super::not_found(),
        Err(e) => return super::server_error("table activation load failed", &e),
    }
    let active = form.active == "true";
    if let Err(e) = table_repository::set_table_active(&pool, id, active, staff.id).await {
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
    Redirect::to("/admin/tables").into_response()
}
