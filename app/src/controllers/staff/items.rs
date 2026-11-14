//! Staff menu item screens: list (with category filter and
//! the sold-out quick toggle), create and edit. The same
//! same-page edit contract as the category screens.

use axum::Form;
use axum::extract::{Path, Query, State};
use axum::response::{IntoResponse, Redirect, Response};
use serde::Deserialize;
use sqlx::PgPool;

use crate::config::CONFIG;
use crate::controllers::render;
use crate::error::AppError;
use crate::models::menu::MenuCategory;
use crate::models::staff::StaffIdentity;
use crate::repositories::menu_repository;
use crate::services::catalog_admin::{self, ItemForm};
use crate::session::CurrentStaff;
use crate::validation::FieldError;
use crate::views::staff::items::{ItemEditTemplate, ItemListTemplate, ItemRow, SelectOption};

/// Query of the list page: the category filter.
#[derive(Deserialize)]
pub struct ListQuery {
    /// Category ID to narrow to; absent shows everything.
    pub category: Option<i64>,
}

/// Query of the edit page: the saved flag after a PRG save.
#[derive(Deserialize)]
pub struct SavedQuery {
    /// Present as "?saved=1" after a successful save.
    pub saved: Option<String>,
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
) -> ItemEditTemplate {
    ItemEditTemplate {
        asset_version: crate::asset_fingerprint().to_string(),
        staff_name: staff.display_name.clone(),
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
        name: form_values.name,
        name_en: form_values.name_en,
        description: form_values.description,
        description_en: form_values.description_en,
        price_yen: form_values.price_yen,
        display_order: form_values.display_order,
        is_sold_out: form_values.is_sold_out,
        is_active: form_values.is_active,
        errors,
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
    /// Display order field value, as typed.
    display_order: String,
    /// Sold-out checkbox state.
    is_sold_out: bool,
    /// Active checkbox state.
    is_active: bool,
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
            display_order: form.display_order.clone(),
            is_sold_out: form.is_sold_out.is_some(),
            is_active: form.is_active.is_some(),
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
    let items = match menu_repository::list_items(&pool, query.category).await {
        Ok(items) => items,
        Err(e) => return super::server_error("item list load failed", &e),
    };
    let mut filter_options = vec![SelectOption {
        value: String::new(),
        label: "All categories".to_string(),
        selected: query.category.is_none(),
    }];
    filter_options.extend(category_options(
        &categories,
        &query.category.map(|id| id.to_string()).unwrap_or_default(),
    ));
    let rows = items
        .into_iter()
        .map(|item| ItemRow {
            id: item.id,
            category_name: item.category_name,
            name: item.name,
            price_text: format!("{}{}", CONFIG.yen_symbol, item.price_yen),
            tax_rate: item.tax_rate,
            printer_target: item.printer_target,
            sold_out: item.is_sold_out,
            status_label: if item.is_active { "Active" } else { "Inactive" }.to_string(),
        })
        .collect();
    render(ItemListTemplate {
        asset_version: crate::asset_fingerprint().to_string(),
        staff_name: staff.display_name,
        category_options: filter_options,
        rows,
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
        display_order: "0".to_string(),
        is_sold_out: false,
        is_active: true,
    };
    render(form_template(
        &staff,
        &categories,
        "New Item",
        "/staff/items".to_string(),
        false,
        values,
        Vec::new(),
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
            Redirect::to(&format!("/staff/items/{id}/edit?saved=1")).into_response()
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
                "/staff/items".to_string(),
                false,
                FormValues::from(&form),
                errors,
            ))
        }
        Err(e) => super::server_error("item create failed", &e),
    }
}

/// The edit form for one item.
pub async fn edit_page(
    State(pool): State<PgPool>,
    CurrentStaff(staff): CurrentStaff,
    Path(id): Path<i64>,
    Query(query): Query<SavedQuery>,
) -> Response {
    let categories = match load_categories(&pool).await {
        Ok(categories) => categories,
        Err(e) => return super::server_error("item screen category load failed", &e),
    };
    let item = match menu_repository::find_item(&pool, id).await {
        Ok(Some(item)) => item,
        Ok(None) => return super::not_found(),
        Err(e) => return super::server_error("item load failed", &e),
    };
    let values = FormValues {
        category_id: item.category_id.to_string(),
        name: item.name,
        name_en: item.name_en.unwrap_or_default(),
        description: item.description.unwrap_or_default(),
        description_en: item.description_en.unwrap_or_default(),
        price_yen: item.price_yen.to_string(),
        tax_rate: item.tax_rate.to_string(),
        printer_target: item.printer_target,
        display_order: item.display_order.to_string(),
        is_sold_out: item.is_sold_out,
        is_active: item.is_active,
    };
    render(form_template(
        &staff,
        &categories,
        "Edit Item",
        format!("/staff/items/{id}"),
        query.saved.is_some(),
        values,
        Vec::new(),
    ))
}

/// Saves one item, back to its own edit page.
pub async fn update(
    State(pool): State<PgPool>,
    CurrentStaff(staff): CurrentStaff,
    Path(id): Path<i64>,
    Form(form): Form<ItemForm>,
) -> Response {
    match catalog_admin::update_item(&pool, id, &form, staff.id).await {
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
            Redirect::to(&format!("/staff/items/{id}/edit?saved=1")).into_response()
        }
        Err(AppError::Validation(errors)) => {
            let categories = match load_categories(&pool).await {
                Ok(categories) => categories,
                Err(e) => return super::server_error("item screen category load failed", &e),
            };
            render(form_template(
                &staff,
                &categories,
                "Edit Item",
                format!("/staff/items/{id}"),
                false,
                FormValues::from(&form),
                errors,
            ))
        }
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
    Redirect::to(&format!("/staff/items?category={}", item.category_id)).into_response()
}
