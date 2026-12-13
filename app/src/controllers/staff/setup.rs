//! UX-M2: the branch setup checklist page and its "not
//! applicable" marks (workbook W4-31..37).

use axum::{
    Form,
    extract::State,
    http::HeaderMap,
    response::{IntoResponse, Redirect, Response},
};
use serde::Deserialize;
use sqlx::PgPool;
use tower_sessions::Session;

use crate::controllers::render;
use crate::models::staff::StaffIdentity;
use crate::services::setup_checklist::{self, StepState};
use crate::session::CurrentStaff;
use crate::staff_text::StaffText;
use crate::views::staff::setup::{SetupCardView, SetupListTemplate, SetupStepView, SetupTemplate};

/// Builds the card view from the step states.
pub fn card_view(text: &StaffText, steps: &[StepState]) -> SetupCardView {
    let settled = steps.iter().filter(|s| s.settled()).count();
    let rows = steps
        .iter()
        .map(|s| {
            let (state, state_text) = if s.done {
                ("done", text.setup_state_done)
            } else if s.not_applicable {
                ("na", text.setup_state_na)
            } else {
                ("open", text.setup_state_open)
            };
            SetupStepView {
                key: s.key,
                label: text.setup_step_label(s.key),
                href: s.href,
                state,
                state_text,
                can_fix: s.can_fix,
            }
        })
        .collect();
    SetupCardView {
        steps: rows,
        progress_text: text.fill3(text.setup_progress, settled, steps.len(), ""),
        settled,
        total: steps.len(),
    }
}

/// Whether the account can fix any step at all: the page's
/// gate, and the Settings tile's.
pub fn can_use(staff: &StaffIdentity) -> bool {
    setup_checklist::STEPS
        .iter()
        .any(|(_, _, permission)| staff.has_permission(permission))
}

/// GET /admin/setup — the checklist, reachable from the
/// Settings group even when every step is settled.
pub async fn page(
    State(pool): State<PgPool>,
    session: Session,
    CurrentStaff(staff): CurrentStaff,
) -> Response {
    let text = crate::staff_text::texts(crate::session::staff_locale(&session).await);
    if !can_use(&staff) {
        return super::forbidden(text.setup_title, text.setup_no_fix);
    }
    let (branch_id, branches) = crate::session::branch_context(&pool, &session, &staff).await;
    let steps = match setup_checklist::load(&pool, branch_id, &staff).await {
        Ok(steps) => steps,
        Err(e) => return super::server_error("setup checklist load failed", &e),
    };
    let card = card_view(&text, &steps);
    let all_settled = card.settled == card.total;
    render(SetupTemplate {
        asset_version: crate::asset_fingerprint().to_string(),
        can_counter_entry: staff.has_permission(crate::models::staff::PERMISSION_ORDER_UPDATE),
        can_settings: staff.has_permission(crate::models::staff::PERMISSION_SETTINGS),
        nav_access: crate::views::staff::NavAccess::from_identity(&staff),
        staff_name: staff.display_name.clone(),
        nav: "setup",
        branch_id,
        branches,
        card,
        all_settled,
        text,
    })
}

/// The mark/undo form.
#[derive(Debug, Deserialize)]
pub struct MarkForm {
    /// The step key.
    pub step: String,
    /// "1" marks not applicable, anything else undoes it.
    #[serde(default)]
    pub not_applicable: String,
}

/// POST /admin/setup/mark — marks a step not applicable, or
/// undoes the mark (W4-33). Only an account that could fix
/// the step may say it does not apply; the permission is read
/// fresh. Both moves are audited.
pub async fn mark(
    State(pool): State<PgPool>,
    session: Session,
    CurrentStaff(staff): CurrentStaff,
    headers: HeaderMap,
    Form(form): Form<MarkForm>,
) -> Response {
    let text = crate::staff_text::texts(crate::session::staff_locale(&session).await);
    let step = form.step.trim();
    let Some(permission) = setup_checklist::permission_for(step) else {
        return super::not_found();
    };
    match crate::services::staff_auth::has_permission(&pool, staff.id, permission).await {
        Ok(true) => {}
        Ok(false) => return super::forbidden(text.setup_title, &text.no_permission(permission)),
        Err(e) => return super::server_error("permission check failed", &e),
    }
    let (branch_id, _) = crate::session::branch_context(&pool, &session, &staff).await;
    let marking = form.not_applicable == "1";
    let changed = if marking {
        setup_checklist::mark_not_applicable(&pool, branch_id, step, staff.id).await
    } else {
        setup_checklist::unmark(&pool, branch_id, step).await
    };
    match changed {
        Ok(true) => {
            let (action, what) = if marking {
                ("setup.not_applicable", "marked not applicable")
            } else {
                ("setup.applicable", "not applicable undone")
            };
            super::audit(
                &pool,
                Some(staff.id),
                action,
                Some("branch"),
                Some(branch_id),
                Some(&format!("setup step {step} {what}, branch #{branch_id}")),
            )
            .await;
        }
        Ok(false) => {}
        Err(e) => return super::server_error("setup mark failed", &e),
    }
    if !super::is_hx(&headers) {
        return Redirect::to("/admin/setup").into_response();
    }
    let steps = match setup_checklist::load(&pool, branch_id, &staff).await {
        Ok(steps) => steps,
        Err(e) => return super::server_error("setup checklist load failed", &e),
    };
    let card = card_view(&text, &steps);
    let all_settled = card.settled == card.total;
    super::fragment_response(super::fragment(SetupListTemplate {
        text,
        card,
        all_settled,
    }))
}
