//! The customer information pages (Phase B CMS): one
//! published content page at /info/{slug}; unpublished or
//! unknown slugs are a plain 404. Bodies are plain text,
//! split into paragraphs on blank lines; Askama escapes
//! everything on render.

use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use sqlx::PgPool;
use tower_sessions::Session;

use super::{customer_chrome, is_en, pick_text};
use crate::controllers::render;
use crate::repositories::cms_repository;
use crate::views::customer::info::InfoPageTemplate;

/// GET /info/{slug} — renders one published content page.
pub async fn info_page(
    State(pool): State<PgPool>,
    session: Session,
    Path(slug): Path<String>,
) -> Response {
    let en = is_en(&session).await;
    let page = match cms_repository::find_published_page_by_slug(&pool, &slug).await {
        Ok(Some(page)) => page,
        Ok(None) => return StatusCode::NOT_FOUND.into_response(),
        Err(error) => {
            tracing::error!("info page load failed: {error}");
            return StatusCode::INTERNAL_SERVER_ERROR.into_response();
        }
    };
    let body = pick_text(&page.body, page.body_en.as_deref(), en);
    let paragraphs: Vec<String> = body
        .split("\n\n")
        .map(str::trim)
        .filter(|p| !p.is_empty())
        .map(str::to_string)
        .collect();
    render(InfoPageTemplate {
        asset_version: crate::asset_fingerprint().to_string(),
        en,
        title: pick_text(&page.title, page.title_en.as_deref(), en).to_string(),
        paragraphs,
        chrome: customer_chrome(&pool, en).await,
    })
}
