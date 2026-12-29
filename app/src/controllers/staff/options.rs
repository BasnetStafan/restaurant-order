//! Staff option screens (Phase D): the registry
//! (/admin/options — groups and values, registered once)
//! and an item's attachment page
//! (/admin/items/{id}/options — attach/detach + order).
//! Every mutation redirects back to the same page (PRG);
//! refusals re-render the page with the reason.

use axum::Form;
use axum::extract::{Path, Query, State};
use axum::response::{IntoResponse, Redirect, Response};
use serde::Deserialize;
use sqlx::PgPool;
use tower_sessions::Session;

use crate::controllers::render;
use crate::error::AppError;
use crate::models::staff::StaffIdentity;
use crate::pricing::display_price;
use crate::repositories::{menu_repository, options_repository};
use crate::services::form_ticket_service;
use crate::services::options_admin::{
    self, AttachForm, AttachmentOrderForm, AttachmentRequiredForm, OptionGroupForm,
    OptionValueEditForm, OptionValueForm,
};
use crate::session::CurrentStaff;
use crate::validation::FieldError;
use crate::views::staff::jst_text;
use crate::views::staff::options::{
    AttachedView, ItemOptionsTemplate, OptionGroupEditTemplate, OptionRegistryTemplate, PickerView,
    RegistryRow, ValueView,
};

/// The ?saved=1 flag the PRG redirects carry.
#[derive(Debug, Deserialize)]
pub struct SavedQuery {
    /// Present after a successful save redirect.
    pub saved: Option<String>,
    /// Present as "?stale=1" after a refused stale save
    /// (the form-ticket guard): the page explains.
    pub stale: Option<String>,
}

/// The form-ticket scope for one option group's edit
/// form (docs/LOCKING_INVENTORY.md).
fn group_scope(id: i64) -> String {
    format!("option_group:{id}")
}

/// Mints a fresh ticket for one group's edit form from
/// its current stamp.
async fn fresh_ticket(pool: &PgPool, session: &Session, id: i64) -> String {
    match options_repository::find_group(pool, id).await {
        Ok(Some(group)) => {
            form_ticket_service::issue(
                session,
                &group_scope(id),
                group.updated_at.timestamp_micros(),
            )
            .await
        }
        Ok(None) => String::new(),
        Err(e) => {
            // Not silent (CR-30): the form renders
            // ticketless and its save will be refused as
            // stale; this log is the only place that
            // story is visible.
            tracing::error!("option group form-ticket stamp read failed for group {id}: {e}");
            String::new()
        }
    }
}

/// Formats one price delta the staff way: "+￥100",
/// "−￥100", "±0".
fn delta_text(delta: i64) -> String {
    if delta > 0 {
        format!("+{}", display_price(delta))
    } else if delta < 0 {
        format!("−{}", display_price(-delta))
    } else {
        "±0".to_string()
    }
}

/// One group's values as one summary line, from the
/// batch-loaded rows (D8).
fn values_summary(rows: &[(i64, String, i64)], group_id: i64) -> String {
    rows.iter()
        .filter(|(gid, _, _)| *gid == group_id)
        .map(|(_, name, delta)| format!("{} {}", name, delta_text(*delta)))
        .collect::<Vec<_>>()
        .join(" · ")
}

// ---------------------------------------------------------------------
// The registry.

/// Renders the registry list.
async fn render_registry(
    pool: &PgPool,
    staff: &StaffIdentity,
    session: &Session,
    message: Option<String>,
) -> Response {
    match build_registry(pool, staff, session, message, None).await {
        Ok(template) => render(template),
        Err(response) => response,
    }
}

/// The registry list with the HTMX build's name filter
/// applied (in memory: the registry is small).
#[allow(clippy::result_large_err)]
async fn build_registry(
    pool: &PgPool,
    staff: &StaffIdentity,
    session: &Session,
    message: Option<String>,
    filter: Option<&str>,
) -> Result<crate::views::staff::options::OptionRegistryTemplate, Response> {
    let (branch_id, branches) = crate::session::branch_context(pool, session, staff).await;
    let groups = match options_repository::list_groups(pool).await {
        Ok(groups) => groups,
        Err(e) => return Err(super::server_error("option registry load failed", &e)),
    };
    // Attachment counts and value summaries arrive in one
    // query each (D8; was two queries per group).
    let counts: std::collections::HashMap<i64, i64> =
        match options_repository::attachment_counts(pool).await {
            Ok(rows) => rows.into_iter().collect(),
            Err(e) => return Err(super::server_error("option registry load failed", &e)),
        };
    let summaries = match options_repository::all_value_summaries(pool).await {
        Ok(rows) => rows,
        Err(e) => return Err(super::server_error("option registry load failed", &e)),
    };
    let mut rows = Vec::new();
    for group in groups {
        rows.push(RegistryRow {
            updated_text: jst_text(group.updated_at),
            rules_label: if group.is_multi() {
                let mut label = crate::staff_text::current().msg_multi.to_string();
                if let (Some(min), Some(max)) = (group.min_select, group.max_select) {
                    label.push_str(&format!(" {min}\u{2013}{max}"));
                } else if let Some(min) = group.min_select {
                    label.push_str(&format!(" {min}+"));
                } else if let Some(max) = group.max_select {
                    label.push_str(&format!(" \u{2264}{max}"));
                }
                label
            } else {
                crate::staff_text::current().msg_single.to_string()
            },
            values_summary: values_summary(&summaries, group.id),
            attachment_count: *counts.get(&group.id).unwrap_or(&0),
            name_en: group.name_en.clone().unwrap_or_else(|| "-".to_string()),
            id: group.id,
            name: group.name.clone(),
        });
    }
    let search_value = filter.unwrap_or_default().to_string();
    if let Some(term) = filter {
        let needle = term.to_lowercase();
        rows.retain(|row| {
            row.name.to_lowercase().contains(&needle)
                || row.name_en.to_lowercase().contains(&needle)
        });
    }
    Ok(OptionRegistryTemplate {
        asset_version: crate::asset_fingerprint().to_string(),
        text: crate::session::staff_text(session).await,
        staff_name: staff.display_name.clone(),
        can_counter_entry: staff.has_permission(crate::models::staff::PERMISSION_ORDER_UPDATE),
        can_settings: staff.has_permission(crate::models::staff::PERMISSION_SETTINGS),
        nav_access: crate::views::staff::NavAccess::from_identity(staff),
        nav: "options",
        branch_id,
        branches,
        rows,
        message,
        search_value,
    })
}

/// GET /admin/options — the registry list.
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

/// Query of the registry list (HTMX build): the name
/// filter text.
#[derive(serde::Deserialize)]
pub struct RegistryQuery {
    /// Filter text matched against group names.
    pub q: Option<String>,
}

pub async fn registry_list(
    State(pool): State<PgPool>,
    session: Session,
    CurrentStaff(staff): CurrentStaff,
    headers: axum::http::HeaderMap,
    Query(query): Query<RegistryQuery>,
) -> Response {
    if let Some(response) = gate(&pool, staff.id).await {
        return response;
    }
    let filter = query
        .q
        .as_deref()
        .map(str::trim)
        .filter(|term| !term.is_empty());
    match build_registry(&pool, &staff, &session, None, filter).await {
        Ok(template) => {
            if super::is_hx(&headers) {
                let crate::views::staff::options::OptionRegistryTemplate { rows, text, .. } =
                    template;
                super::fragment_response(super::fragment(
                    crate::views::staff::options::OptionsRowsTemplate { text, rows },
                ))
            } else {
                render(template)
            }
        }
        Err(response) => super::hx_full_redirect(response),
    }
}

/// Builds the group editor (shared by new/edit/refusals).
#[allow(clippy::too_many_arguments)]
/// The selection-rule field values for the group form
/// (W5): echoed from the record or the rejected post.
struct RulesEcho {
    /// "single" or "multi".
    kind: String,
    /// Minimum picks, as text (blank = unset).
    min_select: String,
    /// Maximum picks, as text (blank = unset).
    max_select: String,
}

impl RulesEcho {
    /// From a stored group.
    fn from_group(group: &crate::models::options::OptionGroup) -> Self {
        Self {
            kind: group.selection_kind.clone(),
            min_select: group.min_select.map(|v| v.to_string()).unwrap_or_default(),
            max_select: group.max_select.map(|v| v.to_string()).unwrap_or_default(),
        }
    }

    /// From a submitted group form.
    fn from_form(form: &OptionGroupForm) -> Self {
        Self {
            kind: if form.selection_kind.trim().is_empty() {
                "single".to_string()
            } else {
                form.selection_kind.clone()
            },
            min_select: form.min_select.clone(),
            max_select: form.max_select.clone(),
        }
    }
}

#[allow(clippy::too_many_arguments)]
async fn group_edit_template(
    pool: &PgPool,
    staff: &StaffIdentity,
    session: &Session,
    group_id: Option<i64>,
    name: String,
    name_en: String,
    saved: bool,
    message: Option<String>,
    errors: Vec<FieldError>,
    rules: RulesEcho,
    form_ticket: String,
) -> OptionGroupEditTemplate {
    let values = match group_id {
        Some(id) => options_repository::list_values(pool, id, false)
            .await
            .unwrap_or_default()
            .into_iter()
            .map(|value| ValueView {
                id: value.id,
                name: value.name,
                name_en: value.name_en.unwrap_or_default(),
                price_delta: value.price_delta_yen.to_string(),
                display_order: value.display_order.to_string(),
                is_active: value.is_active,
                stamp: value.updated_at.timestamp_micros(),
                errors: Vec::new(),
            })
            .collect(),
        None => Vec::new(),
    };
    let (branch_id, branches) = crate::session::branch_context(pool, session, staff).await;
    OptionGroupEditTemplate {
        asset_version: crate::asset_fingerprint().to_string(),
        text: crate::session::staff_text(session).await,
        staff_name: staff.display_name.clone(),
        can_counter_entry: staff.has_permission(crate::models::staff::PERMISSION_ORDER_UPDATE),
        can_settings: staff.has_permission(crate::models::staff::PERMISSION_SETTINGS),
        nav_access: crate::views::staff::NavAccess::from_identity(staff),
        nav: "options",
        branch_id,
        branches,
        heading: if group_id.is_some() {
            crate::staff_text::current().msg_edit_option_group
        } else {
            crate::staff_text::current().msg_new_option_group
        }
        .to_string(),
        action: match group_id {
            Some(id) => format!("/admin/options/{id}"),
            None => "/admin/options".to_string(),
        },
        saved,
        name,
        name_en,
        group_id,
        values,
        message,
        delete_action: group_id.map(|id| format!("/admin/options/{id}/delete")),
        errors,
        value_name: String::new(),
        value_name_en: String::new(),
        value_price_delta: String::new(),
        value_display_order: String::new(),
        form_ticket,
        kind_single: rules.kind != "multi",
        kind_multi: rules.kind == "multi",
        min_select: rules.min_select,
        max_select: rules.max_select,
    }
}

/// GET /admin/options/new — the blank group form.
pub async fn registry_new_page(
    State(pool): State<PgPool>,
    session: Session,
    CurrentStaff(staff): CurrentStaff,
) -> Response {
    if let Some(response) = gate(&pool, staff.id).await {
        return response;
    }
    let (branch_id, branches) = crate::session::branch_context(&pool, &session, &staff).await;
    render(OptionGroupEditTemplate {
        asset_version: crate::asset_fingerprint().to_string(),
        text: crate::session::staff_text(&session).await,
        staff_name: staff.display_name.clone(),
        can_counter_entry: staff.has_permission(crate::models::staff::PERMISSION_ORDER_UPDATE),
        can_settings: staff.has_permission(crate::models::staff::PERMISSION_SETTINGS),
        nav_access: crate::views::staff::NavAccess::from_identity(&staff),
        nav: "options",
        branch_id,
        branches,
        heading: crate::staff_text::current()
            .msg_new_option_group
            .to_string(),
        action: "/admin/options".to_string(),
        saved: false,
        name: String::new(),
        value_name: String::new(),
        value_name_en: String::new(),
        value_price_delta: String::new(),
        value_display_order: String::new(),
        name_en: String::new(),
        group_id: None,
        values: Vec::new(),
        message: None,
        delete_action: None,
        errors: Vec::new(),
        form_ticket: String::new(),
        kind_single: true,
        kind_multi: false,
        min_select: String::new(),
        max_select: String::new(),
    })
}

/// POST /admin/options — creates a registry group.
pub async fn registry_create(
    State(pool): State<PgPool>,
    session: Session,
    CurrentStaff(staff): CurrentStaff,
    Form(form): Form<OptionGroupForm>,
) -> Response {
    if let Some(response) = gate(&pool, staff.id).await {
        return response;
    }
    let rules = RulesEcho::from_form(&form);
    match options_admin::create_group(&pool, &form, staff.id).await {
        Ok(id) => {
            super::audit(
                &pool,
                Some(staff.id),
                "option_group.create",
                Some("option_group"),
                Some(id),
                Some(form.name.trim()),
            )
            .await;
            Redirect::to(&format!("/admin/options/{id}/edit?saved=1")).into_response()
        }
        Err(AppError::Validation(errors)) => render(
            group_edit_template(
                &pool,
                &staff,
                &session,
                None,
                form.name,
                form.name_en,
                false,
                None,
                errors,
                rules,
                String::new(),
            )
            .await,
        ),
        Err(e) => super::server_error("option group create failed", &e),
    }
}

/// GET /admin/options/{id}/edit — the group editor.
pub async fn registry_edit_page(
    State(pool): State<PgPool>,
    CurrentStaff(staff): CurrentStaff,
    session: Session,
    Path(id): Path<i64>,
    Query(query): Query<SavedQuery>,
) -> Response {
    if let Some(response) = gate(&pool, staff.id).await {
        return response;
    }
    let group = match options_repository::find_group(&pool, id).await {
        Ok(Some(group)) => group,
        Ok(None) => return super::not_found(),
        Err(e) => return super::server_error("option group load failed", &e),
    };
    let form_ticket = form_ticket_service::issue(
        &session,
        &group_scope(id),
        group.updated_at.timestamp_micros(),
    )
    .await;
    let message = query
        .stale
        .is_some()
        .then(|| crate::staff_text::current().stale_form.to_string());
    let rules = RulesEcho::from_group(&group);
    render(
        group_edit_template(
            &pool,
            &staff,
            &session,
            Some(id),
            group.name,
            group.name_en.unwrap_or_default(),
            query.saved.is_some(),
            message,
            Vec::new(),
            rules,
            form_ticket,
        )
        .await,
    )
}

/// POST /admin/options/{id} — renames a registry group.
pub async fn registry_update(
    State(pool): State<PgPool>,
    CurrentStaff(staff): CurrentStaff,
    session: Session,
    headers: axum::http::HeaderMap,
    Path(id): Path<i64>,
    Form(form): Form<OptionGroupForm>,
) -> Response {
    let hx = super::is_hx(&headers);
    if let Some(response) = gate(&pool, staff.id).await {
        return response;
    }
    // Spend the form ticket first
    // (docs/LOCKING_INVENTORY.md).
    let expected =
        form_ticket_service::consume(&session, &group_scope(id), &form.form_ticket).await;
    let rules = RulesEcho::from_form(&form);
    let saved = match expected {
        Some(_) => options_admin::update_group(&pool, id, &form, staff.id, expected).await,
        None => Err(form_ticket_service::stale_conflict()),
    };
    match saved {
        Ok(()) => {
            super::audit(
                &pool,
                Some(staff.id),
                "option_group.update",
                Some("option_group"),
                Some(id),
                Some(form.name.trim()),
            )
            .await;
            if hx {
                match rebuild_group_template(&pool, &staff, &session, id).await {
                    Some(template) => {
                        return form_answer(
                            &template,
                            Some(
                                crate::session::staff_text(&session)
                                    .await
                                    .cat_saved
                                    .to_string(),
                            ),
                        );
                    }
                    None => return super::not_found(),
                }
            }
            Redirect::to(&format!("/admin/options/{id}/edit?saved=1")).into_response()
        }
        Err(AppError::NotFound) => super::not_found(),
        Err(error) => {
            // A refusal keeps everything typed.
            let (mut errors, stale) = match form_ticket_service::refused_form(error) {
                Ok(refused) => refused,
                Err(e) => return super::server_error("option group update failed", &e),
            };
            let group = match options_repository::find_group(&pool, id).await {
                Ok(Some(group)) => group,
                Ok(None) => return super::not_found(),
                Err(e) => return super::server_error("option group load failed", &e),
            };
            if stale.is_some() {
                let now = RulesEcho::from_group(&group);
                let name_en = group.name_en.clone().unwrap_or_default();
                errors.extend(
                    [
                        ("name", &form.name, &group.name),
                        ("name_en", &form.name_en, &name_en),
                        ("min_select", &form.min_select, &now.min_select),
                        ("max_select", &form.max_select, &now.max_select),
                    ]
                    .into_iter()
                    .filter_map(|(field, typed, now)| {
                        form_ticket_service::saved_now_note(field, typed, now)
                    }),
                );
            }
            let form_ticket = form_ticket_service::issue(
                &session,
                &group_scope(id),
                form_ticket_service::redraw_stamp(expected, stale.is_some(), group.updated_at),
            )
            .await;
            let template = group_edit_template(
                &pool,
                &staff,
                &session,
                Some(id),
                form.name,
                form.name_en,
                false,
                stale,
                errors,
                rules,
                form_ticket,
            )
            .await;
            if hx {
                form_answer(&template, None)
            } else {
                render(template)
            }
        }
    }
}

/// POST /admin/options/{id}/delete — deletes a group that
/// no item attaches (the service guards this).
pub async fn registry_delete(
    State(pool): State<PgPool>,
    session: Session,
    CurrentStaff(staff): CurrentStaff,
    Path(id): Path<i64>,
) -> Response {
    if let Some(response) = gate(&pool, staff.id).await {
        return response;
    }
    match options_admin::delete_group(&pool, id).await {
        Ok(()) => {
            super::audit(
                &pool,
                Some(staff.id),
                "option_group.delete",
                Some("option_group"),
                Some(id),
                None,
            )
            .await;
            Redirect::to("/admin/options").into_response()
        }
        Err(AppError::Conflict(message)) => {
            render_registry(&pool, &staff, &session, Some(message)).await
        }
        Err(AppError::NotFound) => super::not_found(),
        Err(e) => super::server_error("option group delete failed", &e),
    }
}

/// The HX answer for the value actions: the rebuilt
/// values region, plus an optional out-of-band flash.
fn values_answer(template: &OptionGroupEditTemplate, flash: Option<(String, bool)>) -> Response {
    let mut html =
        super::fragment(crate::views::staff::options::OptionValuesTemplate::from_edit(template));
    html.push_str(
        &flash.map_or_else(super::oob_flash_clear, |(message, is_error)| {
            super::oob_flash(&message, is_error)
        }),
    );
    super::fragment_response(html)
}

/// The HX answer for the group save: the rebuilt form
/// region (carrying the fresh form ticket), plus an
/// optional out-of-band flash.
fn form_answer(template: &OptionGroupEditTemplate, flash: Option<String>) -> Response {
    let mut html = super::fragment(crate::views::staff::options::OptionFormTemplate::from_edit(
        template,
    ));
    html.push_str(&flash.map_or_else(super::oob_flash_clear, |message| {
        super::oob_flash(&message, false)
    }));
    super::fragment_response(html)
}

/// Rebuilds the group editor from the stored record
/// (the fragment answers after a landed write).
async fn rebuild_group_template(
    pool: &PgPool,
    staff: &StaffIdentity,
    session: &Session,
    id: i64,
) -> Option<OptionGroupEditTemplate> {
    let group = options_repository::find_group(pool, id)
        .await
        .ok()
        .flatten()?;
    let form_ticket = fresh_ticket(pool, session, id).await;
    let rules = RulesEcho::from_group(&group);
    Some(
        group_edit_template(
            pool,
            staff,
            session,
            Some(id),
            group.name.clone(),
            group.name_en.clone().unwrap_or_default(),
            false,
            None,
            Vec::new(),
            rules,
            form_ticket,
        )
        .await,
    )
}

/// POST /admin/options/{id}/values — adds a value.
pub async fn value_create(
    State(pool): State<PgPool>,
    CurrentStaff(staff): CurrentStaff,
    session: Session,
    headers: axum::http::HeaderMap,
    Path(id): Path<i64>,
    Form(form): Form<OptionValueForm>,
) -> Response {
    let hx = super::is_hx(&headers);
    if let Some(response) = gate(&pool, staff.id).await {
        return response;
    }
    match options_admin::create_value(&pool, id, &form, staff.id).await {
        Ok(_) => {
            super::audit(
                &pool,
                Some(staff.id),
                "option_value.create",
                Some("option_group"),
                Some(id),
                Some(form.name.trim()),
            )
            .await;
            if hx {
                match rebuild_group_template(&pool, &staff, &session, id).await {
                    Some(template) => {
                        return values_answer(
                            &template,
                            Some((
                                crate::session::staff_text(&session)
                                    .await
                                    .cat_saved
                                    .to_string(),
                                false,
                            )),
                        );
                    }
                    None => return super::not_found(),
                }
            }
            Redirect::to(&format!("/admin/options/{id}/edit?saved=1")).into_response()
        }
        Err(AppError::Validation(errors)) => {
            let group = options_repository::find_group(&pool, id)
                .await
                .ok()
                .flatten();
            match group {
                Some(group) => {
                    // The refused add re-renders with the
                    // typed values intact (U8).
                    let form_ticket = form_ticket_service::issue(
                        &session,
                        &group_scope(id),
                        group.updated_at.timestamp_micros(),
                    )
                    .await;
                    let rules = RulesEcho::from_group(&group);
                    let mut template = group_edit_template(
                        &pool,
                        &staff,
                        &session,
                        Some(id),
                        group.name,
                        group.name_en.unwrap_or_default(),
                        false,
                        None,
                        errors,
                        rules,
                        form_ticket,
                    )
                    .await;
                    template.value_name = form.name.clone();
                    template.value_name_en = form.name_en.clone();
                    template.value_price_delta = form.price_delta_yen.clone();
                    template.value_display_order = form.display_order.clone();
                    if hx {
                        values_answer(&template, None)
                    } else {
                        render(template)
                    }
                }
                None => super::not_found(),
            }
        }
        Err(AppError::NotFound) => super::not_found(),
        Err(e) => super::server_error("option value create failed", &e),
    }
}

/// POST /admin/options/{id}/values/{vid} — saves one value's
/// row. A refusal keeps what was typed in that row, with the
/// message under it.
pub async fn value_update(
    State(pool): State<PgPool>,
    CurrentStaff(staff): CurrentStaff,
    session: Session,
    headers: axum::http::HeaderMap,
    Path((id, value_id)): Path<(i64, i64)>,
    Form(form): Form<OptionValueEditForm>,
) -> Response {
    let hx = super::is_hx(&headers);
    if let Some(response) = gate(&pool, staff.id).await {
        return response;
    }
    let (messages, stale) = match options_admin::update_value(&pool, id, value_id, &form, staff.id)
        .await
    {
        Ok(before) => {
            let delta = crate::validation::whole_number(&form.price_delta_yen).unwrap_or(0);
            let detail = if delta == before.price_delta_yen {
                form.name.trim().to_string()
            } else {
                format!(
                    "{} {} → {}",
                    form.name.trim(),
                    delta_text(before.price_delta_yen),
                    delta_text(delta)
                )
            };
            super::audit(
                &pool,
                Some(staff.id),
                "option_value.update",
                Some("option_group"),
                Some(id),
                Some(&detail),
            )
            .await;
            if !hx {
                return Redirect::to(&format!("/admin/options/{id}/edit?saved=1")).into_response();
            }
            let Some(template) = rebuild_group_template(&pool, &staff, &session, id).await else {
                return super::not_found();
            };
            let saved = crate::staff_text::current().cat_saved.to_string();
            return values_answer(&template, Some((saved, false)));
        }
        Err(AppError::NotFound) => return super::not_found(),
        Err(error) => match form_ticket_service::refused_form(error) {
            Ok((errors, None)) => (
                errors.into_iter().map(|error| error.message).collect(),
                false,
            ),
            Ok((_, Some(message))) => (vec![message], true),
            Err(e) => return super::server_error("option value update failed", &e),
        },
    };
    let Some(mut template) = rebuild_group_template(&pool, &staff, &session, id).await else {
        return super::not_found();
    };
    if let Some(row) = template.values.iter_mut().find(|row| row.id == value_id) {
        refused_value_row(row, form, messages, stale);
    }
    if hx {
        values_answer(&template, None)
    } else {
        render(template)
    }
}

/// Puts a refused save's typed values back into its row. After a
/// stale notice the row also names what is saved now and carries
/// the current stamp, so saving again is a deliberate choice; a
/// field error keeps the stamp the person was working from.
fn refused_value_row(
    row: &mut ValueView,
    form: OptionValueEditForm,
    mut messages: Vec<String>,
    stale: bool,
) {
    if stale {
        let text = crate::staff_text::current();
        let mut now = row.name.clone();
        if !row.name_en.is_empty() {
            now.push_str(&format!(" / {}", row.name_en));
        }
        now.push_str(&format!(
            " / {}",
            delta_text(row.price_delta.parse().unwrap_or(0))
        ));
        messages.push(text.fill1(text.stale_saved_now, now));
    } else if let Ok(stamp) = form.stamp.trim().parse() {
        row.stamp = stamp;
    }
    row.name = form.name;
    row.name_en = form.name_en;
    row.price_delta = form.price_delta_yen;
    row.display_order = form.display_order;
    row.is_active = form.is_active.is_some();
    row.errors = messages;
}

/// POST /admin/options/{id}/values/{vid}/delete.
pub async fn value_delete(
    State(pool): State<PgPool>,
    CurrentStaff(staff): CurrentStaff,
    session: Session,
    headers: axum::http::HeaderMap,
    Path((id, value_id)): Path<(i64, i64)>,
) -> Response {
    let hx = super::is_hx(&headers);
    if let Some(response) = gate(&pool, staff.id).await {
        return response;
    }
    match options_admin::delete_value(&pool, id, value_id).await {
        Ok(()) => {
            super::audit(
                &pool,
                Some(staff.id),
                "option_value.delete",
                Some("option_group"),
                Some(id),
                None,
            )
            .await;
            if hx {
                match rebuild_group_template(&pool, &staff, &session, id).await {
                    Some(template) => {
                        return values_answer(
                            &template,
                            Some((
                                crate::session::staff_text(&session)
                                    .await
                                    .cat_saved
                                    .to_string(),
                                false,
                            )),
                        );
                    }
                    None => return super::not_found(),
                }
            }
            Redirect::to(&format!("/admin/options/{id}/edit?saved=1")).into_response()
        }
        Err(AppError::Conflict(message)) => {
            let group = options_repository::find_group(&pool, id)
                .await
                .ok()
                .flatten();
            match group {
                Some(group) => {
                    let template = group_edit_template(
                        &pool,
                        &staff,
                        &session,
                        Some(id),
                        group.name.clone(),
                        group.name_en.clone().unwrap_or_default(),
                        false,
                        Some(message.clone()),
                        Vec::new(),
                        RulesEcho::from_group(&group),
                        form_ticket_service::issue(
                            &session,
                            &group_scope(id),
                            group.updated_at.timestamp_micros(),
                        )
                        .await,
                    )
                    .await;
                    if hx {
                        values_answer(&template, Some((message, true)))
                    } else {
                        render(template)
                    }
                }
                None => super::not_found(),
            }
        }
        Err(AppError::NotFound) => super::not_found(),
        Err(e) => super::server_error("option value delete failed", &e),
    }
}

// ---------------------------------------------------------------------
// An item's attachments.

/// Builds an item's options (attachment) page; the
/// fragment answers reuse the same build.
#[allow(clippy::result_large_err)]
async fn build_item_options(
    pool: &PgPool,
    staff: &StaffIdentity,
    session: &Session,
    item_id: i64,
    message: Option<String>,
    errors: Vec<FieldError>,
) -> Result<ItemOptionsTemplate, Response> {
    let (branch_id, branches) = crate::session::branch_context(pool, session, staff).await;
    let item = match menu_repository::find_item(pool, item_id).await {
        // An item of another branch reads as absent (W1).
        Ok(Some(item)) if item.branch_id == branch_id => item,
        Ok(_) => return Err(super::not_found()),
        Err(e) => return Err(super::server_error("options item load failed", &e)),
    };
    let attachments = match options_repository::list_attachments(pool, item_id).await {
        Ok(rows) => rows,
        Err(e) => return Err(super::server_error("attachments load failed", &e)),
    };
    // The value summaries for every label on this page
    // come from the one batch query (D8).
    let summaries = options_repository::all_value_summaries(pool)
        .await
        .unwrap_or_default();
    let text = crate::session::staff_text(session).await;
    let mut attached = Vec::new();
    let mut attached_ids = Vec::new();
    for (group, order, required) in attachments {
        attached_ids.push(group.id);
        attached.push(AttachedView {
            values_summary: values_summary(&summaries, group.id),
            kind_label: if group.is_multi() {
                text.menu_kind_multi.to_string()
            } else {
                text.menu_kind_single.to_string()
            },
            required_label: if required {
                text.menu_required.to_string()
            } else {
                text.menu_optional.to_string()
            },
            is_required: required,
            group_id: group.id,
            name: group.name,
            name_en: group.name_en.unwrap_or_else(|| "-".to_string()),
            display_order: order,
        });
    }
    let available = match options_repository::list_groups(pool).await {
        Ok(groups) => {
            let mut picker = Vec::new();
            for group in groups {
                if attached_ids.contains(&group.id) {
                    continue;
                }
                picker.push(PickerView {
                    id: group.id,
                    label: format!("{} — {}", group.name, values_summary(&summaries, group.id)),
                });
            }
            picker
        }
        Err(e) => return Err(super::server_error("registry load failed", &e)),
    };
    Ok(ItemOptionsTemplate {
        asset_version: crate::asset_fingerprint().to_string(),
        text: crate::session::staff_text(session).await,
        staff_name: staff.display_name.clone(),
        can_counter_entry: staff.has_permission(crate::models::staff::PERMISSION_ORDER_UPDATE),
        can_settings: staff.has_permission(crate::models::staff::PERMISSION_SETTINGS),
        nav_access: crate::views::staff::NavAccess::from_identity(staff),
        nav: "items",
        branch_id,
        branches,
        item_id,
        item_name: item.name,
        attached,
        available,
        message,
        errors,
    })
}

/// Renders an item's options (attachment) page.
async fn render_item_page(
    pool: &PgPool,
    staff: &StaffIdentity,
    session: &Session,
    item_id: i64,
    message: Option<String>,
    errors: Vec<FieldError>,
) -> Response {
    match build_item_options(pool, staff, session, item_id, message, errors).await {
        Ok(template) => render(template),
        Err(response) => response,
    }
}

/// The HX answer for the attachment actions: the rebuilt
/// body region (attached rows + the attach picker).
async fn item_options_answer(
    pool: &PgPool,
    staff: &StaffIdentity,
    session: &Session,
    item_id: i64,
    message: Option<String>,
    errors: Vec<FieldError>,
) -> Response {
    match build_item_options(pool, staff, session, item_id, message, errors).await {
        Ok(template) => super::fragment_response(super::fragment(
            crate::views::staff::options::ItemOptionsBodyTemplate::from_page(&template),
        )),
        Err(response) => super::hx_full_redirect(response),
    }
}

/// Refuses an item-scoped write when the item belongs
/// to another branch (W1): the options pages and writes
/// are item-scoped, and a cross-branch item reads as
/// absent everywhere on the staff surface.
#[allow(clippy::result_large_err)]
async fn guard_item_branch(
    pool: &PgPool,
    session: &Session,
    staff: &StaffIdentity,
    item_id: i64,
) -> Result<(), Response> {
    let (branch_id, _b) = crate::session::branch_context(pool, session, staff).await;
    match menu_repository::find_item(pool, item_id).await {
        Ok(Some(item)) if item.branch_id == branch_id => Ok(()),
        Ok(_) => Err(super::not_found()),
        Err(e) => Err(super::server_error("options item load failed", &e)),
    }
}

/// GET /admin/items/{id}/options — the attachment page.
pub async fn page(
    State(pool): State<PgPool>,
    session: Session,
    CurrentStaff(staff): CurrentStaff,
    Path(item_id): Path<i64>,
) -> Response {
    if let Some(response) = gate(&pool, staff.id).await {
        return response;
    }
    render_item_page(&pool, &staff, &session, item_id, None, Vec::new()).await
}

/// POST /admin/items/{id}/options/attach.
pub async fn attach(
    State(pool): State<PgPool>,
    session: Session,
    CurrentStaff(staff): CurrentStaff,
    headers: axum::http::HeaderMap,
    Path(item_id): Path<i64>,
    Form(form): Form<AttachForm>,
) -> Response {
    let hx = super::is_hx(&headers);
    if let Some(response) = gate(&pool, staff.id).await {
        return response;
    }
    if let Err(response) = guard_item_branch(&pool, &session, &staff, item_id).await {
        return response;
    }
    match options_admin::attach_group(&pool, item_id, &form).await {
        Ok(group_id) => {
            super::audit(
                &pool,
                Some(staff.id),
                "menu_item_option.attach",
                Some("menu_item"),
                Some(item_id),
                Some(&format!("group {group_id}")),
            )
            .await;
            if hx {
                item_options_answer(&pool, &staff, &session, item_id, None, Vec::new()).await
            } else {
                Redirect::to(&format!("/admin/items/{item_id}/options")).into_response()
            }
        }
        Err(AppError::Validation(errors)) => {
            if hx {
                item_options_answer(&pool, &staff, &session, item_id, None, errors).await
            } else {
                render_item_page(&pool, &staff, &session, item_id, None, errors).await
            }
        }
        Err(AppError::Conflict(message)) => {
            if hx {
                item_options_answer(&pool, &staff, &session, item_id, Some(message), Vec::new())
                    .await
            } else {
                render_item_page(&pool, &staff, &session, item_id, Some(message), Vec::new()).await
            }
        }
        Err(AppError::NotFound) => super::not_found(),
        Err(e) => super::server_error("option attach failed", &e),
    }
}

/// POST /admin/items/{id}/options/{gid}/detach.
pub async fn detach(
    State(pool): State<PgPool>,
    session: Session,
    CurrentStaff(staff): CurrentStaff,
    headers: axum::http::HeaderMap,
    Path((item_id, group_id)): Path<(i64, i64)>,
) -> Response {
    let hx = super::is_hx(&headers);
    if let Some(response) = gate(&pool, staff.id).await {
        return response;
    }
    if let Err(response) = guard_item_branch(&pool, &session, &staff, item_id).await {
        return response;
    }
    match options_admin::detach_group(&pool, item_id, group_id).await {
        Ok(()) => {
            super::audit(
                &pool,
                Some(staff.id),
                "menu_item_option.detach",
                Some("menu_item"),
                Some(item_id),
                Some(&format!("group {group_id}")),
            )
            .await;
            if hx {
                item_options_answer(&pool, &staff, &session, item_id, None, Vec::new()).await
            } else {
                Redirect::to(&format!("/admin/items/{item_id}/options")).into_response()
            }
        }
        Err(AppError::NotFound) => super::not_found(),
        Err(e) => super::server_error("option detach failed", &e),
    }
}

/// POST /admin/items/{id}/options/{gid}/order.
pub async fn set_order(
    State(pool): State<PgPool>,
    session: Session,
    CurrentStaff(staff): CurrentStaff,
    headers: axum::http::HeaderMap,
    Path((item_id, group_id)): Path<(i64, i64)>,
    Form(form): Form<AttachmentOrderForm>,
) -> Response {
    let hx = super::is_hx(&headers);
    if let Some(response) = gate(&pool, staff.id).await {
        return response;
    }
    if let Err(response) = guard_item_branch(&pool, &session, &staff, item_id).await {
        return response;
    }
    match options_admin::set_attachment_order(&pool, item_id, group_id, &form).await {
        Ok(()) => {
            // Attach and detach are audited; the reorder
            // joins them (D12).
            super::audit(
                &pool,
                Some(staff.id),
                "menu_item_option.reorder",
                Some("menu_item"),
                Some(item_id),
                Some(&format!("group {group_id}")),
            )
            .await;
            if hx {
                item_options_answer(&pool, &staff, &session, item_id, None, Vec::new()).await
            } else {
                Redirect::to(&format!("/admin/items/{item_id}/options")).into_response()
            }
        }
        Err(AppError::Validation(errors)) => {
            if hx {
                item_options_answer(&pool, &staff, &session, item_id, None, errors).await
            } else {
                render_item_page(&pool, &staff, &session, item_id, None, errors).await
            }
        }
        Err(AppError::NotFound) => super::not_found(),
        Err(e) => super::server_error("attachment order failed", &e),
    }
}

/// POST /admin/items/{id}/options/{gid}/required — sets
/// the attachment's required flag (W5).
pub async fn set_required(
    State(pool): State<PgPool>,
    session: Session,
    CurrentStaff(staff): CurrentStaff,
    headers: axum::http::HeaderMap,
    Path((item_id, group_id)): Path<(i64, i64)>,
    Form(form): Form<AttachmentRequiredForm>,
) -> Response {
    let hx = super::is_hx(&headers);
    if let Some(response) = gate(&pool, staff.id).await {
        return response;
    }
    if let Err(response) = guard_item_branch(&pool, &session, &staff, item_id).await {
        return response;
    }
    match options_admin::set_attachment_required(&pool, item_id, group_id, &form).await {
        Ok(()) => {
            super::audit(
                &pool,
                Some(staff.id),
                "menu_item_option.required",
                Some("menu_item"),
                Some(item_id),
                Some(&format!(
                    "group {group_id} required={}",
                    form.is_required.is_some()
                )),
            )
            .await;
            if hx {
                item_options_answer(&pool, &staff, &session, item_id, None, Vec::new()).await
            } else {
                Redirect::to(&format!("/admin/items/{item_id}/options")).into_response()
            }
        }
        Err(AppError::NotFound) => super::not_found(),
        Err(e) => super::server_error("option required toggle failed", &e),
    }
}
