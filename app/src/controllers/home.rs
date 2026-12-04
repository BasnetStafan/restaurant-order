//! The customer landing page controller.

use axum::extract::State;
use axum::response::Response;
use sqlx::PgPool;
use tower_sessions::Session;

use crate::controllers::customer::{customer_chrome, is_en};
use crate::views::home::HomeTemplate;

/// Renders the customer landing page.
pub async fn home(State(pool): State<PgPool>, session: Session) -> Response {
    let en = is_en(&session).await;
    let branch_id = crate::repositories::branch_repository::default_branch_id(&pool)
        .await
        .unwrap_or(1);
    let hero_image = crate::repositories::menu_repository::hero_image_path(&pool, branch_id)
        .await
        .map(|path| crate::image_paths::medium_path(&path));
    super::render(HomeTemplate {
        asset_version: crate::asset_fingerprint().to_string(),
        en,
        t: crate::customer_text::texts(en),
        chrome: customer_chrome(&pool, en).await,
        hero_image,
    })
}
