//! Staff content (CMS) screens: the shop profile, notices
//! and content pages — the restaurant form of the EC
//! store's settings, お知らせ and content sections.
//!
//! Edits follow the back-office rule: a save redirects back
//! to the record's own page with a saved notice, and a
//! validation failure re-renders it with the typed input
//! kept and each error under its field. Deletes return to
//! the list.

use axum::Form;
use axum::extract::{Path, Query, State};
use axum::response::{IntoResponse, Redirect, Response};
use serde::Deserialize;
use sqlx::PgPool;
use tower_sessions::Session;

use crate::controllers::render;
use crate::error::AppError;
use crate::models::staff::StaffIdentity;
use crate::repositories::cms_repository;
use crate::repositories::register_repository;
use crate::services::cms_admin::{
    self, HomepageSectionForm, LandingForm, NoticeForm, PageForm, ShopProfileForm,
};
use crate::services::form_ticket_service;
use crate::session::CurrentStaff;
use crate::validation::FieldError;
use crate::views::staff::content::{
    ContentPageEditTemplate, ContentPageListTemplate, ContentPageRow, HomepageSettingsTemplate,
    NoticeEditTemplate, NoticeListTemplate, NoticeRow, SectionDraft, ShopSettingsTemplate,
};
use crate::views::staff::jst_text;

/// Query of an edit page: the saved flag after a PRG save.
#[derive(Deserialize)]
pub struct SavedQuery {
    /// Present as "?saved=1" after a successful save.
    pub saved: Option<String>,
    /// Present as "?stale=1" after a refused stale save
    /// (the form-ticket guard): the page explains.
    pub stale: Option<String>,
}

/// The stale-save explanation for a ?stale=1 landing.
/// The form-ticket scope for one notice's edit form.
fn notice_scope(id: i64) -> String {
    format!("notice:{id}")
}

/// The form-ticket scope for one content page's form.
fn page_scope(id: i64) -> String {
    format!("content_page:{id}")
}

/// The shop profile's form-ticket scope (single row).
const SHOP_SCOPE: &str = "shop_profile";

/// The HX answer for a CMS form save: the rebuilt form
/// region (its own saved/stale lines render inside it).
fn shop_form_answer(template: &ShopSettingsTemplate) -> Response {
    super::fragment_response(super::fragment(
        crate::views::staff::content::ShopFormTemplate::from_page(template),
    ))
}

/// The HX answer for a notice save.
fn notice_form_answer(template: &NoticeEditTemplate) -> Response {
    super::fragment_response(super::fragment(
        crate::views::staff::content::NoticeFormTemplate::from_edit(template),
    ))
}

/// The HX answer for a content-page save.
fn page_form_answer(template: &ContentPageEditTemplate) -> Response {
    super::fragment_response(super::fragment(
        crate::views::staff::content::PageFormTemplate::from_edit(template),
    ))
}

/// Rebuilds the shop profile form from the stored
/// profile (the settings page's build, shared with the
/// HX save answer).
#[allow(clippy::result_large_err)]
async fn build_shop_template(
    pool: &PgPool,
    staff: &StaffIdentity,
    session: &Session,
    saved: bool,
) -> Result<ShopSettingsTemplate, Response> {
    let (branch_id, branches) = crate::session::branch_context(pool, session, staff).await;
    let profile = match cms_repository::get_profile(pool, branch_id).await {
        Ok(profile) => profile,
        Err(e) => return Err(super::server_error("shop profile load failed", &e)),
    };
    let form_ticket =
        form_ticket_service::issue(session, SHOP_SCOPE, profile.updated_at.timestamp_micros())
            .await;
    Ok(profile_template(
        staff,
        saved,
        profile.shop_name,
        profile.phone,
        profile.address,
        profile.opening_hours,
        profile.invoice_registration_number,
        profile.invoice_issuer_name,
        profile.takeout_enabled,
        cutoff_text(pool, branch_id).await,
        Vec::new(),
        form_ticket,
        None,
        branch_id,
        branches,
        cms_repository::get_map(pool, branch_id).await,
        crate::session::staff_text(session).await,
    ))
}

/// Rebuilds the notice edit form from the stored notice
/// (the edit page's build, shared with the HX answer).
#[allow(clippy::result_large_err)]
async fn build_notice_edit(
    pool: &PgPool,
    staff: &StaffIdentity,
    session: &Session,
    id: i64,
    saved: bool,
    stale: Option<String>,
) -> Result<NoticeEditTemplate, Response> {
    let (branch_id, branches) = crate::session::branch_context(pool, session, staff).await;
    let notice = match cms_repository::find_notice(pool, id).await {
        Ok(Some(notice)) => notice,
        Ok(None) => return Err(super::not_found()),
        Err(e) => return Err(super::server_error("notice load failed", &e)),
    };
    let form_ticket = form_ticket_service::issue(
        session,
        &notice_scope(id),
        notice.updated_at.timestamp_micros(),
    )
    .await;
    Ok(notice_template(
        staff,
        crate::staff_text::current().msg_edit_notice,
        format!("/admin/content/notices/{id}"),
        saved,
        notice.title,
        notice.body,
        notice.title_en.unwrap_or_default(),
        notice.body_en.unwrap_or_default(),
        notice.display_order.to_string(),
        notice.is_published,
        Some(format!("/admin/content/notices/{id}/delete")),
        Vec::new(),
        form_ticket,
        stale,
        branch_id,
        branches,
        crate::session::staff_text(session).await,
    ))
}

/// Rebuilds the content-page edit form from the stored
/// page (the edit page's build, shared with the HX
/// answer).
#[allow(clippy::result_large_err)]
async fn build_page_edit(
    pool: &PgPool,
    staff: &StaffIdentity,
    session: &Session,
    id: i64,
    saved: bool,
    stale: Option<String>,
) -> Result<ContentPageEditTemplate, Response> {
    let (branch_id, branches) = crate::session::branch_context(pool, session, staff).await;
    let page = match cms_repository::find_page(pool, id).await {
        Ok(Some(page)) => page,
        Ok(None) => return Err(super::not_found()),
        Err(e) => return Err(super::server_error("content page load failed", &e)),
    };
    let form_ticket =
        form_ticket_service::issue(session, &page_scope(id), page.updated_at.timestamp_micros())
            .await;
    Ok(page_template(
        staff,
        crate::staff_text::current().msg_edit_page,
        format!("/admin/content/pages/{id}"),
        saved,
        page.slug,
        page.title,
        page.title_en.unwrap_or_default(),
        page.body,
        page.body_en.unwrap_or_default(),
        page.is_published,
        Some(format!("/admin/content/pages/{id}/delete")),
        Vec::new(),
        form_ticket,
        stale,
        branch_id,
        branches,
        crate::session::staff_text(session).await,
    ))
}

/// The HX answer for a notice deletion on the list: the
/// rebuilt rows region.
async fn notice_rows_answer(pool: &PgPool, session: &Session) -> Response {
    let notices = match cms_repository::list_notices(pool).await {
        Ok(notices) => notices,
        Err(e) => {
            return super::hx_full_redirect(super::server_error("notice list load failed", &e));
        }
    };
    let rows = notices
        .into_iter()
        .map(|notice| NoticeRow {
            id: notice.id,
            title: if notice.title.is_empty() {
                crate::staff_text::current().msg_no_title.to_string()
            } else {
                notice.title
            },
            body: notice.body,
            state_label: if notice.is_published {
                crate::staff_text::current().msg_published
            } else {
                crate::staff_text::current().msg_hidden
            }
            .to_string(),
            state_class: if notice.is_published {
                "notice-visible"
            } else {
                "notice-hidden"
            },
            display_order: notice.display_order,
            updated_text: jst_text(notice.updated_at),
        })
        .collect();
    super::fragment_response(super::fragment(
        crate::views::staff::content::NoticeRowsTemplate {
            rows,
            text: crate::session::staff_text(session).await,
        },
    ))
}

/// The HX answer for a content-page deletion on the
/// list: the rebuilt rows region.
async fn page_rows_answer(pool: &PgPool, session: &Session) -> Response {
    let pages = match cms_repository::list_pages(pool).await {
        Ok(pages) => pages,
        Err(e) => {
            return super::hx_full_redirect(super::server_error(
                "content page list load failed",
                &e,
            ));
        }
    };
    let rows = pages
        .into_iter()
        .map(|page| ContentPageRow {
            id: page.id,
            title: page.title,
            url_path: format!("/info/{}", page.slug),
            state_label: if page.is_published {
                crate::staff_text::current().msg_published
            } else {
                crate::staff_text::current().msg_draft
            }
            .to_string(),
            state_class: if page.is_published {
                "status-public"
            } else {
                "status-draft"
            },
            updated_text: jst_text(page.updated_at),
        })
        .collect();
    super::fragment_response(super::fragment(
        crate::views::staff::content::ContentPageRowsTemplate {
            rows,
            text: crate::session::staff_text(session).await,
        },
    ))
}

fn stale_message(query: &SavedQuery) -> Option<String> {
    query
        .stale
        .is_some()
        .then(|| crate::staff_text::current().stale_form.to_string())
}

// --- Shop profile ---

/// Builds the profile form view from explicit values.
#[allow(clippy::too_many_arguments)]
fn profile_template(
    staff: &StaffIdentity,
    saved: bool,
    shop_name: String,
    phone: String,
    address: String,
    opening_hours: String,
    invoice_registration_number: String,
    invoice_issuer_name: String,
    takeout_enabled: bool,
    business_day_start: String,
    errors: Vec<FieldError>,
    form_ticket: String,
    stale_message: Option<String>,
    branch_id: i64,
    branches: Vec<crate::models::branch::BranchOption>,
    map: crate::models::cms::ShopMap,
    text: crate::staff_text::StaffText,
) -> ShopSettingsTemplate {
    ShopSettingsTemplate {
        map_thumb: (!map.map_image_path.is_empty())
            .then(|| crate::image_paths::medium_path(&map.map_image_path)),
        map_link_url: map.map_link_url,
        map_error: None,
        asset_version: crate::asset_fingerprint().to_string(),
        text,
        staff_name: staff.display_name.clone(),
        can_counter_entry: staff.has_permission(crate::models::staff::PERMISSION_ORDER_UPDATE),
        can_settings: staff.has_permission(crate::models::staff::PERMISSION_SETTINGS),
        nav_access: crate::views::staff::NavAccess::from_identity(staff),
        nav: "shop",
        branch_id,
        branches,
        saved,
        shop_name,
        phone,
        address,
        opening_hours,
        invoice_number_warning: !crate::services::cms_admin::registration_number_looks_valid(
            &invoice_registration_number,
        ),
        invoice_registration_number,
        invoice_issuer_name,
        takeout_enabled,
        business_day_start,
        errors,
        form_ticket,
        stale_message,
    }
}

/// The shop settings page's own form: the profile form
/// plus the business-day changeover time (section 5.2),
/// which lives on the same shop_profile row but is saved
/// through the register repository — the profile's own
/// save path does not carry it.
#[derive(Debug, Deserialize)]
pub struct ShopSaveForm {
    /// The one-time form ticket.
    #[serde(default)]
    pub form_ticket: String,
    /// Display name of the shop.
    pub shop_name: String,
    /// Contact phone number, as displayed.
    pub phone: String,
    /// Street address, as displayed.
    pub address: String,
    /// Opening-hours text, as displayed.
    pub opening_hours: String,
    /// Invoice registration number, as typed.
    #[serde(default)]
    pub invoice_registration_number: String,
    /// Business-day changeover time, as typed (HH:MM).
    #[serde(default)]
    pub business_day_start: String,
    /// The invoice issuer's registered name, as typed;
    /// absent keeps the stored value (RS-14).
    #[serde(default)]
    pub invoice_issuer_name: Option<String>,
    /// The takeout section's marker: present when the form
    /// carried the switch (RS-07).
    #[serde(default)]
    pub takeout_field: Option<String>,
    /// The takeout checkbox: present ("1") when ticked.
    #[serde(default)]
    pub takeout_enabled: Option<String>,
}

impl ShopSaveForm {
    /// The profile half of the submission, for the
    /// profile's own save path.
    fn profile_form(&self) -> ShopProfileForm {
        ShopProfileForm {
            form_ticket: self.form_ticket.clone(),
            shop_name: self.shop_name.clone(),
            phone: self.phone.clone(),
            address: self.address.clone(),
            opening_hours: self.opening_hours.clone(),
            invoice_registration_number: self.invoice_registration_number.clone(),
            invoice_issuer_name: self.invoice_issuer_name.clone(),
            takeout_enabled: self.takeout_choice(),
        }
    }

    /// The takeout switch as submitted: `None` when the form
    /// did not carry the takeout section (the stored value is
    /// kept), else whether the box was ticked.
    fn takeout_choice(&self) -> Option<bool> {
        self.takeout_field
            .as_ref()
            .map(|_| self.takeout_enabled.is_some())
    }

    /// The changeover time parsed and validated as HH:MM.
    fn cutoff(&self) -> Result<chrono::NaiveTime, FieldError> {
        chrono::NaiveTime::parse_from_str(self.business_day_start.trim(), "%H:%M").map_err(|_| {
            FieldError::new(
                "business_day_start",
                crate::staff_text::current().msg_enter_the_business_day_changeover,
            )
        })
    }
}

/// The stored changeover time as the form shows it (HH:MM);
/// midnight when the profile read fails.
async fn cutoff_text(pool: &PgPool, branch_id: i64) -> String {
    register_repository::business_day_start(pool, branch_id)
        .await
        .map(|cutoff| cutoff.format("%H:%M").to_string())
        .unwrap_or_else(|_| "00:00".to_string())
}

/// The shop-profile settings page.
/// The surface's gate (W2): these screens require the
/// shop content permission, read fresh from the account row
/// on every request — no grant: no page, no save. The
/// account screens' pattern (RP-02).
async fn gate(pool: &PgPool, staff_id: i64) -> Option<Response> {
    match crate::services::staff_auth::has_permission(
        pool,
        staff_id,
        crate::models::staff::PERMISSION_CONTENT,
    )
    .await
    {
        Ok(true) => None,
        Ok(false) => Some(super::forbidden(
            crate::staff_text::current().msg_shop_content_is_not_permitted,
            &crate::staff_text::current().no_permission(crate::models::staff::PERMISSION_CONTENT),
        )),
        Err(e) => Some(super::server_error("permission check failed", &e)),
    }
}

pub async fn shop_page(
    State(pool): State<PgPool>,
    CurrentStaff(staff): CurrentStaff,
    session: Session,
    Query(query): Query<SavedQuery>,
) -> Response {
    if let Some(response) = gate(&pool, staff.id).await {
        return response;
    }
    let (branch_id, branches) = crate::session::branch_context(&pool, &session, &staff).await;
    let profile = match cms_repository::get_profile(&pool, branch_id).await {
        Ok(profile) => profile,
        Err(e) => return super::server_error("shop profile load failed", &e),
    };
    let form_ticket =
        form_ticket_service::issue(&session, SHOP_SCOPE, profile.updated_at.timestamp_micros())
            .await;
    render(profile_template(
        &staff,
        query.saved.is_some(),
        profile.shop_name,
        profile.phone,
        profile.address,
        profile.opening_hours,
        profile.invoice_registration_number,
        profile.invoice_issuer_name,
        profile.takeout_enabled,
        cutoff_text(&pool, branch_id).await,
        Vec::new(),
        form_ticket,
        stale_message(&query),
        branch_id,
        branches,
        cms_repository::get_map(&pool, branch_id).await,
        crate::session::staff_text(&session).await,
    ))
}

/// Saves the shop profile, back to its own page.
pub async fn shop_save(
    State(pool): State<PgPool>,
    CurrentStaff(staff): CurrentStaff,
    session: Session,
    headers: axum::http::HeaderMap,
    Form(form): Form<ShopSaveForm>,
) -> Response {
    let hx = super::is_hx(&headers);
    if let Some(response) = gate(&pool, staff.id).await {
        return response;
    }
    let (branch_id, branches) = crate::session::branch_context(&pool, &session, &staff).await;
    let profile_form = form.profile_form();
    // Spend the form ticket first
    // (docs/LOCKING_INVENTORY.md).
    let expected = form_ticket_service::consume(&session, SHOP_SCOPE, &form.form_ticket).await;
    // The changeover time validates before anything is saved.
    let cutoff = match (expected, form.cutoff()) {
        (None, _) => Err(form_ticket_service::stale_conflict()),
        (Some(_), Err(error)) => Err(AppError::Validation(vec![error])),
        (Some(_), Ok(cutoff)) => Ok(cutoff),
    };
    let takeout_before = cms_repository::takeout_enabled(&pool, branch_id).await;
    let saved = match cutoff {
        Ok(cutoff) => cms_admin::save_profile(&pool, branch_id, &profile_form, staff.id, expected)
            .await
            .map(|()| cutoff),
        Err(refusal) => Err(refusal),
    };
    match saved {
        Ok(cutoff) => {
            // The takeout switch is audited on its own (RS-06):
            // it changes what guests and the counter can do.
            if let Some(after) = form.takeout_choice()
                && after != takeout_before
            {
                super::audit(
                    &pool,
                    Some(staff.id),
                    if after {
                        "shop_profile.takeout_on"
                    } else {
                        "shop_profile.takeout_off"
                    },
                    Some("shop_profile"),
                    Some(branch_id),
                    None,
                )
                .await;
            }
            if let Err(e) =
                register_repository::set_business_day_start(&pool, branch_id, cutoff).await
            {
                return super::server_error("business-day cutoff save failed", &e);
            }
            super::audit(
                &pool,
                Some(staff.id),
                "shop_profile.update",
                Some("shop_profile"),
                Some(branch_id),
                Some(form.shop_name.trim()),
            )
            .await;
            if hx {
                return match build_shop_template(&pool, &staff, &session, true).await {
                    Ok(template) => shop_form_answer(&template),
                    Err(response) => super::hx_full_redirect(response),
                };
            }
            Redirect::to("/admin/content/shop?saved=1").into_response()
        }
        Err(error) => {
            // A refusal keeps everything typed.
            let (mut errors, stale) = match form_ticket_service::refused_form(error) {
                Ok(refused) => refused,
                Err(e) => return super::server_error("shop profile save failed", &e),
            };
            let profile = match cms_repository::get_profile(&pool, branch_id).await {
                Ok(profile) => profile,
                Err(e) => return super::server_error("shop profile load failed", &e),
            };
            if stale.is_some() {
                let changeover = cutoff_text(&pool, branch_id).await;
                errors.extend(
                    [
                        ("shop_name", form.shop_name.as_str(), &profile.shop_name),
                        ("phone", form.phone.as_str(), &profile.phone),
                        ("address", form.address.as_str(), &profile.address),
                        (
                            "opening_hours",
                            form.opening_hours.as_str(),
                            &profile.opening_hours,
                        ),
                        (
                            "business_day_start",
                            form.business_day_start.as_str(),
                            &changeover,
                        ),
                    ]
                    .into_iter()
                    .filter_map(|(field, typed, now)| {
                        form_ticket_service::saved_now_note(field, typed, now)
                    }),
                );
            }
            let form_ticket = form_ticket_service::issue(
                &session,
                SHOP_SCOPE,
                form_ticket_service::redraw_stamp(expected, stale.is_some(), profile.updated_at),
            )
            .await;
            let template = profile_template(
                &staff,
                false,
                form.shop_name.clone(),
                form.phone.clone(),
                form.address.clone(),
                form.opening_hours.clone(),
                form.invoice_registration_number.clone(),
                form.invoice_issuer_name.clone().unwrap_or_default(),
                form.takeout_choice().unwrap_or(false),
                form.business_day_start.clone(),
                errors,
                form_ticket,
                stale,
                branch_id,
                branches,
                cms_repository::get_map(&pool, branch_id).await,
                crate::session::staff_text(&session).await,
            );
            if hx {
                shop_form_answer(&template)
            } else {
                render(template)
            }
        }
    }
}

// --- Visit-section map (WORKBOOK_MENU_HOMEPAGE) ---

/// The shop page re-rendered with the map form's refusal,
/// the profile fields as stored (the map form is its own
/// form; the profile form keeps a fresh ticket).
async fn shop_page_with_map_error(
    pool: &PgPool,
    staff: &StaffIdentity,
    session: &Session,
    typed_link: Option<String>,
    message: String,
) -> Response {
    match build_shop_template(pool, staff, session, false).await {
        Ok(mut template) => {
            if let Some(link) = typed_link {
                template.map_link_url = link;
            }
            template.map_error = Some(message);
            render(template)
        }
        Err(response) => response,
    }
}

/// Back to the shop page after a map change: a full page
/// load, so the profile form gets a fresh ticket.
fn map_saved_answer(hx: bool) -> Response {
    let response = Redirect::to("/admin/content/shop?saved=1#shop-map").into_response();
    if hx {
        super::hx_full_redirect(response)
    } else {
        response
    }
}

/// The largest picture form that is read to its end. A browser
/// shows the answer only once its whole upload is taken, so a
/// picture over the limit is read and dropped, not cut off.
pub const MAP_FORM_MAX_BYTES: usize = 200 * 1024 * 1024;

/// Reads an uploaded picture, keeping at most the image limit in
/// memory. `None` when it is larger (read to its end anyway).
pub async fn read_image_field(
    field: &mut axum::extract::multipart::Field<'_>,
) -> Result<Option<Vec<u8>>, axum::extract::multipart::MultipartError> {
    let mut kept = Some(Vec::new());
    while let Some(chunk) = field.chunk().await? {
        if let Some(bytes) = &mut kept {
            if bytes.len() + chunk.len() > crate::services::image_upload::MAX_IMAGE_BYTES {
                kept = None;
            } else {
                bytes.extend_from_slice(&chunk);
            }
        }
    }
    Ok(kept)
}

/// Saves the visit section's map: an optional new image and
/// the maps link, from one multipart form (htmx: uploads
/// carry the CSRF header). Success answers with a full
/// redirect; a refusal re-renders the page, of which htmx
/// swaps only the map section.
pub async fn shop_map_save(
    State(pool): State<PgPool>,
    CurrentStaff(staff): CurrentStaff,
    session: Session,
    headers: axum::http::HeaderMap,
    mut multipart: axum::extract::Multipart,
) -> Response {
    let hx = super::is_hx(&headers);
    if let Some(response) = gate(&pool, staff.id).await {
        return response;
    }
    let (branch_id, _) = crate::session::branch_context(&pool, &session, &staff).await;
    let mut upload: Option<(Option<String>, Vec<u8>)> = None;
    let mut link_field: Option<String> = None;
    let mut oversized = false;
    // A form that could not be read to its end is refused whole
    // (MH-38): a field missing from it is not an empty field.
    let failed = loop {
        match multipart.next_field().await {
            Ok(Some(mut field)) => match field.name() {
                Some("map_image") => {
                    let name = field.file_name().map(str::to_string);
                    match read_image_field(&mut field).await {
                        Ok(Some(bytes)) if !bytes.is_empty() => upload = Some((name, bytes)),
                        Ok(Some(_)) => {}
                        Ok(None) => oversized = true,
                        Err(e) => break Some(e),
                    }
                }
                Some("map_link_url") => match field.text().await {
                    Ok(link) => link_field = Some(link),
                    Err(e) => break Some(e),
                },
                _ => {}
            },
            Ok(None) => break None,
            Err(e) => break Some(e),
        }
    };
    if let Some(e) = &failed {
        tracing::warn!("map form read failed: {e}");
        oversized |= e.status() == axum::http::StatusCode::PAYLOAD_TOO_LARGE;
    }
    if oversized || failed.is_some() {
        let message = if oversized {
            crate::staff_text::current().shop_map_too_large
        } else {
            crate::staff_text::current().shop_map_store_failed
        };
        return shop_page_with_map_error(&pool, &staff, &session, link_field, message.to_string())
            .await;
    }
    if !cms_repository::profile_exists(&pool, branch_id).await {
        return map_saved_answer(hx);
    }
    let before = cms_repository::get_map(&pool, branch_id).await;
    let link_raw = link_field.unwrap_or_else(|| before.map_link_url.clone());
    let link = match cms_admin::map_link_value(&link_raw) {
        Ok(link) => link,
        Err(error) => {
            return shop_page_with_map_error(
                &pool,
                &staff,
                &session,
                Some(link_raw),
                error.message,
            )
            .await;
        }
    };
    if let Some((original_name, bytes)) = upload {
        match crate::services::image_upload::store_image(original_name.as_deref(), &bytes).await {
            Ok(stored) => {
                if let Err(e) =
                    cms_repository::set_map_image(&pool, branch_id, &stored.path, staff.id).await
                {
                    crate::services::image_upload::delete_stored_image(&stored.path);
                    return super::server_error("map image save failed", &e);
                }
                if !before.map_image_path.is_empty() && before.map_image_path != stored.path {
                    crate::services::image_upload::delete_stored_image(&before.map_image_path);
                }
                super::audit(
                    &pool,
                    Some(staff.id),
                    "shop_profile.map_image",
                    Some("shop_profile"),
                    Some(branch_id),
                    Some(&stored.filename),
                )
                .await;
            }
            Err(crate::services::image_upload::UploadError::Refused(message)) => {
                return shop_page_with_map_error(&pool, &staff, &session, Some(link_raw), message)
                    .await;
            }
            Err(crate::services::image_upload::UploadError::Internal) => {
                return shop_page_with_map_error(
                    &pool,
                    &staff,
                    &session,
                    Some(link_raw),
                    crate::staff_text::current()
                        .shop_map_store_failed
                        .to_string(),
                )
                .await;
            }
        }
    }
    if link != before.map_link_url {
        if let Err(e) = cms_repository::set_map_link(&pool, branch_id, &link, staff.id).await {
            return super::server_error("map link save failed", &e);
        }
        super::audit(
            &pool,
            Some(staff.id),
            "shop_profile.map_link",
            Some("shop_profile"),
            Some(branch_id),
            Some(&link),
        )
        .await;
    }
    map_saved_answer(hx)
}

/// Removes the visit section's map image (the link stays).
pub async fn shop_map_remove(
    State(pool): State<PgPool>,
    CurrentStaff(staff): CurrentStaff,
    session: Session,
    headers: axum::http::HeaderMap,
) -> Response {
    let hx = super::is_hx(&headers);
    if let Some(response) = gate(&pool, staff.id).await {
        return response;
    }
    let (branch_id, _) = crate::session::branch_context(&pool, &session, &staff).await;
    let before = cms_repository::get_map(&pool, branch_id).await;
    if !before.map_image_path.is_empty() {
        if let Err(e) = cms_repository::set_map_image(&pool, branch_id, "", staff.id).await {
            return super::server_error("map image remove failed", &e);
        }
        crate::services::image_upload::delete_stored_image(&before.map_image_path);
        super::audit(
            &pool,
            Some(staff.id),
            "shop_profile.map_image_remove",
            Some("shop_profile"),
            Some(branch_id),
            Some(&before.map_image_path),
        )
        .await;
    }
    map_saved_answer(hx)
}

// --- Notices ---

/// The notice list.
pub async fn notices_list(
    State(pool): State<PgPool>,
    session: Session,
    CurrentStaff(staff): CurrentStaff,
) -> Response {
    if let Some(response) = gate(&pool, staff.id).await {
        return response;
    }
    let (branch_id, branches) = crate::session::branch_context(&pool, &session, &staff).await;
    let notices = match cms_repository::list_notices(&pool).await {
        Ok(notices) => notices,
        Err(e) => return super::server_error("notice list load failed", &e),
    };
    let rows = notices
        .into_iter()
        .map(|notice| NoticeRow {
            id: notice.id,
            title: if notice.title.is_empty() {
                crate::staff_text::current().msg_no_title.to_string()
            } else {
                notice.title
            },
            body: notice.body,
            state_label: if notice.is_published {
                crate::staff_text::current().msg_published
            } else {
                crate::staff_text::current().msg_hidden
            }
            .to_string(),
            state_class: if notice.is_published {
                "notice-visible"
            } else {
                "notice-hidden"
            },
            display_order: notice.display_order,
            updated_text: jst_text(notice.updated_at),
        })
        .collect();
    render(NoticeListTemplate {
        asset_version: crate::asset_fingerprint().to_string(),
        text: crate::session::staff_text(&session).await,
        can_counter_entry: staff.has_permission(crate::models::staff::PERMISSION_ORDER_UPDATE),
        can_settings: staff.has_permission(crate::models::staff::PERMISSION_SETTINGS),
        nav_access: crate::views::staff::NavAccess::from_identity(&staff),
        staff_name: staff.display_name,
        nav: "notices",
        branch_id,
        branches,
        rows,
    })
}

/// Builds the notice form view from explicit values.
#[allow(clippy::too_many_arguments)]
fn notice_template(
    staff: &StaffIdentity,
    heading: &str,
    action: String,
    saved: bool,
    title: String,
    body: String,
    title_en: String,
    body_en: String,
    display_order: String,
    is_published: bool,
    delete_action: Option<String>,
    errors: Vec<FieldError>,
    form_ticket: String,
    stale_message: Option<String>,
    branch_id: i64,
    branches: Vec<crate::models::branch::BranchOption>,
    text: crate::staff_text::StaffText,
) -> NoticeEditTemplate {
    NoticeEditTemplate {
        asset_version: crate::asset_fingerprint().to_string(),
        text,
        staff_name: staff.display_name.clone(),
        can_counter_entry: staff.has_permission(crate::models::staff::PERMISSION_ORDER_UPDATE),
        can_settings: staff.has_permission(crate::models::staff::PERMISSION_SETTINGS),
        nav_access: crate::views::staff::NavAccess::from_identity(staff),
        nav: "notices",
        branch_id,
        branches,
        heading: heading.to_string(),
        action,
        saved,
        title,
        body,
        title_en,
        body_en,
        display_order,
        is_published,
        delete_action,
        errors,
        form_ticket,
        stale_message,
    }
}

/// The blank notice form. New notices start published.
pub async fn notice_new_page(
    State(pool): State<PgPool>,
    session: Session,
    CurrentStaff(staff): CurrentStaff,
) -> Response {
    if let Some(response) = gate(&pool, staff.id).await {
        return response;
    }
    let (branch_id, branches) = crate::session::branch_context(&pool, &session, &staff).await;
    render(notice_template(
        &staff,
        crate::staff_text::current().msg_new_notice,
        "/admin/content/notices".to_string(),
        false,
        String::new(),
        String::new(),
        String::new(),
        String::new(),
        "0".to_string(),
        true,
        None,
        Vec::new(),
        String::new(),
        None,
        branch_id,
        branches,
        crate::session::staff_text(&session).await,
    ))
}

/// Creates one notice, then lands on its edit page.
pub async fn notice_create(
    State(pool): State<PgPool>,
    session: Session,
    CurrentStaff(staff): CurrentStaff,
    Form(form): Form<NoticeForm>,
) -> Response {
    if let Some(response) = gate(&pool, staff.id).await {
        return response;
    }
    let (branch_id, branches) = crate::session::branch_context(&pool, &session, &staff).await;
    match cms_admin::create_notice(&pool, &form, staff.id).await {
        Ok(id) => {
            super::audit(
                &pool,
                Some(staff.id),
                "notice.create",
                Some("notice"),
                Some(id),
                Some(form.title.trim()),
            )
            .await;
            Redirect::to(&format!("/admin/content/notices/{id}/edit?saved=1")).into_response()
        }
        Err(AppError::Validation(errors)) => render(notice_template(
            &staff,
            crate::staff_text::current().msg_new_notice,
            "/admin/content/notices".to_string(),
            false,
            form.title,
            form.body,
            form.title_en,
            form.body_en,
            form.display_order,
            form.is_published.is_some(),
            None,
            errors,
            String::new(),
            None,
            branch_id,
            branches,
            crate::session::staff_text(&session).await,
        )),
        Err(e) => super::server_error("notice create failed", &e),
    }
}

/// The edit form for one notice.
pub async fn notice_edit_page(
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
    let notice = match cms_repository::find_notice(&pool, id).await {
        Ok(Some(notice)) => notice,
        Ok(None) => return super::not_found(),
        Err(e) => return super::server_error("notice load failed", &e),
    };
    let form_ticket = form_ticket_service::issue(
        &session,
        &notice_scope(id),
        notice.updated_at.timestamp_micros(),
    )
    .await;
    render(notice_template(
        &staff,
        crate::staff_text::current().msg_edit_notice,
        format!("/admin/content/notices/{id}"),
        query.saved.is_some(),
        notice.title,
        notice.body,
        notice.title_en.unwrap_or_default(),
        notice.body_en.unwrap_or_default(),
        notice.display_order.to_string(),
        notice.is_published,
        Some(format!("/admin/content/notices/{id}/delete")),
        Vec::new(),
        form_ticket,
        stale_message(&query),
        branch_id,
        branches,
        crate::session::staff_text(&session).await,
    ))
}

/// Saves one notice, back to its own edit page.
pub async fn notice_update(
    State(pool): State<PgPool>,
    CurrentStaff(staff): CurrentStaff,
    session: Session,
    headers: axum::http::HeaderMap,
    Path(id): Path<i64>,
    Form(form): Form<NoticeForm>,
) -> Response {
    let hx = super::is_hx(&headers);
    if let Some(response) = gate(&pool, staff.id).await {
        return response;
    }
    let (branch_id, branches) = crate::session::branch_context(&pool, &session, &staff).await;
    // Spend the form ticket first
    // (docs/LOCKING_INVENTORY.md).
    let expected =
        form_ticket_service::consume(&session, &notice_scope(id), &form.form_ticket).await;
    let saved = match expected {
        Some(_) => cms_admin::update_notice(&pool, id, &form, staff.id, expected).await,
        None => Err(form_ticket_service::stale_conflict()),
    };
    match saved {
        Ok(()) => {
            super::audit(
                &pool,
                Some(staff.id),
                "notice.update",
                Some("notice"),
                Some(id),
                Some(form.title.trim()),
            )
            .await;
            if hx {
                return match build_notice_edit(&pool, &staff, &session, id, true, None).await {
                    Ok(template) => notice_form_answer(&template),
                    Err(response) => super::hx_full_redirect(response),
                };
            }
            Redirect::to(&format!("/admin/content/notices/{id}/edit?saved=1")).into_response()
        }
        Err(AppError::NotFound) => super::not_found(),
        Err(error) => {
            // A refusal keeps everything typed.
            let (mut errors, stale) = match form_ticket_service::refused_form(error) {
                Ok(refused) => refused,
                Err(e) => return super::server_error("notice update failed", &e),
            };
            let notice = match cms_repository::find_notice(&pool, id).await {
                Ok(Some(notice)) => notice,
                Ok(None) => return super::not_found(),
                Err(e) => return super::server_error("notice load failed", &e),
            };
            if stale.is_some() {
                errors.extend(
                    [
                        ("title", form.title.as_str(), notice.title.clone()),
                        ("body", form.body.as_str(), notice.body.clone()),
                        (
                            "title_en",
                            form.title_en.as_str(),
                            notice.title_en.clone().unwrap_or_default(),
                        ),
                        (
                            "body_en",
                            form.body_en.as_str(),
                            notice.body_en.clone().unwrap_or_default(),
                        ),
                        (
                            "display_order",
                            form.display_order.as_str(),
                            notice.display_order.to_string(),
                        ),
                    ]
                    .into_iter()
                    .filter_map(|(field, typed, now)| {
                        form_ticket_service::saved_now_note(field, typed, &now)
                    }),
                );
            }
            let form_ticket = form_ticket_service::issue(
                &session,
                &notice_scope(id),
                form_ticket_service::redraw_stamp(expected, stale.is_some(), notice.updated_at),
            )
            .await;
            let template = notice_template(
                &staff,
                crate::staff_text::current().msg_edit_notice,
                format!("/admin/content/notices/{id}"),
                false,
                form.title,
                form.body,
                form.title_en,
                form.body_en,
                form.display_order,
                form.is_published.is_some(),
                Some(format!("/admin/content/notices/{id}/delete")),
                errors,
                form_ticket,
                stale,
                branch_id,
                branches,
                crate::session::staff_text(&session).await,
            );
            if hx {
                notice_form_answer(&template)
            } else {
                render(template)
            }
        }
    }
}

/// Deletes one notice, back to the list.
pub async fn notice_delete(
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
    let notice = match cms_repository::find_notice(&pool, id).await {
        Ok(Some(notice)) => notice,
        Ok(None) => return super::not_found(),
        Err(e) => return super::server_error("notice load failed", &e),
    };
    if let Err(e) = cms_repository::delete_notice(&pool, id).await {
        return super::server_error("notice delete failed", &e);
    }
    super::audit(
        &pool,
        Some(staff.id),
        "notice.delete",
        Some("notice"),
        Some(id),
        Some(&notice.title),
    )
    .await;
    if hx {
        return notice_rows_answer(&pool, &session).await;
    }
    Redirect::to("/admin/content/notices").into_response()
}

// --- Content pages ---

/// The content-page list.
pub async fn pages_list(
    State(pool): State<PgPool>,
    session: Session,
    CurrentStaff(staff): CurrentStaff,
) -> Response {
    if let Some(response) = gate(&pool, staff.id).await {
        return response;
    }
    let (branch_id, branches) = crate::session::branch_context(&pool, &session, &staff).await;
    let pages = match cms_repository::list_pages(&pool).await {
        Ok(pages) => pages,
        Err(e) => return super::server_error("content page list load failed", &e),
    };
    let rows = pages
        .into_iter()
        .map(|page| ContentPageRow {
            id: page.id,
            title: page.title,
            url_path: format!("/info/{}", page.slug),
            state_label: if page.is_published {
                crate::staff_text::current().msg_published
            } else {
                crate::staff_text::current().msg_draft
            }
            .to_string(),
            state_class: if page.is_published {
                "status-public"
            } else {
                "status-draft"
            },
            updated_text: jst_text(page.updated_at),
        })
        .collect();
    render(ContentPageListTemplate {
        asset_version: crate::asset_fingerprint().to_string(),
        text: crate::session::staff_text(&session).await,
        can_counter_entry: staff.has_permission(crate::models::staff::PERMISSION_ORDER_UPDATE),
        can_settings: staff.has_permission(crate::models::staff::PERMISSION_SETTINGS),
        nav_access: crate::views::staff::NavAccess::from_identity(&staff),
        staff_name: staff.display_name,
        nav: "pages",
        branch_id,
        branches,
        rows,
    })
}

/// Builds the content-page form view from explicit values.
#[allow(clippy::too_many_arguments)]
fn page_template(
    staff: &StaffIdentity,
    heading: &str,
    action: String,
    saved: bool,
    slug: String,
    title: String,
    title_en: String,
    body: String,
    body_en: String,
    is_published: bool,
    delete_action: Option<String>,
    errors: Vec<FieldError>,
    form_ticket: String,
    stale_message: Option<String>,
    branch_id: i64,
    branches: Vec<crate::models::branch::BranchOption>,
    text: crate::staff_text::StaffText,
) -> ContentPageEditTemplate {
    ContentPageEditTemplate {
        asset_version: crate::asset_fingerprint().to_string(),
        text,
        staff_name: staff.display_name.clone(),
        can_counter_entry: staff.has_permission(crate::models::staff::PERMISSION_ORDER_UPDATE),
        can_settings: staff.has_permission(crate::models::staff::PERMISSION_SETTINGS),
        nav_access: crate::views::staff::NavAccess::from_identity(staff),
        nav: "pages",
        branch_id,
        branches,
        heading: heading.to_string(),
        action,
        saved,
        slug,
        title,
        title_en,
        body,
        body_en,
        is_published,
        delete_action,
        errors,
        form_ticket,
        stale_message,
    }
}

/// The blank content-page form. New pages start as drafts.
pub async fn page_new_page(
    State(pool): State<PgPool>,
    session: Session,
    CurrentStaff(staff): CurrentStaff,
) -> Response {
    if let Some(response) = gate(&pool, staff.id).await {
        return response;
    }
    let (branch_id, branches) = crate::session::branch_context(&pool, &session, &staff).await;
    render(page_template(
        &staff,
        crate::staff_text::current().msg_new_page,
        "/admin/content/pages".to_string(),
        false,
        String::new(),
        String::new(),
        String::new(),
        String::new(),
        String::new(),
        false,
        None,
        Vec::new(),
        String::new(),
        None,
        branch_id,
        branches,
        crate::session::staff_text(&session).await,
    ))
}

/// Creates one content page, then lands on its edit page.
pub async fn page_create(
    State(pool): State<PgPool>,
    session: Session,
    CurrentStaff(staff): CurrentStaff,
    Form(form): Form<PageForm>,
) -> Response {
    if let Some(response) = gate(&pool, staff.id).await {
        return response;
    }
    let (branch_id, branches) = crate::session::branch_context(&pool, &session, &staff).await;
    match cms_admin::create_page(&pool, &form, staff.id).await {
        Ok(id) => {
            super::audit(
                &pool,
                Some(staff.id),
                "content_page.create",
                Some("content_page"),
                Some(id),
                Some(form.slug.trim()),
            )
            .await;
            Redirect::to(&format!("/admin/content/pages/{id}/edit?saved=1")).into_response()
        }
        Err(AppError::Validation(errors)) => render(page_template(
            &staff,
            crate::staff_text::current().msg_new_page,
            "/admin/content/pages".to_string(),
            false,
            form.slug,
            form.title,
            form.title_en,
            form.body,
            form.body_en,
            form.is_published.is_some(),
            None,
            errors,
            String::new(),
            None,
            branch_id,
            branches,
            crate::session::staff_text(&session).await,
        )),
        Err(e) => super::server_error("content page create failed", &e),
    }
}

/// The edit form for one content page.
pub async fn page_edit_page(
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
    let page = match cms_repository::find_page(&pool, id).await {
        Ok(Some(page)) => page,
        Ok(None) => return super::not_found(),
        Err(e) => return super::server_error("content page load failed", &e),
    };
    let form_ticket = form_ticket_service::issue(
        &session,
        &page_scope(id),
        page.updated_at.timestamp_micros(),
    )
    .await;
    render(page_template(
        &staff,
        crate::staff_text::current().msg_edit_page,
        format!("/admin/content/pages/{id}"),
        query.saved.is_some(),
        page.slug,
        page.title,
        page.title_en.unwrap_or_default(),
        page.body,
        page.body_en.unwrap_or_default(),
        page.is_published,
        Some(format!("/admin/content/pages/{id}/delete")),
        Vec::new(),
        form_ticket,
        stale_message(&query),
        branch_id,
        branches,
        crate::session::staff_text(&session).await,
    ))
}

/// Saves one content page, back to its own edit page.
pub async fn page_update(
    State(pool): State<PgPool>,
    CurrentStaff(staff): CurrentStaff,
    session: Session,
    headers: axum::http::HeaderMap,
    Path(id): Path<i64>,
    Form(form): Form<PageForm>,
) -> Response {
    let hx = super::is_hx(&headers);
    if let Some(response) = gate(&pool, staff.id).await {
        return response;
    }
    let (branch_id, branches) = crate::session::branch_context(&pool, &session, &staff).await;
    // Spend the form ticket first
    // (docs/LOCKING_INVENTORY.md).
    let expected = form_ticket_service::consume(&session, &page_scope(id), &form.form_ticket).await;
    let saved = match expected {
        Some(_) => cms_admin::update_page(&pool, id, &form, staff.id, expected).await,
        None => Err(form_ticket_service::stale_conflict()),
    };
    match saved {
        Ok(()) => {
            super::audit(
                &pool,
                Some(staff.id),
                "content_page.update",
                Some("content_page"),
                Some(id),
                Some(form.slug.trim()),
            )
            .await;
            if hx {
                return match build_page_edit(&pool, &staff, &session, id, true, None).await {
                    Ok(template) => page_form_answer(&template),
                    Err(response) => super::hx_full_redirect(response),
                };
            }
            Redirect::to(&format!("/admin/content/pages/{id}/edit?saved=1")).into_response()
        }
        Err(AppError::NotFound) => super::not_found(),
        Err(error) => {
            // A refusal keeps everything typed.
            let (mut errors, stale) = match form_ticket_service::refused_form(error) {
                Ok(refused) => refused,
                Err(e) => return super::server_error("content page update failed", &e),
            };
            let page = match cms_repository::find_page(&pool, id).await {
                Ok(Some(page)) => page,
                Ok(None) => return super::not_found(),
                Err(e) => return super::server_error("content page load failed", &e),
            };
            if stale.is_some() {
                errors.extend(
                    [
                        ("slug", form.slug.as_str(), page.slug.clone()),
                        ("title", form.title.as_str(), page.title.clone()),
                        (
                            "title_en",
                            form.title_en.as_str(),
                            page.title_en.clone().unwrap_or_default(),
                        ),
                        ("body", form.body.as_str(), page.body.clone()),
                        (
                            "body_en",
                            form.body_en.as_str(),
                            page.body_en.clone().unwrap_or_default(),
                        ),
                    ]
                    .into_iter()
                    .filter_map(|(field, typed, now)| {
                        form_ticket_service::saved_now_note(field, typed, &now)
                    }),
                );
            }
            let form_ticket = form_ticket_service::issue(
                &session,
                &page_scope(id),
                form_ticket_service::redraw_stamp(expected, stale.is_some(), page.updated_at),
            )
            .await;
            let template = page_template(
                &staff,
                crate::staff_text::current().msg_edit_page,
                format!("/admin/content/pages/{id}"),
                false,
                form.slug,
                form.title,
                form.title_en,
                form.body,
                form.body_en,
                form.is_published.is_some(),
                Some(format!("/admin/content/pages/{id}/delete")),
                errors,
                form_ticket,
                stale,
                branch_id,
                branches,
                crate::session::staff_text(&session).await,
            );
            if hx {
                page_form_answer(&template)
            } else {
                render(template)
            }
        }
    }
}

/// Deletes one content page, back to the list.
pub async fn page_delete(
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
    let page = match cms_repository::find_page(&pool, id).await {
        Ok(Some(page)) => page,
        Ok(None) => return super::not_found(),
        Err(e) => return super::server_error("content page load failed", &e),
    };
    if let Err(e) = cms_repository::delete_page(&pool, id).await {
        return super::server_error("content page delete failed", &e);
    }
    super::audit(
        &pool,
        Some(staff.id),
        "content_page.delete",
        Some("content_page"),
        Some(id),
        Some(&page.slug),
    )
    .await;
    if hx {
        return page_rows_answer(&pool, &session).await;
    }
    Redirect::to("/admin/content/pages").into_response()
}

// --- Homepage copy (phase 4, B8) ---

/// The homepage-copy page's template.
async fn homepage_template(
    pool: &PgPool,
    staff: &StaffIdentity,
    session: &Session,
    saved: bool,
    form: Option<LandingForm>,
    errors: Vec<FieldError>,
    section_draft: Option<SectionDraft>,
) -> HomepageSettingsTemplate {
    let (branch_id, branches) = crate::session::branch_context(pool, session, staff).await;
    let no_profile = !cms_repository::profile_exists(pool, branch_id).await;
    let form = match form {
        Some(form) => form,
        None => {
            let copy = cms_repository::get_landing(pool, branch_id).await;
            LandingForm {
                landing_tagline: copy.landing_tagline,
                landing_tagline_en: copy.landing_tagline_en,
                landing_hero_title: copy.landing_hero_title,
                landing_hero_title_en: copy.landing_hero_title_en,
                landing_story_title: copy.landing_story_title,
                landing_story_title_en: copy.landing_story_title_en,
                landing_story_body: copy.landing_story_body,
                landing_story_body_en: copy.landing_story_body_en,
                landing_marquee: copy.landing_marquee,
                landing_marquee_en: copy.landing_marquee_en,
                landing_story_item_id: copy
                    .landing_story_item_id
                    .map(|id| id.to_string())
                    .unwrap_or_default(),
                landing_hero_image: copy.landing_hero_image,
            }
        }
    };
    let hero_choices = cms_repository::hero_photo_choices(pool, branch_id).await;
    let hero_preview = hero_choices
        .iter()
        .find(|(path, _)| path == form.landing_hero_image.trim())
        .map(|(path, _)| crate::image_paths::thumb_path(path));
    HomepageSettingsTemplate {
        asset_version: crate::asset_fingerprint().to_string(),
        text: crate::session::staff_text(session).await,
        staff_name: staff.display_name.clone(),
        can_counter_entry: staff.has_permission(crate::models::staff::PERMISSION_ORDER_UPDATE),
        can_settings: staff.has_permission(crate::models::staff::PERMISSION_SETTINGS),
        nav_access: crate::views::staff::NavAccess::from_identity(staff),
        nav: "shop",
        branch_id,
        branches,
        saved,
        no_profile,
        form,
        choices: cms_repository::story_photo_choices(pool, branch_id).await,
        hero_choices,
        hero_preview,
        errors,
        sections: cms_repository::list_sections(pool, branch_id).await,
        section_choices: cms_repository::section_category_choices(pool, branch_id).await,
        section_draft,
    }
}

/// The homepage-copy settings page.
pub async fn homepage_page(
    State(pool): State<PgPool>,
    CurrentStaff(staff): CurrentStaff,
    session: Session,
    Query(query): Query<SavedQuery>,
) -> Response {
    if let Some(response) = gate(&pool, staff.id).await {
        return response;
    }
    render(
        homepage_template(
            &pool,
            &staff,
            &session,
            query.saved.is_some(),
            None,
            Vec::new(),
            None,
        )
        .await,
    )
}

/// Saves the homepage copy, back to its own page.
pub async fn homepage_save(
    State(pool): State<PgPool>,
    CurrentStaff(staff): CurrentStaff,
    session: Session,
    headers: axum::http::HeaderMap,
    Form(form): Form<LandingForm>,
) -> Response {
    let hx = super::is_hx(&headers);
    if let Some(response) = gate(&pool, staff.id).await {
        return response;
    }
    let (branch_id, _) = crate::session::branch_context(&pool, &session, &staff).await;
    let choices = cms_repository::story_photo_choices(&pool, branch_id).await;
    let hero_choices = cms_repository::hero_photo_choices(&pool, branch_id).await;
    let copy = match cms_admin::landing_values(&form, &choices, &hero_choices) {
        Ok(copy) => copy,
        Err(errors) => {
            return render(
                homepage_template(&pool, &staff, &session, false, Some(form), errors, None).await,
            );
        }
    };
    match cms_repository::update_landing(&pool, branch_id, &copy, staff.id).await {
        Ok(0) => {
            let response = Redirect::to("/admin/content/homepage").into_response();
            if hx {
                super::hx_full_redirect(response)
            } else {
                response
            }
        }
        Ok(_) => {
            super::audit(
                &pool,
                Some(staff.id),
                "shop_profile.update",
                Some("shop_profile"),
                Some(branch_id),
                None,
            )
            .await;
            let response = Redirect::to("/admin/content/homepage?saved=1").into_response();
            if hx {
                super::hx_full_redirect(response)
            } else {
                response
            }
        }
        Err(e) => super::server_error("homepage copy save failed", &e),
    }
}

// --- Homepage food-and-drink sections (WORKBOOK_MENU_HOMEPAGE, D10) ---

/// The answer to a section write that went through: back to
/// the sections with the saved notice (a full redirect for
/// htmx, like the homepage-copy save).
fn section_saved(hx: bool) -> Response {
    let response = Redirect::to("/admin/content/homepage?saved=1#hp-sections").into_response();
    if hx {
        super::hx_full_redirect(response)
    } else {
        response
    }
}

/// The answer to a refused section form: the settings page
/// again with that form's values and field errors (htmx
/// swaps in only the sections block).
async fn section_refused(
    pool: &PgPool,
    staff: &StaffIdentity,
    session: &Session,
    target: Option<i64>,
    form: HomepageSectionForm,
    errors: Vec<FieldError>,
) -> Response {
    let draft = SectionDraft {
        target,
        form,
        errors,
    };
    render(homepage_template(pool, staff, session, false, None, Vec::new(), Some(draft)).await)
}

/// Adds a food-and-drink section for one of the working
/// branch's categories, back to Homepage settings.
pub async fn homepage_section_add(
    State(pool): State<PgPool>,
    CurrentStaff(staff): CurrentStaff,
    session: Session,
    headers: axum::http::HeaderMap,
    Form(form): Form<HomepageSectionForm>,
) -> Response {
    let hx = super::is_hx(&headers);
    if let Some(response) = gate(&pool, staff.id).await {
        return response;
    }
    let (branch_id, _) = crate::session::branch_context(&pool, &session, &staff).await;
    let choices = cms_repository::section_category_choices(&pool, branch_id).await;
    let taken: Vec<i64> = cms_repository::list_sections(&pool, branch_id)
        .await
        .iter()
        .map(|section| section.category_id)
        .collect();
    let (category_id, values) = match cms_admin::section_add_values(&form, &choices, &taken) {
        Ok(checked) => checked,
        Err(errors) => {
            return section_refused(&pool, &staff, &session, None, form, errors).await;
        }
    };
    match cms_repository::insert_section(&pool, branch_id, category_id, &values, staff.id).await {
        Ok(Some(id)) => {
            let label = choices
                .iter()
                .find(|(choice, _)| *choice == category_id)
                .map(|(_, label)| label.as_str());
            super::audit(
                &pool,
                Some(staff.id),
                "homepage_section.add",
                Some("homepage_section"),
                Some(id),
                label,
            )
            .await;
            section_saved(hx)
        }
        Ok(None) => {
            let errors = vec![FieldError::new(
                "category_id",
                crate::staff_text::current().hp_sections_taken,
            )];
            section_refused(&pool, &staff, &session, None, form, errors).await
        }
        Err(e) => super::server_error("homepage section add failed", &e),
    }
}

/// Saves one section's stories and order, back to Homepage
/// settings. A section of another branch is not found.
pub async fn homepage_section_save(
    State(pool): State<PgPool>,
    CurrentStaff(staff): CurrentStaff,
    session: Session,
    headers: axum::http::HeaderMap,
    Path(id): Path<i64>,
    Form(form): Form<HomepageSectionForm>,
) -> Response {
    let hx = super::is_hx(&headers);
    if let Some(response) = gate(&pool, staff.id).await {
        return response;
    }
    let (branch_id, _) = crate::session::branch_context(&pool, &session, &staff).await;
    let section = match cms_repository::find_section(&pool, branch_id, id).await {
        Ok(Some(section)) => section,
        Ok(None) => return super::not_found(),
        Err(e) => return super::server_error("homepage section load failed", &e),
    };
    let values = match cms_admin::section_values(&form) {
        Ok(values) => values,
        Err(errors) => {
            return section_refused(&pool, &staff, &session, Some(id), form, errors).await;
        }
    };
    match cms_repository::update_section(&pool, branch_id, id, &values, staff.id).await {
        Ok(0) => super::not_found(),
        Ok(_) => {
            super::audit(
                &pool,
                Some(staff.id),
                "homepage_section.update",
                Some("homepage_section"),
                Some(id),
                Some(&section.category_name),
            )
            .await;
            section_saved(hx)
        }
        Err(e) => super::server_error("homepage section save failed", &e),
    }
}

/// Removes one section (its category and dishes stay), back
/// to Homepage settings. A section of another branch is not
/// found.
pub async fn homepage_section_remove(
    State(pool): State<PgPool>,
    CurrentStaff(staff): CurrentStaff,
    session: Session,
    headers: axum::http::HeaderMap,
    Path(id): Path<i64>,
) -> Response {
    let hx = super::is_hx(&headers);
    if let Some(response) = gate(&pool, staff.id).await {
        return response;
    }
    let (branch_id, _) = crate::session::branch_context(&pool, &session, &staff).await;
    let section = match cms_repository::find_section(&pool, branch_id, id).await {
        Ok(Some(section)) => section,
        Ok(None) => return super::not_found(),
        Err(e) => return super::server_error("homepage section load failed", &e),
    };
    match cms_repository::delete_section(&pool, branch_id, id).await {
        Ok(0) => super::not_found(),
        Ok(_) => {
            super::audit(
                &pool,
                Some(staff.id),
                "homepage_section.remove",
                Some("homepage_section"),
                Some(id),
                Some(&section.category_name),
            )
            .await;
            section_saved(hx)
        }
        Err(e) => super::server_error("homepage section remove failed", &e),
    }
}
