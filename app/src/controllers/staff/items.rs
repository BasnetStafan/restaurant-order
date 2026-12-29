//! Staff menu item screens: list (with category filter and
//! the sold-out quick toggle), create and edit. The same
//! same-page edit contract as the category screens.

use axum::Form;
use axum::extract::{Multipart, Path, Query, State};
use axum::response::{IntoResponse, Redirect, Response};
use serde::Deserialize;
use sqlx::PgPool;
use tower_sessions::Session;

use crate::controllers::render;
use crate::error::AppError;
use crate::models::menu::MenuCategory;
use crate::models::staff::StaffIdentity;
use crate::repositories::menu_repository;
use crate::services::catalog_admin::{self, ItemForm, QuickRegisterRow, QuickRegisterSave};
use crate::services::form_ticket_service;
use crate::services::image_upload::{self, UploadError};
use crate::session::CurrentStaff;
use crate::validation::FieldError;
use std::collections::HashMap;

use crate::views::staff::items::{
    ItemEditTemplate, ItemListTemplate, ItemRow, QuickRow, SelectOption, StockTyped,
};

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
    /// Stock filter (W6): low | out | tracked |
    /// untracked; absent shows everything.
    pub stock: Option<String>,
    /// A stock-adjustment refusal to banner (W6),
    /// carried by the adjustment redirect.
    pub error: Option<String>,
    /// Set after a successful quick register (reskin
    /// build): the list shows the saved notice.
    pub quick: Option<String>,
}

/// Query of the edit page: the saved flag after a PRG save.
#[derive(Deserialize)]
pub struct SavedQuery {
    /// Present as "?saved=1" after a successful save.
    pub saved: Option<String>,
    /// Present as "?stale=1" after a refused stale save
    /// (the form-ticket guard): the page explains.
    pub stale: Option<String>,
    /// A stock-adjustment refusal (W6) from the edit
    /// page's own stock form, via the redirect.
    pub stock_error: Option<String>,
}

/// The form-ticket scope for one item's edit form
/// (docs/LOCKING_INVENTORY.md).
fn item_scope(id: i64) -> String {
    format!("item:{id}")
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
/// A subcategory reads "Parent \u{203a} Child" (W5), so the
/// hierarchy is visible in every category picker.
fn category_options(categories: &[MenuCategory], current_id: &str) -> Vec<SelectOption> {
    let by_id: std::collections::HashMap<i64, &MenuCategory> = categories
        .iter()
        .map(|category| (category.id, category))
        .collect();
    categories
        .iter()
        .map(|category| SelectOption {
            value: category.id.to_string(),
            label: match category.parent_id.and_then(|pid| by_id.get(&pid)) {
                Some(parent) => format!("{} \u{203a} {}", parent.name, category.name),
                None => category.name.clone(),
            },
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
    branch_id: i64,
    branches: Vec<crate::models::branch::BranchOption>,
    text: crate::staff_text::StaffText,
) -> ItemEditTemplate {
    let window = crate::views::staff::WindowFormView::new(&form_values.window, &text);
    let (standard_label, reduced_label) = (text.tax_class_standard, text.tax_class_reduced);
    let tick = |code: &&str| {
        (
            code.to_string(),
            text.tag_label(code).to_string(),
            form_values.tags.iter().any(|tag| tag == code),
        )
    };
    let allergen_ticks = crate::models::menu::ALLERGEN_TAGS
        .iter()
        .map(tick)
        .collect();
    let diet_ticks = crate::models::menu::DIETARY_TAGS.iter().map(tick).collect();
    let allergens_checked = form_values.allergens_checked;
    ItemEditTemplate {
        guest_ja: crate::customer_text::texts(false),
        guest_en: crate::customer_text::texts(true),
        yen_symbol: crate::config::CONFIG.yen_symbol.clone(),
        allergen_ticks,
        diet_ticks,
        allergens_checked,
        asset_version: crate::asset_fingerprint().to_string(),
        text,
        staff_name: staff.display_name.clone(),
        can_counter_entry: staff.has_permission(crate::models::staff::PERMISSION_ORDER_UPDATE),
        can_settings: staff.has_permission(crate::models::staff::PERMISSION_SETTINGS),
        nav_access: crate::views::staff::NavAccess::from_identity(staff),
        nav: "items",
        branch_id,
        branches,
        heading: heading.to_string(),
        action,
        saved,
        category_options: category_options(categories, &form_values.category_id),
        tax_options: options(
            vec![
                (
                    crate::models::tax::CLASS_STANDARD.to_string(),
                    standard_label.to_string(),
                ),
                (
                    crate::models::tax::CLASS_REDUCED.to_string(),
                    reduced_label.to_string(),
                ),
            ],
            &form_values.tax_class,
        ),
        printer_options: options(
            vec![
                (
                    "kitchen".to_string(),
                    crate::staff_text::current().msg_kitchen.to_string(),
                ),
                (
                    "counter".to_string(),
                    crate::staff_text::current().msg_counter.to_string(),
                ),
            ],
            &form_values.printer_target,
        ),
        highlight_options: options(
            vec![
                (
                    String::new(),
                    crate::staff_text::current().msg_none.to_string(),
                ),
                (
                    "popular".to_string(),
                    crate::staff_text::current().msg_popular.to_string(),
                ),
                (
                    "recommended".to_string(),
                    crate::staff_text::current().msg_recommended.to_string(),
                ),
            ],
            &form_values.highlight,
        ),
        name: form_values.name,
        name_en: form_values.name_en,
        description: form_values.description,
        description_en: form_values.description_en,
        display_order: form_values.display_order,
        is_sold_out: form_values.is_sold_out,
        is_active: form_values.is_active,
        errors,
        // A new dish has no price to compare with.
        original_price: match form_values.item_id {
            Some(_) => form_values.price_yen.clone(),
            None => String::new(),
        },
        price_yen: form_values.price_yen,
        item_id: form_values.item_id,
        image_thumb: form_values
            .image_path
            .as_deref()
            .map(crate::image_paths::thumb_path),
        image_path: form_values.image_path,
        image_error,
        form_ticket,
        stale_message,
        window,
        code_value: form_values.code_value,
        barcode_value: form_values.barcode_value,
        cost_price_value: form_values.cost_price_value,
        stock_threshold_value: form_values.stock_threshold_value,
        initial_stock_value: form_values.initial_stock_value,
        stock_current_text: form_values.stock_current_text,
        stock_error: form_values.stock_error,
        stock_typed: StockTyped::default(),
    }
}

/// Audits a change to an item's tags (UX-G2): `menu_item.tags`
/// with the codes added and removed and the checked state.
/// Nothing is written when nothing changed.
async fn audit_tags(
    pool: &PgPool,
    staff_id: i64,
    id: i64,
    before: &[String],
    checked_before: bool,
    form: &ItemForm,
) {
    let after = form.tags();
    let checked = form.allergens_checked();
    let added: Vec<&str> = after
        .iter()
        .filter(|tag| !before.contains(tag))
        .map(String::as_str)
        .collect();
    let removed: Vec<&str> = before
        .iter()
        .filter(|tag| !after.contains(tag))
        .map(String::as_str)
        .collect();
    if added.is_empty() && removed.is_empty() && checked == checked_before {
        return;
    }
    let detail = format!(
        "added {} removed {} checked {}",
        if added.is_empty() {
            "-".to_string()
        } else {
            added.join(",")
        },
        if removed.is_empty() {
            "-".to_string()
        } else {
            removed.join(",")
        },
        if checked { "yes" } else { "no" }
    );
    super::audit(
        pool,
        Some(staff_id),
        "menu_item.tags",
        Some("menu_item"),
        Some(id),
        Some(&detail),
    )
    .await;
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
    /// Tax-class select value.
    tax_class: String,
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
    /// Availability window form values (W5).
    window: crate::views::staff::WindowData,
    /// Product code field value (reskin build).
    code_value: String,
    /// Barcode field value (reskin build).
    barcode_value: String,
    /// Cost price field value (reskin build), as typed.
    cost_price_value: String,
    /// Low-stock threshold field value (W6), as typed.
    stock_threshold_value: String,
    /// Initial-stock field value (W6, create form).
    initial_stock_value: String,
    /// The current stock state on the edit page (W6):
    /// the count, or "Not tracked"; None on create.
    stock_current_text: Option<String>,
    /// A stock-adjustment refusal (W6, edit page).
    stock_error: Option<String>,
    /// Ticked allergen and dietary tags (UX-G2).
    tags: Vec<String>,
    /// The "allergens checked" box (UQ5-6).
    allergens_checked: bool,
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
            tax_class: form.tax_class.clone(),
            printer_target: form.printer_target.clone(),
            highlight: form.highlight.clone(),
            display_order: form.display_order.clone(),
            is_sold_out: form.is_sold_out.is_some(),
            is_active: form.is_active.is_some(),
            item_id: None,
            image_path: None,
            code_value: form.code.clone(),
            barcode_value: form.barcode.clone(),
            cost_price_value: form.cost_price_yen.clone(),
            stock_threshold_value: form.low_stock_threshold.clone(),
            initial_stock_value: form.initial_stock.clone(),
            stock_current_text: None,
            stock_error: None,
            tags: form.tags(),
            allergens_checked: form.allergens_checked(),
            window: crate::views::staff::WindowData {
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
            },
        }
    }
}

/// Loads the category list every item screen needs.
async fn load_categories(pool: &PgPool, branch_id: i64) -> Result<Vec<MenuCategory>, AppError> {
    menu_repository::list_categories(pool, branch_id).await
}

/// The item list under the category filter.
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
    headers: axum::http::HeaderMap,
    Query(query): Query<ListQuery>,
) -> Response {
    if let Some(response) = gate(&pool, staff.id).await {
        return response;
    }
    match build_list(&pool, &session, &staff, &query).await {
        Ok(template) => {
            if super::is_hx(&headers) {
                super::fragment_response(super::fragment(
                    crate::views::staff::items::ItemsRowsTemplate {
                        text: template.text.clone(),
                        low_label: template.low_label.clone(),
                        error: template.error.clone(),
                        rows: template.rows.clone(),
                        pager: template.pager.clone(),
                    },
                ))
            } else {
                render(template)
            }
        }
        Err(response) => super::hx_full_redirect(response),
    }
}

/// One list row from its repository row (shared by the
/// list and the in-place row rebuilds).
fn item_row(
    item: crate::models::menu::MenuItemListRow,
    category_colors: &std::collections::HashMap<i64, usize>,
    text: &crate::staff_text::StaffText,
) -> ItemRow {
    let stock_tracked = item.stock_quantity.is_some();
    let stock_text = item
        .stock_quantity
        .map(|quantity| quantity.to_string())
        .unwrap_or_default();
    let stock_low = item.is_low_stock();
    let stock_out = item.stock_quantity == Some(0);
    ItemRow {
        id: item.id,
        category_color: category_colors.get(&item.category_id).copied().unwrap_or(0),
        category_name: match &item.category_parent_name {
            Some(parent) => format!("{parent} \u{203a} {}", item.category_name),
            None => item.category_name,
        },
        name: item.name,
        price_text: crate::pricing::display_price(item.price_yen),
        tax_label: if item.tax_class == crate::models::tax::CLASS_REDUCED {
            text.tax_class_reduced_short
        } else {
            text.tax_class_standard_short
        },
        printer_target: text.print_target_label(&item.printer_target).to_string(),
        sold_out: item.is_sold_out,
        status_label: if item.is_active {
            text.items_status_active
        } else {
            text.items_status_inactive
        }
        .to_string(),
        state_class: if item.is_active {
            "status-public"
        } else {
            "status-archived"
        },
        scheduled: item.has_window,
        stock_tracked,
        stock_text,
        stock_low,
        stock_out,
        image_url: item
            .image_path
            .as_deref()
            .map(crate::image_paths::thumb_path),
        stock_refused: None,
    }
}

/// The list page builder (the full page and the rows
/// fragment share it).
#[allow(clippy::result_large_err)]
async fn build_list(
    pool: &PgPool,
    session: &Session,
    staff: &crate::models::staff::StaffIdentity,
    query: &ListQuery,
) -> Result<ItemListTemplate, Response> {
    let (branch_id, branches) = crate::session::branch_context(pool, session, staff).await;
    let text = crate::session::staff_text(session).await;
    let categories = match load_categories(pool, branch_id).await {
        Ok(categories) => categories,
        Err(e) => return Err(super::server_error("item screen category load failed", &e)),
    };
    // One page of items (D6), counted under the same
    // category filter and name search.
    let search = query
        .q
        .as_deref()
        .map(str::trim)
        .filter(|term| !term.is_empty());
    // The stock filter (W6) narrows by tracking state,
    // server-side like the category and the search.
    let stock_filter = match query.stock.as_deref() {
        Some("low") => Some(menu_repository::StockFilter::Low),
        Some("out") => Some(menu_repository::StockFilter::Out),
        Some("tracked") => Some(menu_repository::StockFilter::Tracked),
        Some("untracked") => Some(menu_repository::StockFilter::Untracked),
        _ => None,
    };
    let per_page = crate::config::CONFIG.staff_per_page;
    let total = match menu_repository::count_items_filtered(
        pool,
        branch_id,
        query.category,
        search,
        stock_filter,
    )
    .await
    {
        Ok(total) => total,
        Err(e) => return Err(super::server_error("item count failed", &e)),
    };
    let (limit, offset) = crate::pagination::page_window(query.page.unwrap_or(1), total, per_page);
    let items = match menu_repository::list_items_paged(
        pool,
        branch_id,
        query.category,
        search,
        stock_filter,
        limit,
        offset,
    )
    .await
    {
        Ok(items) => items,
        Err(e) => return Err(super::server_error("item list load failed", &e)),
    };
    let pager = crate::pagination::pager(query.page.unwrap_or(1), total, per_page, |page| {
        let mut href = "/admin/items?".to_string();
        if let Some(category) = query.category {
            href.push_str(&format!("category={category}&"));
        }
        if let Some(term) = search {
            href.push_str(&format!("q={}&", super::urlencoding_component(term)));
        }
        if let Some(stock) = query.stock.as_deref().filter(|value| !value.is_empty()) {
            href.push_str(&format!("stock={stock}&"));
        }
        href.push_str(&format!("page={page}"));
        href
    });
    // Two placeholders, filled in order: replacen(.., 1)
    // fills only the first remaining one (replace would
    // put the current page into both slots).
    let mut pager = pager;
    pager.page_text = text
        .items_page_text
        .replacen("{}", &pager.current_page.to_string(), 1)
        .replacen("{}", &pager.total_pages.to_string(), 1);
    let mut filter_options = vec![SelectOption {
        value: String::new(),
        label: text.items_filter_all_categories.to_string(),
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
        .map(|(rank, category)| (category.id, category.effective_color(rank)))
        .collect();
    let rows = items
        .into_iter()
        .map(|item| item_row(item, &category_colors, &text))
        .collect();
    // The stat strip: branch-wide counts, independent
    // of the list's filters.
    let stock_filter_options = options(
        vec![
            (String::new(), text.items_filter_all_stock.to_string()),
            ("low".to_string(), text.items_filter_low_stock.to_string()),
            (
                "out".to_string(),
                text.items_filter_out_of_stock.to_string(),
            ),
            ("tracked".to_string(), text.items_filter_tracked.to_string()),
            (
                "untracked".to_string(),
                text.items_filter_untracked.to_string(),
            ),
        ],
        query.stock.as_deref().unwrap_or_default(),
    );
    let counts = match menu_repository::menu_counts(pool, branch_id).await {
        Ok(counts) => counts,
        Err(e) => return Err(super::server_error("item stats load failed", &e)),
    };
    let low_label = text.menu_stock_badge_low.to_string();
    Ok(ItemListTemplate {
        asset_version: crate::asset_fingerprint().to_string(),
        text,
        can_counter_entry: staff.has_permission(crate::models::staff::PERMISSION_ORDER_UPDATE),
        can_settings: staff.has_permission(crate::models::staff::PERMISSION_SETTINGS),
        nav_access: crate::views::staff::NavAccess::from_identity(staff),
        staff_name: staff.display_name.clone(),
        nav: "items",
        branch_id,
        branches,
        category_options: filter_options,
        stock_filter_options,
        error: query.error.clone(),
        low_label,
        search_value: search.unwrap_or_default().to_string(),
        stat_active: counts.active_items,
        stat_sold_out: counts.sold_out,
        stat_categories: counts.categories,
        stat_option_groups: counts.option_groups,
        rows,
        pager,
        quick_rows: quick_rows(&categories, &[], &[]),
        quick_error: None,
        quick_saved: query.quick.is_some(),
    })
}

/// How many rows the quick register offers.
const QUICK_ROWS: usize = 3;

/// The quick-register rows: blank, or everything typed on a
/// refused save, with the message on each row that failed.
fn quick_rows(
    categories: &[MenuCategory],
    typed: &[QuickRegisterRow],
    errors: &[(usize, String)],
) -> Vec<QuickRow> {
    let blank = QuickRegisterRow::default();
    (0..QUICK_ROWS.max(typed.len()))
        .map(|index| {
            let row = typed.get(index).unwrap_or(&blank);
            QuickRow {
                index,
                name: row.name.clone(),
                price: row.price.clone(),
                reduced: crate::models::tax::parse_class(&row.tax)
                    == Some(crate::models::tax::CLASS_REDUCED),
                error: errors
                    .iter()
                    .find(|(failed, _)| *failed == index)
                    .map(|(_, message)| message.clone()),
                category_options: category_options(categories, &row.category),
            }
        })
        .collect()
}

/// The quick register's one-save POST (reskin build):
/// the service validates every row before writing; the
/// outcome returns to the list — saved notice on success; on
/// a refusal nothing is registered and the form comes back with
/// every typed row and the message on the row that failed.
pub async fn quick_register(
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
    let typed = catalog_admin::quick_register_rows(&form);
    match catalog_admin::quick_register_items(&pool, branch_id, &typed, staff.id).await {
        Ok(QuickRegisterSave::Saved(outcome)) => {
            let names = outcome
                .created
                .iter()
                .map(|(_, name)| name.as_str())
                .collect::<Vec<_>>()
                .join(", ");
            super::audit(
                &pool,
                Some(staff.id),
                "menu_item.quick_register",
                Some("menu_item"),
                None,
                Some(&names),
            )
            .await;
            if hx {
                // The rows region rebuilt unfiltered (the
                // plain path lands on the same unfiltered
                // list) out-of-band beside the fresh quick
                // form, plus the saved line.
                let query = ListQuery {
                    category: None,
                    page: None,
                    q: None,
                    stock: None,
                    error: None,
                    quick: Some("1".to_string()),
                };
                return match build_list(&pool, &session, &staff, &query).await {
                    Ok(template) => {
                        let rows = super::fragment(crate::views::staff::items::ItemsRowsTemplate {
                            text: template.text.clone(),
                            low_label: template.low_label.clone(),
                            error: template.error.clone(),
                            rows: template.rows.clone(),
                            pager: template.pager.clone(),
                        });
                        let mut html = quick_form(&template);
                        html.push_str(&format!(
                            "<div id=\"items-rows\" hx-swap-oob=\"innerHTML\">{rows}</div>"
                        ));
                        html.push_str(&super::oob_flash(template.text.cat_saved, false));
                        super::fragment_response(html)
                    }
                    Err(response) => super::hx_full_redirect(response),
                };
            }
            Redirect::to("/admin/items?quick=1").into_response()
        }
        Ok(QuickRegisterSave::Refused(errors)) => {
            let categories = match load_categories(&pool, branch_id).await {
                Ok(categories) => categories,
                Err(e) => return super::server_error("item screen category load failed", &e),
            };
            let query = ListQuery {
                category: None,
                page: None,
                q: None,
                stock: None,
                error: None,
                quick: None,
            };
            match build_list(&pool, &session, &staff, &query).await {
                Ok(mut template) => {
                    template.quick_rows = quick_rows(&categories, &typed, &errors);
                    template.quick_error = Some(if errors.is_empty() {
                        template.text.msg_enter_at_least_one_item.to_string()
                    } else {
                        template.text.item_quick_refused.to_string()
                    });
                    if hx {
                        let mut html = quick_form(&template);
                        html.push_str(&super::oob_flash_clear());
                        super::fragment_response(html)
                    } else {
                        render(template)
                    }
                }
                Err(response) => super::hx_full_redirect(response),
            }
        }
        Err(e) => super::server_error("quick register failed", &e),
    }
}

/// The quick-register form alone, from a built list page.
fn quick_form(template: &ItemListTemplate) -> String {
    super::fragment(crate::views::staff::items::QuickRegisterTemplate {
        text: template.text.clone(),
        quick_rows: template.quick_rows.clone(),
        quick_error: template.quick_error.clone(),
    })
}

/// The blank create form. New items start active and on sale,
/// at the standard tax rate, routed to the kitchen.
pub async fn new_page(
    State(pool): State<PgPool>,
    session: Session,
    CurrentStaff(staff): CurrentStaff,
) -> Response {
    if let Some(response) = gate(&pool, staff.id).await {
        return response;
    }
    let (branch_id, branches) = crate::session::branch_context(&pool, &session, &staff).await;
    let categories = match load_categories(&pool, branch_id).await {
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
        tax_class: crate::models::tax::CLASS_STANDARD.to_string(),
        printer_target: "kitchen".to_string(),
        highlight: String::new(),
        display_order: "0".to_string(),
        is_sold_out: false,
        is_active: true,
        item_id: None,
        image_path: None,
        window: crate::views::staff::WindowData::default(),
        code_value: String::new(),
        barcode_value: String::new(),
        cost_price_value: String::new(),
        stock_threshold_value: String::new(),
        initial_stock_value: String::new(),
        stock_current_text: None,
        stock_error: None,
        tags: Vec::new(),
        allergens_checked: false,
    };
    render(form_template(
        &staff,
        &categories,
        crate::staff_text::current().msg_new_item,
        "/admin/items".to_string(),
        false,
        values,
        Vec::new(),
        None,
        String::new(),
        None,
        branch_id,
        branches,
        crate::session::staff_text(&session).await,
    ))
}

/// Creates one item, then lands on its edit page.
pub async fn create(
    State(pool): State<PgPool>,
    session: Session,
    CurrentStaff(staff): CurrentStaff,
    Form(form): Form<ItemForm>,
) -> Response {
    if let Some(response) = gate(&pool, staff.id).await {
        return response;
    }
    let (branch_id, branches) = crate::session::branch_context(&pool, &session, &staff).await;
    match catalog_admin::create_item(&pool, branch_id, &form, staff.id).await {
        Ok(id) => {
            audit_tags(&pool, staff.id, id, &[], false, &form).await;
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
            let categories = match load_categories(&pool, branch_id).await {
                Ok(categories) => categories,
                Err(e) => return super::server_error("item screen category load failed", &e),
            };
            render(form_template(
                &staff,
                &categories,
                crate::staff_text::current().msg_new_item,
                "/admin/items".to_string(),
                false,
                FormValues::from(&form),
                errors,
                None,
                String::new(),
                None,
                branch_id,
                branches,
                crate::session::staff_text(&session).await,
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
    if let Some(response) = gate(&pool, staff.id).await {
        return response;
    }
    let stale_message = query
        .stale
        .is_some()
        .then(|| crate::staff_text::current().stale_form.to_string());
    render_edit(
        &pool,
        &staff,
        &session,
        id,
        query.saved.is_some(),
        stale_message,
        None,
        query.stock_error.clone(),
    )
    .await
}

/// Builds the edit form for one item; shared by the
/// edit page itself, the image handlers (which re-render
/// it with an upload refusal in place of a redirect) and
/// the fragment answers.
#[allow(clippy::too_many_arguments)]
#[allow(clippy::result_large_err)]
async fn build_edit(
    pool: &PgPool,
    staff: &StaffIdentity,
    session: &Session,
    id: i64,
    saved: bool,
    stale_message: Option<String>,
    image_error: Option<String>,
    stock_error: Option<String>,
) -> Result<crate::views::staff::items::ItemEditTemplate, Response> {
    let (branch_id, branches) = crate::session::branch_context(pool, session, staff).await;
    let categories = match load_categories(pool, branch_id).await {
        Ok(categories) => categories,
        Err(e) => return Err(super::server_error("item screen category load failed", &e)),
    };
    let item = match menu_repository::find_item(pool, id).await {
        // An item of another branch reads as absent (W1).
        Ok(Some(item)) if item.branch_id == branch_id => item,
        Ok(_) => return Err(super::not_found()),
        Err(e) => return Err(super::server_error("item load failed", &e)),
    };
    // A fresh form ticket for every render of the edit
    // form (docs/LOCKING_INVENTORY.md).
    let form_ticket =
        form_ticket_service::issue(session, &item_scope(id), item.updated_at.timestamp_micros())
            .await;
    let window = crate::views::staff::WindowData::from_window(&item.window());
    let values = FormValues {
        category_id: item.category_id.to_string(),
        image_path: item.image_path,
        name: item.name,
        name_en: item.name_en.unwrap_or_default(),
        description: item.description.unwrap_or_default(),
        description_en: item.description_en.unwrap_or_default(),
        price_yen: item.price_yen.to_string(),
        tax_class: item.tax_class.clone(),
        printer_target: item.printer_target,
        highlight: item.highlight,
        display_order: item.display_order.to_string(),
        is_sold_out: item.is_sold_out,
        is_active: item.is_active,
        item_id: Some(id),
        window,
        code_value: item.code.clone().unwrap_or_default(),
        barcode_value: item.barcode.clone().unwrap_or_default(),
        cost_price_value: item
            .cost_price_yen
            .map(|cost| cost.to_string())
            .unwrap_or_default(),
        stock_threshold_value: item
            .low_stock_threshold
            .map(|threshold| threshold.to_string())
            .unwrap_or_default(),
        initial_stock_value: String::new(),
        stock_current_text: Some(match item.stock_quantity {
            Some(quantity) => quantity.to_string(),
            None => crate::staff_text::current().msg_not_tracked.to_string(),
        }),
        stock_error,
        tags: item.diet_tags.clone(),
        allergens_checked: item.allergens_checked,
    };
    Ok(form_template(
        staff,
        &categories,
        crate::staff_text::current().msg_edit_item,
        format!("/admin/items/{id}"),
        saved,
        values,
        Vec::new(),
        image_error,
        form_ticket,
        stale_message,
        branch_id,
        branches,
        crate::session::staff_text(session).await,
    ))
}

/// Renders the edit form for one item (the full page).
#[allow(clippy::too_many_arguments)]
async fn render_edit(
    pool: &PgPool,
    staff: &StaffIdentity,
    session: &Session,
    id: i64,
    saved: bool,
    stale_message: Option<String>,
    image_error: Option<String>,
    stock_error: Option<String>,
) -> Response {
    match build_edit(
        pool,
        staff,
        session,
        id,
        saved,
        stale_message,
        image_error,
        stock_error,
    )
    .await
    {
        Ok(template) => render(template),
        Err(response) => response,
    }
}

/// The HX answer for the item save: the rebuilt form
/// region (carrying the fresh form ticket), plus an
/// optional out-of-band flash.
fn edit_form_answer(
    template: &crate::views::staff::items::ItemEditTemplate,
    flash: Option<String>,
) -> Response {
    let mut html = super::fragment(crate::views::staff::items::ItemFormTemplate::from_edit(
        template,
    ));
    html.push_str(&flash.map_or_else(super::oob_flash_clear, |message| {
        super::oob_flash(&message, false)
    }));
    super::fragment_response(html)
}

/// The HX answer for the editor's image actions: the
/// rebuilt image block, plus an optional out-of-band
/// flash.
async fn image_block_answer(
    pool: &PgPool,
    branch_id: i64,
    id: i64,
    image_error: Option<String>,
    flash: Option<String>,
) -> Response {
    let item = match menu_repository::find_item(pool, id).await {
        Ok(Some(item)) if item.branch_id == branch_id => item,
        Ok(_) => return super::not_found(),
        Err(e) => return super::server_error("item load failed", &e),
    };
    let mut html = super::fragment(crate::views::staff::items::ItemImageBlockTemplate {
        text: crate::staff_text::current(),
        item_id: id,
        image_error,
        image_thumb: item
            .image_path
            .as_deref()
            .map(crate::image_paths::thumb_path),
    });
    html.push_str(&flash.map_or_else(super::oob_flash_clear, |message| {
        super::oob_flash(&message, false)
    }));
    super::fragment_response(html)
}

/// The HX answer for a stock adjustment made from the
/// edit page: the rebuilt stock block (fresh count, or
/// the refusal in place of it), plus an optional
/// out-of-band flash.
async fn stock_block_answer(
    pool: &PgPool,
    branch_id: i64,
    id: i64,
    refused: Option<(String, StockTyped)>,
    flash: Option<String>,
) -> Response {
    let (stock_error, stock_typed) = match refused {
        Some((message, typed)) => (Some(message), typed),
        None => (None, StockTyped::default()),
    };
    let item = match menu_repository::find_item(pool, id).await {
        Ok(Some(item)) if item.branch_id == branch_id => item,
        Ok(_) => return super::not_found(),
        Err(e) => return super::server_error("item load failed", &e),
    };
    let mut html = super::fragment(crate::views::staff::items::ItemStockBlockTemplate {
        text: crate::staff_text::current(),
        item_id: id,
        stock_error,
        stock_typed,
        stock_current_text: Some(match item.stock_quantity {
            Some(quantity) => quantity.to_string(),
            None => crate::staff_text::current().msg_not_tracked.to_string(),
        }),
    });
    html.push_str(&flash.map_or_else(super::oob_flash_clear, |message| {
        super::oob_flash(&message, false)
    }));
    super::fragment_response(html)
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
    headers: axum::http::HeaderMap,
    Path(id): Path<i64>,
    mut multipart: Multipart,
) -> Response {
    let hx = super::is_hx(&headers);
    if let Some(response) = gate(&pool, staff.id).await {
        return response;
    }
    let (branch_id, _branches) = crate::session::branch_context(&pool, &session, &staff).await;
    let item = match menu_repository::find_item(&pool, id).await {
        Ok(Some(item)) if item.branch_id == branch_id => item,
        Ok(_) => return super::not_found(),
        Err(e) => return super::server_error("image upload load failed", &e),
    };
    let mut upload: Option<(Option<String>, Vec<u8>)> = None;
    // Why nothing usable arrived: no file chosen, a file over the
    // size limit, or an upload cut off on the way.
    let mut problem = crate::staff_text::current().msg_image_file_required;
    loop {
        match multipart.next_field().await {
            Ok(Some(mut field)) => {
                if field.name() == Some("image") {
                    let name = field.file_name().map(str::to_string);
                    match super::content::read_image_field(&mut field).await {
                        Ok(Some(bytes)) if !bytes.is_empty() => upload = Some((name, bytes)),
                        Ok(Some(_)) => {}
                        Ok(None) => problem = crate::staff_text::current().shop_map_too_large,
                        Err(e) => {
                            tracing::warn!("image field read failed: {e}");
                            problem = crate::staff_text::current().shop_map_store_failed;
                            break;
                        }
                    }
                }
            }
            Ok(None) => break,
            Err(e) => {
                tracing::warn!("multipart read failed: {e}");
                problem = crate::staff_text::current().shop_map_store_failed;
                break;
            }
        }
    }
    let Some((original_name, bytes)) = upload else {
        if hx {
            return image_block_answer(&pool, branch_id, id, Some(problem.to_string()), None).await;
        }
        return render_edit(
            &pool,
            &staff,
            &session,
            id,
            false,
            None,
            Some(problem.to_string()),
            None,
        )
        .await;
    };
    match image_upload::store_image(original_name.as_deref(), &bytes).await {
        Ok(stored) => {
            match menu_repository::update_item_image(
                &pool,
                branch_id,
                id,
                Some(&stored.path),
                staff.id,
            )
            .await
            {
                // The person's own photo must not make their open
                // form stale.
                Ok(Some((before, after))) => {
                    form_ticket_service::restamp(&session, &item_scope(id), before, after).await;
                }
                Ok(None) => {
                    image_upload::delete_stored_image(&stored.path);
                    return super::not_found();
                }
                Err(e) => {
                    image_upload::delete_stored_image(&stored.path);
                    return super::server_error("image attach failed", &e);
                }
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
            if hx {
                return image_block_answer(
                    &pool,
                    branch_id,
                    id,
                    None,
                    Some(
                        crate::session::staff_text(&session)
                            .await
                            .cat_saved
                            .to_string(),
                    ),
                )
                .await;
            }
            Redirect::to(&format!("/admin/items/{id}/edit?saved=1")).into_response()
        }
        Err(UploadError::Refused(message)) => {
            if hx {
                image_block_answer(&pool, branch_id, id, Some(message), None).await
            } else {
                render_edit(
                    &pool,
                    &staff,
                    &session,
                    id,
                    false,
                    None,
                    Some(message),
                    None,
                )
                .await
            }
        }
        Err(UploadError::Internal) => {
            if hx {
                image_block_answer(
                    &pool,
                    branch_id,
                    id,
                    Some(
                        crate::staff_text::current()
                            .shop_map_store_failed
                            .to_string(),
                    ),
                    None,
                )
                .await
            } else {
                render_edit(
                    &pool,
                    &staff,
                    &session,
                    id,
                    false,
                    None,
                    Some(
                        crate::staff_text::current()
                            .shop_map_store_failed
                            .to_string(),
                    ),
                    None,
                )
                .await
            }
        }
    }
}

/// Removes one item's image: clears the path and deletes
/// the stored file and its derivatives.
pub async fn remove_image(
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
    let (branch_id, _branches) = crate::session::branch_context(&pool, &session, &staff).await;
    let item = match menu_repository::find_item(&pool, id).await {
        Ok(Some(item)) if item.branch_id == branch_id => item,
        Ok(_) => return super::not_found(),
        Err(e) => return super::server_error("image remove load failed", &e),
    };
    match menu_repository::update_item_image(&pool, branch_id, id, None, staff.id).await {
        Ok(Some((before, after))) => {
            form_ticket_service::restamp(&session, &item_scope(id), before, after).await;
        }
        Ok(None) => return super::not_found(),
        Err(e) => return super::server_error("image remove failed", &e),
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
    if hx {
        return image_block_answer(
            &pool,
            branch_id,
            id,
            None,
            Some(
                crate::session::staff_text(&session)
                    .await
                    .cat_saved
                    .to_string(),
            ),
        )
        .await;
    }
    Redirect::to(&format!("/admin/items/{id}/edit?saved=1")).into_response()
}

/// Saves one item, back to its own edit page.
pub async fn update(
    State(pool): State<PgPool>,
    CurrentStaff(staff): CurrentStaff,
    session: Session,
    headers: axum::http::HeaderMap,
    Path(id): Path<i64>,
    Form(form): Form<ItemForm>,
) -> Response {
    let hx = super::is_hx(&headers);
    if let Some(response) = gate(&pool, staff.id).await {
        return response;
    }
    // Spend the form ticket before anything else
    // (docs/LOCKING_INVENTORY.md): a submit without a
    // valid ticket was not rendered from the current
    // record, so it is refused as stale.
    let expected = form_ticket_service::consume(&session, &item_scope(id), &form.form_ticket).await;
    let (branch_id, branches) = crate::session::branch_context(&pool, &session, &staff).await;
    let before = menu_repository::find_item_in_branch(&pool, branch_id, id)
        .await
        .ok()
        .flatten()
        .map(|item| (item.diet_tags, item.allergens_checked));
    let saved = match expected {
        Some(expected) => {
            catalog_admin::update_item(&pool, branch_id, id, &form, staff.id, Some(expected)).await
        }
        None => Err(form_ticket_service::stale_conflict()),
    };
    match saved {
        Ok(()) => {
            if let Some((tags, checked)) = before {
                audit_tags(&pool, staff.id, id, &tags, checked, &form).await;
            }
            super::audit(
                &pool,
                Some(staff.id),
                "menu_item.update",
                Some("menu_item"),
                Some(id),
                Some(form.name.trim()),
            )
            .await;
            if hx {
                return match build_edit(&pool, &staff, &session, id, false, None, None, None).await
                {
                    Ok(template) => edit_form_answer(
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
            Redirect::to(&format!("/admin/items/{id}/edit?saved=1")).into_response()
        }
        Err(AppError::NotFound) => super::not_found(),
        Err(error) => {
            // A refusal keeps everything typed: field errors, or
            // the explanation that the record moved, with what is
            // saved now beside each field that differs.
            let (mut errors, stale_message) = match form_ticket_service::refused_form(error) {
                Ok(refused) => refused,
                Err(e) => return super::server_error("item update failed", &e),
            };
            let categories = match load_categories(&pool, branch_id).await {
                Ok(categories) => categories,
                Err(e) => return super::server_error("item screen category load failed", &e),
            };
            let item = match menu_repository::find_item_in_branch(&pool, branch_id, id).await {
                Ok(Some(item)) => item,
                Ok(None) => return super::not_found(),
                Err(e) => return super::server_error("item load failed", &e),
            };
            if stale_message.is_some() {
                errors.extend(saved_now_notes(&form, &item, &categories));
            }
            let mut values = FormValues::from(&form);
            values.item_id = Some(id);
            values.image_path = item.image_path.clone();
            values.stock_current_text = Some(match item.stock_quantity {
                Some(quantity) => quantity.to_string(),
                None => crate::staff_text::current().msg_not_tracked.to_string(),
            });
            // The spent ticket is gone; the re-rendered form
            // carries a fresh one.
            let form_ticket = form_ticket_service::issue(
                &session,
                &item_scope(id),
                form_ticket_service::redraw_stamp(
                    expected,
                    stale_message.is_some(),
                    item.updated_at,
                ),
            )
            .await;
            let mut template = form_template(
                &staff,
                &categories,
                crate::staff_text::current().msg_edit_item,
                format!("/admin/items/{id}"),
                false,
                values,
                errors,
                None,
                form_ticket,
                stale_message,
                branch_id,
                branches,
                crate::session::staff_text(&session).await,
            );
            // The price question compares with the price on
            // record, not with the one typed before the refusal.
            template.original_price = item.price_yen.to_string();
            if hx {
                edit_form_answer(&template, None)
            } else {
                render(template)
            }
        }
    }
}

/// What the record holds now, under each field where a refused
/// stale form differs from it: the person sees what the other
/// change was before replacing it.
fn saved_now_notes(
    form: &ItemForm,
    item: &crate::models::menu::MenuItem,
    categories: &[MenuCategory],
) -> Vec<FieldError> {
    let text = crate::staff_text::current();
    let number = |value: Option<i64>| value.map(|n| n.to_string()).unwrap_or_default();
    let same_number = |typed: &str, stored: &str| {
        crate::validation::whole_number(typed).map(|n| n.to_string()) == Some(stored.to_string())
    };
    let on_off = |on: bool| -> String {
        let word = if on {
            text.stale_box_on
        } else {
            text.stale_box_off
        };
        word.to_string()
    };
    let stored_category = categories
        .iter()
        .find(|category| category.id == item.category_id)
        .map(|category| category.name.clone())
        .unwrap_or_default();
    let mut notes = Vec::new();
    let mut note = |field: &'static str, differs: bool, now: String| {
        if differs {
            let now = if now.trim().is_empty() {
                text.stale_blank.to_string()
            } else {
                now
            };
            notes.push(FieldError::new(
                field,
                &text.fill1(text.stale_saved_now, now),
            ));
        }
    };
    note(
        "category_id",
        form.category_id.trim() != item.category_id.to_string(),
        stored_category,
    );
    for (field, typed, now) in [
        ("name", &form.name, Some(&item.name)),
        ("name_en", &form.name_en, item.name_en.as_ref()),
        ("description", &form.description, item.description.as_ref()),
        (
            "description_en",
            &form.description_en,
            item.description_en.as_ref(),
        ),
        ("code", &form.code, item.code.as_ref()),
        ("barcode", &form.barcode, item.barcode.as_ref()),
    ] {
        let now = now.map(String::as_str).unwrap_or_default();
        // A browser sends line breaks as CRLF.
        let differs = typed.replace("\r\n", "\n").trim() != now.replace("\r\n", "\n").trim();
        note(field, differs, now.to_string());
    }
    for (field, typed, now) in [
        ("price_yen", &form.price_yen, item.price_yen.to_string()),
        (
            "cost_price_yen",
            &form.cost_price_yen,
            number(item.cost_price_yen),
        ),
        (
            "low_stock_threshold",
            &form.low_stock_threshold,
            number(item.low_stock_threshold),
        ),
        (
            "display_order",
            &form.display_order,
            item.display_order.to_string(),
        ),
    ] {
        let differs = typed.trim() != now && !same_number(typed, &now);
        note(field, differs, now);
    }
    note(
        "tax_class",
        crate::models::tax::parse_class(&form.tax_class) != Some(item.tax_class.as_str()),
        if item.tax_class == crate::models::tax::CLASS_REDUCED {
            text.tax_class_reduced
        } else {
            text.tax_class_standard
        }
        .to_string(),
    );
    note(
        "printer_target",
        form.printer_target.trim() != item.printer_target,
        text.print_target_label(&item.printer_target).to_string(),
    );
    note(
        "is_sold_out",
        form.is_sold_out.is_some() != item.is_sold_out,
        on_off(item.is_sold_out),
    );
    note(
        "is_active",
        form.is_active.is_some() != item.is_active,
        on_off(item.is_active),
    );
    notes
}

/// The sold-out quick toggle: flips the flag and returns to
/// the list, still filtered to the item's category (the
/// back-office list rule).
/// The HX answer for a row action: the rebuilt row; a refused
/// stock change shows its message on the row and keeps what was
/// typed.
async fn row_answer(
    pool: &PgPool,
    session: &Session,
    branch_id: i64,
    id: i64,
    refused: Option<crate::views::staff::items::StockRefused>,
) -> Response {
    let categories = match load_categories(pool, branch_id).await {
        Ok(categories) => categories,
        Err(e) => return super::server_error("item screen category load failed", &e),
    };
    let category_colors: std::collections::HashMap<i64, usize> = categories
        .iter()
        .enumerate()
        .map(|(rank, category)| (category.id, category.effective_color(rank)))
        .collect();
    let text = crate::session::staff_text(session).await;
    let mut row = match menu_repository::find_item_list_row(pool, branch_id, id).await {
        Ok(Some(row)) => item_row(row, &category_colors, &text),
        Ok(None) => return super::not_found(),
        Err(e) => return super::server_error("item row load failed", &e),
    };
    row.stock_refused = refused;
    let mut html = super::fragment(crate::views::staff::items::ItemRowTemplate {
        text: text.clone(),
        low_label: text.menu_stock_badge_low.to_string(),
        row,
    });
    // A message from an earlier action never outlives it.
    html.push_str(&super::oob_flash_clear());
    super::fragment_response(html)
}

pub async fn toggle_sold_out(
    State(pool): State<PgPool>,
    session: Session,
    CurrentStaff(staff): CurrentStaff,
    headers: axum::http::HeaderMap,
    Path(id): Path<i64>,
    Form(form): Form<SoldOutForm>,
) -> Response {
    if let Some(response) = gate(&pool, staff.id).await {
        return response;
    }
    let (branch_id, _branches) = crate::session::branch_context(&pool, &session, &staff).await;
    let item = match menu_repository::find_item(&pool, id).await {
        Ok(Some(item)) if item.branch_id == branch_id => item,
        Ok(_) => return super::not_found(),
        Err(e) => return super::server_error("sold-out toggle load failed", &e),
    };
    let sold_out = form.sold_out == "true";
    if let Err(e) =
        menu_repository::set_item_sold_out(&pool, branch_id, id, sold_out, staff.id).await
    {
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
    if super::is_hx(&headers) {
        row_answer(&pool, &session, branch_id, id, None).await
    } else {
        Redirect::to(&format!("/admin/items?category={}", item.category_id)).into_response()
    }
}

/// The stock adjustment form (W6), posted by the items
/// list row and by the editor's stock section.
#[derive(Deserialize)]
pub struct StockAdjustForm {
    /// set | add | subtract | waste | stop.
    pub action: String,
    /// The set level, or the units to add or remove;
    /// blank reads as 0 (Stop ignores it).
    #[serde(default)]
    pub quantity: String,
    /// The required reason: it lands in the stock
    /// ledger's note and the audit detail.
    #[serde(default)]
    pub reason: String,
    /// "edit" when the editor's stock form posted: the
    /// redirect returns there instead of the list.
    #[serde(default)]
    pub from: String,
}

/// Answers a refused stock change where the person is looking:
/// on the list row or in the editor's stock section, with the
/// action, quantity and reason still filled in. Without htmx the
/// message rides the redirect back.
async fn stock_refusal(
    pool: &PgPool,
    session: &Session,
    branch_id: i64,
    id: i64,
    hx: bool,
    form: &StockAdjustForm,
    message: &str,
) -> Response {
    let from_edit = form.from == "edit";
    if !hx {
        let encoded = super::urlencoding_component(message);
        return if from_edit {
            Redirect::to(&format!("/admin/items/{id}/edit?stock_error={encoded}")).into_response()
        } else {
            Redirect::to(&format!("/admin/items?error={encoded}")).into_response()
        };
    }
    let typed = StockTyped {
        action: form.action.clone(),
        quantity: form.quantity.clone(),
        reason: form.reason.clone(),
    };
    if from_edit {
        stock_block_answer(
            pool,
            branch_id,
            id,
            Some((message.to_string(), typed)),
            None,
        )
        .await
    } else {
        let refused = crate::views::staff::items::StockRefused {
            message: message.to_string(),
            typed,
        };
        row_answer(pool, session, branch_id, id, Some(refused)).await
    }
}

/// POST /admin/items/{id}/stock — one manual stock
/// adjustment (W6, workbook STOCK section 5): the menu
/// gate, the session branch, the ledger movement and
/// the audit row in one service call. A refusal answers
/// where the form is, with everything typed kept.
pub async fn adjust_stock(
    State(pool): State<PgPool>,
    session: Session,
    CurrentStaff(staff): CurrentStaff,
    headers: axum::http::HeaderMap,
    Path(id): Path<i64>,
    Form(form): Form<StockAdjustForm>,
) -> Response {
    let hx = super::is_hx(&headers);
    if let Some(response) = gate(&pool, staff.id).await {
        return response;
    }
    let (branch_id, _branches) = crate::session::branch_context(&pool, &session, &staff).await;
    let from_edit = form.from == "edit";
    let hx_list = hx && !from_edit;
    let action = match form.action.as_str() {
        "set" => crate::services::stock_admin::StockAction::Set,
        "add" => crate::services::stock_admin::StockAction::Add,
        "subtract" => crate::services::stock_admin::StockAction::Subtract,
        "waste" => crate::services::stock_admin::StockAction::Waste,
        "stop" => crate::services::stock_admin::StockAction::Stop,
        _ => {
            let message = crate::staff_text::current().msg_choose_a_stock_action;
            return stock_refusal(&pool, &session, branch_id, id, hx, &form, message).await;
        }
    };
    let quantity = match form.quantity.trim() {
        // Stop tracking takes no quantity; every other action
        // needs one (a blank "set to" is not zero).
        _ if action == crate::services::stock_admin::StockAction::Stop => 0,
        raw => match crate::validation::whole_number(raw) {
            Some(value) => value,
            None => {
                let message = crate::staff_text::current().msg_quantity_must_be_a_whole;
                return stock_refusal(&pool, &session, branch_id, id, hx, &form, message).await;
            }
        },
    };
    match crate::services::stock_admin::adjust_stock(
        &pool,
        branch_id,
        id,
        staff.id,
        action,
        quantity,
        &form.reason,
    )
    .await
    {
        Ok(adjustment) => {
            // The person's own stock change must not make their
            // open form stale.
            let (before, after) = adjustment.stamps;
            form_ticket_service::restamp(&session, &item_scope(id), before, after).await;
            let reason = form.reason.trim();
            let detail = match action {
                crate::services::stock_admin::StockAction::Set => format!(
                    "set stock to {} — {reason}",
                    adjustment.new_level.unwrap_or_default()
                ),
                crate::services::stock_admin::StockAction::Add => format!(
                    "added {quantity} (stock now {}) — {reason}",
                    adjustment.new_level.unwrap_or_default()
                ),
                crate::services::stock_admin::StockAction::Subtract => format!(
                    "removed {quantity} (stock now {}) — {reason}",
                    adjustment.new_level.unwrap_or_default()
                ),
                crate::services::stock_admin::StockAction::Waste => format!(
                    "wasted {quantity} (stock now {}) — {reason}",
                    adjustment.new_level.unwrap_or_default()
                ),
                crate::services::stock_admin::StockAction::Stop => format!(
                    "stopped tracking (was {}) — {reason}",
                    adjustment.previous_level.unwrap_or_default()
                ),
            };
            super::audit(
                &pool,
                Some(staff.id),
                "menu_item.stock_adjust",
                Some("menu_item"),
                Some(id),
                Some(&detail),
            )
            .await;
            if from_edit {
                if hx {
                    stock_block_answer(
                        &pool,
                        branch_id,
                        id,
                        None,
                        Some(
                            crate::session::staff_text(&session)
                                .await
                                .cat_saved
                                .to_string(),
                        ),
                    )
                    .await
                } else {
                    Redirect::to(&format!("/admin/items/{id}/edit?saved=1")).into_response()
                }
            } else if hx_list {
                row_answer(&pool, &session, branch_id, id, None).await
            } else {
                Redirect::to("/admin/items").into_response()
            }
        }
        Err(AppError::Conflict(message)) => {
            stock_refusal(&pool, &session, branch_id, id, hx, &form, &message).await
        }
        Err(AppError::NotFound) => super::not_found(),
        Err(e) => super::server_error("stock adjustment failed", &e),
    }
}

/// The sold-outs list's query: the outcome of the last save.
#[derive(Deserialize)]
pub struct SoldOutsQuery {
    /// Items changed by the last save.
    pub updated: Option<i64>,
    /// The last save was refused as stale.
    pub stale: Option<String>,
}

/// GET /admin/items/sold-outs — the sold-outs list (UX-M6):
/// every active item, by category, ticked when sold out.
pub async fn sold_outs_page(
    State(pool): State<PgPool>,
    session: Session,
    CurrentStaff(staff): CurrentStaff,
    Query(query): Query<SoldOutsQuery>,
) -> Response {
    if let Some(response) = gate(&pool, staff.id).await {
        return response;
    }
    let (branch_id, branches) = crate::session::branch_context(&pool, &session, &staff).await;
    let text = crate::session::staff_text(&session).await;
    let categories = match menu_repository::list_categories(&pool, branch_id).await {
        Ok(categories) => categories,
        Err(e) => return super::server_error("sold-outs categories load failed", &e),
    };
    let items = match menu_repository::list_active_items(&pool, branch_id).await {
        Ok(items) => items,
        Err(e) => return super::server_error("sold-outs items load failed", &e),
    };
    let groups: Vec<crate::views::staff::items::SoldOutGroup> = categories
        .iter()
        .map(|category| crate::views::staff::items::SoldOutGroup {
            name: category.name.clone(),
            rows: items
                .iter()
                .filter(|item| item.category_id == category.id)
                .map(|item| crate::views::staff::items::SoldOutRow {
                    id: item.id,
                    name: item.name.clone(),
                    sold_out: item.is_sold_out,
                    locked: item.stock_quantity == Some(0),
                })
                .collect(),
        })
        .filter(|group| !group.rows.is_empty())
        .collect();
    let updated_text = query
        .updated
        .map(|n| text.fill(text.soldouts_updated, &n.to_string()));
    let stale_text = query
        .stale
        .as_ref()
        .map(|_| text.soldouts_stale.to_string());
    render(crate::views::staff::items::SoldOutsTemplate {
        asset_version: crate::asset_fingerprint().to_string(),
        can_counter_entry: staff.has_permission(crate::models::staff::PERMISSION_ORDER_UPDATE),
        can_settings: staff.has_permission(crate::models::staff::PERMISSION_SETTINGS),
        nav_access: crate::views::staff::NavAccess::from_identity(&staff),
        staff_name: staff.display_name.clone(),
        nav: "items",
        branch_id,
        branches,
        groups,
        updated_text,
        stale_text,
        text,
    })
}

/// POST /admin/items/sold-outs — saves the list (UX-M6).
/// Each row posts `w_<id>` (the flag as loaded) and, when
/// ticked, `s_<id>`. Only the rows whose tick changed are
/// written, in one transaction; each change is audited like
/// the single toggle.
pub async fn sold_outs_save(
    State(pool): State<PgPool>,
    session: Session,
    CurrentStaff(staff): CurrentStaff,
    Form(form): Form<HashMap<String, String>>,
) -> Response {
    if let Some(response) = gate(&pool, staff.id).await {
        return response;
    }
    let (branch_id, _) = crate::session::branch_context(&pool, &session, &staff).await;
    let mut changes: Vec<(i64, bool, bool)> = Vec::new();
    for (key, value) in &form {
        let Some(id) = key
            .strip_prefix("w_")
            .and_then(|raw| raw.parse::<i64>().ok())
        else {
            continue;
        };
        let loaded = value == "1";
        let wanted = form.contains_key(&format!("s_{id}"));
        if loaded != wanted {
            changes.push((id, loaded, wanted));
        }
    }
    changes.sort_by_key(|(id, _, _)| *id);
    if changes.is_empty() {
        return Redirect::to("/admin/items/sold-outs?updated=0").into_response();
    }
    match menu_repository::save_sold_outs(&pool, branch_id, &changes, staff.id).await {
        Ok(menu_repository::SoldOutsSave::Saved(saved)) => {
            for (id, sold_out) in &saved {
                super::audit(
                    &pool,
                    Some(staff.id),
                    "menu_item.sold_out",
                    Some("menu_item"),
                    Some(*id),
                    Some(if *sold_out {
                        "sold out"
                    } else {
                        "back on sale"
                    }),
                )
                .await;
            }
            Redirect::to(&format!("/admin/items/sold-outs?updated={}", saved.len())).into_response()
        }
        Ok(menu_repository::SoldOutsSave::UnknownItem) => super::not_found(),
        Ok(menu_repository::SoldOutsSave::Stale) => {
            Redirect::to("/admin/items/sold-outs?stale=1").into_response()
        }
        Err(e) => super::server_error("sold-outs save failed", &e),
    }
}
