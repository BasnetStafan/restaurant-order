//! Staff category screens: list, create and edit.
//!
//! Edits complete on the record's own page (the back-office
//! rule): a save redirects back to the same edit page with a
//! saved notice, and a validation failure re-renders it with
//! the typed input kept and each error under its field.

use axum::Form;
use axum::extract::{Path, Query, State};
use axum::response::{IntoResponse, Redirect, Response};
use serde::Deserialize;
use sqlx::PgPool;
use tower_sessions::Session;

use crate::controllers::render;
use crate::error::AppError;
use crate::models::staff::StaffIdentity;
use crate::repositories::menu_repository;
use crate::services::catalog_admin::{self, CategoryForm};
use crate::services::form_ticket_service;
use crate::session::CurrentStaff;
use crate::validation::FieldError;
use crate::views::staff::categories::{CategoryEditTemplate, CategoryListTemplate, CategoryRow};
use crate::views::staff::jst_text;

/// Query of the edit page: the saved flag after a PRG save.
#[derive(Deserialize)]
pub struct SavedQuery {
    /// Present as "?saved=1" after a successful save.
    pub saved: Option<String>,
    /// Present as "?stale=1" after a refused stale save
    /// (the form-ticket guard): the page explains.
    pub stale: Option<String>,
}

/// The form-ticket scope for one category's edit form
/// (docs/LOCKING_INVENTORY.md).
fn category_scope(id: i64) -> String {
    format!("category:{id}")
}

/// The stale-save refusal: back to the edit page, which
/// reloads the current values under a fresh ticket.
fn stale_redirect(id: i64) -> Response {
    Redirect::to(&format!("/admin/categories/{id}/edit?stale=1")).into_response()
}

/// Builds the edit form view from explicit values.
#[allow(clippy::too_many_arguments)]
fn form_template(
    staff: &StaffIdentity,
    heading: &str,
    action: String,
    saved: bool,
    name: String,
    name_en: String,
    display_order: String,
    is_active: bool,
    errors: Vec<FieldError>,
    form_ticket: String,
    stale_message: Option<String>,
) -> CategoryEditTemplate {
    CategoryEditTemplate {
        asset_version: crate::asset_fingerprint().to_string(),
        staff_name: staff.display_name.clone(),
        can_counter_entry: staff.has_permission(crate::models::staff::PERMISSION_ORDER_UPDATE),
        can_settings: staff.has_permission(crate::models::staff::PERMISSION_SETTINGS),
        nav: "categories",
        heading: heading.to_string(),
        action,
        saved,
        name,
        name_en,
        display_order,
        is_active,
        errors,
        form_ticket,
        stale_message,
    }
}

/// The category list.
pub async fn list(State(pool): State<PgPool>, CurrentStaff(staff): CurrentStaff) -> Response {
    let categories = match menu_repository::list_categories(&pool).await {
        Ok(categories) => categories,
        Err(e) => return super::server_error("category list load failed", &e),
    };
    let rows = categories
        .into_iter()
        .map(|category| CategoryRow {
            id: category.id,
            name: category.name,
            name_en: category.name_en.unwrap_or_else(|| "-".to_string()),
            display_order: category.display_order,
            status_label: if category.is_active {
                "Active"
            } else {
                "Inactive"
            }
            .to_string(),
            state_class: if category.is_active {
                "status-public"
            } else {
                "status-archived"
            },
            updated_text: jst_text(category.updated_at),
        })
        .collect();
    render(CategoryListTemplate {
        asset_version: crate::asset_fingerprint().to_string(),
        can_counter_entry: staff.has_permission(crate::models::staff::PERMISSION_ORDER_UPDATE),
        can_settings: staff.has_permission(crate::models::staff::PERMISSION_SETTINGS),
        staff_name: staff.display_name,
        nav: "categories",
        rows,
    })
}

/// The blank create form. New categories start active.
pub async fn new_page(CurrentStaff(staff): CurrentStaff) -> Response {
    render(form_template(
        &staff,
        "New Category",
        "/admin/categories".to_string(),
        false,
        String::new(),
        String::new(),
        "0".to_string(),
        true,
        Vec::new(),
        String::new(),
        None,
    ))
}

/// Creates one category, then lands on its edit page.
pub async fn create(
    State(pool): State<PgPool>,
    CurrentStaff(staff): CurrentStaff,
    Form(form): Form<CategoryForm>,
) -> Response {
    match catalog_admin::create_category(&pool, &form, staff.id).await {
        Ok(id) => {
            super::audit(
                &pool,
                Some(staff.id),
                "menu_category.create",
                Some("menu_category"),
                Some(id),
                Some(form.name.trim()),
            )
            .await;
            Redirect::to(&format!("/admin/categories/{id}/edit?saved=1")).into_response()
        }
        Err(AppError::Validation(errors)) => render(form_template(
            &staff,
            "New Category",
            "/admin/categories".to_string(),
            false,
            form.name,
            form.name_en,
            form.display_order,
            form.is_active.is_some(),
            errors,
            String::new(),
            None,
        )),
        Err(e) => super::server_error("category create failed", &e),
    }
}

/// The edit form for one category.
pub async fn edit_page(
    State(pool): State<PgPool>,
    CurrentStaff(staff): CurrentStaff,
    session: Session,
    Path(id): Path<i64>,
    Query(query): Query<SavedQuery>,
) -> Response {
    let category = match menu_repository::find_category(&pool, id).await {
        Ok(Some(category)) => category,
        Ok(None) => return super::not_found(),
        Err(e) => return super::server_error("category load failed", &e),
    };
    let form_ticket = form_ticket_service::issue(
        &session,
        &category_scope(id),
        category.updated_at.timestamp_micros(),
    )
    .await;
    let stale_message = query
        .stale
        .is_some()
        .then(|| crate::messages::STALE_FORM_MESSAGE.to_string());
    render(form_template(
        &staff,
        "Edit Category",
        format!("/admin/categories/{id}"),
        query.saved.is_some(),
        category.name,
        category.name_en.unwrap_or_default(),
        category.display_order.to_string(),
        category.is_active,
        Vec::new(),
        form_ticket,
        stale_message,
    ))
}

/// Saves one category, back to its own edit page.
pub async fn update(
    State(pool): State<PgPool>,
    CurrentStaff(staff): CurrentStaff,
    session: Session,
    Path(id): Path<i64>,
    Form(form): Form<CategoryForm>,
) -> Response {
    // Spend the form ticket first
    // (docs/LOCKING_INVENTORY.md).
    let Some(expected) =
        form_ticket_service::consume(&session, &category_scope(id), &form.form_ticket).await
    else {
        return stale_redirect(id);
    };
    match catalog_admin::update_category(&pool, id, &form, staff.id, Some(expected)).await {
        Ok(()) => {
            super::audit(
                &pool,
                Some(staff.id),
                "menu_category.update",
                Some("menu_category"),
                Some(id),
                Some(form.name.trim()),
            )
            .await;
            Redirect::to(&format!("/admin/categories/{id}/edit?saved=1")).into_response()
        }
        Err(AppError::Validation(errors)) => {
            // Fresh ticket from the record's current
            // stamp for the re-rendered form.
            let form_ticket = match menu_repository::find_category(&pool, id).await {
                Ok(Some(category)) => {
                    form_ticket_service::issue(
                        &session,
                        &category_scope(id),
                        category.updated_at.timestamp_micros(),
                    )
                    .await
                }
                _ => String::new(),
            };
            render(form_template(
                &staff,
                "Edit Category",
                format!("/admin/categories/{id}"),
                false,
                form.name,
                form.name_en,
                form.display_order,
                form.is_active.is_some(),
                errors,
                form_ticket,
                None,
            ))
        }
        Err(AppError::Conflict(_)) => stale_redirect(id),
        Err(AppError::NotFound) => super::not_found(),
        Err(e) => super::server_error("category update failed", &e),
    }
}
