//! Template structs for the staff content (CMS) pages:
//! the shop profile, notices and content pages.

use askama::Template;

use crate::validation::FieldError;

/// The shop-profile settings form.
#[derive(Template)]
#[template(path = "staff/pages/shop_settings.html")]
pub struct ShopSettingsTemplate {
    /// Fingerprint query value for first-party CSS/JS URLs.
    pub asset_version: String,
    /// The resolved staff strings (W3): the shared layout
    /// renders its chrome from the catalogue.
    pub text: crate::staff_text::StaffText,
    /// The signed-in staff member's display name (layout).
    pub staff_name: String,
    /// Whether the sidebar shows the Counter Entry link (the signed-in member holds the order_update permission).
    pub can_counter_entry: bool,
    /// Whether the sidebar shows the Printers link (the signed-in member holds the settings permission).
    pub can_settings: bool,
    /// Which gated sections the layout shows this member (W2; see NavAccess).
    pub nav_access: super::NavAccess,
    /// Sidebar section key for the layout's active nav state.
    pub nav: &'static str,
    /// The working branch (W1): the layout switcher's
    /// current value.
    pub branch_id: i64,
    /// The active branches (W1): the layout switcher
    /// renders only when this holds more than one.
    pub branches: Vec<crate::models::branch::BranchOption>,
    /// Whether to show the "saved" notice (after the PRG
    /// redirect back to this page).
    pub saved: bool,
    /// Shop name field value.
    pub shop_name: String,
    /// Phone field value.
    pub phone: String,
    /// Address field value.
    pub address: String,
    /// Opening-hours field value.
    pub opening_hours: String,
    /// Invoice registration number field value (RP-14).
    pub invoice_registration_number: String,
    /// Invoice issuer name field value (RS-10).
    pub invoice_issuer_name: String,
    /// Whether the registration number shown does not look
    /// like T + 13 digits (RS-11): a warning, never a block.
    pub invoice_number_warning: bool,
    /// The takeout switch's state (RS-01).
    pub takeout_enabled: bool,
    /// Business-day changeover time field value (HH:MM;
    /// register programme section 5.2).
    pub business_day_start: String,
    /// Per-field validation errors.
    pub errors: Vec<FieldError>,
    /// The visit-section map image's preview path, when set.
    pub map_thumb: Option<String>,
    /// The maps link, as stored or as typed.
    pub map_link_url: String,
    /// The map form's refusal (upload or link), when any.
    pub map_error: Option<String>,
    /// The one-time form ticket the edit form carries
    /// (empty where no guard applies).
    pub form_ticket: String,
    /// The stale-save explanation, when the page was
    /// reached from a refused stale save.
    pub stale_message: Option<String>,
}

/// One row of the notice list.
#[derive(Debug, Clone)]
pub struct NoticeRow {
    /// Notice ID (edit link target).
    pub id: i64,
    /// Registered title, or "(no title)".
    pub title: String,
    /// Registered body (shown truncated by CSS).
    pub body: String,
    /// "Published" or "Hidden".
    pub state_label: String,
    /// Badge modifier (the EC notice classes).
    pub state_class: &'static str,
    /// Display order in the band.
    pub display_order: i32,
    /// Last update, as JST wall-clock text.
    pub updated_text: String,
}

/// The notice list page.
#[derive(Template)]
#[template(path = "staff/pages/notices.html")]
pub struct NoticeListTemplate {
    /// Fingerprint query value for first-party CSS/JS URLs.
    pub asset_version: String,
    /// The resolved staff strings (W3): the shared layout
    /// renders its chrome from the catalogue.
    pub text: crate::staff_text::StaffText,
    /// The signed-in staff member's display name (layout).
    pub staff_name: String,
    /// Whether the sidebar shows the Counter Entry link (the signed-in member holds the order_update permission).
    pub can_counter_entry: bool,
    /// Whether the sidebar shows the Printers link (the signed-in member holds the settings permission).
    pub can_settings: bool,
    /// Which gated sections the layout shows this member (W2; see NavAccess).
    pub nav_access: super::NavAccess,
    /// Sidebar section key for the layout's active nav state.
    pub nav: &'static str,
    /// The working branch (W1): the layout switcher's
    /// current value.
    pub branch_id: i64,
    /// The active branches (W1): the layout switcher
    /// renders only when this holds more than one.
    pub branches: Vec<crate::models::branch::BranchOption>,
    /// All notices, in band order.
    pub rows: Vec<NoticeRow>,
}

/// The notice create/edit form. One struct for both, like
/// the category form: values come from the record, the
/// rejected submission, or blank, so typed input is never
/// lost.
#[derive(Template)]
#[template(path = "staff/pages/notice_edit.html")]
pub struct NoticeEditTemplate {
    /// Fingerprint query value for first-party CSS/JS URLs.
    pub asset_version: String,
    /// The resolved staff strings (W3): the shared layout
    /// renders its chrome from the catalogue.
    pub text: crate::staff_text::StaffText,
    /// The signed-in staff member's display name (layout).
    pub staff_name: String,
    /// Whether the sidebar shows the Counter Entry link (the signed-in member holds the order_update permission).
    pub can_counter_entry: bool,
    /// Whether the sidebar shows the Printers link (the signed-in member holds the settings permission).
    pub can_settings: bool,
    /// Which gated sections the layout shows this member (W2; see NavAccess).
    pub nav_access: super::NavAccess,
    /// Sidebar section key for the layout's active nav state.
    pub nav: &'static str,
    /// The working branch (W1): the layout switcher's
    /// current value.
    pub branch_id: i64,
    /// The active branches (W1): the layout switcher
    /// renders only when this holds more than one.
    pub branches: Vec<crate::models::branch::BranchOption>,
    /// Page heading: "New Notice" or "Edit Notice".
    pub heading: String,
    /// Form POST target.
    pub action: String,
    /// Whether to show the "saved" notice.
    pub saved: bool,
    /// Title field value.
    pub title: String,
    /// Body field value.
    pub body: String,
    /// English title field value.
    pub title_en: String,
    /// English body field value.
    pub body_en: String,
    /// Display order field value, as typed.
    pub display_order: String,
    /// Published checkbox state.
    pub is_published: bool,
    /// The delete form target on the edit page; None when
    /// creating.
    pub delete_action: Option<String>,
    /// Per-field validation errors.
    pub errors: Vec<FieldError>,
    /// The one-time form ticket the edit form carries
    /// (empty where no guard applies).
    pub form_ticket: String,
    /// The stale-save explanation, when the page was
    /// reached from a refused stale save.
    pub stale_message: Option<String>,
}

/// One row of the content-page list.
#[derive(Debug, Clone)]
pub struct ContentPageRow {
    /// Page ID (edit link target).
    pub id: i64,
    /// Registered title.
    pub title: String,
    /// The customer URL path, /info/{slug}.
    pub url_path: String,
    /// "Published" or "Draft".
    pub state_label: String,
    /// Badge modifier (the EC state classes).
    pub state_class: &'static str,
    /// Last update, as JST wall-clock text.
    pub updated_text: String,
}

/// The content-page list.
#[derive(Template)]
#[template(path = "staff/pages/content_pages.html")]
pub struct ContentPageListTemplate {
    /// Fingerprint query value for first-party CSS/JS URLs.
    pub asset_version: String,
    /// The resolved staff strings (W3): the shared layout
    /// renders its chrome from the catalogue.
    pub text: crate::staff_text::StaffText,
    /// The signed-in staff member's display name (layout).
    pub staff_name: String,
    /// Whether the sidebar shows the Counter Entry link (the signed-in member holds the order_update permission).
    pub can_counter_entry: bool,
    /// Whether the sidebar shows the Printers link (the signed-in member holds the settings permission).
    pub can_settings: bool,
    /// Which gated sections the layout shows this member (W2; see NavAccess).
    pub nav_access: super::NavAccess,
    /// Sidebar section key for the layout's active nav state.
    pub nav: &'static str,
    /// The working branch (W1): the layout switcher's
    /// current value.
    pub branch_id: i64,
    /// The active branches (W1): the layout switcher
    /// renders only when this holds more than one.
    pub branches: Vec<crate::models::branch::BranchOption>,
    /// All pages, by slug.
    pub rows: Vec<ContentPageRow>,
}

/// The content-page create/edit form. Same one-struct
/// contract as the notice form.
#[derive(Template)]
#[template(path = "staff/pages/content_page_edit.html")]
pub struct ContentPageEditTemplate {
    /// Fingerprint query value for first-party CSS/JS URLs.
    pub asset_version: String,
    /// The resolved staff strings (W3): the shared layout
    /// renders its chrome from the catalogue.
    pub text: crate::staff_text::StaffText,
    /// The signed-in staff member's display name (layout).
    pub staff_name: String,
    /// Whether the sidebar shows the Counter Entry link (the signed-in member holds the order_update permission).
    pub can_counter_entry: bool,
    /// Whether the sidebar shows the Printers link (the signed-in member holds the settings permission).
    pub can_settings: bool,
    /// Which gated sections the layout shows this member (W2; see NavAccess).
    pub nav_access: super::NavAccess,
    /// Sidebar section key for the layout's active nav state.
    pub nav: &'static str,
    /// The working branch (W1): the layout switcher's
    /// current value.
    pub branch_id: i64,
    /// The active branches (W1): the layout switcher
    /// renders only when this holds more than one.
    pub branches: Vec<crate::models::branch::BranchOption>,
    /// Page heading: "New Page" or "Edit Page".
    pub heading: String,
    /// Form POST target.
    pub action: String,
    /// Whether to show the "saved" notice.
    pub saved: bool,
    /// Slug field value.
    pub slug: String,
    /// Title field value.
    pub title: String,
    /// English title field value.
    pub title_en: String,
    /// Body field value.
    pub body: String,
    /// English body field value.
    pub body_en: String,
    /// Published checkbox state.
    pub is_published: bool,
    /// The delete form target on the edit page; None when
    /// creating.
    pub delete_action: Option<String>,
    /// Per-field validation errors.
    pub errors: Vec<FieldError>,
    /// The one-time form ticket the edit form carries
    /// (empty where no guard applies).
    pub form_ticket: String,
    /// The stale-save explanation, when the page was
    /// reached from a refused stale save.
    pub stale_message: Option<String>,
}

/// The shop profile form as a fragment (the postback
/// build): the settings save answers this region.
#[derive(Template)]
#[template(path = "staff/parts/shop_form.html")]
pub struct ShopFormTemplate {
    /// Whether to show the "saved" notice.
    pub saved: bool,
    /// Shop name field value.
    pub shop_name: String,
    /// Phone field value.
    pub phone: String,
    /// Address field value.
    pub address: String,
    /// Opening-hours field value.
    pub opening_hours: String,
    /// Invoice registration number field value.
    pub invoice_registration_number: String,
    /// Invoice issuer name field value (RS-10).
    pub invoice_issuer_name: String,
    /// Whether the registration number shown does not look
    /// like T + 13 digits (RS-11): a warning, never a block.
    pub invoice_number_warning: bool,
    /// The takeout switch's state (RS-01).
    pub takeout_enabled: bool,
    /// Business-day changeover time field value.
    pub business_day_start: String,
    /// Per-field validation errors.
    pub errors: Vec<FieldError>,
    /// The one-time form ticket.
    pub form_ticket: String,
    /// The stale-save explanation, when any.
    pub stale_message: Option<String>,
    /// The resolved staff strings (PD-26 warning).
    pub text: crate::staff_text::StaffText,
}

impl ShopFormTemplate {
    /// Builds the fragment from a built settings page.
    pub fn from_page(page: &ShopSettingsTemplate) -> Self {
        Self {
            saved: page.saved,
            shop_name: page.shop_name.clone(),
            phone: page.phone.clone(),
            address: page.address.clone(),
            opening_hours: page.opening_hours.clone(),
            invoice_registration_number: page.invoice_registration_number.clone(),
            invoice_issuer_name: page.invoice_issuer_name.clone(),
            invoice_number_warning: page.invoice_number_warning,
            takeout_enabled: page.takeout_enabled,
            business_day_start: page.business_day_start.clone(),
            errors: page.errors.clone(),
            form_ticket: page.form_ticket.clone(),
            stale_message: page.stale_message.clone(),
            text: page.text.clone(),
        }
    }
}

/// The notice form as a fragment (the postback build).
#[derive(Template)]
#[template(path = "staff/parts/notice_form.html")]
pub struct NoticeFormTemplate {
    /// Form POST target.
    pub action: String,
    /// Whether to show the "saved" notice.
    pub saved: bool,
    /// Title field value.
    pub title: String,
    /// Body field value.
    pub body: String,
    /// English title field value.
    pub title_en: String,
    /// English body field value.
    pub body_en: String,
    /// Display order field value, as typed.
    pub display_order: String,
    /// Published checkbox state.
    pub is_published: bool,
    /// The delete form target on the edit page.
    pub delete_action: Option<String>,
    /// Per-field validation errors.
    pub errors: Vec<FieldError>,
    /// The one-time form ticket.
    pub form_ticket: String,
    /// The stale-save explanation, when any.
    pub stale_message: Option<String>,
    /// The text catalogue (the delete confirmation, PD-16).
    pub text: crate::staff_text::StaffText,
}

impl NoticeFormTemplate {
    /// Builds the fragment from a built edit page.
    pub fn from_edit(page: &NoticeEditTemplate) -> Self {
        Self {
            action: page.action.clone(),
            saved: page.saved,
            title: page.title.clone(),
            body: page.body.clone(),
            title_en: page.title_en.clone(),
            body_en: page.body_en.clone(),
            display_order: page.display_order.clone(),
            is_published: page.is_published,
            delete_action: page.delete_action.clone(),
            errors: page.errors.clone(),
            form_ticket: page.form_ticket.clone(),
            stale_message: page.stale_message.clone(),
            text: page.text.clone(),
        }
    }
}

/// The content-page form as a fragment (the postback
/// build).
#[derive(Template)]
#[template(path = "staff/parts/page_form.html")]
pub struct PageFormTemplate {
    /// Form POST target.
    pub action: String,
    /// Whether to show the "saved" notice.
    pub saved: bool,
    /// Slug field value.
    pub slug: String,
    /// Title field value.
    pub title: String,
    /// English title field value.
    pub title_en: String,
    /// Body field value.
    pub body: String,
    /// English body field value.
    pub body_en: String,
    /// Published checkbox state.
    pub is_published: bool,
    /// The delete form target on the edit page.
    pub delete_action: Option<String>,
    /// Per-field validation errors.
    pub errors: Vec<FieldError>,
    /// The one-time form ticket.
    pub form_ticket: String,
    /// The stale-save explanation, when any.
    pub stale_message: Option<String>,
    /// The text catalogue (the delete confirmation, PD-16).
    pub text: crate::staff_text::StaffText,
}

impl PageFormTemplate {
    /// Builds the fragment from a built edit page.
    pub fn from_edit(page: &ContentPageEditTemplate) -> Self {
        Self {
            action: page.action.clone(),
            saved: page.saved,
            slug: page.slug.clone(),
            title: page.title.clone(),
            title_en: page.title_en.clone(),
            body: page.body.clone(),
            body_en: page.body_en.clone(),
            is_published: page.is_published,
            delete_action: page.delete_action.clone(),
            errors: page.errors.clone(),
            form_ticket: page.form_ticket.clone(),
            stale_message: page.stale_message.clone(),
            text: page.text.clone(),
        }
    }
}

/// The notice rows as a fragment (the postback build):
/// a deletion on the list answers this region.
#[derive(Template)]
#[template(path = "staff/parts/notices_list.html")]
pub struct NoticeRowsTemplate {
    /// All notices, in band order.
    pub rows: Vec<NoticeRow>,
    /// The resolved staff strings (DV-16).
    pub text: crate::staff_text::StaffText,
}

impl NoticeRowsTemplate {
    /// Builds the fragment from a built list page.
    pub fn from_page(page: &NoticeListTemplate) -> Self {
        Self {
            text: page.text.clone(),
            rows: page.rows.clone(),
        }
    }
}

/// The content-page rows as a fragment (the postback
/// build).
#[derive(Template)]
#[template(path = "staff/parts/pages_list.html")]
pub struct ContentPageRowsTemplate {
    /// All pages, by slug.
    pub rows: Vec<ContentPageRow>,
    /// The resolved staff strings (DV-16).
    pub text: crate::staff_text::StaffText,
}

impl ContentPageRowsTemplate {
    /// Builds the fragment from a built list page.
    pub fn from_page(page: &ContentPageListTemplate) -> Self {
        Self {
            text: page.text.clone(),
            rows: page.rows.clone(),
        }
    }
}

/// The homepage-copy settings form (phase 4, B8).
#[derive(Template)]
#[template(path = "staff/pages/homepage_settings.html")]
pub struct HomepageSettingsTemplate {
    /// Fingerprint query value for first-party CSS/JS URLs.
    pub asset_version: String,
    /// The resolved staff strings.
    pub text: crate::staff_text::StaffText,
    /// The signed-in staff member's display name (layout).
    pub staff_name: String,
    /// Whether the sidebar shows the Counter Entry link.
    pub can_counter_entry: bool,
    /// Whether the sidebar shows the Printers link.
    pub can_settings: bool,
    /// Which gated sections the layout shows this member.
    pub nav_access: super::NavAccess,
    /// Sidebar section key for the layout's active nav state.
    pub nav: &'static str,
    /// The working branch (layout switcher).
    pub branch_id: i64,
    /// The active branches (layout switcher).
    pub branches: Vec<crate::models::branch::BranchOption>,
    /// Whether to show the "saved" notice.
    pub saved: bool,
    /// Whether the branch has no shop profile yet (the
    /// shop page must be saved first).
    pub no_profile: bool,
    /// The field values, as stored or as typed.
    pub form: crate::services::cms_admin::LandingForm,
    /// The story-photo choices: (item id, label).
    pub choices: Vec<(i64, String)>,
    /// The hero-photo choices: (served path, label).
    pub hero_choices: Vec<(String, String)>,
    /// The hero photo's preview path, when one is chosen.
    pub hero_preview: Option<String>,
    /// Per-field validation errors.
    pub errors: Vec<FieldError>,
    /// The branch's food-and-drink sections, in display order.
    pub sections: Vec<crate::models::cms::HomepageSectionRow>,
    /// The add picker's categories: (id, label).
    pub section_choices: Vec<(i64, String)>,
    /// A refused section form, shown again with its errors.
    pub section_draft: Option<SectionDraft>,
}

/// A homepage-section form that was refused: which form it
/// was, the values as typed and the field errors.
#[derive(Debug, Clone)]
pub struct SectionDraft {
    /// The section saved, or None for the add form.
    pub target: Option<i64>,
    /// The values as typed.
    pub form: crate::services::cms_admin::HomepageSectionForm,
    /// Per-field validation errors.
    pub errors: Vec<FieldError>,
}

impl HomepageSettingsTemplate {
    /// The error message for one field, if any.
    pub fn error_for(&self, field: &str) -> Option<&str> {
        self.errors
            .iter()
            .find(|e| e.field == field)
            .map(|e| e.message.as_str())
    }

    /// Whether `path` is the selected hero photo.
    pub fn is_hero(&self, path: &str) -> bool {
        self.form.landing_hero_image.trim() == path
    }

    /// Whether `id` is the selected story item.
    pub fn is_story_item(&self, id: &i64) -> bool {
        self.form.landing_story_item_id.trim() == id.to_string()
    }

    /// The refused draft of one section form: `target` is the
    /// section id, or None for the add form.
    fn draft_for(&self, target: Option<i64>) -> Option<&SectionDraft> {
        self.section_draft
            .as_ref()
            .filter(|draft| draft.target == target)
    }

    /// The add form's error message for one field, if any.
    pub fn add_error(&self, field: &str) -> Option<&str> {
        self.draft_for(None).and_then(|draft| {
            draft
                .errors
                .iter()
                .find(|e| e.field == field)
                .map(|e| e.message.as_str())
        })
    }

    /// One section form's error message for one field, if any.
    pub fn row_error(&self, id: &i64, field: &str) -> Option<&str> {
        self.draft_for(Some(*id)).and_then(|draft| {
            draft
                .errors
                .iter()
                .find(|e| e.field == field)
                .map(|e| e.message.as_str())
        })
    }

    /// The add form's typed values (empty when not refused).
    pub fn add_form(&self) -> crate::services::cms_admin::HomepageSectionForm {
        self.draft_for(None)
            .map(|draft| draft.form.clone())
            .unwrap_or_default()
    }

    /// Whether `id` is the add form's typed category.
    pub fn is_add_category(&self, id: &i64) -> bool {
        self.draft_for(None)
            .is_some_and(|draft| draft.form.category_id.trim() == id.to_string())
    }

    /// One section form's values: as typed when that form was
    /// refused, else as stored.
    pub fn row_form(
        &self,
        row: &crate::models::cms::HomepageSectionRow,
    ) -> crate::services::cms_admin::HomepageSectionForm {
        match self.draft_for(Some(row.id)) {
            Some(draft) => draft.form.clone(),
            None => crate::services::cms_admin::HomepageSectionForm {
                category_id: row.category_id.to_string(),
                story: row.story.clone(),
                story_en: row.story_en.clone(),
                display_order: row.display_order.to_string(),
            },
        }
    }
}
