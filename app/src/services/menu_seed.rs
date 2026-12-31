//! The release menu seed (WORKBOOK_MENU_HOMEPAGE D1-D4):
//! `server --seed-menu <dir>` loads `<dir>/menu.json` and the
//! dish photos in `<dir>/photos/` into the default branch.
//!
//! Insert-only: a category is matched by its English name on
//! the default branch, an item by its English name inside its
//! category; anything that exists is left exactly as it is,
//! so a second run changes nothing and an admin's edits
//! survive. A category created now that carries a story or a
//! `section_order` also gets its homepage section (D12); a
//! category that already existed never gets one, so an
//! owner's edited or removed section stays as it is. Every
//! inserted item gets its own photo copy
//! (`seed-<item key>.jpg`) because removing one item's photo
//! deletes the file. The whole file is validated before the
//! first write.

use std::collections::HashSet;
use std::path::Path;

use serde::Deserialize;
use sqlx::PgPool;

use crate::services::image_upload::{DerivativeSpec, generate_derivatives};

/// Longest name the catalogue accepts (catalog_admin).
const MAX_NAME_CHARS: usize = 100;
/// Longest description the catalogue accepts (catalog_admin).
const MAX_DESCRIPTION_CHARS: usize = 1000;
/// Longest homepage section story (MH-20).
const MAX_STORY_CHARS: usize = 1000;
/// Largest homepage section order the seed accepts.
const MAX_SECTION_ORDER: i32 = 9999;
/// Largest photo file the seed accepts.
const MAX_PHOTO_BYTES: u64 = 20 * 1024 * 1024;

#[derive(Deserialize)]
struct SeedFile {
    categories: Vec<SeedCategory>,
}

#[derive(Deserialize)]
struct SeedCategory {
    name: String,
    name_en: String,
    /// Homepage section story (Japanese); with `story_en` or
    /// `section_order` the category gets a section when it is
    /// created.
    #[serde(default)]
    story: String,
    #[serde(default)]
    story_en: String,
    #[serde(default)]
    section_order: Option<i32>,
    items: Vec<SeedItem>,
}

impl SeedCategory {
    fn has_section(&self) -> bool {
        !self.story.trim().is_empty()
            || !self.story_en.trim().is_empty()
            || self.section_order.is_some()
    }
}

#[derive(Deserialize)]
struct SeedItem {
    key: String,
    name: String,
    name_en: String,
    /// None: the price is not printed; the item is seeded
    /// hidden at ¥0 for the owner to price (D4).
    price_yen: Option<i64>,
    photo: Option<String>,
    #[serde(default)]
    description: String,
    #[serde(default)]
    description_en: String,
    /// `standard` for alcohol (10% eaten in or taken out);
    /// left out, the item is `reduced`: food and non-alcoholic
    /// drink (MH-41).
    #[serde(default)]
    tax_class: Option<String>,
    /// Where the item's order slip prints: `counter` for
    /// drinks; left out, the `kitchen` (MH-42).
    #[serde(default)]
    printer_target: Option<String>,
}

impl SeedItem {
    /// The item's tax class, or None when the file names one
    /// the seed does not know.
    fn class(&self) -> Option<&'static str> {
        use crate::models::tax::{CLASS_REDUCED, CLASS_STANDARD};
        match self.tax_class.as_deref() {
            None | Some(CLASS_REDUCED) => Some(CLASS_REDUCED),
            Some(CLASS_STANDARD) => Some(CLASS_STANDARD),
            Some(_) => None,
        }
    }

    /// Where the item prints, or None when the file names a
    /// place the seed does not know.
    fn prints_at(&self) -> Option<&'static str> {
        match self.printer_target.as_deref() {
            None | Some("kitchen") => Some("kitchen"),
            Some("counter") => Some("counter"),
            Some(_) => None,
        }
    }
}

/// What one run did.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct SeedReport {
    /// The branch the menu went into.
    pub branch_id: i64,
    /// Categories created now.
    pub categories_created: usize,
    /// Categories that already existed (left alone).
    pub categories_kept: usize,
    /// Items created now.
    pub items_created: usize,
    /// Items that already existed (left alone).
    pub items_kept: usize,
    /// Items created hidden because their price is not set.
    pub items_hidden: usize,
    /// Photo files written into the uploads directory now.
    pub photos_written: usize,
    /// Homepage sections created now (with their category).
    pub sections_created: usize,
}

/// Reads and validates the seed directory: every problem is
/// reported together, before anything is written.
fn load(dir: &Path) -> Result<SeedFile, String> {
    let raw = std::fs::read_to_string(dir.join("menu.json"))
        .map_err(|e| format!("cannot read {}: {e}", dir.join("menu.json").display()))?;
    let seed: SeedFile =
        serde_json::from_str(&raw).map_err(|e| format!("menu.json does not parse: {e}"))?;
    let mut problems = Vec::new();
    let mut keys = HashSet::new();
    let mut categories = HashSet::new();
    if seed.categories.is_empty() {
        problems.push("no categories".to_string());
    }
    for category in &seed.categories {
        let label = &category.name_en;
        check_name(&mut problems, label, "category name", &category.name);
        check_name(&mut problems, label, "category name_en", &category.name_en);
        if !categories.insert(category.name_en.trim().to_lowercase()) {
            problems.push(format!("category {label}: English name repeated"));
        }
        for (field, text) in [("story", &category.story), ("story_en", &category.story_en)] {
            if text.chars().count() > MAX_STORY_CHARS {
                problems.push(format!("category {label}: {field} too long"));
            }
        }
        if category
            .section_order
            .is_some_and(|o| !(0..=MAX_SECTION_ORDER).contains(&o))
        {
            problems.push(format!(
                "category {label}: section_order must be 0 to {MAX_SECTION_ORDER}"
            ));
        }
        let mut names = HashSet::new();
        for item in &category.items {
            let label = &item.key;
            let key_ok = !item.key.is_empty()
                && item.key.len() <= 60
                && item
                    .key
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-');
            if !key_ok {
                problems.push(format!("item {label}: key must be a-z, 0-9 and '-'"));
            }
            if !keys.insert(item.key.clone()) {
                problems.push(format!("item {label}: key repeated"));
            }
            check_name(&mut problems, label, "name", &item.name);
            check_name(&mut problems, label, "name_en", &item.name_en);
            if !names.insert(item.name_en.trim().to_lowercase()) {
                problems.push(format!(
                    "item {label}: English name repeated in its category"
                ));
            }
            for (field, text) in [
                ("description", &item.description),
                ("description_en", &item.description_en),
            ] {
                if text.chars().count() > MAX_DESCRIPTION_CHARS {
                    problems.push(format!("item {label}: {field} too long"));
                }
            }
            if item.price_yen.is_some_and(|p| p < 0) {
                problems.push(format!("item {label}: negative price"));
            }
            if item.class().is_none() {
                problems.push(format!(
                    "item {label}: tax_class must be standard or reduced"
                ));
            }
            if item.prints_at().is_none() {
                problems.push(format!(
                    "item {label}: printer_target must be kitchen or counter"
                ));
            }
            if let Some(photo) = &item.photo
                && let Err(problem) = check_photo(dir, photo)
            {
                problems.push(format!("item {label}: {problem}"));
            }
        }
    }
    if problems.is_empty() {
        Ok(seed)
    } else {
        Err(format!(
            "the seed data was refused:\n  {}",
            problems.join("\n  ")
        ))
    }
}

fn check_name(problems: &mut Vec<String>, label: &str, field: &str, value: &str) {
    let chars = value.trim().chars().count();
    if chars == 0 {
        problems.push(format!("{label}: {field} is empty"));
    } else if chars > MAX_NAME_CHARS {
        problems.push(format!("{label}: {field} too long"));
    }
}

/// The served path of one item's seed photo.
fn served_path(key: &str) -> String {
    format!("/assets/images/uploads/seed-{key}.jpg")
}

fn photo_file(dir: &Path, photo: &str) -> std::path::PathBuf {
    dir.join("photos").join(format!("{photo}.jpg"))
}

/// A photo must be a bare name whose file is a JPEG that
/// decodes.
fn check_photo(dir: &Path, photo: &str) -> Result<(), String> {
    if photo.is_empty()
        || !photo
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
    {
        return Err(format!("photo name {photo:?} is not a bare name"));
    }
    let path = photo_file(dir, photo);
    let size = std::fs::metadata(&path)
        .map_err(|_| format!("photo {photo} has no file"))?
        .len();
    if size == 0 || size > MAX_PHOTO_BYTES {
        return Err(format!("photo {photo} is empty or too large"));
    }
    let bytes = std::fs::read(&path).map_err(|e| format!("photo {photo}: {e}"))?;
    if !matches!(image::guess_format(&bytes), Ok(image::ImageFormat::Jpeg))
        || image::load_from_memory(&bytes).is_err()
    {
        return Err(format!("photo {photo} is not a JPEG that decodes"));
    }
    Ok(())
}

/// Copies one item's photo into the uploads directory as
/// `seed-<key>.jpg` with its derivatives. An intact photo is
/// kept as it is; whatever an interrupted run left missing or
/// cut short is made again (MH-40). The photo itself is placed
/// last. Returns the served path and whether a file was
/// written now.
fn install_photo(
    dir: &Path,
    uploads: &Path,
    photo: &str,
    key: &str,
) -> Result<(String, bool), String> {
    let filename = format!("seed-{key}.jpg");
    let served = served_path(key);
    let target = uploads.join(&filename);
    let spec = DerivativeSpec::from_config();
    let placed = image::open(&target).is_ok();
    if placed && derivatives_intact(uploads, &served, &spec) {
        return Ok((served, false));
    }
    let source = if placed {
        target.clone()
    } else {
        photo_file(dir, photo)
    };
    let bytes = std::fs::read(&source).map_err(|e| format!("photo {photo}: {e}"))?;
    std::fs::create_dir_all(uploads).map_err(|e| format!("create uploads dir: {e}"))?;
    generate_derivatives(&bytes, uploads, &format!("seed-{key}"), &spec)?;
    if placed {
        return Ok((served, true));
    }
    let partial = uploads.join(format!(".{filename}.part"));
    std::fs::write(&partial, &bytes).map_err(|e| format!("write {filename}: {e}"))?;
    std::fs::rename(&partial, &target).map_err(|e| format!("place {filename}: {e}"))?;
    Ok((served, true))
}

/// Whether every derivative the settings ask for is there and
/// decodes.
fn derivatives_intact(uploads: &Path, served: &str, spec: &DerivativeSpec) -> bool {
    use crate::image_paths::{medium_path, small_path, thumb_path};
    let mut wanted = vec![small_path(served)];
    if spec.thumb_max_px > 0 {
        wanted.push(thumb_path(served));
    }
    if spec.medium_max_px > 0 {
        wanted.push(medium_path(served));
    }
    wanted.iter().all(|path| {
        let name = path.rsplit('/').next().unwrap_or(path);
        image::open(uploads.join(name)).is_ok()
    })
}

/// Loads the seed into the default branch. One transaction:
/// either the whole menu lands or none of it.
pub async fn seed_menu(pool: &PgPool, dir: &Path) -> Result<SeedReport, String> {
    let seed = load(dir)?;
    let uploads = crate::routes::uploads_dir();
    let branch_id = crate::repositories::branch_repository::default_branch_id(pool)
        .await
        .map_err(|e| format!("default branch: {e:?}"))?;
    let mut report = SeedReport {
        branch_id,
        ..SeedReport::default()
    };
    let db = |e: sqlx::Error| format!("database: {e}");
    let mut tx = pool.begin().await.map_err(db)?;
    // New categories go after whatever the branch already has.
    let mut next_category_order: i32 = sqlx::query_scalar(
        "SELECT COALESCE(max(display_order), 0) + 1 FROM menu_categories \
         WHERE branch_id = $1 AND NOT is_system",
    )
    .bind(branch_id)
    .fetch_one(&mut *tx)
    .await
    .map_err(db)?;
    for category in &seed.categories {
        let existing: Option<i64> = sqlx::query_scalar(
            "SELECT id FROM menu_categories WHERE branch_id = $1 AND NOT is_system \
             AND lower(btrim(name_en)) = lower(btrim($2)) ORDER BY id LIMIT 1",
        )
        .bind(branch_id)
        .bind(&category.name_en)
        .fetch_optional(&mut *tx)
        .await
        .map_err(db)?;
        let category_id = if let Some(id) = existing {
            report.categories_kept += 1;
            id
        } else {
            let id: i64 = sqlx::query_scalar(
                "INSERT INTO menu_categories (name, name_en, display_order, branch_id) \
                 VALUES ($1, $2, $3, $4) RETURNING id",
            )
            .bind(category.name.trim())
            .bind(category.name_en.trim())
            .bind(next_category_order)
            .bind(branch_id)
            .fetch_one(&mut *tx)
            .await
            .map_err(db)?;
            next_category_order += 1;
            report.categories_created += 1;
            if category.has_section() {
                let inserted = sqlx::query(
                    "INSERT INTO homepage_sections \
                     (branch_id, category_id, display_order, story, story_en) \
                     VALUES ($1, $2, $3, $4, $5) \
                     ON CONFLICT (branch_id, category_id) DO NOTHING",
                )
                .bind(branch_id)
                .bind(id)
                .bind(category.section_order.unwrap_or(0))
                .bind(category.story.trim())
                .bind(category.story_en.trim())
                .execute(&mut *tx)
                .await
                .map_err(db)?;
                report.sections_created += usize::try_from(inserted.rows_affected()).unwrap_or(0);
            }
            id
        };
        for (position, item) in category.items.iter().enumerate() {
            let existing: Option<Option<String>> = sqlx::query_scalar(
                "SELECT image_path FROM menu_items WHERE category_id = $1 \
                 AND lower(btrim(name_en)) = lower(btrim($2)) ORDER BY id LIMIT 1",
            )
            .bind(category_id)
            .bind(&item.name_en)
            .fetch_optional(&mut *tx)
            .await
            .map_err(db)?;
            if let Some(stored) = existing {
                // A dish still showing its seed photo gets missing
                // files made again; an owner's photo is not touched.
                if let Some(photo) = &item.photo
                    && stored.as_deref() == Some(served_path(&item.key).as_str())
                {
                    let (_, written) = install_photo(dir, &uploads, photo, &item.key)?;
                    report.photos_written += usize::from(written);
                }
                report.items_kept += 1;
                continue;
            }
            let image_path = match &item.photo {
                Some(photo) => {
                    let (served, written) = install_photo(dir, &uploads, photo, &item.key)?;
                    report.photos_written += usize::from(written);
                    Some(served)
                }
                None => None,
            };
            let visible = item.price_yen.is_some();
            let class = item
                .class()
                .ok_or_else(|| format!("item {}: unknown tax_class", item.key))?;
            let prints_at = item
                .prints_at()
                .ok_or_else(|| format!("item {}: unknown printer_target", item.key))?;
            sqlx::query(
                "INSERT INTO menu_items (category_id, name, name_en, description, \
                 description_en, price_yen, tax_rate, tax_class, printer_target, \
                 is_active, image_path, display_order, branch_id) \
                 VALUES ($1, $2, $3, NULLIF($4, ''), NULLIF($5, ''), $6, $7, $8, \
                 $13, $9, $10, $11, $12)",
            )
            .bind(category_id)
            .bind(item.name.trim())
            .bind(item.name_en.trim())
            .bind(item.description.trim())
            .bind(item.description_en.trim())
            .bind(item.price_yen.unwrap_or(0))
            .bind(crate::models::tax::legacy_rate(class))
            .bind(class)
            .bind(visible)
            .bind(image_path)
            .bind(i32::try_from(position + 1).unwrap_or(i32::MAX))
            .bind(branch_id)
            .bind(prints_at)
            .execute(&mut *tx)
            .await
            .map_err(db)?;
            report.items_created += 1;
            report.items_hidden += usize::from(!visible);
        }
    }
    tx.commit().await.map_err(db)?;
    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write_seed(dir: &Path, json: &str) {
        std::fs::create_dir_all(dir.join("photos")).unwrap();
        std::fs::write(dir.join("menu.json"), json).unwrap();
    }

    fn scratch(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("menu-seed-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn refuses_every_problem_before_writing() {
        let dir = scratch("bad");
        let long = "x".repeat(MAX_NAME_CHARS + 1);
        let story = "x".repeat(MAX_STORY_CHARS + 1);
        write_seed(
            &dir,
            &format!(
                r#"{{"categories":[{{"name":"A","name_en":"A","story_en":"{story}","section_order":10000,"items":[
                {{"key":"one","name":"{long}","name_en":"One","price_yen":-5,"photo":"missing","tax_class":"alcohol","printer_target":"bar"}},
                {{"key":"one","name":"B","name_en":"one","price_yen":100}},
                {{"key":"Bad Key","name":"C","name_en":"C","price_yen":100,"photo":"../x"}}]}}]}}"#
            ),
        );
        let message = load(&dir).err().unwrap();
        for expected in [
            "name too long",
            "negative price",
            "tax_class must be standard or reduced",
            "printer_target must be kitchen or counter",
            "photo missing has no file",
            "key repeated",
            "English name repeated",
            "key must be",
            "not a bare name",
            "story_en too long",
            "section_order must be 0 to 9999",
        ] {
            assert!(
                message.contains(expected),
                "{expected} missing in {message}"
            );
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// MH-41, MH-42: alcohol is standard-rated and drinks print
    /// at the counter; an item that names neither is food for
    /// the kitchen.
    #[test]
    fn an_item_takes_its_tax_class_and_printer() {
        let dir = scratch("tax");
        write_seed(
            &dir,
            r#"{"categories":[{"name":"A","name_en":"A","items":[
            {"key":"beer","name":"B","name_en":"Beer","price_yen":500,"tax_class":"standard","printer_target":"counter"},
            {"key":"cola","name":"C","name_en":"Cola","price_yen":350,"tax_class":"reduced","printer_target":"kitchen"},
            {"key":"momo","name":"M","name_en":"Momo","price_yen":550}]}]}"#,
        );
        let seed = load(&dir).unwrap();
        let classes: Vec<_> = seed.categories[0]
            .items
            .iter()
            .map(SeedItem::class)
            .collect();
        assert_eq!(
            classes,
            [Some("standard"), Some("reduced"), Some("reduced")]
        );
        let printers: Vec<_> = seed.categories[0]
            .items
            .iter()
            .map(SeedItem::prints_at)
            .collect();
        assert_eq!(
            printers,
            [Some("counter"), Some("kitchen"), Some("kitchen")]
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// MH-40: a run stopped after the photo, or in the middle of
    /// a thumbnail, is repaired by the next one.
    #[test]
    fn a_second_run_repairs_missing_and_cut_short_thumbnails() {
        let dir = scratch("repair");
        let uploads = dir.join("uploads");
        std::fs::create_dir_all(dir.join("photos")).unwrap();
        image::RgbImage::from_pixel(1200, 800, image::Rgb([190, 90, 40]))
            .save(dir.join("photos/dish.jpg"))
            .unwrap();
        let run = || install_photo(&dir, &uploads, "dish", "dish").unwrap();
        assert_eq!(run(), (served_path("dish"), true));
        assert_eq!(run(), (served_path("dish"), false));
        let photo = uploads.join("seed-dish.jpg");
        let original = std::fs::read(&photo).unwrap();
        let thumb = uploads.join("seed-dish_thumb.jpg");
        let small = uploads.join("seed-dish_s320.jpg");
        std::fs::remove_file(&thumb).unwrap();
        std::fs::write(&small, b"").unwrap();
        assert!(run().1);
        assert!(image::open(&thumb).is_ok() && image::open(&small).is_ok());
        assert_eq!(std::fs::read(&photo).unwrap(), original);
        assert!(!run().1);
        std::fs::write(&photo, &original[..200]).unwrap();
        assert!(run().1);
        assert_eq!(std::fs::read(&photo).unwrap(), original);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn accepts_the_shipped_seed() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../seed/menu");
        let seed = load(&dir).expect("seed/menu validates");
        let items: usize = seed.categories.iter().map(|c| c.items.len()).sum();
        assert_eq!(seed.categories.len(), 11);
        assert_eq!(items, 87);
        assert!(
            seed.categories
                .iter()
                .flat_map(|c| &c.items)
                .all(|i| i.photo.is_some())
        );
        let stories: Vec<&SeedCategory> =
            seed.categories.iter().filter(|c| c.has_section()).collect();
        assert_eq!(stories.len(), 4);
        for (position, category) in stories.iter().enumerate() {
            assert_eq!(category.section_order, i32::try_from(position + 1).ok());
            for text in [&category.story, &category.story_en] {
                assert!(!text.trim().is_empty(), "{}", category.name_en);
                assert!(text.chars().count() <= MAX_STORY_CHARS);
            }
        }
    }
}
