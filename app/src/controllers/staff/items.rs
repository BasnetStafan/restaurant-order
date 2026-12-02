//! Staff menu item screens: list (with category filter and
//! the sold-out quick toggle), create and edit. The same
//! same-page edit contract as the category screens.

use axum::Form;
use axum::extract::{Multipart, Path, Query, State};
use axum::response::{IntoResponse, Redirect, Response};
use serde::Deserialize;
use sqlx::PgPool;
use tower_sessions::Session;

use crate::config::CONFIG;
use crate::controllers::render;
use crate::error::AppError;
use crate::messages::{IMAGE_FILE_REQUIRED_MESSAGE, IMAGE_STORE_FAILED_MESSAGE};
use crate::models::menu::MenuCategory;
use crate::models::staff::StaffIdentity;
use crate::repositories::menu_repository;
use crate::services::catalog_admin::{self, ItemForm};
use crate::services::form_ticket_service;
use crate::services::image_upload::{self, UploadError};
use crate::session::CurrentStaff;
use crate::validation::FieldError;
use crate::views::staff::items::{ItemEditTemplate, ItemListTemplate, ItemRow, SelectOption};

/// Query of the list page: the category filter.
#[derive(Deserialize)]
pub struct ListQuery {
    /// Category ID to narrow to; absent shows everything
    /// (an empty value counts as absent: the filter's
    /// "All categories").
    #[serde(default, deserialize_with = "super::empty_as_none_i64")]
    pub category: Option<i64>,
    /// The list page (1-based; clamped by the pager).
    #[serde(default, deserialize_with = "super::empty_as_none_i64")]
    pub page: Option<i64>,
    /// Name search text (F-10): a substring match against
    /// the Japanese and English names. A filter input,
    /// not a select — it filters server-side like the
    /// category does.
    pub q: Option<String>,
}

/// Query of the edit page: the saved flag after a PRG save.
#[derive(Deserialize)]
pub struct SavedQuery {
    /// Present as "?saved=1" after a successful save.
    pub saved: Option<String>,
    /// Present as "?stale=1" after a refused stale save
    /// (the form-ticket guard): the page explains.
    pub stale: Option<String>,
}

/// The form-ticket scope for one item's edit form
/// (docs/LOCKING_INVENTORY.md).
fn item_scope(id: i64) -> String {
    format!("item:{id}")
}

/// The stale-save refusal: back to the edit page, which
/// reloads the current values under a fresh ticket and
/// shows the shared explanation.
fn stale_redirect(id: i64) -> Response {
    Redirect::to(&format!("/admin/items/{id}/edit?stale=1")).into_response()
}

/// The sold-out toggle form.
#[derive(Deserialize)]
pub struct SoldOutForm {
    /// The state to set: "true" or "false".
    pub sold_out: String,
}

/// Builds select options from `values`, marking `current`.
fn options(values: Vec<(String, String)>, current: &str) -> Vec<SelectOption> {
    values
        .into_iter()
        .map(|(value, label)| SelectOption {
            selected: value == current,
            value,
            label,
        })
        .collect()
}

/// Category select options with `current_id` marked; the
/// blank option (filter's "all") is the caller's to add.
fn category_options(categories: &[MenuCategory], current_id: &str) -> Vec<SelectOption> {
    categories
        .iter()
        .map(|category| SelectOption {
            value: category.id.to_string(),
            label: category.name.clone(),
            selected: category.id.to_string() == current_id,
        })
        .collect()
}

/// Builds the edit form view from explicit values.
#[allow(clippy::too_many_arguments)]
fn form_template(
    staff: &StaffIdentity,
    categories: &[MenuCategory],
    heading: &str,
    action: String,
    saved: bool,
    form_values: FormValues,
    errors: Vec<FieldError>,
    image_error: Option<String>,
    form_ticket: String,
    stale_message: Option<String>,
) -> ItemEditTemplate {
    ItemEditTemplate {
        asset_version: crate::asset_fingerprint().to_string(),
        staff_name: staff.display_name.clone(),
        can_counter_entry: staff.has_permission(crate::models::staff::PERMISSION_ORDER_UPDATE),
        can_settings: staff.has_permission(crate::models::staff::PERMISSION_SETTINGS),
        nav: "items",
        heading: heading.to_string(),
        action,
        saved,
        category_options: category_options(categories, &form_values.category_id),
        tax_options: options(
            vec![
                ("10".to_string(), "10% (standard)".to_string()),
                ("8".to_string(), "8% (reduced)".to_string()),
            ],
            &form_values.tax_rate,
        ),
        printer_options: options(
            vec![
                ("kitchen".to_string(), "Kitchen".to_string()),
                ("counter".to_string(), "Counter".to_string()),
            ],
            &form_values.printer_target,
        ),
        highlight_options: options(
            vec![
                (String::new(), "None".to_string()),
                ("popular".to_string(), "Popular".to_string()),
                ("recommended".to_string(), "Recommended".to_string()),
            ],
            &form_values.highlight,
        ),
        name: form_values.name,
        name_en: form_values.name_en,
        description: form_values.description,
        description_en: form_values.description_en,
        price_yen: form_values.price_yen,
        display_order: form_values.display_order,
        is_sold_out: form_values.is_sold_out,
        is_active: form_values.is_active,
        errors,
        item_id: form_values.item_id,
        image_thumb: form_values
            .image_path
            .as_deref()
            .map(crate::image_paths::thumb_path),
        image_path: form_values.image_path,
        image_error,
        form_ticket,
        stale_message,
    }
}

/// The edit form's field values, from a record, a rejected
/// submission, or defaults.
struct FormValues {
    /// Category select value.
    category_id: String,
    /// Name field value.
    name: String,
    /// English name field value.
    name_en: String,
    /// Description field value.
    description: String,
    /// English description field value.
    description_en: String,
    /// Price field value, as typed.
    price_yen: String,
    /// Tax-rate select value.
    tax_rate: String,
    /// Printer-target select value.
    printer_target: String,
    /// Highlight select value.
    highlight: String,
    /// Display order field value, as typed.
    display_order: String,
    /// Sold-out checkbox state.
    is_sold_out: bool,
    /// Active checkbox state.
    is_active: bool,
    /// Item ID on the edit page (None for the create form).
    item_id: Option<i64>,
    /// Attached image path, when the item has one.
    image_path: Option<String>,
}

impl From<&ItemForm> for FormValues {
    fn from(form: &ItemForm) -> Self {
        Self {
            category_id: form.category_id.clone(),
            name: form.name.clone(),
            name_en: form.name_en.clone(),
            description: form.description.clone(),
            description_en: form.description_en.clone(),
            price_yen: form.price_yen.clone(),
            tax_rate: form.tax_rate.clone(),
            printer_target: form.printer_target.clone(),
            highlight: form.highlight.clone(),
            display_order: form.display_order.clone(),
            is_sold_out: form.is_sold_out.is_some(),
            is_active: form.is_active.is_some(),
            item_id: None,
            image_path: None,
        }
    }
}

/// Loads the category list every item screen needs.
async fn load_categories(pool: &PgPool) -> Result<Vec<MenuCategory>, AppError> {
    menu_repository::list_categories(pool).await
}

/// The item list under the category filter.
pub async fn list(
    State(pool): State<PgPool>,
    CurrentStaff(staff): CurrentStaff,
    Query(query): Query<ListQuery>,
) -> Response {
    let categories = match load_categories(&pool).await {
        Ok(categories) => categories,
        Err(e) => return super::server_error("item screen category load failed", &e),
    };
    // One page of items (D6), counted under the same
    // category filter and name search.
    let search = query
        .q
        .as_deref()
        .map(str::trim)
        .filter(|term| !term.is_empty());
    let per_page = crate::config::CONFIG.staff_per_page;
    let total = match menu_repository::count_items_filtered(&pool, query.category, search).await {
        Ok(total) => total,
        Err(e) => return super::server_error("item count failed", &e),
    };
    let (limit, offset) = crate::pagination::page_window(query.page.unwrap_or(1), total, per_page);
    let items =
        match menu_repository::list_items_paged(&pool, query.category, search, limit, offset).await
        {
            Ok(items) => items,
            Err(e) => return super::server_error("item list load failed", &e),
        };
    let pager = crate::pagination::pager(query.page.unwrap_or(1), total, per_page, |page| {
        let mut href = "/admin/items?".to_string();
        if let Some(category) = query.category {
            href.push_str(&format!("category={category}&"));
        }
        if let Some(term) = search {
            href.push_str(&format!("q={}&", super::urlencoding_component(term)));
        }
        href.push_str(&format!("page={page}"));
        href
    });
    let mut filter_options = vec![SelectOption {
        value: String::new(),
        label: "All categories".to_string(),
        selected: query.category.is_none(),
    }];
    filter_options.extend(category_options(
        &categories,
        &query.category.map(|id| id.to_string()).unwrap_or_default(),
    ));
    // Category colour slots follow the categories' display
    // order — the same sequence the register tiles cycle —
    // so a category reads as one colour across the staff UI.
    let category_colors: std::collections::HashMap<i64, usize> = categories
        .iter()
        .enumerate()
        .map(|(rank, category)| (category.id, rank % 6))
        .collect();
    let rows = items
        .into_iter()
        .map(|item| ItemRow {
            id: item.id,
            category_color: category_colors
                .get(&item.category_id)
                .copied()
                .unwrap_or(0),
            category_name: item.category_name,
            name: item.name,
            price_text: format!("{}{}", CONFIG.yen_symbol, item.price_yen),
            tax_rate: item.tax_rate,
            printer_target: item.printer_target,
            sold_out: item.is_sold_out,
            status_label: if item.is_active { "Active" } else { "Inactive" }.to_string(),
            state_class: if item.is_active {
                "status-public"
            } else {
                "status-archived"
            },
        })
        .collect();
    render(ItemListTemplate {
        asset_version: crate::asset_fingerprint().to_string(),
        can_counter_entry: staff.has_permission(crate::models::staff::PERMISSION_ORDER_UPDATE),
        can_settings: staff.has_permission(crate::models::staff::PERMISSION_SETTINGS),
        staff_name: staff.display_name,
        nav: "items",
        category_options: filter_options,
        search_value: search.unwrap_or_default().to_string(),
        rows,
        pager,
    })
}

/// The blank create form. New items start active and on sale,
/// at the standard tax rate, routed to the kitchen.
pub async fn new_page(State(pool): State<PgPool>, CurrentStaff(staff): CurrentStaff) -> Response {
    let categories = match load_categories(&pool).await {
        Ok(categories) => categories,
        Err(e) => return super::server_error("item screen category load failed", &e),
    };
    let values = FormValues {
        category_id: categories
            .first()
            .map(|category| category.id.to_string())
            .unwrap_or_default(),
        name: String::new(),
        name_en: String::new(),
        description: String::new(),
        description_en: String::new(),
        price_yen: String::new(),
        tax_rate: "10".to_string(),
        printer_target: "kitchen".to_string(),
        highlight: String::new(),
        display_order: "0".to_string(),
        is_sold_out: false,
        is_active: true,
        item_id: None,
        image_path: None,
    };
    render(form_template(
        &staff,
        &categories,
        "New Item",
        "/admin/items".to_string(),
        false,
        values,
        Vec::new(),
        None,
        String::new(),
        None,
    ))
}

/// Creates one item, then lands on its edit page.
pub async fn create(
    State(pool): State<PgPool>,
    CurrentStaff(staff): CurrentStaff,
    Form(form): Form<ItemForm>,
) -> Response {
    match catalog_admin::create_item(&pool, &form, staff.id).await {
        Ok(id) => {
            super::audit(
                &pool,
                Some(staff.id),
                "menu_item.create",
                Some("menu_item"),
                Some(id),
                Some(form.name.trim()),
            )
            .await;
            Redirect::to(&format!("/admin/items/{id}/edit?saved=1")).into_response()
        }
        Err(AppError::Validation(errors)) => {
            let categories = match load_categories(&pool).await {
                Ok(categories) => categories,
                Err(e) => return super::server_error("item screen category load failed", &e),
            };
            render(form_template(
                &staff,
                &categories,
                "New Item",
                "/admin/items".to_string(),
                false,
                FormValues::from(&form),
                errors,
                None,
                String::new(),
                None,
            ))
        }
        Err(e) => super::server_error("item create failed", &e),
    }
}

/// The edit form for one item.
pub async fn edit_page(
    State(pool): State<PgPool>,
    CurrentStaff(staff): CurrentStaff,
    session: Session,
    Path(id): Path<i64>,
    Query(query): Query<SavedQuery>,
) -> Response {
    let stale_message = query
        .stale
        .is_some()
        .then(|| crate::messages::STALE_FORM_MESSAGE.to_string());
    render_edit(
        &pool,
        &staff,
        &session,
        id,
        query.saved.is_some(),
        stale_message,
        None,
    )
    .await
}

/// Renders the edit form for one item; shared by the edit
/// page itself and the image handlers, which re-render it
/// with an upload refusal in place of a redirect.
async fn render_edit(
    pool: &PgPool,
    staff: &StaffIdentity,
    session: &Session,
    id: i64,
    saved: bool,
    stale_message: Option<String>,
    image_error: Option<String>,
) -> Response {
    let categories = match load_categories(pool).await {
        Ok(categories) => categories,
        Err(e) => return super::server_error("item screen category load failed", &e),
    };
    let item = match menu_repository::find_item(pool, id).await {
        Ok(Some(item)) => item,
        Ok(None) => return super::not_found(),
        Err(e) => return super::server_error("item load failed", &e),
    };
    // A fresh form ticket for every render of the edit
    // form (docs/LOCKING_INVENTORY.md).
    let form_ticket =
        form_ticket_service::issue(session, &item_scope(id), item.updated_at.timestamp_micros())
            .await;
    let values = FormValues {
        category_id: item.category_id.to_string(),
        image_path: item.image_path,
        name: item.name,
        name_en: item.name_en.unwrap_or_default(),
        description: item.description.unwrap_or_default(),
        description_en: item.description_en.unwrap_or_default(),
        price_yen: item.price_yen.to_string(),
        tax_rate: item.tax_rate.to_string(),
        printer_target: item.printer_target,
        highlight: item.highlight,
        display_order: item.display_order.to_string(),
        is_sold_out: item.is_sold_out,
        is_active: item.is_active,
        item_id: Some(id),
    };
    render(form_template(
        staff,
        &categories,
        "Edit Item",
        format!("/admin/items/{id}"),
        saved,
        values,
        Vec::new(),
        image_error,
        form_ticket,
        stale_message,
    ))
}

/// Attaches an uploaded image to one item: the EC upload
/// flow (magic-byte type check, first-5 + UUID filename,
/// derivatives) on its own endpoint, so the edit form and
/// its save flow are untouched. Replacing an image removes
/// the previous file and its derivatives.
pub async fn upload_image(
    State(pool): State<PgPool>,
    CurrentStaff(staff): CurrentStaff,
    session: Session,
    Path(id): Path<i64>,
    mut multipart: Multipart,
) -> Response {
    let item = match menu_repository::find_item(&pool, id).await {
        Ok(Some(item)) => item,
        Ok(None) => return super::not_found(),
        Err(e) => return super::server_error("image upload load failed", &e),
    };
    let mut upload: Option<(Option<String>, Vec<u8>)> = None;
    loop {
        match multipart.next_field().await {
            Ok(Some(field)) => {
                if field.name() == Some("image") {
                    let name = field.file_name().map(str::to_string);
                    match field.bytes().await {
                        Ok(bytes) => upload = Some((name, bytes.to_vec())),
                        Err(e) => tracing::warn!("image field read failed: {e}"),
                    }
                }
            }
            Ok(None) => break,
            Err(e) => {
                tracing::warn!("multipart read failed: {e}");
                break;
            }
        }
    }
    let Some((original_name, bytes)) = upload else {
        return render_edit(
            &pool,
            &staff,
            &session,
            id,
            false,
            None,
            Some(IMAGE_FILE_REQUIRED_MESSAGE.to_string()),
        )
        .await;
    };
    match image_upload::store_image(original_name.as_deref(), &bytes).await {
        Ok(stored) => {
            if let Err(e) =
                menu_repository::update_item_image(&pool, id, Some(&stored.path), staff.id).await
            {
                image_upload::delete_stored_image(&stored.path);
                return super::server_error("image attach failed", &e);
            }
            if let Some(old) = item.image_path.as_deref() {
                image_upload::delete_stored_image(old);
            }
            super::audit(
                &pool,
                Some(staff.id),
                "menu_item.image",
                Some("menu_item"),
                Some(id),
                Some(&stored.filename),
            )
            .await;
            Redirect::to(&format!("/admin/items/{id}/edit?saved=1")).into_response()
        }
        Err(UploadError::Refused(message)) => {
            render_edit(&pool, &staff, &session, id, false, None, Some(message)).await
        }
        Err(UploadError::Internal) => {
            render_edit(
                &pool,
                &staff,
                &session,
                id,
                false,
                None,
                Some(IMAGE_STORE_FAILED_MESSAGE.to_string()),
            )
            .await
        }
    }
}

/// Removes one item's image: clears the path and deletes
/// the stored file and its derivatives.
pub async fn remove_image(
    State(pool): State<PgPool>,
    CurrentStaff(staff): CurrentStaff,
    Path(id): Path<i64>,
) -> Response {
    let item = match menu_repository::find_item(&pool, id).await {
        Ok(Some(item)) => item,
        Ok(None) => return super::not_found(),
        Err(e) => return super::server_error("image remove load failed", &e),
    };
    if let Err(e) = menu_repository::update_item_image(&pool, id, None, staff.id).await {
        return super::server_error("image remove failed", &e);
    }
    if let Some(old) = item.image_path.as_deref() {
        image_upload::delete_stored_image(old);
    }
    super::audit(
        &pool,
        Some(staff.id),
        "menu_item.image_remove",
        Some("menu_item"),
        Some(id),
        item.image_path.as_deref(),
    )
    .await;
    Redirect::to(&format!("/admin/items/{id}/edit?saved=1")).into_response()
}

/// Saves one item, back to its own edit page.
pub async fn update(
    State(pool): State<PgPool>,
    CurrentStaff(staff): CurrentStaff,
    session: Session,
    Path(id): Path<i64>,
    Form(form): Form<ItemForm>,
) -> Response {
    // Spend the form ticket before anything else
    // (docs/LOCKING_INVENTORY.md): a submit without a
    // valid ticket was not rendered from the current
    // record, so it is refused as stale.
    let Some(expected) =
        form_ticket_service::consume(&session, &item_scope(id), &form.form_ticket).await
    else {
        return stale_redirect(id);
    };
    match catalog_admin::update_item(&pool, id, &form, staff.id, Some(expected)).await {
        Ok(()) => {
            super::audit(
                &pool,
                Some(staff.id),
                "menu_item.update",
                Some("menu_item"),
                Some(id),
                Some(form.name.trim()),
            )
            .await;
            Redirect::to(&format!("/admin/items/{id}/edit?saved=1")).into_response()
        }
        Err(AppError::Validation(errors)) => {
            let categories = match load_categories(&pool).await {
                Ok(categories) => categories,
                Err(e) => return super::server_error("item screen category load failed", &e),
            };
            let mut values = FormValues::from(&form);
            let mut form_ticket = String::new();
            if let Ok(Some(item)) = menu_repository::find_item(&pool, id).await {
                values.item_id = Some(id);
                values.image_path = item.image_path.clone();
                // The spent ticket is gone; the
                // re-rendered form carries a fresh one
                // minted from the record's current stamp.
                form_ticket = form_ticket_service::issue(
                    &session,
                    &item_scope(id),
                    item.updated_at.timestamp_micros(),
                )
                .await;
            }
            render(form_template(
                &staff,
                &categories,
                "Edit Item",
                format!("/admin/items/{id}"),
                false,
                values,
                errors,
                None,
                form_ticket,
                None,
            ))
        }
        Err(AppError::Conflict(_)) => stale_redirect(id),
        Err(AppError::NotFound) => super::not_found(),
        Err(e) => super::server_error("item update failed", &e),
    }
}

/// The sold-out quick toggle: flips the flag and returns to
/// the list, still filtered to the item's category (the
/// back-office list rule).
pub async fn toggle_sold_out(
    State(pool): State<PgPool>,
    CurrentStaff(staff): CurrentStaff,
    Path(id): Path<i64>,
    Form(form): Form<SoldOutForm>,
) -> Response {
    let item = match menu_repository::find_item(&pool, id).await {
        Ok(Some(item)) => item,
        Ok(None) => return super::not_found(),
        Err(e) => return super::server_error("sold-out toggle load failed", &e),
    };
    let sold_out = form.sold_out == "true";
    if let Err(e) = menu_repository::set_item_sold_out(&pool, id, sold_out, staff.id).await {
        return super::server_error("sold-out toggle failed", &e);
    }
    super::audit(
        &pool,
        Some(staff.id),
        "menu_item.sold_out",
        Some("menu_item"),
        Some(id),
        Some(if sold_out { "sold out" } else { "back on sale" }),
    )
    .await;
    Redirect::to(&format!("/admin/items?category={}", item.category_id)).into_response()
}
