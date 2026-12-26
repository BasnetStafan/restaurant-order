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

/// Trims a required text field and records its error, if any.
fn required_text(
    errors: &mut Vec<FieldError>,
    field: &'static str,
    label: &str,
    raw: &str,
    max_chars: usize,
) -> String {
    let value = raw.trim().to_string();
    if value.is_empty() {
        errors.push(FieldError::new(field, &format!("{label} is required.")));
    } else if value.chars().count() > max_chars {
        errors.push(FieldError::new(
            field,
            &format!("{label} must be {max_chars} characters or fewer."),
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
    let value = raw.trim().to_string();
    if value.chars().count() > max_chars {
        errors.push(FieldError::new(
            field,
            &format!("{label} must be {max_chars} characters or fewer."),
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
    match raw.parse::<i32>() {
        Ok(value) => value,
        Err(_) => {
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
    let value = raw.trim().to_string();
    if value.chars().count() > max {
        let text = crate::staff_text::current();
        errors.push(FieldError::new(field, &text.fill1(text.hp_too_long, max)));
    }
    value
}

/// Validates the homepage-copy form against the branch's
/// photo items: every field within its cap, the story item
/// one of `choices` (or none).
pub fn landing_values(
    form: &LandingForm,
    choices: &[(i64, String)],
) -> Result<crate::models::cms::LandingCopy, Vec<FieldError>> {
    let mut errors = Vec::new();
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
    };
    if errors.is_empty() {
        Ok(copy)
    } else {
        Err(errors)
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
