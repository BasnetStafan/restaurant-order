//! HTTP controllers: the only layer that renders templates.

pub mod cloudprnt;
pub mod customer;
pub mod home;
pub mod square_webhook;
pub mod staff;

use askama::Template;
use axum::http::StatusCode;
use axum::response::{Html, IntoResponse, Response};

/// Renders one Askama template into an HTML response.
///
/// A render failure is logged and answered with a plain 500:
/// details go to the log only, never to the customer.
pub fn render<T: Template>(view: T) -> Response {
    match view.render() {
        Ok(html) => Html(html).into_response(),
        Err(e) => {
            tracing::error!("Failed to render template: {e}");
            (StatusCode::INTERNAL_SERVER_ERROR, "Internal Server Error").into_response()
        }
    }
}
