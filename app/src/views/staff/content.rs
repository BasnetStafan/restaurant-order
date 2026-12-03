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
    /// Business-day changeover time field value (HH:MM;
    /// AirREGI programme section 5.2).
    pub business_day_start: String,
    /// Per-field validation errors.
    pub errors: Vec<FieldError>,
    /// The one-time form ticket the edit form carries
    /// (empty where no guard applies).
    pub form_ticket: String,
    /// The stale-save explanation, when the page was
    /// reached from a refused stale save.
    pub stale_message: Option<String>,
}

/// One row of the notice list.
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
