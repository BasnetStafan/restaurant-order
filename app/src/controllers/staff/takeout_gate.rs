//! The staff side of the branch's takeout switch (first-release
//! scope, WORKBOOK_RELEASE_SCOPE RS-04): counter entry's takeout
//! mode, its receipts and its hold are closed while the working
//! branch has takeout off. Dine-in counter entry is untouched.

use axum::body::Body;
use axum::extract::{FromRequestParts, Request, State};
use axum::http::{Method, StatusCode};
use axum::middleware::Next;
use axum::response::{IntoResponse, Redirect, Response};
use sqlx::PgPool;
use tower_sessions::Session;

use crate::session::CurrentStaff;

/// The counter-entry URL that shows the switched-off page.
const TAKEOUT_MODE_PATH: &str = "/admin/counter-entry?mode=takeout";

/// The largest counter-entry form body read to find its mode.
const BODY_LIMIT: usize = 1 << 20;

/// Whether an urlencoded query or body asks for takeout mode.
fn asks_takeout(encoded: &[u8]) -> bool {
    form_urlencoded::parse(encoded).any(|(key, value)| key == "mode" && value == "takeout")
}

/// The receipts, hold and draft paths are takeout's own.
fn takeout_only_path(path: &str) -> bool {
    path == "/admin/counter-entry/hold" || path.starts_with("/admin/counter-entry/drafts")
}

/// Middleware on the counter-entry routes: a request with
/// takeout intent (`mode=takeout` in the query or the form
/// body, or a takeout-only path) for a branch with takeout off
/// gets the switched-off page (a GET) or is sent to it (a post;
/// htmx posts through HX-Redirect). Nothing is written.
pub async fn counter_entry(State(pool): State<PgPool>, req: Request, next: Next) -> Response {
    let path = req.uri().path().to_string();
    let mut takeout = takeout_only_path(&path)
        || req
            .uri()
            .query()
            .is_some_and(|query| asks_takeout(query.as_bytes()));
    let (mut parts, body) = req.into_parts();
    let body = if parts.method == Method::POST && !takeout {
        match axum::body::to_bytes(body, BODY_LIMIT).await {
            Ok(bytes) => {
                takeout = asks_takeout(&bytes);
                Body::from(bytes)
            }
            Err(_) => return StatusCode::PAYLOAD_TOO_LARGE.into_response(),
        }
    } else {
        body
    };
    if !takeout {
        return next.run(Request::from_parts(parts, body)).await;
    }
    let staff = match CurrentStaff::from_request_parts(&mut parts, &pool).await {
        Ok(CurrentStaff(staff)) => staff,
        Err(rejection) => return rejection.into_response(),
    };
    let Some(session) = parts.extensions.get::<Session>().cloned() else {
        return StatusCode::FORBIDDEN.into_response();
    };
    let (branch_id, branches) = crate::session::branch_context(&pool, &session, &staff).await;
    if crate::repositories::cms_repository::takeout_enabled(&pool, branch_id).await {
        return next.run(Request::from_parts(parts, body)).await;
    }
    if parts.method != Method::GET {
        let response = Redirect::to(TAKEOUT_MODE_PATH).into_response();
        return if super::is_hx(&parts.headers) {
            super::hx_full_redirect(response)
        } else {
            response
        };
    }
    let text = crate::session::staff_text(&session).await;
    let mut exits = vec![(
        "/admin/counter-entry?mode=dine_in".to_string(),
        text.takeout_off_back.to_string(),
    )];
    if staff.has_permission(crate::models::staff::PERMISSION_CONTENT) {
        exits.push((
            "/admin/content/shop#shop-takeout".to_string(),
            text.takeout_off_settings.to_string(),
        ));
    }
    crate::controllers::render(crate::views::staff::error::SwitchedOffTemplate {
        asset_version: crate::asset_fingerprint().to_string(),
        heading: text.takeout_off_title.to_string(),
        message: text.takeout_off_body.to_string(),
        text,
        staff_name: staff.display_name.clone(),
        can_counter_entry: staff.has_permission(crate::models::staff::PERMISSION_ORDER_UPDATE),
        can_settings: staff.has_permission(crate::models::staff::PERMISSION_SETTINGS),
        nav_access: crate::views::staff::NavAccess::from_identity(&staff),
        nav: "counter_entry",
        branch_id,
        branches,
        exits,
    })
}

#[cfg(test)]
mod tests {
    use super::{asks_takeout, takeout_only_path};

    #[test]
    fn takeout_intent_is_read_from_the_mode_field_and_the_takeout_paths() {
        assert!(asks_takeout(b"mode=takeout"));
        assert!(asks_takeout(b"csrf_token=x&mode=takeout&qty=1"));
        assert!(!asks_takeout(b"mode=dine_in&table_id=3"));
        assert!(!asks_takeout(b"name=takeout"));
        assert!(!asks_takeout(b""));
        assert!(takeout_only_path("/admin/counter-entry/hold"));
        assert!(takeout_only_path("/admin/counter-entry/drafts"));
        assert!(takeout_only_path("/admin/counter-entry/drafts/5/delete"));
        assert!(!takeout_only_path("/admin/counter-entry/place"));
    }
}
