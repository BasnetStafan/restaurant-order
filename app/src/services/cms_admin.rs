//! Staff content administration: form validation and
//! persistence for the shop profile, notices and content
//! pages. Controllers render; this layer decides what may
//! be saved and returns one error per failing field
//! (English: the staff surface). Bodies are plain text —
//! nothing here interprets markup.

use serde::Deserialize;
use sqlx::PgPool;

use crate::error::AppError;
use crate::repositories::cms_repository::{self, NoticeValues, PageValues, ProfileValues};
use crate::validation::{FieldError, is_valid_slug};

/// Longest shop-profile name, in characters.
const MAX_SHOP_NAME_CHARS: usize = 50;
/// Longest short profile line (phone), in characters.
const MAX_PHONE_CHARS: usize = 30;
/// Longest profile text block (address / hours).
const MAX_PROFILE_TEXT_CHARS: usize = 200;
/// Longest notice title, in characters.
const MAX_TITLE_CHARS: usize = 100;
/// Longest notice body, in characters.
const MAX_NOTICE_BODY_CHARS: usize = 2000;
/// Longest content-page title, in characters.
const MAX_PAGE_TITLE_CHARS: usize = 80;
/// Longest content-page body, in characters.
const MAX_PAGE_BODY_CHARS: usize = 10000;

/// The shop-profile form. Every input always submits
/// (possibly empty); blank lines clear the footer entry.
#[derive(Debug, Deserialize)]
pub struct ShopProfileForm {
    /// The one-time form ticket (edit forms;
    /// docs/LOCKING_INVENTORY.md).
    #[serde(default)]
    pub form_ticket: String,
    /// Display name of the shop.
    pub shop_name: String,
    /// Contact phone number, as displayed.
    pub phone: String,
    /// Street address, as displayed.
    pub address: String,
    /// Opening-hours text, as displayed.
    pub opening_hours: String,
    /// Invoice registration number, as typed (RP-14);
    /// blank when the shop is not a registered issuer.
    #[serde(default)]
    pub invoice_registration_number: String,
    /// The invoice issuer's registered name, as typed;
    /// `None` when the form did not carry the field (kept).
    #[serde(default)]
    pub invoice_issuer_name: Option<String>,
    /// The takeout switch; `None` when the form did not
    /// carry it (kept, RS-07).
    #[serde(default)]
    pub takeout_enabled: Option<bool>,
}

/// The notice edit form. Text inputs always submit; the
/// checkbox arrives only when checked.
#[derive(Debug, Deserialize)]
pub struct NoticeForm {
    /// The one-time form ticket (edit forms;
    /// docs/LOCKING_INVENTORY.md).
    #[serde(default)]
    pub form_ticket: String,
    /// Title as registered (Japanese); may be empty.
    pub title: String,
    /// Body as registered (Japanese).
    pub body: String,
    /// Optional English title.
    pub title_en: String,
    /// Optional English body.
    pub body_en: String,
    /// Display order, typed as text and parsed here.
    pub display_order: String,
    /// Checkbox: present when the notice is published.
    pub is_published: Option<String>,
}

/// The content-page edit form. Same submission contract
/// as [`NoticeForm`].
#[derive(Debug, Deserialize)]
pub struct PageForm {
    /// The one-time form ticket (edit forms;
    /// docs/LOCKING_INVENTORY.md).
    #[serde(default)]
    pub form_ticket: String,
    /// URL slug.
    pub slug: String,
    /// Title as registered (Japanese).
    pub title: String,
    /// Optional English title.
    pub title_en: String,
    /// Body as registered (Japanese), plain text.
    pub body: String,
    /// Optional English body, plain text.
    pub body_en: String,
    /// Checkbox: present when the page is published.
    pub is_published: Option<String>,
}

/// Browsers send a text area's line breaks as CRLF. Stored text
/// uses plain line feeds, so a blank line reads as a paragraph
/// break wherever the text is split.
fn unix_breaks(raw: &str) -> String {
    raw.replace("\r\n", "\n").replace('\r', "\n")
}

/// Trims a required text field and records its error, if any.
fn required_text(
    errors: &mut Vec<FieldError>,
    field: &'static str,
    label: &str,
    raw: &str,
    max_chars: usize,
) -> String {
    let value = unix_breaks(raw.trim());
    if value.is_empty() {
        let text = crate::staff_text::current();
        errors.push(FieldError::new(
            field,
            &text.fill1(text.err_required, label),
        ));
    } else if value.chars().count() > max_chars {
        let text = crate::staff_text::current();
        errors.push(FieldError::new(
            field,
            &text.fill2(text.err_too_long, label, max_chars),
        ));
    }
    value
}

/// Trims an optional text field and records a length error
/// when over the cap. Returns the text as typed (trimmed);
/// multiline bodies keep their inner line breaks.
fn optional_text(
    errors: &mut Vec<FieldError>,
    field: &'static str,
    label: &str,
    raw: &str,
    max_chars: usize,
) -> String {
    let value = unix_breaks(raw.trim());
    if value.chars().count() > max_chars {
        let text = crate::staff_text::current();
        errors.push(FieldError::new(
            field,
            &text.fill2(text.err_too_long, label, max_chars),
        ));
    }
    value
}

/// An optional text field as a database value: blank is None.
fn blank_to_none(value: String) -> Option<String> {
    if value.is_empty() { None } else { Some(value) }
}

/// Parses a display-order field: blank means 0.
fn parse_display_order(errors: &mut Vec<FieldError>, raw: &str) -> i32 {
    let raw = raw.trim();
    if raw.is_empty() {
        return 0;
    }
    match crate::validation::whole_number(raw).and_then(|value| i32::try_from(value).ok()) {
        Some(value) => value,
        None => {
            errors.push(FieldError::new(
                "display_order",
                crate::staff_text::current().msg_display_order_must_be_a,
            ));
            0
        }
    }
}

/// Validates and saves the shop profile.
pub async fn save_profile(
    pool: &PgPool,
    branch_id: i64,
    form: &ShopProfileForm,
    staff_id: i64,
    expected: Option<i64>,
) -> Result<(), AppError> {
    let mut errors = Vec::new();
    let values = ProfileValues {
        shop_name: required_text(
            &mut errors,
            "shop_name",
            crate::staff_text::current().msg_shop_name,
            &form.shop_name,
            MAX_SHOP_NAME_CHARS,
        ),
        phone: optional_text(
            &mut errors,
            "phone",
            crate::staff_text::current().msg_phone,
            &form.phone,
            MAX_PHONE_CHARS,
        ),
        address: optional_text(
            &mut errors,
            "address",
            crate::staff_text::current().msg_address,
            &form.address,
            MAX_PROFILE_TEXT_CHARS,
        ),
        opening_hours: optional_text(
            &mut errors,
            "opening_hours",
            crate::staff_text::current().msg_opening_hours,
            &form.opening_hours,
            MAX_PROFILE_TEXT_CHARS,
        ),
        invoice_registration_number: form.invoice_registration_number.trim().to_string(),
        invoice_issuer_name: form.invoice_issuer_name.as_ref().map(|name| {
            optional_text(
                &mut errors,
                "invoice_issuer_name",
                crate::staff_text::current().msg_invoice_issuer_name,
                name,
                MAX_PROFILE_TEXT_CHARS,
            )
        }),
        takeout_enabled: form.takeout_enabled,
    };
    if !errors.is_empty() {
        return Err(AppError::Validation(errors));
    }
    let stamp = crate::services::form_ticket_service::expected_stamp(expected)?;
    let rows = cms_repository::update_profile(pool, branch_id, &values, staff_id, stamp).await?;
    if rows == 0 && expected.is_some() {
        return Err(crate::services::form_ticket_service::stale_conflict());
    }
    Ok(())
}

/// The invoice registration number (RP-14): blank
/// stays blank; a typed value must be the legal shape
/// — T followed by 13 digits — because it prints
/// verbatim on a legal document.
/// Whether a registration number has the expected shape
/// (T followed by 13 digits), or is blank. A mismatch only
/// warns on the form (RS-11): the value is stored as typed,
/// never refused and never rewritten.
pub fn registration_number_looks_valid(raw: &str) -> bool {
    let value = raw.trim();
    value.is_empty()
        || (value.len() == 14
            && value.starts_with('T')
            && value[1..].chars().all(|c| c.is_ascii_digit()))
}

/// Validates a notice form into storable values.
fn notice_values(form: &NoticeForm) -> Result<NoticeValues, AppError> {
    let mut errors = Vec::new();
    let values = NoticeValues {
        title: optional_text(
            &mut errors,
            "title",
            crate::staff_text::current().msg_title,
            &form.title,
            MAX_TITLE_CHARS,
        ),
        body: required_text(
            &mut errors,
            "body",
            crate::staff_text::current().msg_body,
            &form.body,
            MAX_NOTICE_BODY_CHARS,
        ),
        title_en: blank_to_none(optional_text(
            &mut errors,
            "title_en",
            crate::staff_text::current().msg_english_title,
            &form.title_en,
            MAX_TITLE_CHARS,
        )),
        body_en: blank_to_none(optional_text(
            &mut errors,
            "body_en",
            crate::staff_text::current().msg_english_body,
            &form.body_en,
            MAX_NOTICE_BODY_CHARS,
        )),
        is_published: form.is_published.is_some(),
        display_order: parse_display_order(&mut errors, &form.display_order),
    };
    if !errors.is_empty() {
        return Err(AppError::Validation(errors));
    }
    Ok(values)
}

/// Creates one notice; returns its new ID.
pub async fn create_notice(
    pool: &PgPool,
    form: &NoticeForm,
    staff_id: i64,
) -> Result<i64, AppError> {
    let values = notice_values(form)?;
    cms_repository::insert_notice(pool, &values, staff_id).await
}

/// Updates one notice.
pub async fn update_notice(
    pool: &PgPool,
    id: i64,
    form: &NoticeForm,
    staff_id: i64,
    expected: Option<i64>,
) -> Result<(), AppError> {
    if cms_repository::find_notice(pool, id).await?.is_none() {
        return Err(AppError::NotFound);
    }
    let values = notice_values(form)?;
    let stamp = crate::services::form_ticket_service::expected_stamp(expected)?;
    let rows = cms_repository::update_notice(pool, id, &values, staff_id, stamp).await?;
    if rows == 0 && expected.is_some() {
        return Err(crate::services::form_ticket_service::stale_conflict());
    }
    Ok(())
}

/// Validates a content-page form into storable values,
/// including the slug's shape and uniqueness.
async fn page_values(
    pool: &PgPool,
    form: &PageForm,
    editing_id: Option<i64>,
) -> Result<PageValues, AppError> {
    let mut errors = Vec::new();
    let slug = required_text(
        &mut errors,
        "slug",
        crate::staff_text::current().msg_slug,
        &form.slug,
        60,
    );
    if !slug.is_empty() && !is_valid_slug(&slug) {
        errors.push(FieldError::new(
            "slug",
            crate::staff_text::current().msg_slug_must_be_lowercase_letters,
        ));
    }
    let values = PageValues {
        slug,
        title: required_text(
            &mut errors,
            "title",
            crate::staff_text::current().msg_title,
            &form.title,
            MAX_PAGE_TITLE_CHARS,
        ),
        title_en: blank_to_none(optional_text(
            &mut errors,
            "title_en",
            crate::staff_text::current().msg_english_title,
            &form.title_en,
            MAX_PAGE_TITLE_CHARS,
        )),
        body: optional_text(
            &mut errors,
            "body",
            crate::staff_text::current().msg_body,
            &form.body,
            MAX_PAGE_BODY_CHARS,
        ),
        body_en: blank_to_none(optional_text(
            &mut errors,
            "body_en",
            crate::staff_text::current().msg_english_body,
            &form.body_en,
            MAX_PAGE_BODY_CHARS,
        )),
        is_published: form.is_published.is_some(),
    };
    if errors.is_empty() && cms_repository::slug_taken(pool, &values.slug, editing_id).await? {
        errors.push(FieldError::new(
            "slug",
            crate::staff_text::current().msg_another_page_already_uses_this,
        ));
    }
    if !errors.is_empty() {
        return Err(AppError::Validation(errors));
    }
    Ok(values)
}

/// Creates one content page; returns its new ID.
pub async fn create_page(pool: &PgPool, form: &PageForm, staff_id: i64) -> Result<i64, AppError> {
    let values = page_values(pool, form, None).await?;
    cms_repository::insert_page(pool, &values, staff_id).await
}

/// Updates one content page.
pub async fn update_page(
    pool: &PgPool,
    id: i64,
    form: &PageForm,
    staff_id: i64,
    expected: Option<i64>,
) -> Result<(), AppError> {
    if cms_repository::find_page(pool, id).await?.is_none() {
        return Err(AppError::NotFound);
    }
    let values = page_values(pool, form, Some(id)).await?;
    let stamp = crate::services::form_ticket_service::expected_stamp(expected)?;
    let rows = cms_repository::update_page(pool, id, &values, staff_id, stamp).await?;
    if rows == 0 && expected.is_some() {
        return Err(crate::services::form_ticket_service::stale_conflict());
    }
    Ok(())
}

/// The homepage-copy form as posted (phase 4).
#[derive(Debug, Default, serde::Deserialize)]
pub struct LandingForm {
    /// Tagline (JA).
    #[serde(default)]
    pub landing_tagline: String,
    /// Tagline (EN).
    #[serde(default)]
    pub landing_tagline_en: String,
    /// Hero title (JA).
    #[serde(default)]
    pub landing_hero_title: String,
    /// Hero title (EN).
    #[serde(default)]
    pub landing_hero_title_en: String,
    /// Story heading (JA).
    #[serde(default)]
    pub landing_story_title: String,
    /// Story heading (EN).
    #[serde(default)]
    pub landing_story_title_en: String,
    /// Story text (JA).
    #[serde(default)]
    pub landing_story_body: String,
    /// Story text (EN).
    #[serde(default)]
    pub landing_story_body_en: String,
    /// Moving band text (JA).
    #[serde(default)]
    pub landing_marquee: String,
    /// Moving band text (EN).
    #[serde(default)]
    pub landing_marquee_en: String,
    /// The story photo's item id, as posted; blank for none.
    #[serde(default)]
    pub landing_story_item_id: String,
    /// The hero photo's served path, as posted; blank picks
    /// automatically.
    #[serde(default)]
    pub landing_hero_image: String,
}

/// Longest tagline, in characters.
pub const MAX_LANDING_TAGLINE: usize = 80;
/// Longest hero or story heading, in characters.
pub const MAX_LANDING_TITLE: usize = 120;
/// Longest story text, in characters.
pub const MAX_LANDING_STORY: usize = 1200;
/// Longest moving-band text, in characters.
pub const MAX_LANDING_MARQUEE: usize = 200;

/// One trimmed copy field, with a catalogue message when it
/// runs over its cap.
fn landing_text(
    errors: &mut Vec<FieldError>,
    field: &'static str,
    raw: &str,
    max: usize,
) -> String {
    let value = unix_breaks(raw.trim());
    if value.chars().count() > max {
        let text = crate::staff_text::current();
        errors.push(FieldError::new(field, &text.fill1(text.hp_too_long, max)));
    }
    value
}

/// Validates the homepage-copy form against the branch's
/// photo items: every field within its cap, the story item
/// one of `choices` and the hero photo one of
/// `hero_choices` (or none).
pub fn landing_values(
    form: &LandingForm,
    choices: &[(i64, String)],
    hero_choices: &[(String, String)],
) -> Result<crate::models::cms::LandingCopy, Vec<FieldError>> {
    let mut errors = Vec::new();
    let hero = form.landing_hero_image.trim();
    let landing_hero_image = if hero.is_empty() || hero_choices.iter().any(|(path, _)| path == hero)
    {
        hero.to_string()
    } else {
        errors.push(FieldError::new(
            "landing_hero_image",
            crate::staff_text::current().hp_bad_hero,
        ));
        String::new()
    };
    let story_item = match form.landing_story_item_id.trim() {
        "" => None,
        raw => match raw.parse::<i64>() {
            Ok(id) if choices.iter().any(|(choice, _)| *choice == id) => Some(id),
            _ => {
                errors.push(FieldError::new(
                    "landing_story_item_id",
                    crate::staff_text::current().hp_bad_item,
                ));
                None
            }
        },
    };
    let copy = crate::models::cms::LandingCopy {
        landing_tagline: landing_text(
            &mut errors,
            "landing_tagline",
            &form.landing_tagline,
            MAX_LANDING_TAGLINE,
        ),
        landing_tagline_en: landing_text(
            &mut errors,
            "landing_tagline_en",
            &form.landing_tagline_en,
            MAX_LANDING_TAGLINE,
        ),
        landing_hero_title: landing_text(
            &mut errors,
            "landing_hero_title",
            &form.landing_hero_title,
            MAX_LANDING_TITLE,
        ),
        landing_hero_title_en: landing_text(
            &mut errors,
            "landing_hero_title_en",
            &form.landing_hero_title_en,
            MAX_LANDING_TITLE,
        ),
        landing_story_title: landing_text(
            &mut errors,
            "landing_story_title",
            &form.landing_story_title,
            MAX_LANDING_TITLE,
        ),
        landing_story_title_en: landing_text(
            &mut errors,
            "landing_story_title_en",
            &form.landing_story_title_en,
            MAX_LANDING_TITLE,
        ),
        landing_story_body: landing_text(
            &mut errors,
            "landing_story_body",
            &form.landing_story_body,
            MAX_LANDING_STORY,
        ),
        landing_story_body_en: landing_text(
            &mut errors,
            "landing_story_body_en",
            &form.landing_story_body_en,
            MAX_LANDING_STORY,
        ),
        landing_marquee: landing_text(
            &mut errors,
            "landing_marquee",
            &form.landing_marquee,
            MAX_LANDING_MARQUEE,
        ),
        landing_marquee_en: landing_text(
            &mut errors,
            "landing_marquee_en",
            &form.landing_marquee_en,
            MAX_LANDING_MARQUEE,
        ),
        landing_story_item_id: story_item,
        landing_hero_image,
    };
    if errors.is_empty() {
        Ok(copy)
    } else {
        Err(errors)
    }
}

/// The add and save forms of one homepage section
/// (WORKBOOK_MENU_HOMEPAGE, D10), as posted. The save form
/// carries no category: a section keeps its category.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct HomepageSectionForm {
    /// The category id, as posted (add form only).
    #[serde(default)]
    pub category_id: String,
    /// Story (JA).
    #[serde(default)]
    pub story: String,
    /// Story (EN).
    #[serde(default)]
    pub story_en: String,
    /// Display order, as typed; blank means 0.
    #[serde(default)]
    pub display_order: String,
}

/// Longest section story, in characters (each language).
pub const MAX_SECTION_STORY: usize = 1000;
/// Highest section display order.
pub const MAX_SECTION_ORDER: i32 = 9999;

/// Validates a section's story and order fields: each story
/// within its cap (trimmed) and the order a whole number in
/// 0..=9999, blank meaning 0. The save form's whole check;
/// the add form's after the category.
pub fn section_values(
    form: &HomepageSectionForm,
) -> Result<cms_repository::HomepageSectionValues, Vec<FieldError>> {
    let mut errors = Vec::new();
    let values = section_fields(&mut errors, form);
    if errors.is_empty() {
        Ok(values)
    } else {
        Err(errors)
    }
}

/// Validates the add-a-section form against the branch:
/// the category must be one of `choices` (the branch's
/// non-system categories without a section); a category in
/// `taken` (already has a section) gets its own message.
/// Returns the category id and the values.
pub fn section_add_values(
    form: &HomepageSectionForm,
    choices: &[(i64, String)],
    taken: &[i64],
) -> Result<(i64, cms_repository::HomepageSectionValues), Vec<FieldError>> {
    let mut errors = Vec::new();
    let text = crate::staff_text::current();
    let category = form.category_id.trim().parse::<i64>().ok();
    let category_id = match category {
        Some(id) if choices.iter().any(|(choice, _)| *choice == id) => id,
        Some(id) if taken.contains(&id) => {
            errors.push(FieldError::new("category_id", text.hp_sections_taken));
            0
        }
        _ => {
            errors.push(FieldError::new(
                "category_id",
                text.hp_sections_bad_category,
            ));
            0
        }
    };
    let values = section_fields(&mut errors, form);
    if errors.is_empty() {
        Ok((category_id, values))
    } else {
        Err(errors)
    }
}

/// The story and order checks both section forms share.
fn section_fields(
    errors: &mut Vec<FieldError>,
    form: &HomepageSectionForm,
) -> cms_repository::HomepageSectionValues {
    let story = landing_text(errors, "story", &form.story, MAX_SECTION_STORY);
    let story_en = landing_text(errors, "story_en", &form.story_en, MAX_SECTION_STORY);
    let raw = form.display_order.trim();
    let display_order = if raw.is_empty() {
        0
    } else {
        match crate::validation::whole_number(raw).and_then(|value| i32::try_from(value).ok()) {
            Some(value) if (0..=MAX_SECTION_ORDER).contains(&value) => value,
            _ => {
                errors.push(FieldError::new(
                    "display_order",
                    crate::staff_text::current().hp_sections_bad_order,
                ));
                0
            }
        }
    };
    cms_repository::HomepageSectionValues {
        display_order,
        story,
        story_en,
    }
}

#[cfg(test)]
mod section_tests {
    use super::{HomepageSectionForm, section_add_values, section_values};

    fn form(category: &str, story: &str, story_en: &str, order: &str) -> HomepageSectionForm {
        HomepageSectionForm {
            category_id: category.to_string(),
            story: story.to_string(),
            story_en: story_en.to_string(),
            display_order: order.to_string(),
        }
    }

    fn fields(errors: &[crate::validation::FieldError]) -> Vec<&'static str> {
        errors.iter().map(|e| e.field).collect()
    }

    #[test]
    fn story_and_order_are_trimmed_capped_and_ranged() {
        let values = section_values(&form("", "  モモ  ", " Momo ", "")).unwrap();
        assert_eq!(values.story, "モモ");
        assert_eq!(values.story_en, "Momo");
        assert_eq!(values.display_order, 0);
        assert_eq!(
            section_values(&form("", "", "", " 9999 "))
                .unwrap()
                .display_order,
            9999
        );
        let at_cap = "字".repeat(1000);
        assert!(section_values(&form("", &at_cap, &at_cap, "1")).is_ok());
        let over = "字".repeat(1001);
        let errors = section_values(&form("", &over, &over, "1")).unwrap_err();
        assert_eq!(fields(&errors), vec!["story", "story_en"]);
        for bad in ["abc", "-1", "10000", "1.5", "99999999999"] {
            let errors = section_values(&form("", "", "", bad)).unwrap_err();
            assert_eq!(fields(&errors), vec!["display_order"], "order {bad}");
        }
    }

    #[test]
    fn the_category_must_be_a_listed_choice() {
        let choices = vec![(7, "モモ (Momo)".to_string())];
        let taken = vec![9];
        let (id, values) =
            section_add_values(&form(" 7 ", "s", "", "3"), &choices, &taken).unwrap();
        assert_eq!(id, 7);
        assert_eq!(values.display_order, 3);
        let text = crate::staff_text::current();
        let repeat = section_add_values(&form("9", "", "", ""), &choices, &taken).unwrap_err();
        assert_eq!(fields(&repeat), vec!["category_id"]);
        assert_eq!(repeat[0].message, text.hp_sections_taken);
        for bad in ["", "abc", "8", "-7"] {
            let errors = section_add_values(&form(bad, "", "", ""), &choices, &taken).unwrap_err();
            assert_eq!(fields(&errors), vec!["category_id"], "category {bad:?}");
            assert_eq!(errors[0].message, text.hp_sections_bad_category);
        }
        let all = section_add_values(&form("8", &"x".repeat(1001), "", "abc"), &choices, &taken)
            .unwrap_err();
        assert_eq!(fields(&all), vec!["category_id", "story", "display_order"]);
    }
}

/// Longest maps link, in characters.
pub const MAX_MAP_LINK: usize = 500;

/// Validates the visit section's maps link: blank, or an
/// http(s) URL without spaces or quotes within the cap. The
/// link is rendered as an `href`, so anything that could run
/// as script (`javascript:`) or break out of the attribute is
/// refused.
pub fn map_link_value(raw: &str) -> Result<String, FieldError> {
    let value = raw.trim();
    if value.is_empty() {
        return Ok(String::new());
    }
    let lower = value.to_ascii_lowercase();
    let scheme_ok = lower.starts_with("https://") || lower.starts_with("http://");
    let host_ok = value
        .split_once("://")
        .map(|(_, rest)| rest.split(['/', '?', '#']).next().unwrap_or(""))
        .is_some_and(|host| !host.is_empty());
    let clean = !value
        .chars()
        .any(|c| c.is_whitespace() || c.is_control() || matches!(c, '"' | '\'' | '<' | '>' | '\\'));
    if !scheme_ok || !host_ok || !clean {
        return Err(FieldError::new(
            "map_link_url",
            crate::staff_text::current().shop_map_link_bad,
        ));
    }
    if value.chars().count() > MAX_MAP_LINK {
        let text = crate::staff_text::current();
        return Err(FieldError::new(
            "map_link_url",
            &text.fill1(text.hp_too_long, MAX_MAP_LINK),
        ));
    }
    Ok(value.to_string())
}

#[cfg(test)]
mod map_link_tests {
    use super::map_link_value;

    #[test]
    fn only_blank_or_http_urls_pass() {
        assert_eq!(map_link_value("  ").unwrap(), "");
        assert_eq!(
            map_link_value(" https://maps.example.com/?q=shop ").unwrap(),
            "https://maps.example.com/?q=shop"
        );
        assert!(map_link_value("http://example.com").is_ok());
        assert!(map_link_value("javascript:alert(1)").is_err());
        assert!(map_link_value("https://").is_err());
        assert!(map_link_value("maps.example.com").is_err());
        assert!(map_link_value("https://a.b/x y").is_err());
        assert!(map_link_value("https://a.b/\"onmouseover").is_err());
        assert!(map_link_value(&format!("https://a.b/{}", "x".repeat(600))).is_err());
    }
}

#[cfg(test)]
mod registration_number_tests {
    use super::registration_number_looks_valid;

    #[test]
    fn the_expected_shape_and_blank_pass_anything_else_only_warns() {
        assert!(registration_number_looks_valid(""));
        assert!(registration_number_looks_valid("  "));
        assert!(registration_number_looks_valid("T1234567890123"));
        assert!(registration_number_looks_valid(" T1234567890123 "));
        assert!(!registration_number_looks_valid("T123"));
        assert!(!registration_number_looks_valid("1234567890123"));
        assert!(!registration_number_looks_valid("t1234567890123"));
        assert!(!registration_number_looks_valid("T12345678901234"));
        assert!(!registration_number_looks_valid("T123456789012A"));
    }
}
