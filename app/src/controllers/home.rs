//! The customer landing page controller.

use axum::response::Response;

use crate::views::home::HomeTemplate;

/// Renders the customer landing page.
pub async fn home() -> Response {
    super::render(HomeTemplate {
        asset_version: crate::asset_fingerprint().to_string(),
    })
}
