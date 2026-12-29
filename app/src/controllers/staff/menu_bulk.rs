//! Staff bulk menu operations and CSV transfer (W5,
//! workbook section 4): preview-first bulk activate /
//! deactivate / price adjustment, CSV export of the menu,
//! and the upload → validate → preview → apply import.
//! Every screen and action sits behind the menu
//! permission, is scoped to the working branch, and
//! writes an audit row when it changes data.

use axum::Form;
use axum::extract::{Multipart, Path, Query, State};
use axum::http::header;
use axum::response::{IntoResponse, Redirect, Response};
use serde::Deserialize;
use sqlx::PgPool;
use tower_sessions::Session;

use crate::controllers::render;
use crate::error::AppError;
use crate::models::staff::StaffIdentity;
use crate::pricing::display_price;
use crate::repositories::{menu_import_repository, menu_repository};
use crate::services::menu_bulk::{self, BulkForm, BulkPlan, ImportReport};
use crate::session::CurrentStaff;
use crate::validation::FieldError;
use crate::views::staff::items::SelectOption;
use crate::views::staff::menu_bulk::{
    BulkPreviewView, BulkTemplate, ImportPreviewTemplate, ImportTemplate, PriceChangeView,
};

/// The surface's gate (W2): the menu management
/// permission, read fresh on every request.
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

/// Query of the bulk page after an apply redirect.
#[derive(Deserialize)]
pub struct DoneQuery {
    /// Rows changed by the apply, as "?done=N".
    #[serde(default, deserialize_with = "super::empty_as_none_i64")]
    pub done: Option<i64>,
}

/// Scope options for the bulk form: the whole-menu blank
/// plus every category (subcategories read "Parent ›
/// Child", the items list's convention).
async fn scope_options(
    pool: &PgPool,
    branch_id: i64,
    current: &str,
    whole_label: &str,
) -> Vec<SelectOption> {
    let categories = menu_repository::list_categories(pool, branch_id)
        .await
        .unwrap_or_default();
    let by_id: std::collections::HashMap<i64, &crate::models::menu::MenuCategory> =
        categories.iter().map(|c| (c.id, c)).collect();
    let mut options = vec![SelectOption {
        value: String::new(),
        label: whole_label.to_string(),
        selected: current.is_empty(),
    }];
    options.extend(categories.iter().map(|category| SelectOption {
        value: category.id.to_string(),
        label: match category.parent_id.and_then(|pid| by_id.get(&pid)) {
            Some(parent) => format!("{} \u{203a} {}", parent.name, category.name),
            None => category.name.clone(),
        },
        selected: category.id.to_string() == current,
    }));
    options
}

/// Builds the bulk page (form + optional preview).
#[allow(clippy::too_many_arguments)]
#[allow(clippy::result_large_err)]
async fn build_bulk(
    pool: &PgPool,
    session: &Session,
    staff: &StaffIdentity,
    form: &BulkForm,
    errors: Vec<FieldError>,
    message: Option<String>,
    preview: Option<BulkPreviewView>,
) -> Result<BulkTemplate, Response> {
    let (branch_id, branches) = crate::session::branch_context(pool, session, staff).await;
    let text = crate::session::staff_text(session).await;
    Ok(BulkTemplate {
        asset_version: crate::asset_fingerprint().to_string(),
        scope_options: scope_options(pool, branch_id, &form.scope, text.menu_bulk_whole_branch)
            .await,
        text,
        staff_name: staff.display_name.clone(),
        can_counter_entry: staff.has_permission(crate::models::staff::PERMISSION_ORDER_UPDATE),
        can_settings: staff.has_permission(crate::models::staff::PERMISSION_SETTINGS),
        nav_access: crate::views::staff::NavAccess::from_identity(staff),
        nav: "items",
        branch_id,
        branches,
        scope_value: form.scope.clone(),
        op_value: if form.op.is_empty() {
            "activate".to_string()
        } else {
            form.op.clone()
        },
        mode_value: if form.mode.is_empty() {
            "fixed".to_string()
        } else {
            form.mode.clone()
        },
        amount_value: form.amount.clone(),
        errors,
        message,
        preview,
    })
}

/// Renders the bulk page.
#[allow(clippy::too_many_arguments)]
async fn render_bulk(
    pool: &PgPool,
    session: &Session,
    staff: &StaffIdentity,
    form: &BulkForm,
    errors: Vec<FieldError>,
    message: Option<String>,
    preview: Option<BulkPreviewView>,
) -> Response {
    match build_bulk(pool, session, staff, form, errors, message, preview).await {
        Ok(template) => render(template),
        Err(response) => response,
    }
}

/// The HX answer for the bulk posts: the rebuilt
/// workspace region.
#[allow(clippy::too_many_arguments)]
async fn bulk_answer(
    pool: &PgPool,
    session: &Session,
    staff: &StaffIdentity,
    form: &BulkForm,
    errors: Vec<FieldError>,
    message: Option<String>,
    preview: Option<BulkPreviewView>,
) -> Response {
    match build_bulk(pool, session, staff, form, errors, message, preview).await {
        Ok(template) => super::fragment_response(super::fragment(
            crate::views::staff::menu_bulk::BulkWorkspaceTemplate::from_page(&template),
        )),
        Err(response) => super::hx_full_redirect(response),
    }
}

/// The blank bulk form, for handlers that render without a
/// submission.
fn blank_form() -> BulkForm {
    BulkForm {
        scope: String::new(),
        op: String::new(),
        mode: String::new(),
        amount: String::new(),
        confirm: String::new(),
        seen: String::new(),
    }
}

/// GET /admin/items/bulk — the bulk operations page.
pub async fn bulk_page(
    State(pool): State<PgPool>,
    session: Session,
    CurrentStaff(staff): CurrentStaff,
    Query(query): Query<DoneQuery>,
) -> Response {
    if let Some(response) = gate(&pool, staff.id).await {
        return response;
    }
    let message = query.done.map(|done| {
        crate::staff_text::current().fill1(
            crate::staff_text::current().msg_applied_item_s_changed,
            done,
        )
    });
    render_bulk(
        &pool,
        &session,
        &staff,
        &blank_form(),
        Vec::new(),
        message,
        None,
    )
    .await
}

/// Builds the preview block from a validated plan.
fn preview_view(form: &BulkForm, plan: &BulkPlan) -> BulkPreviewView {
    let summary = match plan.op.as_str() {
        "activate" => crate::staff_text::current().msg_activate_items.to_string(),
        "deactivate" => crate::staff_text::current()
            .msg_deactivate_items
            .to_string(),
        _ => match plan.mode.as_str() {
            "percent" => crate::staff_text::current().fill1(
                crate::staff_text::current().msg_adjust_prices_by,
                plan.amount,
            ),
            _ => crate::staff_text::current().fill1(
                crate::staff_text::current().msg_adjust_prices_by_yen,
                display_price(plan.amount),
            ),
        },
    };
    let new_prices: std::collections::HashMap<i64, i64> = plan.updates.iter().copied().collect();
    let (lowest_price, highest_price) = if plan.op == "price" && !plan.items.is_empty() {
        let resulting: Vec<i64> = plan
            .items
            .iter()
            .map(|(id, _name, price)| *new_prices.get(id).unwrap_or(price))
            .collect();
        (
            display_price(*resulting.iter().min().unwrap_or(&0)),
            display_price(*resulting.iter().max().unwrap_or(&0)),
        )
    } else {
        (String::new(), String::new())
    };
    BulkPreviewView {
        scope: form.scope.clone(),
        op: form.op.clone(),
        mode: form.mode.clone(),
        amount: form.amount.clone(),
        seen: if plan.op == "price" {
            menu_bulk::seen_prices(
                plan.items
                    .iter()
                    .map(|(id, _, price)| (*id, *price))
                    .collect(),
            )
        } else {
            String::new()
        },
        moved: false,
        summary,
        count: plan.items.len(),
        names: plan
            .items
            .iter()
            .take(10)
            .map(|(_, name, _)| name.clone())
            .collect(),
        price_changes: plan
            .items
            .iter()
            .filter_map(|(id, name, price)| {
                new_prices.get(id).map(|new_price| PriceChangeView {
                    name: name.clone(),
                    old_price: display_price(*price),
                    new_price: display_price(*new_price),
                })
            })
            .take(10)
            .collect(),
        negative_count: plan.negative_count,
        lowest_price,
        highest_price,
        can_apply: plan.negative_count == 0,
    }
}

/// POST /admin/items/bulk/preview — validate + preview.
pub async fn bulk_preview(
    State(pool): State<PgPool>,
    session: Session,
    CurrentStaff(staff): CurrentStaff,
    headers: axum::http::HeaderMap,
    Form(form): Form<BulkForm>,
) -> Response {
    let hx = super::is_hx(&headers);
    if let Some(response) = gate(&pool, staff.id).await {
        return response;
    }
    let (branch_id, _branches) = crate::session::branch_context(&pool, &session, &staff).await;
    match menu_bulk::plan_bulk(&pool, branch_id, &form).await {
        Ok(plan) => {
            let preview = preview_view(&form, &plan);
            if hx {
                bulk_answer(
                    &pool,
                    &session,
                    &staff,
                    &form,
                    Vec::new(),
                    None,
                    Some(preview),
                )
                .await
            } else {
                render_bulk(
                    &pool,
                    &session,
                    &staff,
                    &form,
                    Vec::new(),
                    None,
                    Some(preview),
                )
                .await
            }
        }
        Err(AppError::Validation(errors)) => {
            if hx {
                bulk_answer(&pool, &session, &staff, &form, errors, None, None).await
            } else {
                render_bulk(&pool, &session, &staff, &form, errors, None, None).await
            }
        }
        Err(e) => super::server_error("bulk plan failed", &e),
    }
}

/// POST /admin/items/bulk/apply — re-plan and apply in
/// one transaction, with one audit row.
pub async fn bulk_apply(
    State(pool): State<PgPool>,
    session: Session,
    CurrentStaff(staff): CurrentStaff,
    headers: axum::http::HeaderMap,
    Form(form): Form<BulkForm>,
) -> Response {
    let hx = super::is_hx(&headers);
    if let Some(response) = gate(&pool, staff.id).await {
        return response;
    }
    let (branch_id, _branches) = crate::session::branch_context(&pool, &session, &staff).await;
    let plan = match menu_bulk::plan_bulk(&pool, branch_id, &form).await {
        Ok(plan) => plan,
        Err(AppError::Validation(errors)) => {
            if hx {
                return bulk_answer(&pool, &session, &staff, &form, errors, None, None).await;
            }
            return render_bulk(&pool, &session, &staff, &form, errors, None, None).await;
        }
        Err(e) => return super::server_error("bulk plan failed", &e),
    };
    if plan.negative_count > 0 {
        let preview = preview_view(&form, &plan);
        if hx {
            return bulk_answer(
                &pool,
                &session,
                &staff,
                &form,
                Vec::new(),
                None,
                Some(preview),
            )
            .await;
        }
        return render_bulk(
            &pool,
            &session,
            &staff,
            &form,
            Vec::new(),
            None,
            Some(preview),
        )
        .await;
    }
    match menu_bulk::apply_bulk(&pool, branch_id, &plan, &form.seen, staff.id).await {
        Ok(None) => {
            // A price moved after the preview: nothing is
            // written, and the preview comes back with the
            // prices as they are now.
            let mut preview = match menu_bulk::plan_bulk(&pool, branch_id, &form).await {
                Ok(plan) => preview_view(&form, &plan),
                Err(e) => return super::server_error("bulk plan failed", &e),
            };
            preview.moved = true;
            if hx {
                bulk_answer(
                    &pool,
                    &session,
                    &staff,
                    &form,
                    Vec::new(),
                    None,
                    Some(preview),
                )
                .await
            } else {
                render_bulk(
                    &pool,
                    &session,
                    &staff,
                    &form,
                    Vec::new(),
                    None,
                    Some(preview),
                )
                .await
            }
        }
        Ok(Some(changed)) => {
            let (action, detail) = match plan.op.as_str() {
                "activate" => ("menu_item.bulk_activate", format!("{changed} item(s)")),
                "deactivate" => ("menu_item.bulk_deactivate", format!("{changed} item(s)")),
                _ => (
                    "menu_item.bulk_price",
                    format!("{} {} — {} item(s)", plan.mode, plan.amount, changed),
                ),
            };
            super::audit(
                &pool,
                Some(staff.id),
                action,
                Some("menu_item"),
                plan.category_id,
                Some(&detail),
            )
            .await;
            if hx {
                let message = crate::staff_text::current().fill1(
                    crate::staff_text::current().msg_applied_item_s_changed,
                    changed,
                );
                return bulk_answer(
                    &pool,
                    &session,
                    &staff,
                    &blank_form(),
                    Vec::new(),
                    Some(message),
                    None,
                )
                .await;
            }
            Redirect::to(&format!("/admin/items/bulk?done={changed}")).into_response()
        }
        Err(e) => super::server_error("bulk apply failed", &e),
    }
}

/// A CSV download response (UTF-8 with BOM, produced by
/// the service's serializer).
fn csv_download(body: String, filename: &str) -> Response {
    let mut response = body.into_response();
    let headers = response.headers_mut();
    headers.insert(
        header::CONTENT_TYPE,
        header::HeaderValue::from_static("text/csv; charset=utf-8"),
    );
    if let Ok(value) =
        header::HeaderValue::from_str(&format!("attachment; filename=\"{filename}\""))
    {
        headers.insert(header::CONTENT_DISPOSITION, value);
    }
    response
}

/// GET /admin/items/export — the items CSV.
pub async fn export_items(
    State(pool): State<PgPool>,
    session: Session,
    CurrentStaff(staff): CurrentStaff,
) -> Response {
    if let Some(response) = gate(&pool, staff.id).await {
        return response;
    }
    let (branch_id, _branches) = crate::session::branch_context(&pool, &session, &staff).await;
    let categories = match menu_repository::list_categories(&pool, branch_id).await {
        Ok(categories) => categories,
        Err(e) => return super::server_error("export category load failed", &e),
    };
    let items = match menu_repository::list_all_items(&pool, branch_id).await {
        Ok(items) => items,
        Err(e) => return super::server_error("export item load failed", &e),
    };
    csv_download(menu_bulk::items_csv(&items, &categories), "items.csv")
}

/// GET /admin/categories/export — the categories CSV.
pub async fn export_categories(
    State(pool): State<PgPool>,
    session: Session,
    CurrentStaff(staff): CurrentStaff,
) -> Response {
    if let Some(response) = gate(&pool, staff.id).await {
        return response;
    }
    let (branch_id, _branches) = crate::session::branch_context(&pool, &session, &staff).await;
    let categories = match menu_repository::list_categories(&pool, branch_id).await {
        Ok(categories) => categories,
        Err(e) => return super::server_error("export category load failed", &e),
    };
    csv_download(menu_bulk::categories_csv(&categories), "categories.csv")
}

/// Renders the import upload page.
async fn render_import(
    pool: &PgPool,
    session: &Session,
    staff: &StaffIdentity,
    message: Option<String>,
) -> Response {
    let (branch_id, branches) = crate::session::branch_context(pool, session, staff).await;
    render(ImportTemplate {
        asset_version: crate::asset_fingerprint().to_string(),
        text: crate::session::staff_text(session).await,
        staff_name: staff.display_name.clone(),
        can_counter_entry: staff.has_permission(crate::models::staff::PERMISSION_ORDER_UPDATE),
        can_settings: staff.has_permission(crate::models::staff::PERMISSION_SETTINGS),
        nav_access: crate::views::staff::NavAccess::from_identity(staff),
        nav: "items",
        branch_id,
        branches,
        message,
    })
}

/// GET /admin/items/import — the upload page.
pub async fn import_page(
    State(pool): State<PgPool>,
    session: Session,
    CurrentStaff(staff): CurrentStaff,
) -> Response {
    if let Some(response) = gate(&pool, staff.id).await {
        return response;
    }
    render_import(&pool, &session, &staff, None).await
}

/// POST /admin/items/import — decode, validate, store the
/// batch, and land on its preview.
pub async fn import_upload(
    State(pool): State<PgPool>,
    session: Session,
    CurrentStaff(staff): CurrentStaff,
    headers: axum::http::HeaderMap,
    mut multipart: Multipart,
) -> Response {
    let hx = super::is_hx(&headers);
    if let Some(response) = gate(&pool, staff.id).await {
        return response;
    }
    let (branch_id, _branches) = crate::session::branch_context(&pool, &session, &staff).await;
    let mut kind = String::new();
    let mut file_bytes: Option<Vec<u8>> = None;
    loop {
        match multipart.next_field().await {
            Ok(Some(field)) => match field.name() {
                Some("kind") => {
                    kind = field.text().await.unwrap_or_default();
                }
                Some("file") => match field.bytes().await {
                    // An empty file field: no file was chosen.
                    Ok(bytes) if bytes.is_empty() => {}
                    Ok(bytes) => file_bytes = Some(bytes.to_vec()),
                    Err(e) => {
                        tracing::warn!("import file read failed: {e}");
                    }
                },
                _ => {}
            },
            Ok(None) => break,
            Err(e) => {
                tracing::warn!("import multipart read failed: {e}");
                break;
            }
        }
    }
    let kind = if kind == "categories" {
        "categories"
    } else {
        "items"
    };
    let Some(bytes) = file_bytes else {
        return render_import(
            &pool,
            &session,
            &staff,
            Some(
                crate::staff_text::current()
                    .msg_choose_a_csv_file
                    .to_string(),
            ),
        )
        .await;
    };
    if bytes.len() > menu_bulk::MAX_IMPORT_BYTES {
        return render_import(
            &pool,
            &session,
            &staff,
            Some(
                crate::staff_text::current()
                    .msg_the_file_is_too_large
                    .to_string(),
            ),
        )
        .await;
    }
    let Some(text) = menu_bulk::decode_csv(&bytes) else {
        return render_import(
            &pool,
            &session,
            &staff,
            Some(crate::staff_text::current().csv_not_text.to_string()),
        )
        .await;
    };
    let validated = if kind == "categories" {
        menu_bulk::validate_categories(&pool, branch_id, &text)
            .await
            .map(|(report, _rows)| report)
    } else {
        menu_bulk::validate_items(&pool, branch_id, &text)
            .await
            .map(|(report, _rows)| report)
    };
    let report = match validated {
        Ok(report) => report,
        Err(e) => return super::server_error("import validation failed", &e),
    };
    let report_json = serde_json::to_string(&report).unwrap_or_default();
    match menu_import_repository::insert_batch(
        &pool,
        branch_id,
        staff.id,
        kind,
        &text,
        &report_json,
    )
    .await
    {
        Ok(id) => {
            let response = Redirect::to(&format!("/admin/items/import/{id}")).into_response();
            if hx {
                super::hx_full_redirect(response)
            } else {
                response
            }
        }
        Err(e) => super::server_error("import batch store failed", &e),
    }
}

/// Loads one batch under the working branch (another
/// branch's batch reads as absent).
#[allow(clippy::result_large_err)]
async fn load_batch(
    pool: &PgPool,
    session: &Session,
    staff: &StaffIdentity,
    id: i64,
) -> Result<menu_import_repository::MenuImportBatch, Response> {
    let (branch_id, _branches) = crate::session::branch_context(pool, session, staff).await;
    match menu_import_repository::find_batch(pool, id).await {
        Ok(Some(batch)) if batch.branch_id == branch_id => Ok(batch),
        Ok(_) => Err(super::not_found()),
        Err(e) => Err(super::server_error("import batch load failed", &e)),
    }
}

/// Builds a batch's preview page.
#[allow(clippy::result_large_err)]
async fn build_import_preview(
    pool: &PgPool,
    session: &Session,
    staff: &StaffIdentity,
    batch: &menu_import_repository::MenuImportBatch,
) -> ImportPreviewTemplate {
    let (branch_id, branches) = crate::session::branch_context(pool, session, staff).await;
    let text = crate::session::staff_text(session).await;
    let report: ImportReport = serde_json::from_str(&batch.report).unwrap_or_default();
    let applied = batch.applied_at.is_some();
    let can_apply = !applied && report.errors.is_empty();
    ImportPreviewTemplate {
        asset_version: crate::asset_fingerprint().to_string(),
        kind_label: if batch.kind == "categories" {
            text.menu_import_kind_categories.to_string()
        } else {
            text.menu_import_kind_items.to_string()
        },
        text,
        staff_name: staff.display_name.clone(),
        can_counter_entry: staff.has_permission(crate::models::staff::PERMISSION_ORDER_UPDATE),
        can_settings: staff.has_permission(crate::models::staff::PERMISSION_SETTINGS),
        nav_access: crate::views::staff::NavAccess::from_identity(staff),
        nav: "items",
        branch_id,
        branches,
        batch_id: batch.id,
        new_count: report.new_count,
        update_count: report.update_count,
        errors: report.errors,
        applied,
        can_apply,
    }
}

/// Renders a batch's preview page.
async fn render_import_preview(
    pool: &PgPool,
    session: &Session,
    staff: &StaffIdentity,
    batch: &menu_import_repository::MenuImportBatch,
) -> Response {
    render(build_import_preview(pool, session, staff, batch).await)
}

/// The HX answer for an import apply: the rebuilt
/// preview body with the batch's new state.
async fn import_preview_answer(
    pool: &PgPool,
    session: &Session,
    staff: &StaffIdentity,
    batch: &menu_import_repository::MenuImportBatch,
) -> Response {
    let template = build_import_preview(pool, session, staff, batch).await;
    super::fragment_response(super::fragment(
        crate::views::staff::menu_bulk::ImportPreviewBodyTemplate::from_page(&template),
    ))
}

/// GET /admin/items/import/{id} — the preview page.
pub async fn import_preview(
    State(pool): State<PgPool>,
    session: Session,
    CurrentStaff(staff): CurrentStaff,
    Path(id): Path<i64>,
) -> Response {
    if let Some(response) = gate(&pool, staff.id).await {
        return response;
    }
    match load_batch(&pool, &session, &staff, id).await {
        Ok(batch) => render_import_preview(&pool, &session, &staff, &batch).await,
        Err(response) => response,
    }
}

/// POST /admin/items/import/{id}/apply — re-validate the
/// stored payload and apply it in one transaction with
/// the batch's applied stamp; one audit row.
pub async fn import_apply(
    State(pool): State<PgPool>,
    session: Session,
    CurrentStaff(staff): CurrentStaff,
    headers: axum::http::HeaderMap,
    Path(id): Path<i64>,
) -> Response {
    let hx = super::is_hx(&headers);
    if let Some(response) = gate(&pool, staff.id).await {
        return response;
    }
    let batch = match load_batch(&pool, &session, &staff, id).await {
        Ok(batch) => batch,
        Err(response) => return response,
    };
    if batch.applied_at.is_some() {
        if hx {
            return import_preview_answer(&pool, &session, &staff, &batch).await;
        }
        return render_import_preview(&pool, &session, &staff, &batch).await;
    }
    let (branch_id, _branches) = crate::session::branch_context(&pool, &session, &staff).await;
    // Re-validate the stored payload: the menu may have
    // moved since the upload, and only an error-free plan
    // may apply (all-or-nothing). The plan is read before
    // the transaction opens, so no pool connection is taken
    // while the transaction holds one (app review M1); the
    // apply re-checks under its own locks.
    let begin = || async {
        pool.begin()
            .await
            .map_err(|e| super::server_error("import apply failed", &AppError::from(e)))
    };
    let (mut tx, applied) = if batch.kind == "categories" {
        match menu_bulk::validate_categories(&pool, branch_id, &batch.payload).await {
            Ok((report, rows)) if report.errors.is_empty() => {
                let mut tx = match begin().await {
                    Ok(tx) => tx,
                    Err(response) => return response,
                };
                let applied =
                    menu_bulk::apply_categories(&mut tx, branch_id, &rows, staff.id).await;
                (tx, applied)
            }
            Ok(_) => {
                if hx {
                    return import_preview_answer(&pool, &session, &staff, &batch).await;
                }
                return render_import_preview(&pool, &session, &staff, &batch).await;
            }
            Err(e) => return super::server_error("import revalidation failed", &e),
        }
    } else {
        match menu_bulk::validate_items(&pool, branch_id, &batch.payload).await {
            Ok((report, rows)) if report.errors.is_empty() => {
                let mut tx = match begin().await {
                    Ok(tx) => tx,
                    Err(response) => return response,
                };
                let applied = menu_bulk::apply_items(&mut tx, branch_id, &rows, staff.id).await;
                (tx, applied)
            }
            Ok(_) => {
                if hx {
                    return import_preview_answer(&pool, &session, &staff, &batch).await;
                }
                return render_import_preview(&pool, &session, &staff, &batch).await;
            }
            Err(e) => return super::server_error("import revalidation failed", &e),
        }
    };
    if let Err(e) = applied {
        return super::server_error("import apply failed", &e);
    }
    match menu_import_repository::mark_applied(&mut tx, id).await {
        Ok(1) => {}
        Ok(_) => {
            // Lost a race with a second apply: drop the
            // transaction (rollback) and show the batch.
            drop(tx);
            if hx {
                return import_preview_answer(&pool, &session, &staff, &batch).await;
            }
            return render_import_preview(&pool, &session, &staff, &batch).await;
        }
        Err(e) => return super::server_error("import stamp failed", &e),
    }
    if let Err(e) = tx.commit().await {
        return super::server_error("import commit failed", &AppError::from(e));
    }
    let report: ImportReport = serde_json::from_str(&batch.report).unwrap_or_default();
    super::audit(
        &pool,
        Some(staff.id),
        "menu_csv.import",
        Some("menu_import_batch"),
        Some(id),
        Some(&format!(
            "{}: {} new, {} updated",
            batch.kind, report.new_count, report.update_count
        )),
    )
    .await;
    if hx {
        return match load_batch(&pool, &session, &staff, id).await {
            Ok(batch) => import_preview_answer(&pool, &session, &staff, &batch).await,
            Err(response) => super::hx_full_redirect(response),
        };
    }
    Redirect::to(&format!("/admin/items/import/{id}")).into_response()
}
