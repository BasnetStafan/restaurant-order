//! The printer setup page (/admin/printers): printer
//! channel, host/port, MAC and format per station,
//! plus the CloudPRNT credentials — editable here
//! instead of only in the server config file
//! (Basnet, 2026-11-20).
//!
//! Storage follows the shop_profile pattern: the
//! page's row (printer_settings) wins per field, the
//! config file is the fallback for anything unset, so
//! a fresh install behaves exactly as before. Saves
//! take effect on the next job or poll — the print
//! paths resolve settings at work time through
//! printer_settings::load_effective; nothing here (or
//! there) caches them, and no restart is involved.
//!
//! Access is the `settings` permission, read fresh
//! from the account row on every request (the same
//! per-request check as the counter-entry gate): no
//! grant, no page, no save, no sidebar entry. The
//! CloudPRNT credential is write-only on the form: it
//! is never rendered back, only its set/unset state
//! and source are shown.

use axum::Form;
use axum::extract::{Query, State};
use axum::http::HeaderMap;
use axum::response::{IntoResponse, Redirect, Response};
use serde::Deserialize;
use sqlx::PgPool;
use tower_sessions::Session;

use crate::config::{PrinterChannel, PrinterFormat};
use crate::controllers::render;
use crate::models::staff::PERMISSION_SETTINGS;
use crate::repositories::printer_settings_repository;
use crate::services::form_ticket_service;
use crate::services::printer_settings::{
    self, EffectivePrinters, PrinterSettingsForm, StationEffective, StationForm,
};
use crate::session::CurrentStaff;
use crate::validation::FieldError;
use crate::views::staff::items::SelectOption;
use crate::views::staff::printers::{PrintersTemplate, StationSettingsView};

/// The page's gate: the signed-in staff member must
/// currently hold the settings permission.
async fn gate(pool: &PgPool, staff_id: i64) -> Option<Response> {
    match crate::services::staff_auth::has_permission(pool, staff_id, PERMISSION_SETTINGS).await {
        Ok(true) => None,
        Ok(false) => Some(super::forbidden(
            crate::staff_text::current().msg_printer_setup_is_not_permitted,
            &crate::staff_text::current().no_permission(crate::models::staff::PERMISSION_SETTINGS),
        )),
        Err(e) => Some(super::server_error("permission check failed", &e)),
    }
}

/// "Setup page" / "Config file" for a field's source.
fn source(from_page: bool) -> String {
    if from_page {
        crate::staff_text::current().msg_setup_page.to_string()
    } else {
        crate::staff_text::current().msg_config_file.to_string()
    }
}

/// Channel choices with the effective one selected.
fn channel_options(channel: PrinterChannel) -> Vec<SelectOption> {
    vec![
        SelectOption {
            value: "tcp".to_string(),
            label: crate::staff_text::current()
                .msg_tcp_the_app_pushes_jobs
                .to_string(),
            selected: channel == PrinterChannel::Tcp,
        },
        SelectOption {
            value: "cloudprnt".to_string(),
            label: crate::staff_text::current()
                .msg_cloudprnt_the_printer_polls_the
                .to_string(),
            selected: channel == PrinterChannel::CloudPrnt,
        },
    ]
}

/// Format choices with the effective one selected.
fn format_options(format: PrinterFormat) -> Vec<SelectOption> {
    vec![
        SelectOption {
            value: "escpos".to_string(),
            label: crate::staff_text::current()
                .msg_esc_pos_epson_tm_series
                .to_string(),
            selected: format == PrinterFormat::EscPos,
        },
        SelectOption {
            value: "starprnt".to_string(),
            label: crate::staff_text::current()
                .msg_starprnt_star_mc_print_series
                .to_string(),
            selected: format == PrinterFormat::StarPrnt,
        },
    ]
}

/// One station's page block from its effective values.
fn station_view(title: &str, prefix: &str, station: &StationEffective) -> StationSettingsView {
    StationSettingsView {
        title: title.to_string(),
        prefix: prefix.to_string(),
        channel_options: channel_options(station.channel),
        channel_source: source(station.channel_from_page),
        host: station.host.clone(),
        host_source: source(station.host_from_page),
        port: station.port.to_string(),
        port_source: source(station.port_from_page),
        mac: station.mac.clone(),
        mac_source: source(station.mac_from_page),
        format_options: format_options(station.format),
        format_source: source(station.format_from_page),
        auth_username: station.cloudprnt_username.clone().unwrap_or_default(),
        auth_state: if station.cloudprnt_username.is_some()
            && station.cloudprnt_credential.is_some()
        {
            crate::staff_text::current()
                .msg_this_station_has_its_own
                .to_string()
        } else if station.cloudprnt_username.is_some() || station.cloudprnt_credential.is_some() {
            crate::staff_text::current()
                .msg_station_login_half_set_the
                .to_string()
        } else {
            crate::staff_text::current()
                .msg_uses_the_shared_cloudprnt_login
                .to_string()
        },
        auth_credential_state: match &station.cloudprnt_credential {
            Some(_) => crate::staff_text::current()
                .msg_set_for_this_station_hidden
                .to_string(),
            None => crate::staff_text::current()
                .msg_not_set_for_this_station
                .to_string(),
        },
    }
}

/// One station's page block from a refused form's
/// echoes (the typed values come back; the sources
/// still describe the stored state).
fn station_view_echo(
    title: &str,
    prefix: &str,
    form: &StationForm,
    auth_username: &str,
    station: &StationEffective,
) -> StationSettingsView {
    let mut view = station_view(title, prefix, station);
    view.channel_options = channel_options(PrinterChannel::from_config(&form.channel));
    view.host = form.host.clone();
    view.port = form.port.clone();
    view.mac = form.mac.clone();
    view.format_options = format_options(PrinterFormat::from_config(&form.format));
    view.auth_username = auth_username.to_string();
    view
}

/// The re-render for a refused save (validation or the
/// station-pair coherence check): the typed values echo
/// back, the sources still describe the stored state.
#[allow(clippy::too_many_arguments)]
async fn form_error_page(
    pool: &PgPool,
    staff: &crate::models::staff::StaffIdentity,
    session: &Session,
    headers: &HeaderMap,
    effective: &EffectivePrinters,
    form: &PrinterSettingsForm,
    errors: Vec<FieldError>,
) -> Response {
    render(build_form_error(pool, staff, session, headers, effective, form, errors).await)
}

/// The CloudPRNT server URL for the printers' own web
/// pages, derived from this request: the forwarded
/// scheme when a proxy set one, else http; the Host
/// see why, instead of saving a half pair.
fn station_pair_errors(
    form: &PrinterSettingsForm,
    values: &crate::models::printer_settings::PrinterSettings,
    effective: &EffectivePrinters,
) -> Vec<FieldError> {
    let mut errors = Vec::new();
    for (username, typed, stored, field, label) in [
        (
            &values.kitchen_cloudprnt_username,
            &form.kitchen_cloudprnt_credential,
            &effective.kitchen.cloudprnt_credential,
            "kitchen_cloudprnt_credential",
            crate::staff_text::current().msg_kitchen,
        ),
        (
            &values.counter_cloudprnt_username,
            &form.counter_cloudprnt_credential,
            &effective.counter.cloudprnt_credential,
            "counter_cloudprnt_credential",
            crate::staff_text::current().msg_counter,
        ),
    ] {
        if username.is_some() && typed.trim().is_empty() && stored.is_none() {
            let message = format!(
                "{label} station user name needs a credential — type one, or clear the user name to keep the shared login."
            );
            errors.push(FieldError::new(field, &message));
        }
    }
    errors
}

/// The CloudPRNT server URL for the printers' own web
/// pages, derived from this request: the forwarded
/// scheme when a proxy set one, else http; the Host
/// header as addressed.
fn cloudprnt_url(headers: &HeaderMap) -> String {
    // The URL is pasted into the printers themselves,
    // which then present the shop's CloudPRNT credentials
    // to whatever it names (CR-15) — so the forwarded
    // scheme is honoured only behind a trusted proxy
    // (the session's own rule for forwarded headers),
    // and a Host that is not host-shaped falls back to
    // the local address instead of being echoed into a
    // credential-bearing URL.
    let scheme = if crate::config::CONFIG.trust_proxy_headers {
        headers
            .get("x-forwarded-proto")
            .and_then(|value| value.to_str().ok())
            .filter(|proto| *proto == "http" || *proto == "https")
            .unwrap_or("http")
    } else {
        "http"
    };
    let host = headers
        .get("host")
        .and_then(|value| value.to_str().ok())
        .filter(|host| is_host_shaped(host))
        .unwrap_or("127.0.0.1:3200");
    format!("{scheme}://{host}/cloudprnt")
}

/// Whether a Host header value is shaped like a host
/// (name or address, optional port): non-empty, and
/// nothing that could break out of the URL's authority
/// component.
fn is_host_shaped(host: &str) -> bool {
    !host.is_empty()
        && host.len() <= 255
        && host
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b':' | b'[' | b']'))
}

/// The form-ticket scope for the printer settings
/// (docs/LOCKING_INVENTORY.md).
const PRINTERS_SCOPE: &str = "printer_settings";

/// Mints a fresh ticket for the setup form from the
/// row's current stamp.
async fn fresh_ticket(pool: &PgPool, branch_id: i64, session: &Session) -> String {
    match printer_settings_repository::find_updated_at(pool, branch_id).await {
        Ok(Some(stamp)) => {
            form_ticket_service::issue(session, PRINTERS_SCOPE, stamp.timestamp_micros()).await
        }
        // No row yet (a branch from before every branch got
        // one, FN-1): the first save inserts it. The epoch
        // stamp can never match a real row, so a row that
        // appears meanwhile still reads as stale.
        Ok(None) => form_ticket_service::issue(session, PRINTERS_SCOPE, 0).await,
        Err(e) => {
            // Not silent (CR-30): the form renders
            // ticketless and its save will be refused as
            // stale; this log is the only place that
            // story is visible.
            tracing::error!("printer settings form-ticket stamp read failed: {e}");
            String::new()
        }
    }
}

/// The stale save's landing: the page re-rendered from
/// the CURRENT stored values with the shared
/// explanation and a fresh ticket.
async fn stale_page(
    pool: &PgPool,
    staff: &crate::models::staff::StaffIdentity,
    session: &Session,
    headers: &HeaderMap,
) -> Response {
    render(build_stale(pool, staff, session, headers).await)
}

/// Builds the page.
#[allow(clippy::too_many_arguments)]
fn build_page(
    staff: &crate::models::staff::StaffIdentity,
    headers: &HeaderMap,
    effective: &EffectivePrinters,
    kitchen: StationSettingsView,
    counter: StationSettingsView,
    username: String,
    saved: bool,
    errors: Vec<FieldError>,
    form_ticket: String,
    stale_message: Option<String>,
    branch_id: i64,
    branches: Vec<crate::models::branch::BranchOption>,
    text: crate::staff_text::StaffText,
) -> PrintersTemplate {
    PrintersTemplate {
        asset_version: crate::asset_fingerprint().to_string(),
        text,
        staff_name: staff.display_name.clone(),
        can_counter_entry: staff.has_permission(crate::models::staff::PERMISSION_ORDER_UPDATE),
        can_settings: true,
        nav_access: crate::views::staff::NavAccess::from_identity(staff),
        nav: "printers",
        branch_id,
        branches,
        saved,
        errors,
        kitchen,
        counter,
        cloudprnt_username: username,
        username_source: source(effective.username_from_page),
        credential_state: match &effective.cloudprnt_credential {
            Some(_) if effective.credential_from_page => crate::staff_text::current()
                .msg_set_on_this_page_hidden
                .to_string(),
            Some(_) => crate::staff_text::current()
                .msg_set_in_the_server_environment
                .to_string(),
            None => crate::staff_text::current()
                .msg_not_set_cloudprnt_stays_closed
                .to_string(),
        },
        cloudprnt_url: cloudprnt_url(headers),
        form_ticket,
        stale_message,
    }
}

/// Renders the page.
#[allow(clippy::too_many_arguments)]
fn page(
    staff: &crate::models::staff::StaffIdentity,
    headers: &HeaderMap,
    effective: &EffectivePrinters,
    kitchen: StationSettingsView,
    counter: StationSettingsView,
    username: String,
    saved: bool,
    errors: Vec<FieldError>,
    form_ticket: String,
    stale_message: Option<String>,
    branch_id: i64,
    branches: Vec<crate::models::branch::BranchOption>,
    text: crate::staff_text::StaffText,
) -> Response {
    render(build_page(
        staff,
        headers,
        effective,
        kitchen,
        counter,
        username,
        saved,
        errors,
        form_ticket,
        stale_message,
        branch_id,
        branches,
        text,
    ))
}

/// The HX answer for a settings save: the rebuilt form
/// region.
fn printers_form_answer(template: &PrintersTemplate) -> Response {
    super::fragment_response(super::fragment(
        crate::views::staff::printers::PrintersFormTemplate::from_page(template),
    ))
}

/// Builds the stale save's landing as a template (the
/// current stored values, the shared explanation, a
/// fresh ticket).
async fn build_stale(
    pool: &PgPool,
    staff: &crate::models::staff::StaffIdentity,
    session: &Session,
    headers: &HeaderMap,
) -> PrintersTemplate {
    let (branch_id, branches) = crate::session::branch_context(pool, session, staff).await;
    let effective = printer_settings::load_effective(pool, branch_id).await;
    build_page(
        staff,
        headers,
        &effective,
        station_view(
            crate::staff_text::current().msg_kitchen_printer,
            "kitchen",
            &effective.kitchen,
        ),
        station_view(
            crate::staff_text::current().msg_counter_printer,
            "counter",
            &effective.counter,
        ),
        effective.cloudprnt_username.clone().unwrap_or_default(),
        false,
        Vec::new(),
        fresh_ticket(pool, branch_id, session).await,
        Some(crate::messages::STALE_FORM_MESSAGE.to_string()),
        branch_id,
        branches,
        crate::session::staff_text(session).await,
    )
}

/// Builds the saved landing as a template (the setup
/// page's build with the saved flag set).
async fn build_saved(
    pool: &PgPool,
    staff: &crate::models::staff::StaffIdentity,
    session: &Session,
    headers: &HeaderMap,
) -> PrintersTemplate {
    let (branch_id, branches) = crate::session::branch_context(pool, session, staff).await;
    let effective = printer_settings::load_effective(pool, branch_id).await;
    build_page(
        staff,
        headers,
        &effective,
        station_view(
            crate::staff_text::current().msg_kitchen_printer,
            "kitchen",
            &effective.kitchen,
        ),
        station_view(
            crate::staff_text::current().msg_counter_printer,
            "counter",
            &effective.counter,
        ),
        effective.cloudprnt_username.clone().unwrap_or_default(),
        true,
        Vec::new(),
        fresh_ticket(pool, branch_id, session).await,
        None,
        branch_id,
        branches,
        crate::session::staff_text(session).await,
    )
}

/// Builds the validation-refusal landing as a template
/// (the submitted values echoed, the errors listed).
async fn build_form_error(
    pool: &PgPool,
    staff: &crate::models::staff::StaffIdentity,
    session: &Session,
    headers: &HeaderMap,
    effective: &EffectivePrinters,
    form: &PrinterSettingsForm,
    errors: Vec<FieldError>,
) -> PrintersTemplate {
    let (branch_id, branches) = crate::session::branch_context(pool, session, staff).await;
    build_page(
        staff,
        headers,
        effective,
        station_view_echo(
            crate::staff_text::current().msg_kitchen_printer,
            "kitchen",
            &form.kitchen,
            &form.kitchen_cloudprnt_username,
            &effective.kitchen,
        ),
        station_view_echo(
            crate::staff_text::current().msg_counter_printer,
            "counter",
            &form.counter,
            &form.counter_cloudprnt_username,
            &effective.counter,
        ),
        form.cloudprnt_username.clone(),
        false,
        errors,
        fresh_ticket(pool, branch_id, session).await,
        None,
        branch_id,
        branches,
        crate::session::staff_text(session).await,
    )
}

/// The saved flag on the redirect target.
#[derive(Debug, Deserialize)]
pub struct PageQuery {
    /// Set after a successful save.
    pub saved: Option<String>,
    /// Set after a refused stale save (kept for parity
    /// with the other guarded pages; this page
    /// re-renders directly instead of redirecting).
    pub stale: Option<String>,
}

/// GET /admin/printers — the setup page, showing every
/// station's effective values and their sources.
pub async fn show(
    State(pool): State<PgPool>,
    CurrentStaff(staff): CurrentStaff,
    session: Session,
    headers: HeaderMap,
    Query(query): Query<PageQuery>,
) -> Response {
    if let Some(response) = gate(&pool, staff.id).await {
        return response;
    }
    let (branch_id, branches) = crate::session::branch_context(&pool, &session, &staff).await;
    let effective = printer_settings::load_effective(&pool, branch_id).await;
    let stale_message = query
        .stale
        .is_some()
        .then(|| crate::messages::STALE_FORM_MESSAGE.to_string());
    page(
        &staff,
        &headers,
        &effective,
        station_view(
            crate::staff_text::current().msg_kitchen_printer,
            "kitchen",
            &effective.kitchen,
        ),
        station_view(
            crate::staff_text::current().msg_counter_printer,
            "counter",
            &effective.counter,
        ),
        effective.cloudprnt_username.clone().unwrap_or_default(),
        query.saved.is_some(),
        Vec::new(),
        fresh_ticket(&pool, branch_id, &session).await,
        stale_message,
        branch_id,
        branches,
        crate::session::staff_text(&session).await,
    )
}

/// The setup form's posted shape.
#[derive(Debug, Deserialize)]
pub struct PrintersForm {
    /// The one-time form ticket
    /// (docs/LOCKING_INVENTORY.md).
    #[serde(default)]
    pub form_ticket: String,
    /// Kitchen channel.
    pub kitchen_channel: String,
    /// Kitchen host.
    pub kitchen_host: String,
    /// Kitchen port.
    pub kitchen_port: String,
    /// Kitchen MAC.
    pub kitchen_mac: String,
    /// Kitchen format.
    pub kitchen_format: String,
    /// Counter channel.
    pub counter_channel: String,
    /// Counter host.
    pub counter_host: String,
    /// Counter port.
    pub counter_port: String,
    /// Counter MAC.
    pub counter_mac: String,
    /// Counter format.
    pub counter_format: String,
    /// CloudPRNT user name.
    pub cloudprnt_username: String,
    /// CloudPRNT credential (blank keeps the current).
    pub cloudprnt_credential: String,
    /// Kitchen station's own CloudPRNT user name (S3-05).
    #[serde(default)]
    pub kitchen_cloudprnt_username: String,
    /// Kitchen station's own CloudPRNT credential (blank
    /// keeps the current).
    #[serde(default)]
    pub kitchen_cloudprnt_credential: String,
    /// Counter station's own CloudPRNT user name (S3-05).
    #[serde(default)]
    pub counter_cloudprnt_username: String,
    /// Counter station's own CloudPRNT credential (blank
    /// keeps the current).
    #[serde(default)]
    pub counter_cloudprnt_credential: String,
}

/// POST /admin/printers — validates everything, then
/// saves all of it or none of it.
pub async fn save(
    State(pool): State<PgPool>,
    CurrentStaff(staff): CurrentStaff,
    session: Session,
    headers: HeaderMap,
    Form(form): Form<PrintersForm>,
) -> Response {
    if let Some(response) = gate(&pool, staff.id).await {
        return response;
    }
    // Spend the form ticket first
    // (docs/LOCKING_INVENTORY.md).
    let hx = super::is_hx(&headers);
    let Some(expected) =
        form_ticket_service::consume(&session, PRINTERS_SCOPE, &form.form_ticket).await
    else {
        if hx {
            return printers_form_answer(&build_stale(&pool, &staff, &session, &headers).await);
        }
        return stale_page(&pool, &staff, &session, &headers).await;
    };
    let settings_form = PrinterSettingsForm {
        kitchen: StationForm {
            channel: form.kitchen_channel.clone(),
            host: form.kitchen_host.clone(),
            port: form.kitchen_port.clone(),
            mac: form.kitchen_mac.clone(),
            format: form.kitchen_format.clone(),
        },
        counter: StationForm {
            channel: form.counter_channel.clone(),
            host: form.counter_host.clone(),
            port: form.counter_port.clone(),
            mac: form.counter_mac.clone(),
            format: form.counter_format.clone(),
        },
        cloudprnt_username: form.cloudprnt_username.clone(),
        cloudprnt_credential: form.cloudprnt_credential.clone(),
        kitchen_cloudprnt_username: form.kitchen_cloudprnt_username.clone(),
        kitchen_cloudprnt_credential: form.kitchen_cloudprnt_credential.clone(),
        counter_cloudprnt_username: form.counter_cloudprnt_username.clone(),
        counter_cloudprnt_credential: form.counter_cloudprnt_credential.clone(),
    };
    let (branch_id, _branches) = crate::session::branch_context(&pool, &session, &staff).await;
    let effective = printer_settings::load_effective(&pool, branch_id).await;
    let values = match printer_settings::validate(&settings_form) {
        Ok(values) => {
            let pair_errors = station_pair_errors(&settings_form, &values, &effective);
            if !pair_errors.is_empty() {
                if hx {
                    return printers_form_answer(
                        &build_form_error(
                            &pool,
                            &staff,
                            &session,
                            &headers,
                            &effective,
                            &settings_form,
                            pair_errors,
                        )
                        .await,
                    );
                }
                return form_error_page(
                    &pool,
                    &staff,
                    &session,
                    &headers,
                    &effective,
                    &settings_form,
                    pair_errors,
                )
                .await;
            }
            values
        }
        Err(errors) => {
            if hx {
                return printers_form_answer(
                    &build_form_error(
                        &pool,
                        &staff,
                        &session,
                        &headers,
                        &effective,
                        &settings_form,
                        errors,
                    )
                    .await,
                );
            }
            return form_error_page(
                &pool,
                &staff,
                &session,
                &headers,
                &effective,
                &settings_form,
                errors,
            )
            .await;
        }
    };
    // A credential typed into the form is stored only
    // as an Argon2id hash (CR-08).
    let values = match printer_settings::hash_typed_credential(values).await {
        Ok(values) => values,
        Err(e) => return super::server_error("printer credential hashing failed", &e),
    };
    let stamp = match form_ticket_service::expected_stamp(Some(expected)) {
        Ok(stamp) => stamp,
        // A stamp that cannot be a timestamp is a stale
        // form (CR-27), never an unguarded save.
        Err(_) => {
            if hx {
                return printers_form_answer(&build_stale(&pool, &staff, &session, &headers).await);
            }
            return stale_page(&pool, &staff, &session, &headers).await;
        }
    };
    match printer_settings_repository::save_settings(&pool, branch_id, &values, staff.id, stamp)
        .await
    {
        Ok(1) => {}
        // The CAS matched nothing: the settings moved
        // after this form was rendered.
        Ok(_) => {
            if hx {
                return printers_form_answer(&build_stale(&pool, &staff, &session, &headers).await);
            }
            return stale_page(&pool, &staff, &session, &headers).await;
        }
        Err(e) => return super::server_error("printer settings save failed", &e),
    }
    super::audit(
        &pool,
        Some(staff.id),
        "printers.save",
        Some("printer_settings"),
        Some(branch_id),
        Some("printer settings updated"),
    )
    .await;
    if hx {
        return printers_form_answer(&build_saved(&pool, &staff, &session, &headers).await);
    }
    Redirect::to("/admin/printers?saved=1").into_response()
}

/// The test print's posted shape (UX-M3): the station.
#[derive(Debug, Deserialize)]
pub struct TestPrintForm {
    /// "kitchen" or "counter".
    pub station: String,
}

/// The inline line for one test job's current state
/// (UX-M3, S-40). A job still waiting past the answer window
/// reads as "No answer", whatever the worker has done yet.
fn test_state_view(
    text: &crate::staff_text::StaffText,
    job: &crate::models::ordering::PrintJob,
    channel: PrinterChannel,
) -> crate::views::staff::printers::PrinterTestStateTemplate {
    use crate::repositories::print_job_repository::TEST_ANSWER_SECS;
    let (state, message, pending) = match job.status.as_str() {
        "printed" => {
            let at = job.printed_at.unwrap_or(job.updated_at);
            let time = at
                .with_timezone(&crate::models::jst::jst())
                .format("%H:%M")
                .to_string();
            (
                "printed",
                text.printers_test_printed.replace("{}", &time),
                false,
            )
        }
        "failed" => match job.last_error.as_deref() {
            Some(error) if error != "no answer from the printer" => (
                "failed",
                text.printers_test_failed.replace("{}", error),
                false,
            ),
            _ => ("failed", text.printers_test_no_answer.to_string(), false),
        },
        _ if (chrono::Utc::now() - job.created_at).num_seconds() >= TEST_ANSWER_SECS => {
            ("failed", text.printers_test_no_answer.to_string(), false)
        }
        "pending" if channel == PrinterChannel::CloudPrnt => {
            ("waiting", text.printers_test_waiting.to_string(), true)
        }
        _ => ("sending", text.printers_test_sending.to_string(), true),
    };
    crate::views::staff::printers::PrinterTestStateTemplate {
        job_id: job.id,
        state,
        message,
        pending,
    }
}

/// POST /admin/printers/test — queues a test print for one
/// station of the working branch, through its saved channel
/// (UX-M3, spec §9). Gated by `settings`; audited as
/// `print.test` with the station and branch, never a
/// credential. A test of the station still waiting answers
/// that test's state instead of queuing a second.
pub async fn test_print(
    State(pool): State<PgPool>,
    CurrentStaff(staff): CurrentStaff,
    session: Session,
    Form(form): Form<TestPrintForm>,
) -> Response {
    if let Some(response) = gate(&pool, staff.id).await {
        return response;
    }
    let target = match form.station.as_str() {
        "kitchen" => "kitchen",
        "counter" => "counter",
        _ => return super::not_found(),
    };
    let (branch_id, branches) = crate::session::branch_context(&pool, &session, &staff).await;
    let (job_id, queued) =
        match crate::repositories::print_job_repository::queue_test(&pool, branch_id, target).await
        {
            Ok(pair) => pair,
            Err(e) => return super::server_error("test print queue failed", &e),
        };
    if queued {
        let branch_name = branches
            .iter()
            .find(|b| b.id == branch_id)
            .map(|b| b.name.clone())
            .unwrap_or_default();
        super::audit(
            &pool,
            Some(staff.id),
            "print.test",
            Some("print_job"),
            Some(job_id),
            Some(&format!(
                "test print to the {target} station, branch {branch_name} (#{branch_id})"
            )),
        )
        .await;
    }
    test_state_answer(&pool, &session, branch_id, job_id).await
}

/// GET /admin/printers/test/{id} — the inline state of one
/// test job of the working branch (UX-M3). Any other job
/// reads as absent.
pub async fn test_state(
    State(pool): State<PgPool>,
    CurrentStaff(staff): CurrentStaff,
    session: Session,
    axum::extract::Path(job_id): axum::extract::Path<i64>,
) -> Response {
    if let Some(response) = gate(&pool, staff.id).await {
        return response;
    }
    let (branch_id, _branches) = crate::session::branch_context(&pool, &session, &staff).await;
    test_state_answer(&pool, &session, branch_id, job_id).await
}

/// The state fragment of one test job of the branch.
async fn test_state_answer(
    pool: &PgPool,
    session: &Session,
    branch_id: i64,
    job_id: i64,
) -> Response {
    let job = match crate::repositories::print_job_repository::find(pool, job_id).await {
        Ok(Some(job)) if job.branch_id == branch_id && job.kind == "test" => job,
        Ok(_) => return super::not_found(),
        Err(e) => return super::server_error("test print load failed", &e),
    };
    let channel = printer_settings::load_effective(pool, branch_id)
        .await
        .station(&job.target)
        .channel;
    let text = crate::session::staff_text(session).await;
    super::fragment_response(super::fragment(test_state_view(&text, &job, channel)))
}
