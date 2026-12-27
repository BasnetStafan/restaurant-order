//! The customer landing page (public homepage) controller.

use axum::extract::State;
use axum::response::Response;
use sqlx::PgPool;
use tower_sessions::Session;

use crate::controllers::customer::{customer_chrome, is_en, menu_notices, pick_text};
use crate::models::cms::LandingCopy;
use crate::repositories::cms_repository;
use crate::repositories::menu_repository::{self, HighlightedItem};
use crate::views::home::{
    DishCard, GlanceCard, HomeDishView, HomeLanding, HomeTemplate, SectionCard, VisitMap,
};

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

/// One dish for a homepage list, in the guest's language.
fn dish_view(
    dish: &menu_repository::HomeDish,
    en: bool,
    t: &crate::customer_text::UiText,
) -> HomeDishView {
    HomeDishView {
        name: pick_text(&dish.name, dish.name_en.as_deref(), en).to_string(),
        sub_name: if en {
            dish.name.clone()
        } else {
            dish.name_en.clone().unwrap_or_default()
        },
        description: pick_text(
            dish.description.as_deref().unwrap_or_default(),
            dish.description_en.as_deref(),
            en,
        )
        .to_string(),
        price_label: crate::pricing::display_price(dish.price_yen),
        image: dish
            .image_path
            .as_deref()
            .filter(|path| !path.is_empty())
            .map(crate::image_paths::thumb_path),
        badge: match dish.highlight.as_str() {
            "recommended" => Some(t.recommended),
            "popular" => Some(t.popular),
            _ => None,
        },
    }
}

/// "13 dishes" / "1 dish" / "13品".
fn count_label(t: &crate::customer_text::UiText, count: usize) -> String {
    if count == 1 {
        t.landing_menu_count_one.to_string()
    } else {
        t.landing_menu_count.replace("{}", &count.to_string())
    }
}

/// Renders the customer landing page (the public homepage).
pub async fn home(State(pool): State<PgPool>, session: Session) -> Response {
    let en = is_en(&session).await;
    let branch_id = crate::repositories::branch_repository::default_branch_id(&pool)
        .await
        .unwrap_or(1);
    // The shop's homepage copy (phase 4) and its pictures:
    // the hero photo chosen in admin while its file exists,
    // else the automatic pick.
    let copy = cms_repository::get_landing(&pool, branch_id).await;
    let chosen_hero = Some(copy.landing_hero_image.trim())
        .filter(|path| crate::services::image_upload::upload_exists(path))
        .map(str::to_string);
    let hero_image = match chosen_hero {
        Some(path) => Some(path),
        None => crate::repositories::menu_repository::hero_image_path(&pool, branch_id).await,
    }
    .map(|path| crate::image_paths::medium_path(&path));
    let notices = menu_notices(&pool, en).await;
    let signatures: Vec<DishCard> =
        menu_repository::highlighted_items(&pool, branch_id, "recommended")
            .await
            .iter()
            .map(|item| dish_card(item, en))
            .collect();
    let popular = menu_repository::highlighted_items(&pool, branch_id, "popular")
        .await
        .iter()
        .map(|item| dish_card(item, en))
        .collect();
    // The story photo is the chosen item's, else the hero.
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
    // The default headline speaks of takeout only while the
    // shop offers it (first release: takeout off).
    let chrome = customer_chrome(&pool, en).await;
    let default_hero = if chrome.takeout_on {
        t.landing_hero_title
    } else {
        t.landing_hero_title_dine_in
    };
    let landing = HomeLanding {
        tagline: LandingCopy::pick(&copy.landing_tagline, &copy.landing_tagline_en, en).to_string(),
        hero_title: or_default(
            LandingCopy::pick(&copy.landing_hero_title, &copy.landing_hero_title_en, en),
            default_hero,
        ),
        story_title: or_default(
            LandingCopy::pick(&copy.landing_story_title, &copy.landing_story_title_en, en),
            t.landing_story_title,
        ),
        story_body: LandingCopy::pick(&copy.landing_story_body, &copy.landing_story_body_en, en)
            .to_string(),
        marquee: LandingCopy::pick(&copy.landing_marquee, &copy.landing_marquee_en, en).to_string(),
    };
    let dishes = menu_repository::home_dishes(&pool, branch_id).await;
    let dishes_of = |category_id: i64| -> Vec<&menu_repository::HomeDish> {
        dishes
            .iter()
            .filter(|dish| dish.category_id == category_id)
            .collect()
    };
    let sections: Vec<SectionCard> = menu_repository::home_sections(&pool, branch_id)
        .await
        .into_iter()
        .filter_map(|section| {
            let mut list = dishes_of(section.category_id);
            if list.is_empty() {
                return None;
            }
            let total = list.len();
            // Badged dishes lead the row; the rest keep menu order.
            list.sort_by_key(|dish| match dish.highlight.as_str() {
                "recommended" => 0,
                "popular" => 1,
                _ => 2,
            });
            Some(SectionCard {
                id: section.category_id,
                name: pick_text(&section.name, section.name_en.as_deref(), en).to_string(),
                story: LandingCopy::pick(&section.story, &section.story_en, en).to_string(),
                dishes: list.iter().map(|dish| dish_view(dish, en, &t)).collect(),
                count_label: count_label(&t, total),
            })
        })
        .collect();
    let glance: Vec<GlanceCard> = menu_repository::glance_categories(&pool, branch_id)
        .await
        .into_iter()
        .map(|category| GlanceCard {
            id: category.id,
            dishes: dishes_of(category.id)
                .into_iter()
                .map(|dish| dish_view(dish, en, &t))
                .collect(),
            name: pick_text(&category.name, category.name_en.as_deref(), en).to_string(),
            count_label: count_label(&t, usize::try_from(category.items).unwrap_or(0)),
            from_label: t
                .landing_from_price
                .replace("{}", &crate::pricing::display_price(category.min_price_yen)),
            image: category
                .image_path
                .as_deref()
                .map(crate::image_paths::thumb_path),
        })
        .collect();
    let shop_map = cms_repository::get_map(&pool, branch_id).await;
    let map_link = Some(shop_map.map_link_url.trim())
        .filter(|link| !link.is_empty())
        .map(str::to_string);
    let map = Some(shop_map.map_image_path.trim())
        .filter(|path| crate::services::image_upload::upload_exists(path))
        .map(|path| VisitMap {
            image: crate::image_paths::medium_path(path),
            link: map_link.clone(),
        });
    let menu_anchor = if !glance.is_empty() {
        Some("#menu")
    } else if !signatures.is_empty() {
        Some("#signatures")
    } else {
        None
    };
    let seo = crate::seo::home(
        &crate::seo::HomeFacts {
            shop_name: &chrome.shop_name,
            tagline: &landing.tagline,
            story: &landing.story_body,
            categories: glance.iter().map(|card| card.name.as_str()).collect(),
            address: chrome.address.trim(),
            phone: chrome.phone.trim(),
            map_link: map_link.as_deref(),
            image: hero_image.as_deref(),
            prices: dishes
                .iter()
                .map(|dish| dish.price_yen)
                .filter(|price| *price > 0)
                .fold(None, |range, price| match range {
                    None => Some((price, price)),
                    Some((low, high)) => Some((price.min(low), price.max(high))),
                }),
        },
        en,
        &t,
    );
    super::render(HomeTemplate {
        seo,
        asset_version: crate::asset_fingerprint().to_string(),
        en,
        t,
        chrome,
        hero_image,
        notices,
        signatures,
        popular,
        story_image,
        landing,
        glance,
        sections,
        map,
        map_link,
        menu_anchor,
    })
}
