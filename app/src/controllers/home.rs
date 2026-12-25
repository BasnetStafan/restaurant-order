//! The customer landing page (public homepage) controller.

use axum::extract::State;
use axum::response::Response;
use sqlx::PgPool;
use tower_sessions::Session;

use crate::controllers::customer::{customer_chrome, is_en, menu_notices, pick_text};
use crate::repositories::menu_repository::{self, HighlightedItem};
use crate::views::home::{DishCard, HomeTemplate};

/// "¥1,300" — yen with thousands separators, the card format.
fn price_label(price_yen: i64) -> String {
    let digits = price_yen.to_string();
    let mut grouped = String::new();
    for (i, ch) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            grouped.push(',');
        }
        grouped.push(ch);
    }
    format!("¥{grouped}")
}

/// Resolves one highlighted item into a homepage dish card
/// in the active language; the other language's name rides
/// along as the small-caps sub-line.
fn dish_card(item: &HighlightedItem, en: bool) -> DishCard {
    let name = pick_text(&item.name, item.name_en.as_deref(), en).to_string();
    let sub_name = if en {
        item.name.clone()
    } else {
        item.name_en.clone().unwrap_or_default()
    };
    DishCard {
        name,
        sub_name,
        description: pick_text(
            item.description.as_deref().unwrap_or_default(),
            item.description_en.as_deref(),
            en,
        )
        .to_string(),
        price_label: price_label(item.price_yen),
        image: item
            .image_path
            .as_deref()
            .map(crate::image_paths::medium_path),
    }
}

/// Renders the customer landing page (the public homepage).
pub async fn home(State(pool): State<PgPool>, session: Session) -> Response {
    let en = is_en(&session).await;
    let branch_id = crate::repositories::branch_repository::default_branch_id(&pool)
        .await
        .unwrap_or(1);
    let hero_image = crate::repositories::menu_repository::hero_image_path(&pool, branch_id)
        .await
        .map(|path| crate::image_paths::medium_path(&path));
    let notices = menu_notices(&pool, en).await;
    let signatures = menu_repository::highlighted_items(&pool, branch_id, "recommended")
        .await
        .iter()
        .map(|item| dish_card(item, en))
        .collect();
    let popular = menu_repository::highlighted_items(&pool, branch_id, "popular")
        .await
        .iter()
        .map(|item| dish_card(item, en))
        .collect();
    // The story photo is the dinner thali's (the fullest
    // table shot); without it the story borrows the hero.
    let story_image = menu_repository::item_image_path(&pool, branch_id, "Dinner Thali Set")
        .await
        .map(|path| crate::image_paths::medium_path(&path))
        .or_else(|| hero_image.clone());
    super::render(HomeTemplate {
        asset_version: crate::asset_fingerprint().to_string(),
        en,
        t: crate::customer_text::texts(en),
        chrome: customer_chrome(&pool, en).await,
        hero_image,
        notices,
        signatures,
        popular,
        story_image,
    })
}
