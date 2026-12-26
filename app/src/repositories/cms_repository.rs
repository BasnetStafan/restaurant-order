//! Content-management persistence: shop profile, notices and
//! content pages. The only layer that writes CMS SQL.

use chrono::{DateTime, Utc};
use sqlx::PgPool;

use crate::error::AppError;
use crate::models::cms::{
    ContentPage, HomepageSectionRow, LandingCopy, Notice, ShopMap, ShopProfile,
};

const PROFILE_COLUMNS: &str = "shop_name, phone, address, opening_hours, invoice_registration_number, \
     invoice_issuer_name, takeout_enabled, updated_at";
const NOTICE_COLUMNS: &str = "id, title, body, title_en, body_en, is_published, \
    display_order, created_at, updated_at";
const PAGE_COLUMNS: &str = "id, slug, title, title_en, body, body_en, is_published, \
    created_at, updated_at";

/// The shop name printed surfaces show: the CMS profile
/// wins whenever it names the shop; the configured name
/// is the fallback (NEW-2 — the profile is the editable
/// source of truth, the config only a bootstrap default).
pub async fn display_shop_name(pool: &PgPool, branch_id: i64) -> String {
    match get_profile(pool, branch_id).await {
        Ok(profile) if !profile.shop_name.trim().is_empty() => profile.shop_name,
        _ => crate::config::CONFIG.shop_name.clone(),
    }
}

/// The shop profile (the table's single row, seeded by the
/// migration; an absent row reads as an empty profile).
pub async fn get_profile(pool: &PgPool, branch_id: i64) -> Result<ShopProfile, AppError> {
    let profile = sqlx::query_as::<_, ShopProfile>(&format!(
        "SELECT {PROFILE_COLUMNS} FROM shop_profile WHERE branch_id = $1"
    ))
    .bind(branch_id)
    .fetch_optional(pool)
    .await?;
    Ok(profile.unwrap_or(ShopProfile {
        shop_name: String::new(),
        phone: String::new(),
        address: String::new(),
        opening_hours: String::new(),
        invoice_registration_number: String::new(),
        invoice_issuer_name: String::new(),
        takeout_enabled: false,
        updated_at: chrono::Utc::now(),
    }))
}

/// Whether the branch takes takeout orders (first-release
/// scope, RS-01). A missing profile row or a failed read is
/// "off": takeout opens only when a branch switched it on.
pub async fn takeout_enabled(pool: &PgPool, branch_id: i64) -> bool {
    match sqlx::query_scalar::<_, bool>(
        "SELECT takeout_enabled FROM shop_profile WHERE branch_id = $1",
    )
    .bind(branch_id)
    .fetch_optional(pool)
    .await
    {
        Ok(found) => found.unwrap_or(false),
        Err(e) => {
            tracing::error!("takeout switch read failed for branch {branch_id}: {e}");
            false
        }
    }
}

/// The values one profile save writes.
pub struct ProfileValues {
    /// Display name of the shop.
    pub shop_name: String,
    /// Contact phone number, as displayed.
    pub phone: String,
    /// Street address, as displayed.
    pub address: String,
    /// Opening-hours text, as displayed.
    pub opening_hours: String,
    /// Invoice registration number (RP-14).
    pub invoice_registration_number: String,
    /// The invoice issuer's registered name; `None` (the form
    /// did not carry the field) keeps the stored value.
    pub invoice_issuer_name: Option<String>,
    /// The takeout switch; `None` (the form did not carry the
    /// field) keeps the stored value (RS-07).
    pub takeout_enabled: Option<bool>,
}

/// Saves the shop profile.
pub async fn update_profile(
    pool: &PgPool,
    branch_id: i64,
    values: &ProfileValues,
    updated_by: i64,
    expected: Option<DateTime<Utc>>,
) -> Result<u64, AppError> {
    // One row per branch (W1): the first save for a
    // branch inserts its row, later saves update it.
    // The form-ticket guard (docs/LOCKING_INVENTORY.md)
    // rides the update side: with `expected`, the stamp
    // must match or nothing is written.
    let rows = sqlx::query(
        "INSERT INTO shop_profile (id, branch_id, shop_name, phone, address, \
         opening_hours, invoice_registration_number, invoice_issuer_name, \
         takeout_enabled, updated_by) \
         SELECT (SELECT COALESCE(MAX(id), 0) + 1 FROM shop_profile), $8, $1, $2, $3, \
         $4, $5, COALESCE($9::text, ''), COALESCE($10::boolean, false), $6 \
         ON CONFLICT (branch_id) DO UPDATE SET \
         shop_name = EXCLUDED.shop_name, phone = EXCLUDED.phone, \
         address = EXCLUDED.address, opening_hours = EXCLUDED.opening_hours, \
         invoice_registration_number = EXCLUDED.invoice_registration_number, \
         invoice_issuer_name = COALESCE($9::text, shop_profile.invoice_issuer_name), \
         takeout_enabled = COALESCE($10::boolean, shop_profile.takeout_enabled), \
         updated_by = EXCLUDED.updated_by \
         WHERE ($7::timestamptz IS NULL OR shop_profile.updated_at = $7)",
    )
    .bind(&values.shop_name)
    .bind(&values.phone)
    .bind(&values.address)
    .bind(&values.opening_hours)
    .bind(&values.invoice_registration_number)
    .bind(updated_by)
    .bind(expected)
    .bind(branch_id)
    .bind(&values.invoice_issuer_name)
    .bind(values.takeout_enabled)
    .execute(pool)
    .await?
    .rows_affected();
    Ok(rows)
}

/// Every notice for the staff list, in band order.
pub async fn list_notices(pool: &PgPool) -> Result<Vec<Notice>, AppError> {
    let notices = sqlx::query_as::<_, Notice>(&format!(
        "SELECT {NOTICE_COLUMNS} FROM notices ORDER BY display_order, id"
    ))
    .fetch_all(pool)
    .await?;
    Ok(notices)
}

/// Published notices only, in band order (the customer menus).
pub async fn published_notices(pool: &PgPool) -> Result<Vec<Notice>, AppError> {
    let notices = sqlx::query_as::<_, Notice>(&format!(
        "SELECT {NOTICE_COLUMNS} FROM notices WHERE is_published \
         ORDER BY display_order, id"
    ))
    .fetch_all(pool)
    .await?;
    Ok(notices)
}

/// One notice by ID.
pub async fn find_notice(pool: &PgPool, id: i64) -> Result<Option<Notice>, AppError> {
    let notice = sqlx::query_as::<_, Notice>(&format!(
        "SELECT {NOTICE_COLUMNS} FROM notices WHERE id = $1"
    ))
    .bind(id)
    .fetch_optional(pool)
    .await?;
    Ok(notice)
}

/// The values one notice save writes.
pub struct NoticeValues {
    /// Title as registered (Japanese); may be empty.
    pub title: String,
    /// Body as registered (Japanese).
    pub body: String,
    /// Optional English title.
    pub title_en: Option<String>,
    /// Optional English body.
    pub body_en: Option<String>,
    /// Whether the notice is on the customer menus.
    pub is_published: bool,
    /// Sort key within the band.
    pub display_order: i32,
}

/// Inserts one notice; returns its new ID.
pub async fn insert_notice(
    pool: &PgPool,
    values: &NoticeValues,
    updated_by: i64,
) -> Result<i64, AppError> {
    let id: i64 = sqlx::query_scalar(
        "INSERT INTO notices (title, body, title_en, body_en, is_published, \
         display_order, updated_by) VALUES ($1, $2, $3, $4, $5, $6, $7) RETURNING id",
    )
    .bind(&values.title)
    .bind(&values.body)
    .bind(&values.title_en)
    .bind(&values.body_en)
    .bind(values.is_published)
    .bind(values.display_order)
    .bind(updated_by)
    .fetch_one(pool)
    .await?;
    Ok(id)
}

/// Updates one notice.
pub async fn update_notice(
    pool: &PgPool,
    id: i64,
    values: &NoticeValues,
    updated_by: i64,
    expected: Option<DateTime<Utc>>,
) -> Result<u64, AppError> {
    // The form-ticket guard: see update_profile.
    let rows = sqlx::query(
        "UPDATE notices SET title = $1, body = $2, title_en = $3, body_en = $4, \
         is_published = $5, display_order = $6, updated_by = $7 WHERE id = $8 \
         AND ($9::timestamptz IS NULL OR updated_at = $9)",
    )
    .bind(&values.title)
    .bind(&values.body)
    .bind(&values.title_en)
    .bind(&values.body_en)
    .bind(values.is_published)
    .bind(values.display_order)
    .bind(updated_by)
    .bind(id)
    .bind(expected)
    .execute(pool)
    .await?
    .rows_affected();
    Ok(rows)
}

/// Deletes one notice.
pub async fn delete_notice(pool: &PgPool, id: i64) -> Result<(), AppError> {
    sqlx::query("DELETE FROM notices WHERE id = $1")
        .bind(id)
        .execute(pool)
        .await?;
    Ok(())
}

/// Every content page for the staff list, by slug.
pub async fn list_pages(pool: &PgPool) -> Result<Vec<ContentPage>, AppError> {
    let pages = sqlx::query_as::<_, ContentPage>(&format!(
        "SELECT {PAGE_COLUMNS} FROM content_pages ORDER BY slug"
    ))
    .fetch_all(pool)
    .await?;
    Ok(pages)
}

/// Published pages only (the customer footer links).
pub async fn published_pages(pool: &PgPool) -> Result<Vec<ContentPage>, AppError> {
    let pages = sqlx::query_as::<_, ContentPage>(&format!(
        "SELECT {PAGE_COLUMNS} FROM content_pages WHERE is_published ORDER BY slug"
    ))
    .fetch_all(pool)
    .await?;
    Ok(pages)
}

/// One content page by ID.
pub async fn find_page(pool: &PgPool, id: i64) -> Result<Option<ContentPage>, AppError> {
    let page = sqlx::query_as::<_, ContentPage>(&format!(
        "SELECT {PAGE_COLUMNS} FROM content_pages WHERE id = $1"
    ))
    .bind(id)
    .fetch_optional(pool)
    .await?;
    Ok(page)
}

/// One published content page by slug (the customer route).
pub async fn find_published_page_by_slug(
    pool: &PgPool,
    slug: &str,
) -> Result<Option<ContentPage>, AppError> {
    let page = sqlx::query_as::<_, ContentPage>(&format!(
        "SELECT {PAGE_COLUMNS} FROM content_pages WHERE slug = $1 AND is_published"
    ))
    .bind(slug)
    .fetch_optional(pool)
    .await?;
    Ok(page)
}

/// The values one content-page save writes.
pub struct PageValues {
    /// URL slug (unique).
    pub slug: String,
    /// Title as registered (Japanese).
    pub title: String,
    /// Optional English title.
    pub title_en: Option<String>,
    /// Body as registered (Japanese), plain text.
    pub body: String,
    /// Optional English body, plain text.
    pub body_en: Option<String>,
    /// Whether the page is served and linked.
    pub is_published: bool,
}

/// Inserts one content page; returns its new ID.
pub async fn insert_page(
    pool: &PgPool,
    values: &PageValues,
    updated_by: i64,
) -> Result<i64, AppError> {
    let id: i64 = sqlx::query_scalar(
        "INSERT INTO content_pages (slug, title, title_en, body, body_en, \
         is_published, updated_by) VALUES ($1, $2, $3, $4, $5, $6, $7) RETURNING id",
    )
    .bind(&values.slug)
    .bind(&values.title)
    .bind(&values.title_en)
    .bind(&values.body)
    .bind(&values.body_en)
    .bind(values.is_published)
    .bind(updated_by)
    .fetch_one(pool)
    .await?;
    Ok(id)
}

/// Updates one content page.
pub async fn update_page(
    pool: &PgPool,
    id: i64,
    values: &PageValues,
    updated_by: i64,
    expected: Option<DateTime<Utc>>,
) -> Result<u64, AppError> {
    // The form-ticket guard: see update_profile.
    let rows = sqlx::query(
        "UPDATE content_pages SET slug = $1, title = $2, title_en = $3, body = $4, \
         body_en = $5, is_published = $6, updated_by = $7 WHERE id = $8 \
         AND ($9::timestamptz IS NULL OR updated_at = $9)",
    )
    .bind(&values.slug)
    .bind(&values.title)
    .bind(&values.title_en)
    .bind(&values.body)
    .bind(&values.body_en)
    .bind(values.is_published)
    .bind(updated_by)
    .bind(id)
    .bind(expected)
    .execute(pool)
    .await?
    .rows_affected();
    Ok(rows)
}

/// Deletes one content page.
pub async fn delete_page(pool: &PgPool, id: i64) -> Result<(), AppError> {
    sqlx::query("DELETE FROM content_pages WHERE id = $1")
        .bind(id)
        .execute(pool)
        .await?;
    Ok(())
}

/// Whether another page already uses this slug (the edit
/// form's uniqueness check; `exclude_id` spares the record
/// being edited).
pub async fn slug_taken(
    pool: &PgPool,
    slug: &str,
    exclude_id: Option<i64>,
) -> Result<bool, AppError> {
    let taken: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM content_pages WHERE slug = $1 \
         AND ($2::BIGINT IS NULL OR id <> $2))",
    )
    .bind(slug)
    .bind(exclude_id)
    .fetch_one(pool)
    .await?;
    Ok(taken)
}

const LANDING_COLUMNS: &str = "landing_tagline, landing_tagline_en, landing_hero_title, \
    landing_hero_title_en, landing_story_title, landing_story_title_en, landing_story_body, \
    landing_story_body_en, landing_marquee, landing_marquee_en, landing_story_item_id, \
    landing_hero_image";

/// One branch's homepage copy (phase 4); all empty when the
/// branch has no profile row yet. Failures degrade to empty,
/// so the homepage still renders with the neutral defaults.
pub async fn get_landing(pool: &PgPool, branch_id: i64) -> LandingCopy {
    sqlx::query_as::<_, LandingCopy>(&format!(
        "SELECT {LANDING_COLUMNS} FROM shop_profile WHERE branch_id = $1"
    ))
    .bind(branch_id)
    .fetch_optional(pool)
    .await
    .ok()
    .flatten()
    .unwrap_or_default()
}

/// Saves one branch's homepage copy. The branch's profile
/// row must exist (the shop page saves it first); returns
/// the rows written, 0 when there is no row.
pub async fn update_landing(
    pool: &PgPool,
    branch_id: i64,
    copy: &LandingCopy,
    updated_by: i64,
) -> Result<u64, AppError> {
    let rows = sqlx::query(
        "UPDATE shop_profile SET landing_tagline = $1, landing_tagline_en = $2, \
         landing_hero_title = $3, landing_hero_title_en = $4, landing_story_title = $5, \
         landing_story_title_en = $6, landing_story_body = $7, landing_story_body_en = $8, \
         landing_marquee = $9, landing_marquee_en = $10, landing_story_item_id = $11, \
         updated_by = $12, landing_hero_image = $14 WHERE branch_id = $13",
    )
    .bind(&copy.landing_tagline)
    .bind(&copy.landing_tagline_en)
    .bind(&copy.landing_hero_title)
    .bind(&copy.landing_hero_title_en)
    .bind(&copy.landing_story_title)
    .bind(&copy.landing_story_title_en)
    .bind(&copy.landing_story_body)
    .bind(&copy.landing_story_body_en)
    .bind(&copy.landing_marquee)
    .bind(&copy.landing_marquee_en)
    .bind(copy.landing_story_item_id)
    .bind(updated_by)
    .bind(branch_id)
    .bind(&copy.landing_hero_image)
    .execute(pool)
    .await?
    .rows_affected();
    Ok(rows)
}

/// The branch's active items that have a photo, for the
/// story-photo picker: (id, label) with the English name in
/// brackets when there is one.
pub async fn story_photo_choices(pool: &PgPool, branch_id: i64) -> Vec<(i64, String)> {
    sqlx::query_as::<_, (i64, String, Option<String>)>(
        "SELECT id, name, name_en FROM menu_items \
         WHERE branch_id = $1 AND is_active \
         AND image_path IS NOT NULL AND image_path <> '' \
         ORDER BY display_order, id",
    )
    .bind(branch_id)
    .fetch_all(pool)
    .await
    .unwrap_or_default()
    .into_iter()
    .map(
        |(id, name, name_en)| match name_en.filter(|n| !n.trim().is_empty()) {
            Some(en) => (id, format!("{name} ({en})")),
            None => (id, name),
        },
    )
    .collect()
}

/// The branch's uploaded item photos, for the hero picker:
/// (served path, label) - one entry per distinct photo, its
/// label the names of the items that use it. Inactive items
/// count too: a hidden dish can still make a fine hero.
pub async fn hero_photo_choices(pool: &PgPool, branch_id: i64) -> Vec<(String, String)> {
    sqlx::query_as::<_, (String, String)>(
        "SELECT image_path, string_agg(CASE WHEN COALESCE(btrim(name_en), '') = '' THEN name \
         ELSE name || ' (' || name_en || ')' END, ' / ' ORDER BY display_order, id) \
         FROM menu_items \
         WHERE branch_id = $1 AND image_path LIKE '/assets/images/uploads/%' \
         GROUP BY image_path ORDER BY min(display_order), min(id)",
    )
    .bind(branch_id)
    .fetch_all(pool)
    .await
    .unwrap_or_default()
    .into_iter()
    .filter(|(path, _)| crate::services::image_upload::is_upload_path(path))
    .collect()
}

/// One branch's visit-section map; empty when unset or when
/// the branch has no profile row.
pub async fn get_map(pool: &PgPool, branch_id: i64) -> ShopMap {
    sqlx::query_as::<_, ShopMap>(
        "SELECT map_image_path, map_link_url FROM shop_profile WHERE branch_id = $1",
    )
    .bind(branch_id)
    .fetch_optional(pool)
    .await
    .ok()
    .flatten()
    .unwrap_or_default()
}

/// Saves the map image path (empty clears it); returns the
/// rows written, 0 when the branch has no profile row.
pub async fn set_map_image(
    pool: &PgPool,
    branch_id: i64,
    path: &str,
    updated_by: i64,
) -> Result<u64, AppError> {
    Ok(sqlx::query(
        "UPDATE shop_profile SET map_image_path = $1, updated_by = $2 WHERE branch_id = $3",
    )
    .bind(path)
    .bind(updated_by)
    .bind(branch_id)
    .execute(pool)
    .await?
    .rows_affected())
}

/// Saves the maps link (empty clears it); returns the rows
/// written, 0 when the branch has no profile row.
pub async fn set_map_link(
    pool: &PgPool,
    branch_id: i64,
    url: &str,
    updated_by: i64,
) -> Result<u64, AppError> {
    Ok(sqlx::query(
        "UPDATE shop_profile SET map_link_url = $1, updated_by = $2 WHERE branch_id = $3",
    )
    .bind(url)
    .bind(updated_by)
    .bind(branch_id)
    .execute(pool)
    .await?
    .rows_affected())
}

/// Whether the branch has its shop-profile row.
pub async fn profile_exists(pool: &PgPool, branch_id: i64) -> bool {
    sqlx::query_scalar::<_, bool>("SELECT EXISTS (SELECT 1 FROM shop_profile WHERE branch_id = $1)")
        .bind(branch_id)
        .fetch_one(pool)
        .await
        .unwrap_or(false)
}

/// The editable values of one homepage section, validated
/// (WORKBOOK_MENU_HOMEPAGE, D10).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HomepageSectionValues {
    /// Sort key among the branch's sections (0..=9999).
    pub display_order: i32,
    /// The story (JA), trimmed; may be empty.
    pub story: String,
    /// The story (EN), trimmed; may be empty.
    pub story_en: String,
}

/// The column list every section read shares.
const SECTION_SELECT: &str = "SELECT s.id, s.category_id, c.name AS category_name, \
    c.name_en AS category_name_en, s.display_order, s.story, s.story_en \
    FROM homepage_sections s JOIN menu_categories c ON c.id = s.category_id";

/// The branch's homepage sections in display order, with
/// their categories' names, for Homepage settings. A failed
/// read degrades to an empty list.
pub async fn list_sections(pool: &PgPool, branch_id: i64) -> Vec<HomepageSectionRow> {
    sqlx::query_as::<_, HomepageSectionRow>(&format!(
        "{SECTION_SELECT} WHERE s.branch_id = $1 ORDER BY s.display_order, s.id"
    ))
    .bind(branch_id)
    .fetch_all(pool)
    .await
    .unwrap_or_default()
}

/// One section of the branch, or None when the id belongs to
/// no section of that branch.
pub async fn find_section(
    pool: &PgPool,
    branch_id: i64,
    id: i64,
) -> Result<Option<HomepageSectionRow>, AppError> {
    Ok(sqlx::query_as::<_, HomepageSectionRow>(&format!(
        "{SECTION_SELECT} WHERE s.branch_id = $1 AND s.id = $2"
    ))
    .bind(branch_id)
    .bind(id)
    .fetch_optional(pool)
    .await?)
}

/// The branch's categories that may get a section, for the
/// add picker: non-system categories without a section yet,
/// as (id, label) with the English name in brackets when
/// there is one. A failed read degrades to an empty list.
pub async fn section_category_choices(pool: &PgPool, branch_id: i64) -> Vec<(i64, String)> {
    sqlx::query_as::<_, (i64, String, Option<String>)>(
        "SELECT c.id, c.name, c.name_en FROM menu_categories c \
         WHERE c.branch_id = $1 AND NOT c.is_system \
         AND NOT EXISTS (SELECT 1 FROM homepage_sections s \
             WHERE s.branch_id = c.branch_id AND s.category_id = c.id) \
         ORDER BY c.display_order, c.id",
    )
    .bind(branch_id)
    .fetch_all(pool)
    .await
    .unwrap_or_default()
    .into_iter()
    .map(
        |(id, name, name_en)| match name_en.filter(|n| !n.trim().is_empty()) {
            Some(en) => (id, format!("{name} ({en})")),
            None => (id, name),
        },
    )
    .collect()
}

/// Adds a section for one of the branch's categories. The
/// insert re-checks in SQL that the category is a non-system
/// category of the branch and has no section yet; returns the
/// new id, or None when it does not qualify (nothing written).
pub async fn insert_section(
    pool: &PgPool,
    branch_id: i64,
    category_id: i64,
    values: &HomepageSectionValues,
    updated_by: i64,
) -> Result<Option<i64>, AppError> {
    Ok(sqlx::query_scalar::<_, i64>(
        "INSERT INTO homepage_sections \
             (branch_id, category_id, display_order, story, story_en, updated_by) \
         SELECT c.branch_id, c.id, $3, $4, $5, $6 FROM menu_categories c \
         WHERE c.id = $2 AND c.branch_id = $1 AND NOT c.is_system \
         ON CONFLICT (branch_id, category_id) DO NOTHING \
         RETURNING id",
    )
    .bind(branch_id)
    .bind(category_id)
    .bind(values.display_order)
    .bind(&values.story)
    .bind(&values.story_en)
    .bind(updated_by)
    .fetch_optional(pool)
    .await?)
}

/// Saves one section's story and order; returns the rows
/// written, 0 when the id is no section of the branch.
pub async fn update_section(
    pool: &PgPool,
    branch_id: i64,
    id: i64,
    values: &HomepageSectionValues,
    updated_by: i64,
) -> Result<u64, AppError> {
    Ok(sqlx::query(
        "UPDATE homepage_sections SET display_order = $3, story = $4, story_en = $5, \
         updated_by = $6, updated_at = now() WHERE branch_id = $1 AND id = $2",
    )
    .bind(branch_id)
    .bind(id)
    .bind(values.display_order)
    .bind(&values.story)
    .bind(&values.story_en)
    .bind(updated_by)
    .execute(pool)
    .await?
    .rows_affected())
}

/// Deletes one section (never its category); returns the rows
/// deleted, 0 when the id is no section of the branch.
pub async fn delete_section(pool: &PgPool, branch_id: i64, id: i64) -> Result<u64, AppError> {
    Ok(
        sqlx::query("DELETE FROM homepage_sections WHERE branch_id = $1 AND id = $2")
            .bind(branch_id)
            .bind(id)
            .execute(pool)
            .await?
            .rows_affected(),
    )
}
