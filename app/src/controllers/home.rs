//! The customer landing page (public homepage) controller.

use axum::extract::State;
use axum::response::Response;
use sqlx::PgPool;
use tower_sessions::Session;

use crate::controllers::customer::{customer_chrome, is_en, menu_notices, pick_text};
use crate::models::cms::LandingCopy;
use crate::repositories::cms_repository;
use crate::repositories::menu_repository::{self, HighlightedItem};
use crate::views::home::{DishCard, HomeLanding, HomeTemplate};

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
        price_label: crate::pricing::display_price(item.price_yen),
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
    // The shop's own homepage copy (phase 4): the story
    // photo is the chosen item's, else the hero photo.
    let copy = cms_repository::get_landing(&pool, branch_id).await;
    let story_image = match copy.landing_story_item_id {
        Some(item_id) => menu_repository::item_image_path_by_id(&pool, branch_id, item_id)
            .await
            .map(|path| crate::image_paths::medium_path(&path)),
        None => None,
    }
    .or_else(|| hero_image.clone());
    let t = crate::customer_text::texts(en);
    let or_default = |value: &str, default: &str| {
        if value.is_empty() {
            default.to_string()
        } else {
            value.to_string()
        }
    };
    let landing = HomeLanding {
        tagline: LandingCopy::pick(&copy.landing_tagline, &copy.landing_tagline_en, en).to_string(),
        hero_title: or_default(
            LandingCopy::pick(&copy.landing_hero_title, &copy.landing_hero_title_en, en),
            t.landing_hero_title,
        ),
        story_title: or_default(
            LandingCopy::pick(&copy.landing_story_title, &copy.landing_story_title_en, en),
            t.landing_story_title,
        ),
        story_body: LandingCopy::pick(&copy.landing_story_body, &copy.landing_story_body_en, en)
            .to_string(),
        marquee: LandingCopy::pick(&copy.landing_marquee, &copy.landing_marquee_en, en).to_string(),
    };
    super::render(HomeTemplate {
        asset_version: crate::asset_fingerprint().to_string(),
        en,
        t,
        chrome: customer_chrome(&pool, en).await,
        hero_image,
        notices,
        signatures,
        popular,
        story_image,
        landing,
    })
}
