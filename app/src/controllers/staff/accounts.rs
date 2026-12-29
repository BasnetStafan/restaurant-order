//! Staff account screens (Phase E): list, register, edit
//! (profile, password reset, activate/deactivate) in the
//! EC admin-account composition. Mutations redirect back
//! to the same page (PRG); guard refusals re-render the
//! edit page with the reason.

use axum::Form;
use axum::extract::{Path, Query, State};
use axum::response::{IntoResponse, Redirect, Response};
use serde::Deserialize;
use sqlx::PgPool;
use tower_sessions::Session;

use crate::controllers::render;
use crate::error::AppError;
use crate::models::staff::{PERMISSION_SETTINGS, StaffIdentity};
use crate::repositories::staff_repository;
use crate::services::form_ticket_service;
use crate::services::staff_admin::{self, StaffCreateForm, StaffEditForm};
use crate::session::CurrentStaff;
use crate::validation::FieldError;
use crate::views::staff::accounts::{
    PermissionRow, RoleRow, SessionRow, StaffEditTemplate, StaffListTemplate, StaffRow,
    StaffSessionsTemplate,
};
use crate::views::staff::jst_text;

/// The ?saved=1 flag the PRG redirects carry.
#[derive(Debug, Deserialize)]
pub struct SavedQuery {
    /// Present after a successful save redirect.
    pub saved: Option<String>,
    /// Present as "?stale=1" after a refused stale save
    /// (the form-ticket guard): the page explains.
    pub stale: Option<String>,
}

/// The form-ticket scope for one account's edit form
/// (docs/LOCKING_INVENTORY.md).
fn staff_scope(id: i64) -> String {
    format!("staff:{id}")
}

/// Mints a fresh ticket for one account's edit form
/// from its current stamp.
async fn fresh_ticket(pool: &PgPool, session: &Session, id: i64) -> String {
    match staff_repository::find_updated_at(pool, id).await {
        Ok(Some(stamp)) => {
            form_ticket_service::issue(session, &staff_scope(id), stamp.timestamp_micros()).await
        }
        Ok(None) => String::new(),
        Err(e) => {
            // Not silent (CR-30): the form renders
            // ticketless and its save will be refused as
            // stale; this log is the only place that
            // story is visible.
            tracing::error!("staff form-ticket stamp read failed for account {id}: {e}");
            String::new()
        }
    }
}

/// Re-renders the edit form from the account's CURRENT
/// stored values with a refusal message and a fresh
/// ticket: the stale save's landing (nothing the stale
/// form typed is applied or kept).
async fn current_edit_template(
    pool: &PgPool,
    staff: &StaffIdentity,
    session: &Session,
    id: i64,
    message: Option<String>,
) -> Option<StaffEditTemplate> {
    let target = match staff_repository::find_identity_by_id(pool, id).await {
        Ok(target) => target,
        Err(e) => {
            // Logged (CR-22): a failed load must not read
            // as a plain not-found, nor a failed
            // permission read as a revocation.
            tracing::error!("staff re-render load failed for account {id}: {e}");
            None
        }
    };
    match target {
        Some(target) => {
            let permissions = match staff_repository::find_permissions(pool, id).await {
                Ok(permissions) => permissions,
                Err(e) => {
                    tracing::error!("staff permission read failed for account {id}: {e}");
                    Vec::new()
                }
            };
            let (ctx_branch_id, ctx_branches) =
                crate::session::branch_context(pool, session, staff).await;
            let home_branches = active_branch_options(pool).await;
            let assigned = staff_repository::assigned_branches(pool, id)
                .await
                .unwrap_or_else(|e| {
                    tracing::error!("assigned branches read failed for account {id}: {e}");
                    Vec::new()
                });
            Some(edit_template(
                staff,
                crate::staff_text::current().msg_edit_staff,
                format!("/admin/staff/{id}"),
                false,
                target.display_name.clone(),
                target.email.clone(),
                target.is_active,
                true,
                message,
                Vec::new(),
                &permissions,
                target.role.clone(),
                fresh_ticket(pool, session, id).await,
                ctx_branch_id,
                ctx_branches,
                target.home_branch_id,
                home_branches,
                &assigned,
                crate::session::staff_text(session).await,
            ))
            .map(|mut template| {
                template.lang_value = target.lang.clone().unwrap_or_default();
                template
            })
        }
        None => None,
    }
}

/// The HX answer for the staff edit save: the rebuilt
/// form region, plus an optional out-of-band flash.
fn form_answer(template: &StaffEditTemplate, flash: Option<String>) -> Response {
    let mut html = super::fragment(crate::views::staff::accounts::StaffFormTemplate::from_edit(
        template,
    ));
    html.push_str(&flash.map_or_else(super::oob_flash_clear, |message| {
        super::oob_flash(&message, false)
    }));
    super::fragment_response(html)
}

/// The HX answer rebuilt from the account's current
/// stored values (the stale/conflict/success landings).
async fn current_edit_answer(
    pool: &PgPool,
    staff: &StaffIdentity,
    session: &Session,
    id: i64,
    message: Option<String>,
    flash: Option<String>,
) -> Response {
    match current_edit_template(pool, staff, session, id, message).await {
        Some(template) => form_answer(&template, flash),
        None => super::hx_full_redirect(super::not_found()),
    }
}

/// Builds the register/edit form (shared by the new page,
/// the edit page and refusals).
#[allow(clippy::too_many_arguments)]
fn edit_template(
    staff: &StaffIdentity,
    heading: &str,
    action: String,
    saved: bool,
    display_name: String,
    email: String,
    is_active: bool,
    show_active: bool,
    message: Option<String>,
    errors: Vec<FieldError>,
    permissions: &[String],
    role: Option<String>,
    form_ticket: String,
    branch_id: i64,
    branches: Vec<crate::models::branch::BranchOption>,
    home_branch_id: i64,
    home_branches: Vec<crate::models::branch::BranchOption>,
    assigned: &[i64],
    text: crate::staff_text::StaffText,
) -> StaffEditTemplate {
    let text_lang = (text.staff_lang_label, text.staff_lang_help);
    let deactivate_confirm = (
        text.confirm_staff_deactivate,
        text.confirm_staff_deactivate_detail,
        text.confirm_deactivate,
    );
    let extra_branches = crate::views::staff::accounts::ExtraBranches {
        label: text.staff_extra_branches_label.to_string(),
        hint: text.staff_extra_branches_hint.to_string(),
        rows: home_branches
            .iter()
            .filter(|branch| branch.id != home_branch_id)
            .map(|branch| crate::views::staff::accounts::ExtraBranchRow {
                id: branch.id,
                name: branch.name.clone(),
                checked: assigned.contains(&branch.id),
            })
            .collect(),
    };
    StaffEditTemplate {
        asset_version: crate::asset_fingerprint().to_string(),
        text,
        staff_name: staff.display_name.clone(),
        can_counter_entry: staff.has_permission(crate::models::staff::PERMISSION_ORDER_UPDATE),
        can_settings: staff.has_permission(crate::models::staff::PERMISSION_SETTINGS),
        nav_access: crate::views::staff::NavAccess::from_identity(staff),
        nav: "staff",
        branch_id,
        branches,
        heading: heading.to_string(),
        action,
        saved,
        display_name,
        email,
        is_active,
        was_active: is_active,
        show_active,
        message,
        errors,
        permission_rows: crate::models::staff::ALL_PERMISSIONS
            .iter()
            .map(|(key, _)| (*key, false))
            .chain(
                crate::models::staff::PRESET_ONLY_PERMISSIONS
                    .iter()
                    .map(|key| (*key, true)),
            )
            .map(|(key, locked)| PermissionRow {
                key,
                label: crate::staff_text::current().permission_label(key),
                checked: permissions.iter().any(|p| p == key),
                locked,
            })
            .collect(),
        role_rows: std::iter::once(RoleRow {
            key: "",
            label: crate::staff_text::current()
                .msg_custom_individual_permissions
                .to_string(),
            perms: String::new(),
            selected: role.is_none(),
        })
        .chain(crate::models::staff::ALL_ROLES.iter().map(|def| {
            RoleRow {
                key: def.key,
                label: crate::staff_text::current()
                    .role_label(def.key)
                    .unwrap_or(def.label)
                    .to_string(),
                perms: def.permissions.join(","),
                selected: role.as_deref() == Some(def.key),
            }
        }))
        .collect(),
        form_ticket,
        home_branch_id,
        home_branches,
        extra_branches,
        lang_value: String::new(),
        lang_label: text_lang.0,
        lang_help: text_lang.1,
        deactivate_confirm,
    }
}

/// The surface's gate: these screens administer the
/// permissions themselves, so they require the settings
/// permission, read fresh from the account row on every
/// request (RP-02) — the printer setup page's pattern. No
/// grant: no list, no form, no save.
async fn gate(pool: &PgPool, staff_id: i64) -> Option<Response> {
    match crate::services::staff_auth::has_permission(pool, staff_id, PERMISSION_SETTINGS).await {
        Ok(true) => None,
        Ok(false) => Some(super::forbidden(
            crate::staff_text::current().msg_staff_accounts_are_not_permitted,
            &crate::staff_text::current().no_permission(crate::models::staff::PERMISSION_SETTINGS),
        )),
        Err(e) => Some(super::server_error("permission check failed", &e)),
    }
}

/// The active branches as select options (W1): the
/// home-branch select on the account forms.
async fn active_branch_options(pool: &PgPool) -> Vec<crate::models::branch::BranchOption> {
    crate::repositories::branch_repository::list_active_branches(pool)
        .await
        .unwrap_or_default()
        .iter()
        .map(crate::models::branch::BranchOption::from)
        .collect()
}

/// The submitted home-branch value for a validation
/// re-render (W1): the parsed ID when usable, else the
/// fallback.
fn submitted_home_branch(form_value: &Option<String>, fallback: i64) -> i64 {
    form_value
        .as_deref()
        .and_then(|raw| raw.trim().parse::<i64>().ok())
        .unwrap_or(fallback)
}

/// GET /admin/staff — the account list.
/// The staff list's query (HTMX build): a name/email
/// search and the inactive-accounts toggle.
#[derive(serde::Deserialize)]
pub struct StaffListQuery {
    /// Name/email search text.
    pub q: Option<String>,
    /// "1" shows inactive accounts too.
    pub all: Option<String>,
    /// The 1-based page (DV-14).
    pub page: Option<i64>,
}

/// The staff list URL with the filters kept (DV-14).
fn staff_href(query: &StaffListQuery, show_all: bool, page: i64) -> String {
    let mut params: Vec<String> = Vec::new();
    if let Some(term) = query
        .q
        .as_deref()
        .map(str::trim)
        .filter(|term| !term.is_empty())
    {
        params.push(format!("q={}", super::urlencoding_component(term)));
    }
    if show_all {
        params.push("all=1".to_string());
    }
    if page > 1 {
        params.push(format!("page={page}"));
    }
    if params.is_empty() {
        "/admin/staff".to_string()
    } else {
        format!("/admin/staff?{}", params.join("&"))
    }
}

pub async fn list(
    State(pool): State<PgPool>,
    session: Session,
    CurrentStaff(staff): CurrentStaff,
    headers: axum::http::HeaderMap,
    Query(query): Query<StaffListQuery>,
) -> Response {
    if let Some(response) = gate(&pool, staff.id).await {
        return response;
    }
    match build_list(&pool, &session, &staff, &query).await {
        Ok(template) => {
            if super::is_hx(&headers) {
                let crate::views::staff::accounts::StaffListTemplate {
                    rows,
                    show_all,
                    all_href,
                    pager,
                    text,
                    ..
                } = template;
                super::fragment_response(super::fragment(
                    crate::views::staff::accounts::StaffRowsTemplate {
                        rows,
                        show_all,
                        all_href,
                        pager,
                        text,
                    },
                ))
            } else {
                render(template)
            }
        }
        Err(response) => super::hx_full_redirect(response),
    }
}

#[allow(clippy::result_large_err)]
async fn build_list(
    pool: &PgPool,
    session: &Session,
    staff: &crate::models::staff::StaffIdentity,
    query: &StaffListQuery,
) -> Result<crate::views::staff::accounts::StaffListTemplate, Response> {
    let (branch_id, branches) = crate::session::branch_context(pool, session, staff).await;
    let accounts = match staff_repository::list_staff(pool).await {
        Ok(rows) => rows,
        Err(e) => return Err(super::server_error("staff list load failed", &e)),
    };
    let show_all = query.all.as_deref() == Some("1");
    let term = query
        .q
        .as_deref()
        .map(str::trim)
        .filter(|term| !term.is_empty())
        .map(str::to_lowercase);
    let text = crate::session::staff_text(session).await;
    let matching: Vec<_> = accounts
        .into_iter()
        .filter(|account| show_all || account.is_active)
        .filter(|account| match &term {
            Some(term) => {
                account.display_name.to_lowercase().contains(term)
                    || account.email.to_lowercase().contains(term)
            }
            None => true,
        })
        .collect();
    // One page of the matching accounts (DV-14): the list
    // is filtered first, so the pages count what matches.
    let per_page = crate::config::CONFIG.staff_per_page;
    let total = matching.len() as i64;
    let (limit, offset) = crate::pagination::page_window(query.page.unwrap_or(1), total, per_page);
    let mut pager = crate::pagination::pager(query.page.unwrap_or(1), total, per_page, |page| {
        staff_href(query, show_all, page)
    });
    pager.page_text = text
        .items_page_text
        .replacen("{}", &pager.current_page.to_string(), 1)
        .replacen("{}", &pager.total_pages.to_string(), 1);
    let rows = matching
        .into_iter()
        .skip(usize::try_from(offset).unwrap_or(0))
        .take(usize::try_from(limit).unwrap_or(0))
        .map(|account| StaffRow {
            is_self: account.id == staff.id,
            state_label: if account.is_active {
                crate::staff_text::current().msg_active
            } else {
                crate::staff_text::current().msg_inactive
            }
            .to_string(),
            state_class: if account.is_active {
                "status-public"
            } else {
                "status-archived"
            },
            last_login_text: match account.last_login_at {
                Some(ts) => jst_text(ts),
                None => crate::staff_text::current().msg_never.to_string(),
            },
            permissions_label: account.permissions_label(),
            permissions_count: account.permissions.len(),
            is_active: account.is_active,
            role_label: account.role_label(),
            id: account.id,
            display_name: account.display_name,
            email: account.email,
        })
        .collect();
    Ok(StaffListTemplate {
        asset_version: crate::asset_fingerprint().to_string(),
        text,
        staff_name: staff.display_name.clone(),
        can_counter_entry: staff.has_permission(crate::models::staff::PERMISSION_ORDER_UPDATE),
        can_settings: staff.has_permission(crate::models::staff::PERMISSION_SETTINGS),
        nav_access: crate::views::staff::NavAccess::from_identity(staff),
        nav: "staff",
        branch_id,
        branches,
        rows,
        search_value: query.q.clone().unwrap_or_default(),
        show_all,
        // The toggle keeps the search and goes back to page 1.
        all_href: staff_href(query, !show_all, 1),
        pager,
    })
}

/// GET /admin/staff/new — the blank register form.
pub async fn new_page(
    State(pool): State<PgPool>,
    session: Session,
    CurrentStaff(staff): CurrentStaff,
) -> Response {
    if let Some(response) = gate(&pool, staff.id).await {
        return response;
    }
    let (branch_id, branches) = crate::session::branch_context(&pool, &session, &staff).await;
    let home_branches = active_branch_options(&pool).await;
    render(edit_template(
        &staff,
        crate::staff_text::current().msg_register_staff,
        "/admin/staff".to_string(),
        false,
        String::new(),
        String::new(),
        true,
        false,
        None,
        Vec::new(),
        &[],
        None,
        String::new(),
        branch_id,
        branches,
        // The branch being worked in is the likely home.
        branch_id,
        home_branches,
        &[],
        crate::session::staff_text(&session).await,
    ))
}

/// POST /admin/staff — registers one account.
pub async fn create(
    State(pool): State<PgPool>,
    session: Session,
    CurrentStaff(staff): CurrentStaff,
    Form(form): Form<StaffCreateForm>,
) -> Response {
    if let Some(response) = gate(&pool, staff.id).await {
        return response;
    }
    let (branch_id, branches) = crate::session::branch_context(&pool, &session, &staff).await;
    // The form names the home branch; a post without it means
    // the branch being worked in.
    let mut form = form;
    if form
        .home_branch_id
        .as_deref()
        .is_none_or(|raw| raw.trim().is_empty())
    {
        form.home_branch_id = Some(branch_id.to_string());
    }
    match staff_admin::create_staff(&pool, &form, staff.id).await {
        Ok(id) => {
            super::audit(
                &pool,
                Some(staff.id),
                "staff.create",
                Some("staff"),
                Some(id),
                Some(form.email.trim()),
            )
            .await;
            Redirect::to(&format!("/admin/staff/{id}/edit?saved=1")).into_response()
        }
        Err(AppError::Validation(errors)) => {
            let submitted = form.permissions();
            let home_branches = active_branch_options(&pool).await;
            let home = submitted_home_branch(&form.home_branch_id, branch_id);
            render(edit_template(
                &staff,
                crate::staff_text::current().msg_register_staff,
                "/admin/staff".to_string(),
                false,
                form.display_name.clone(),
                form.email.clone(),
                true,
                false,
                None,
                errors,
                &submitted,
                form.role.clone(),
                String::new(),
                branch_id,
                branches,
                home,
                home_branches,
                &crate::services::staff_admin::submitted_extra_branches(&form.extra),
                crate::session::staff_text(&session).await,
            ))
        }
        Err(e) => super::server_error("staff create failed", &e),
    }
}

/// GET /admin/staff/{id}/edit — the edit form.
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
    let target = match staff_repository::find_identity_by_id(&pool, id).await {
        Ok(Some(target)) => target,
        Ok(None) => return super::not_found(),
        Err(e) => return super::server_error("staff load failed", &e),
    };
    let permissions = match staff_repository::find_permissions(&pool, id).await {
        Ok(permissions) => permissions,
        Err(e) => return super::server_error("staff load failed", &e),
    };
    let message = query
        .stale
        .is_some()
        .then(|| crate::staff_text::current().stale_form.to_string());
    let assigned = match staff_repository::assigned_branches(&pool, id).await {
        Ok(ids) => ids,
        Err(e) => return super::server_error("staff load failed", &e),
    };
    let (branch_id, branches) = crate::session::branch_context(&pool, &session, &staff).await;
    let home_branches = active_branch_options(&pool).await;
    let mut template = edit_template(
        &staff,
        crate::staff_text::current().msg_edit_staff,
        format!("/admin/staff/{id}"),
        query.saved.is_some(),
        target.display_name.clone(),
        target.email.clone(),
        target.is_active,
        true,
        message,
        Vec::new(),
        &permissions,
        target.role.clone(),
        fresh_ticket(&pool, &session, id).await,
        branch_id,
        branches,
        target.home_branch_id,
        home_branches,
        &assigned,
        crate::session::staff_text(&session).await,
    );
    template.lang_value = target.lang.clone().unwrap_or_default();
    render(template)
}

/// POST /admin/staff/{id} — applies one edit.
pub async fn update(
    State(pool): State<PgPool>,
    CurrentStaff(staff): CurrentStaff,
    session: Session,
    headers: axum::http::HeaderMap,
    Path(id): Path<i64>,
    Form(form): Form<StaffEditForm>,
) -> Response {
    let hx = super::is_hx(&headers);
    if let Some(response) = gate(&pool, staff.id).await {
        return response;
    }
    // Spend the form ticket first
    // (docs/LOCKING_INVENTORY.md): without a valid
    // ticket the save is refused as stale.
    let expected =
        form_ticket_service::consume(&session, &staff_scope(id), &form.form_ticket).await;
    let saved = match expected {
        Some(_) => staff_admin::update_staff(&pool, id, &form, staff.id, expected).await,
        None => Err(form_ticket_service::stale_conflict()),
    };
    match saved {
        Ok(outcome) => {
            let action = if outcome.deactivated {
                "staff.deactivate"
            } else if outcome.activated {
                "staff.activate"
            } else if outcome.password_reset {
                "staff.password_reset"
            } else {
                "staff.update"
            };
            // One audit row, but the detail names EVERY
            // effect of a combined edit (D14): the primary
            // action alone used to hide that a password was
            // also reset, or an account also deactivated.
            let mut effects = vec!["profile updated"];
            if outcome.password_reset {
                effects.push("password reset");
            }
            if outcome.activated {
                effects.push("activated");
            }
            if outcome.deactivated {
                effects.push("deactivated");
            }
            if outcome.permissions_changed {
                effects.push("permissions updated");
            }
            if outcome.role_changed {
                effects.push("role updated");
            }
            if outcome.branches_changed {
                effects.push("branches updated");
            }
            if outcome.lang_changed {
                effects.push("language updated");
            }
            // Phase 6 (SEC-5): a reset password ends the
            // account's sessions (all of them; the editor's own
            // stays when the editor reset their own password).
            let mut ended_note = String::new();
            if outcome.password_reset {
                let keep = if id == staff.id { session.id() } else { None };
                let ended = crate::session::end_staff_sessions(&pool, id, keep).await;
                ended_note = format!("{ended} session(s) ended");
            }
            if !ended_note.is_empty() {
                effects.push(&ended_note);
            }
            let detail = effects.join("; ");
            super::audit(
                &pool,
                Some(staff.id),
                action,
                Some("staff"),
                Some(id),
                Some(&detail),
            )
            .await;
            if hx {
                return current_edit_answer(
                    &pool,
                    &staff,
                    &session,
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
            Redirect::to(&format!("/admin/staff/{id}/edit?saved=1")).into_response()
        }
        Err(AppError::NotFound) => super::not_found(),
        Err(error) => {
            // A refusal keeps everything typed (a password is
            // never sent back).
            let (mut errors, message) = match form_ticket_service::refused_form(error) {
                Ok(refused) => refused,
                Err(e) => return super::server_error("staff update failed", &e),
            };
            let target = match staff_repository::find_identity_by_id(&pool, id).await {
                Ok(Some(target)) => target,
                Ok(None) => return super::not_found(),
                Err(e) => return super::server_error("staff load failed", &e),
            };
            let stamp = match staff_repository::find_updated_at(&pool, id).await {
                Ok(Some(stamp)) => stamp,
                Ok(None) => return super::not_found(),
                Err(e) => return super::server_error("staff load failed", &e),
            };
            if message.is_some() {
                errors.extend(
                    [
                        ("display_name", &form.display_name, &target.display_name),
                        ("email", &form.email, &target.email),
                    ]
                    .into_iter()
                    .filter_map(|(field, typed, now)| {
                        form_ticket_service::saved_now_note(field, typed, now)
                    }),
                );
            }
            let form_ticket = form_ticket_service::issue(
                &session,
                &staff_scope(id),
                form_ticket_service::redraw_stamp(expected, message.is_some(), stamp),
            )
            .await;
            let submitted = form.permissions();
            let (branch_id, branches) =
                crate::session::branch_context(&pool, &session, &staff).await;
            let home_branches = active_branch_options(&pool).await;
            let home = submitted_home_branch(&form.home_branch_id, target.home_branch_id);
            let mut template = edit_template(
                &staff,
                crate::staff_text::current().msg_edit_staff,
                format!("/admin/staff/{id}"),
                false,
                form.display_name.clone(),
                form.email.clone(),
                form.is_active.is_some(),
                true,
                message,
                errors,
                &submitted,
                form.role.clone(),
                form_ticket,
                branch_id,
                branches,
                home,
                home_branches,
                &crate::services::staff_admin::submitted_extra_branches(&form.extra),
                crate::session::staff_text(&session).await,
            );
            template.was_active = target.is_active;
            template.lang_value = form.lang.clone().unwrap_or_default();
            if hx {
                form_answer(&template, None)
            } else {
                render(template)
            }
        }
    }
}

/// Funnels a session-store failure into the app's error
/// type (the store's error is not a sqlx error): the
/// detail is logged here and carried in the Db variant,
/// the same funnel db.rs uses for configuration errors.
fn store_error(context: &str, e: tower_sessions::session_store::Error) -> AppError {
    tracing::error!("{context}: {e}");
    AppError::Db(sqlx::Error::Configuration(
        std::io::Error::other(format!("{context}: {e}")).into(),
    ))
}

/// The query string of the sessions page.
#[derive(Debug, Deserialize)]
pub struct SessionsQuery {
    /// A notice carried over the revocation redirect.
    pub notice: Option<String>,
}

/// Decodes every unexpired staff session through the
/// session store itself (the records are the store's
/// binary codec — reading the table directly would
/// re-implement it). Customer sessions (no staff ID in
/// the record) are never listed: this page manages
/// staff sign-ins only.
async fn staff_session_rows(
    pool: &PgPool,
    current_session: Option<String>,
) -> Result<Vec<SessionRow>, AppError> {
    use std::str::FromStr;
    use tower_sessions::SessionStore;

    let store = tower_sessions_sqlx_store::PostgresStore::new(pool.clone());
    let ids = staff_repository::list_unexpired_session_ids(pool).await?;
    let mut rows = Vec::new();
    for id_text in ids {
        let Ok(session_id) = tower_sessions::session::Id::from_str(&id_text) else {
            tracing::warn!("session row with an unparseable ID skipped: {id_text}");
            continue;
        };
        let Some(record) = store
            .load(&session_id)
            .await
            .map_err(|e| store_error("session store load failed", e))?
        else {
            continue;
        };
        let Some(staff_id) = record
            .data
            .get(crate::session::SESSION_STAFF_ID)
            .and_then(serde_json::Value::as_i64)
        else {
            continue;
        };
        let identity = staff_repository::find_identity_by_id(pool, staff_id).await?;
        let (staff_label, email) = match &identity {
            Some(identity) => (identity.display_name.clone(), identity.email.clone()),
            None => (
                {
                    let text = crate::staff_text::current();
                    text.fill1(text.msg_staff, staff_id)
                },
                String::new(),
            ),
        };
        let expires = chrono::DateTime::<chrono::Utc>::from_timestamp(
            record.expiry_date.unix_timestamp(),
            record.expiry_date.nanosecond(),
        )
        .unwrap_or_default();
        rows.push(SessionRow {
            is_current: current_session.as_deref() == Some(id_text.as_str()),
            session_id: id_text,
            staff_label,
            email,
            expires_text: jst_text(expires),
        });
    }
    Ok(rows)
}

/// The admin session view (W2): every active staff
/// sign-in, so a lost device or a departed member's
/// session can be revoked without a password reset.
pub async fn sessions_page(
    State(pool): State<PgPool>,
    session: Session,
    CurrentStaff(staff): CurrentStaff,
    Query(query): Query<SessionsQuery>,
) -> Response {
    if let Some(response) = gate(&pool, staff.id).await {
        return response;
    }
    let current = session.id().map(|id| id.to_string());
    let rows = match staff_session_rows(&pool, current).await {
        Ok(rows) => rows,
        Err(e) => return super::server_error("listing staff sessions failed", &e),
    };
    let (branch_id, branches) = crate::session::branch_context(&pool, &session, &staff).await;
    render(StaffSessionsTemplate {
        asset_version: crate::asset_fingerprint().to_string(),
        text: crate::session::staff_text(&session).await,
        staff_name: staff.display_name.clone(),
        can_counter_entry: staff.has_permission(crate::models::staff::PERMISSION_ORDER_UPDATE),
        can_settings: staff.has_permission(crate::models::staff::PERMISSION_SETTINGS),
        nav_access: crate::views::staff::NavAccess::from_identity(&staff),
        nav: "staff",
        branch_id,
        branches,
        message: query.notice,
        rows,
    })
}

/// The revoke form of the sessions page.
#[derive(Debug, Deserialize)]
pub struct RevokeSessionForm {
    /// The session record's ID.
    pub session_id: String,
}

/// Revokes one staff session (W2): the record is
/// deleted through the store, so that browser's next
/// request starts signed out. The viewer's OWN current
/// session is refused (signing out is Log out's job),
/// and a customer session ID posted here is refused —
/// the page manages staff sessions only.
/// The HX answer for a revocation: the rebuilt
/// sessions list carrying the same notice the plain
/// redirect would have shown.
async fn sessions_answer(pool: &PgPool, session: &Session, notice: &str) -> Response {
    let current = session.id().map(|id| id.to_string());
    match staff_session_rows(pool, current).await {
        Ok(rows) => super::fragment_response(super::fragment(
            crate::views::staff::accounts::StaffSessionsListTemplate {
                text: crate::session::staff_text(session).await,
                message: Some(notice.to_string()),
                rows,
            },
        )),
        Err(e) => super::hx_full_redirect(super::server_error("listing staff sessions failed", &e)),
    }
}

pub async fn sessions_revoke(
    State(pool): State<PgPool>,
    session: Session,
    CurrentStaff(staff): CurrentStaff,
    headers: axum::http::HeaderMap,
    Form(form): Form<RevokeSessionForm>,
) -> Response {
    let hx = super::is_hx(&headers);
    use std::str::FromStr;
    use tower_sessions::SessionStore;

    if let Some(response) = gate(&pool, staff.id).await {
        return response;
    }
    macro_rules! back {
        ($notice:expr) => {{
            let notice: &str = $notice;
            if hx {
                return sessions_answer(&pool, &session, notice).await;
            }
            return Redirect::to(&format!(
                "/admin/staff/sessions?notice={}",
                super::urlencoding_component(notice)
            ))
            .into_response();
        }};
    }
    let Ok(session_id) = tower_sessions::session::Id::from_str(form.session_id.trim()) else {
        back!(crate::staff_text::current().msg_that_session_no_longer_exists);
    };
    if session.id() == Some(session_id) {
        back!(crate::staff_text::current().msg_you_cannot_revoke_your_own);
    }
    let store = tower_sessions_sqlx_store::PostgresStore::new(pool.clone());
    let record = match store.load(&session_id).await {
        Ok(Some(record)) => record,
        Ok(None) => back!(crate::staff_text::current().msg_that_session_no_longer_exists),
        Err(e) => {
            return super::server_error(
                "loading the session failed",
                &store_error("session store load failed", e),
            );
        }
    };
    let Some(target_id) = record
        .data
        .get(crate::session::SESSION_STAFF_ID)
        .and_then(serde_json::Value::as_i64)
    else {
        back!(crate::staff_text::current().msg_that_session_is_not_a);
    };
    if let Err(e) = store.delete(&session_id).await {
        return super::server_error(
            "revoking the session failed",
            &store_error("session store delete failed", e),
        );
    }
    super::audit(
        &pool,
        Some(staff.id),
        "staff.session_revoke",
        Some("staff"),
        Some(target_id),
        Some("session revoked"),
    )
    .await;
    back!(crate::staff_text::current().msg_session_revoked)
}
