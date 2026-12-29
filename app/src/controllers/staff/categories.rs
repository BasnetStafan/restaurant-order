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
use crate::models::menu::MenuCategory;
use crate::models::staff::StaffIdentity;
use crate::repositories::menu_repository;
use crate::services::catalog_admin::{
    self, CategoryForm, CategorySheetRefusal, CategorySheetRow, CategorySheetSave,
};
use crate::services::form_ticket_service;
use crate::session::CurrentStaff;
use crate::validation::FieldError;
use crate::views::staff::categories::{
    CategoryBulkRow, CategoryEditTemplate, CategoryListTemplate, palette,
};
use std::collections::HashMap;

use crate::views::staff::items::SelectOption;
use crate::views::staff::{WindowData, WindowFormView};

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

/// Parent select options (W5): top-level categories
/// only, the category being edited excluded, `current`
/// marked.
fn parent_options(
    categories: &[MenuCategory],
    self_id: Option<i64>,
    current: Option<i64>,
) -> Vec<SelectOption> {
    categories
        .iter()
        .filter(|category| category.parent_id.is_none() && Some(category.id) != self_id)
        .map(|category| SelectOption {
            value: category.id.to_string(),
            label: category.name.clone(),
            selected: current == Some(category.id),
        })
        .collect()
}

/// The submitted parent value, for the error re-render.
fn submitted_parent(form: &CategoryForm) -> Option<i64> {
    form.parent_id.trim().parse::<i64>().ok()
}

/// Window form values from a rejected submission.
fn window_data_from_form(form: &CategoryForm) -> WindowData {
    WindowData {
        from: form.available_from.clone(),
        to: form.available_to.clone(),
        start: form.available_start_time.clone(),
        end: form.available_end_time.clone(),
        weekdays: [
            form.avail_wd_0.is_some(),
            form.avail_wd_1.is_some(),
            form.avail_wd_2.is_some(),
            form.avail_wd_3.is_some(),
            form.avail_wd_4.is_some(),
            form.avail_wd_5.is_some(),
            form.avail_wd_6.is_some(),
        ],
    }
}

/// Loads the branch's categories for the parent picker;
/// on failure the picker is simply empty (the save still
/// validates the submitted parent server-side).
async fn load_categories(pool: &PgPool, branch_id: i64) -> Vec<MenuCategory> {
    menu_repository::list_categories(pool, branch_id)
        .await
        .unwrap_or_default()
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
    short_name: String,
    code: String,
    color_index: String,
    display_order: String,
    is_active: bool,
    errors: Vec<FieldError>,
    form_ticket: String,
    stale_message: Option<String>,
    branch_id: i64,
    branches: Vec<crate::models::branch::BranchOption>,
    parent_options: Vec<SelectOption>,
    has_children: bool,
    window_data: WindowData,
    text: crate::staff_text::StaffText,
) -> CategoryEditTemplate {
    let window = WindowFormView::new(&window_data, &text);
    CategoryEditTemplate {
        asset_version: crate::asset_fingerprint().to_string(),
        text,
        staff_name: staff.display_name.clone(),
        can_counter_entry: staff.has_permission(crate::models::staff::PERMISSION_ORDER_UPDATE),
        can_settings: staff.has_permission(crate::models::staff::PERMISSION_SETTINGS),
        nav_access: crate::views::staff::NavAccess::from_identity(staff),
        nav: "categories",
        branch_id,
        branches,
        heading: heading.to_string(),
        action,
        saved,
        name,
        name_en,
        short_name,
        code,
        color_index,
        palette: palette(),
        display_order,
        is_active,
        errors,
        form_ticket,
        stale_message,
        parent_options,
        has_children,
        window,
    }
}

/// The category list.
/// The surface's gate (W2): these screens require the
/// menu management permission, read fresh from the account row
/// on every request — no grant: no page, no save. The
/// account screens' pattern (RP-02).
async fn gate(pool: &PgPool, staff_id: i64) -> Option<Response> {
    match crate::services::staff_auth::has_permission(
        pool,
        staff_id,
        crate::models::staff::PERMISSION_MENU,
    )
    .await
    {
        Ok(true) => None,
        Ok(false) => Some(super::forbidden(
            crate::staff_text::current().msg_menu_management_is_not_permitted,
            &crate::staff_text::current().no_permission(crate::models::staff::PERMISSION_MENU),
        )),
        Err(e) => Some(super::server_error("permission check failed", &e)),
    }
}

pub async fn list(
    State(pool): State<PgPool>,
    session: Session,
    CurrentStaff(staff): CurrentStaff,
    Query(query): Query<SavedQuery>,
) -> Response {
    if let Some(response) = gate(&pool, staff.id).await {
        return response;
    }
    render_bulk(&pool, &session, &staff, query.saved.is_some(), None).await
}

/// Renders the registration screen (reskin build): the
/// branch's categories in hierarchy sequence, each as an
/// editable row of the one-save form. After a refused save
/// the rows the person changed show what they typed, with the
/// reason on each row that stopped it; rows they left alone
/// show the current record.
#[allow(clippy::result_large_err)]
async fn build_bulk(
    pool: &PgPool,
    session: &Session,
    staff: &StaffIdentity,
    saved: bool,
    refused: Option<&RefusedSheet>,
) -> Result<CategoryListTemplate, Response> {
    let (branch_id, branches) = crate::session::branch_context(pool, session, staff).await;
    let categories = match menu_repository::list_categories(pool, branch_id).await {
        Ok(categories) => categories,
        Err(e) => return Err(super::server_error("category list load failed", &e)),
    };
    // Hierarchy order (W5): each subcategory directly
    // under its parent, whatever the display orders say.
    let mut sequenced: Vec<MenuCategory> = Vec::new();
    for parent in categories.iter().filter(|c| c.parent_id.is_none()) {
        sequenced.push(parent.clone());
        for child in categories.iter().filter(|c| c.parent_id == Some(parent.id)) {
            sequenced.push(child.clone());
        }
    }
    for orphan in categories
        .iter()
        .filter(|c| c.parent_id.is_some() && !categories.iter().any(|p| Some(p.id) == c.parent_id))
    {
        sequenced.push(orphan.clone());
    }
    let mut rows: Vec<CategoryBulkRow> = sequenced
        .iter()
        .enumerate()
        .map(|(index, category)| {
            let stored = CategorySheetRow::stored(category);
            let typed = refused.and_then(|sheet| sheet.typed(category.id));
            let (shown, error) = match typed {
                Some((posted, row)) if !category.is_system => {
                    let mut row = row.clone();
                    // A row somebody else changed is now shown
                    // against their version: the next save is a
                    // decision to replace it.
                    if refused.is_some_and(|sheet| sheet.refusal.stale.contains(&posted)) {
                        row.was = stored.was;
                    }
                    (row, refused.and_then(|sheet| sheet.error(posted)))
                }
                Some((posted, _)) => (stored, refused.and_then(|sheet| sheet.error(posted))),
                None => (stored, None),
            };
            CategoryBulkRow {
                index,
                id: category.id,
                name: shown.name,
                name_en: shown.name_en,
                short_name: shown.short_name,
                code: shown.code,
                color_value: shown.color,
                effective_color: category.effective_color(index),
                display_order: shown.order,
                is_active: shown.active,
                was: shown.was,
                delete_marked: shown.delete,
                error,
                depth: usize::from(category.parent_id.is_some()),
                scheduled: !category.window().is_unrestricted(),
                is_system: category.is_system,
            }
        })
        .collect();
    // Added rows, and rows whose category was deleted meanwhile:
    // the typed text stays, and the next save creates them.
    for (posted, row) in refused
        .map(|sheet| sheet.rows.as_slice())
        .unwrap_or(&[])
        .iter()
        .enumerate()
    {
        if row
            .id
            .is_some_and(|id| categories.iter().any(|c| c.id == id))
            || !row.touched()
            || row.delete
        {
            continue;
        }
        rows.push(CategoryBulkRow {
            index: rows.len(),
            id: 0,
            name: row.name.clone(),
            name_en: row.name_en.clone(),
            short_name: row.short_name.clone(),
            code: row.code.clone(),
            color_value: row.color.clone(),
            effective_color: rows.len() % palette().len(),
            display_order: row.order.clone(),
            is_active: row.active,
            was: String::new(),
            delete_marked: false,
            error: refused.and_then(|sheet| sheet.error(posted)),
            depth: 0,
            scheduled: false,
            is_system: false,
        });
    }
    Ok(CategoryListTemplate {
        asset_version: crate::asset_fingerprint().to_string(),
        text: crate::session::staff_text(session).await,
        can_counter_entry: staff.has_permission(crate::models::staff::PERMISSION_ORDER_UPDATE),
        can_settings: staff.has_permission(crate::models::staff::PERMISSION_SETTINGS),
        nav_access: crate::views::staff::NavAccess::from_identity(staff),
        staff_name: staff.display_name.clone(),
        nav: "categories",
        branch_id,
        branches,
        rows,
        palette: palette(),
        saved,
        refused: refused.is_some(),
    })
}

/// A sheet save that was refused: the posted rows and why.
struct RefusedSheet {
    /// The rows exactly as posted.
    rows: Vec<CategorySheetRow>,
    /// The failing rows.
    refusal: CategorySheetRefusal,
}

impl RefusedSheet {
    /// The posted row of one category, when the person changed
    /// it or it stopped the save, with its posted index.
    fn typed(&self, id: i64) -> Option<(usize, &CategorySheetRow)> {
        self.rows
            .iter()
            .enumerate()
            .find(|(i, row)| row.id == Some(id) && (row.touched() || self.error(*i).is_some()))
    }

    /// The message of one posted row, when it has one.
    fn error(&self, posted: usize) -> Option<String> {
        self.refusal
            .errors
            .iter()
            .find(|(i, _)| *i == posted)
            .map(|(_, message)| message.clone())
    }
}

/// Renders the registration screen.
async fn render_bulk(
    pool: &PgPool,
    session: &Session,
    staff: &StaffIdentity,
    saved: bool,
    refused: Option<&RefusedSheet>,
) -> Response {
    match build_bulk(pool, session, staff, saved, refused).await {
        Ok(template) => render(template),
        Err(response) => response,
    }
}

/// The HX answer for the bulk save: the rebuilt sheet
/// region.
async fn bulk_answer(
    pool: &PgPool,
    session: &Session,
    staff: &StaffIdentity,
    saved: bool,
    refused: Option<&RefusedSheet>,
) -> Response {
    match build_bulk(pool, session, staff, saved, refused).await {
        Ok(template) => super::fragment_response(super::fragment(
            crate::views::staff::categories::CategoryBulkTemplate::from_page(&template),
        )),
        Err(response) => super::hx_full_redirect(response),
    }
}

/// The HX answer for the single-category edit save:
/// the rebuilt form region, plus an optional
/// out-of-band flash.
fn category_form_answer(template: &CategoryEditTemplate, flash: Option<String>) -> Response {
    let mut html =
        super::fragment(crate::views::staff::categories::CategoryFormTemplate::from_edit(template));
    if let Some(message) = flash {
        html.push_str(&super::oob_flash(&message, false));
    }
    super::fragment_response(html)
}

/// Rebuilds the category edit form from the stored
/// record (the edit page's build, shared with the HX
/// answer).
#[allow(clippy::result_large_err)]
async fn build_category_edit(
    pool: &PgPool,
    staff: &StaffIdentity,
    session: &Session,
    id: i64,
    saved: bool,
    stale_message: Option<String>,
) -> Result<CategoryEditTemplate, Response> {
    let (branch_id, branches) = crate::session::branch_context(pool, session, staff).await;
    let category = match menu_repository::find_category(pool, id).await {
        Ok(Some(category)) if category.branch_id == branch_id => category,
        Ok(_) => return Err(super::not_found()),
        Err(e) => return Err(super::server_error("category load failed", &e)),
    };
    let form_ticket = form_ticket_service::issue(
        session,
        &category_scope(id),
        category.updated_at.timestamp_micros(),
    )
    .await;
    let categories = load_categories(pool, branch_id).await;
    let parent_id = category.parent_id;
    let window_data = WindowData::from_window(&category.window());
    Ok(form_template(
        staff,
        crate::staff_text::current().msg_edit_category,
        format!("/admin/categories/{id}"),
        saved,
        category.name.clone(),
        category.name_en.clone().unwrap_or_default(),
        category.short_name.clone().unwrap_or_default(),
        category.code.clone().unwrap_or_default(),
        category
            .color_index
            .map(|index| index.to_string())
            .unwrap_or_default(),
        category.display_order.to_string(),
        category.is_active,
        Vec::new(),
        form_ticket,
        stale_message,
        branch_id,
        branches,
        parent_options(&categories, Some(id), parent_id),
        menu_repository::has_children(pool, id)
            .await
            .unwrap_or(false),
        window_data,
        crate::session::staff_text(session).await,
    ))
}

/// The one-save POST of the registration screen (reskin
/// build): the service validates every row before any
/// write; a refusal re-renders the screen with what was typed
/// and the reason on each failing row (nothing was saved).
pub async fn bulk_save(
    State(pool): State<PgPool>,
    session: Session,
    CurrentStaff(staff): CurrentStaff,
    headers: axum::http::HeaderMap,
    Form(form): Form<HashMap<String, String>>,
) -> Response {
    let hx = super::is_hx(&headers);
    if let Some(response) = gate(&pool, staff.id).await {
        return response;
    }
    let (branch_id, _branches) = crate::session::branch_context(&pool, &session, &staff).await;
    let rows = catalog_admin::category_sheet_rows(&form);
    match catalog_admin::save_categories_bulk(&pool, branch_id, &rows, staff.id).await {
        Ok(CategorySheetSave::Saved(outcome)) => {
            for (id, name) in &outcome.created {
                super::audit(
                    &pool,
                    Some(staff.id),
                    "menu_category.create",
                    Some("menu_category"),
                    Some(*id),
                    Some(name),
                )
                .await;
            }
            for (id, name) in &outcome.updated {
                super::audit(
                    &pool,
                    Some(staff.id),
                    "menu_category.update",
                    Some("menu_category"),
                    Some(*id),
                    Some(name),
                )
                .await;
            }
            for (id, name) in &outcome.deleted {
                super::audit(
                    &pool,
                    Some(staff.id),
                    "menu_category.delete",
                    Some("menu_category"),
                    Some(*id),
                    Some(name),
                )
                .await;
            }
            if hx {
                return bulk_answer(&pool, &session, &staff, true, None).await;
            }
            Redirect::to("/admin/categories?saved=1").into_response()
        }
        Ok(CategorySheetSave::Refused(refusal)) => {
            let sheet = RefusedSheet { rows, refusal };
            if hx {
                bulk_answer(&pool, &session, &staff, false, Some(&sheet)).await
            } else {
                render_bulk(&pool, &session, &staff, false, Some(&sheet)).await
            }
        }
        Err(e) => super::server_error("category bulk save failed", &e),
    }
}

/// The blank create form. New categories start active.
pub async fn new_page(
    State(pool): State<PgPool>,
    session: Session,
    CurrentStaff(staff): CurrentStaff,
) -> Response {
    if let Some(response) = gate(&pool, staff.id).await {
        return response;
    }
    let (branch_id, branches) = crate::session::branch_context(&pool, &session, &staff).await;
    let categories = load_categories(&pool, branch_id).await;
    render(form_template(
        &staff,
        crate::staff_text::current().msg_new_category,
        "/admin/categories".to_string(),
        false,
        String::new(),
        String::new(),
        String::new(),
        String::new(),
        String::new(),
        "0".to_string(),
        true,
        Vec::new(),
        String::new(),
        None,
        branch_id,
        branches,
        parent_options(&categories, None, None),
        false,
        WindowData::default(),
        crate::session::staff_text(&session).await,
    ))
}

/// Creates one category, then lands on its edit page.
pub async fn create(
    State(pool): State<PgPool>,
    session: Session,
    CurrentStaff(staff): CurrentStaff,
    Form(form): Form<CategoryForm>,
) -> Response {
    if let Some(response) = gate(&pool, staff.id).await {
        return response;
    }
    let (branch_id, branches) = crate::session::branch_context(&pool, &session, &staff).await;
    match catalog_admin::create_category(&pool, branch_id, &form, staff.id).await {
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
        Err(AppError::Validation(errors)) => {
            let categories = load_categories(&pool, branch_id).await;
            render(form_template(
                &staff,
                crate::staff_text::current().msg_new_category,
                "/admin/categories".to_string(),
                false,
                form.name.clone(),
                form.name_en.clone(),
                form.short_name.clone(),
                form.code.clone(),
                form.color_index.clone(),
                form.display_order.clone(),
                form.is_active.is_some(),
                errors,
                String::new(),
                None,
                branch_id,
                branches,
                parent_options(&categories, None, submitted_parent(&form)),
                false,
                window_data_from_form(&form),
                crate::session::staff_text(&session).await,
            ))
        }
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
    if let Some(response) = gate(&pool, staff.id).await {
        return response;
    }
    let (branch_id, branches) = crate::session::branch_context(&pool, &session, &staff).await;
    let category = match menu_repository::find_category(&pool, id).await {
        // A category of another branch reads as absent
        // (W1).
        Ok(Some(category)) if category.branch_id == branch_id => category,
        Ok(_) => return super::not_found(),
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
        .then(|| crate::staff_text::current().stale_form.to_string());
    let categories = load_categories(&pool, branch_id).await;
    let parent_id = category.parent_id;
    let window_data = WindowData::from_window(&category.window());
    render(form_template(
        &staff,
        crate::staff_text::current().msg_edit_category,
        format!("/admin/categories/{id}"),
        query.saved.is_some(),
        category.name.clone(),
        category.name_en.clone().unwrap_or_default(),
        category.short_name.clone().unwrap_or_default(),
        category.code.clone().unwrap_or_default(),
        category
            .color_index
            .map(|index| index.to_string())
            .unwrap_or_default(),
        category.display_order.to_string(),
        category.is_active,
        Vec::new(),
        form_ticket,
        stale_message,
        branch_id,
        branches,
        parent_options(&categories, Some(id), parent_id),
        menu_repository::has_children(&pool, id)
            .await
            .unwrap_or(false),
        window_data,
        crate::session::staff_text(&session).await,
    ))
}

/// Saves one category, back to its own edit page.
pub async fn update(
    State(pool): State<PgPool>,
    CurrentStaff(staff): CurrentStaff,
    session: Session,
    headers: axum::http::HeaderMap,
    Path(id): Path<i64>,
    Form(form): Form<CategoryForm>,
) -> Response {
    let hx = super::is_hx(&headers);
    if let Some(response) = gate(&pool, staff.id).await {
        return response;
    }
    // Spend the form ticket first
    // (docs/LOCKING_INVENTORY.md).
    let expected =
        form_ticket_service::consume(&session, &category_scope(id), &form.form_ticket).await;
    let (branch_id, branches) = crate::session::branch_context(&pool, &session, &staff).await;
    let saved = match expected {
        Some(expected) => {
            catalog_admin::update_category(&pool, branch_id, id, &form, staff.id, Some(expected))
                .await
        }
        // A form without a valid ticket was not rendered from
        // the current record: refused as stale.
        None => Err(form_ticket_service::stale_conflict()),
    };
    match saved {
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
            if hx {
                return match build_category_edit(&pool, &staff, &session, id, false, None).await {
                    Ok(template) => category_form_answer(
                        &template,
                        Some(
                            crate::session::staff_text(&session)
                                .await
                                .cat_saved
                                .to_string(),
                        ),
                    ),
                    Err(response) => super::hx_full_redirect(response),
                };
            }
            Redirect::to(&format!("/admin/categories/{id}/edit?saved=1")).into_response()
        }
        Err(AppError::NotFound) => super::not_found(),
        Err(error) => {
            // A refusal keeps everything typed: field errors,
            // or the explanation that the record moved.
            let (errors, stale_message) = match form_ticket_service::refused_form(error) {
                Ok(refused) => refused,
                Err(e) => return super::server_error("category update failed", &e),
            };
            let form_ticket =
                match menu_repository::find_category_in_branch(&pool, branch_id, id).await {
                    Ok(Some(category)) => {
                        form_ticket_service::issue(
                            &session,
                            &category_scope(id),
                            form_ticket_service::redraw_stamp(
                                expected,
                                stale_message.is_some(),
                                category.updated_at,
                            ),
                        )
                        .await
                    }
                    Ok(None) => return super::not_found(),
                    Err(e) => return super::server_error("category load failed", &e),
                };
            let categories = load_categories(&pool, branch_id).await;
            let template = form_template(
                &staff,
                crate::staff_text::current().msg_edit_category,
                format!("/admin/categories/{id}"),
                false,
                form.name.clone(),
                form.name_en.clone(),
                form.short_name.clone(),
                form.code.clone(),
                form.color_index.clone(),
                form.display_order.clone(),
                form.is_active.is_some(),
                errors,
                form_ticket,
                stale_message,
                branch_id,
                branches,
                parent_options(&categories, Some(id), submitted_parent(&form)),
                menu_repository::has_children(&pool, id)
                    .await
                    .unwrap_or(false),
                window_data_from_form(&form),
                crate::session::staff_text(&session).await,
            );
            if hx {
                category_form_answer(&template, None)
            } else {
                render(template)
            }
        }
    }
}
