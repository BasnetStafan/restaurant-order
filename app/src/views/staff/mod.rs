//! Template structs for the staff surface (English).
//!
//! Every staff page struct carries the signed-in staff member's
//! display name and the asset fingerprint: the shared layout
//! renders both, and Askama resolves the layout's fields from
//! the page's own struct.

pub mod account;
pub mod accounts;
pub mod audit;
pub mod auth;
pub mod billing;
pub mod branches;
pub mod categories;
pub mod content;
pub mod counter_entry;
pub mod dashboard;
pub mod error;
pub mod items;
pub mod kitchen;
pub mod menu_bulk;
pub mod options;
pub mod orders;
pub mod printers;
pub mod tables;

pub use crate::views::jst_text;
pub mod register;
pub mod reports;
pub mod service;
pub mod setup;

/// Which gated sections the sidebar and the home tiles
/// show the signed-in member (W2). Display only: every
/// page and action re-checks its permission server-side
/// on each request, so a stale or crafted nav can never
/// open anything — it can only hide a link the member
/// could have used. Built from the identity snapshot,
/// like the counter-entry and settings flags beside it.
#[derive(Debug, Clone, Copy, Default)]
pub struct NavAccess {
    /// The Orders board link (orders, service or kitchen).
    pub orders: bool,
    /// The Kitchen display link (kitchen).
    pub kitchen: bool,
    /// The Service view link (service).
    pub service: bool,
    /// The Billing link.
    pub billing: bool,
    /// The Tables link.
    pub tables: bool,
    /// The register links (Register Cash, Day Closing).
    pub register: bool,
    /// The Sales Reports link.
    pub reports: bool,
    /// The menu links (Categories, Items, Options).
    pub menu: bool,
    /// The content links (Shop Profile, Notices, Pages).
    pub content: bool,
}

impl NavAccess {
    /// Derives the visible sections from the signed-in
    /// member's granted permissions.
    pub fn from_identity(staff: &crate::models::staff::StaffIdentity) -> Self {
        use crate::models::staff::*;
        Self {
            kitchen: staff.has_permission(PERMISSION_KITCHEN),
            service: staff.has_permission(PERMISSION_SERVICE),
            orders: staff.has_permission(PERMISSION_ORDERS)
                || staff.has_permission(PERMISSION_SERVICE)
                || staff.has_permission(PERMISSION_KITCHEN),
            billing: staff.has_permission(PERMISSION_BILLING),
            tables: staff.has_permission(PERMISSION_TABLES),
            register: staff.has_permission(PERMISSION_REGISTER_ADMIN),
            reports: staff.has_permission(PERMISSION_REPORTS),
            menu: staff.has_permission(PERMISSION_MENU),
            content: staff.has_permission(PERMISSION_CONTENT),
        }
    }
}

/// The availability window's form values (W5): the raw
/// field strings plus the weekday checkbox states, carried
/// from a record, a rejected submission or blank defaults
/// into the edit templates.
#[derive(Debug, Clone, Default)]
pub struct WindowData {
    /// Start date field value (YYYY-MM-DD or blank).
    pub from: String,
    /// End date field value.
    pub to: String,
    /// Start time field value (HH:MM or blank).
    pub start: String,
    /// End time field value.
    pub end: String,
    /// Weekday checkbox states, Monday first.
    pub weekdays: [bool; 7],
}

impl WindowData {
    /// Builds the form values from a stored window.
    pub fn from_window(window: &crate::models::menu::AvailabilityWindow) -> Self {
        let mut weekdays = [false; 7];
        if let Some(mask) = window.weekdays {
            for (bit, checked) in weekdays.iter_mut().enumerate() {
                *checked = mask & (1_i16 << bit) != 0;
            }
        }
        Self {
            from: window.from.map(|d| d.to_string()).unwrap_or_default(),
            to: window.to.map(|d| d.to_string()).unwrap_or_default(),
            start: window
                .start
                .map(|t| t.format("%H:%M").to_string())
                .unwrap_or_default(),
            end: window
                .end
                .map(|t| t.format("%H:%M").to_string())
                .unwrap_or_default(),
            weekdays,
        }
    }
}

/// One weekday checkbox of the availability section.
#[derive(Debug, Clone)]
pub struct WeekdayBox {
    /// The submitted field name (avail_wd_0 .. avail_wd_6).
    pub field: &'static str,
    /// The day's short name in the staff language.
    pub label: String,
    /// Whether the box starts ticked.
    pub checked: bool,
}

/// The availability section as the edit templates render
/// it: field values plus labelled weekday boxes.
#[derive(Debug, Clone)]
pub struct WindowFormView {
    /// Start date field value.
    pub from: String,
    /// End date field value.
    pub to: String,
    /// Start time field value.
    pub start: String,
    /// End time field value.
    pub end: String,
    /// The seven weekday boxes, Monday first.
    pub weekdays: Vec<WeekdayBox>,
}

impl WindowFormView {
    /// Resolves the view from raw values + the catalogue's
    /// weekday names.
    pub fn new(data: &WindowData, text: &crate::staff_text::StaffText) -> Self {
        const FIELDS: [&str; 7] = [
            "avail_wd_0",
            "avail_wd_1",
            "avail_wd_2",
            "avail_wd_3",
            "avail_wd_4",
            "avail_wd_5",
            "avail_wd_6",
        ];
        let labels: Vec<&str> = text.menu_weekdays_short.split('|').collect();
        let weekdays = FIELDS
            .iter()
            .enumerate()
            .map(|(bit, field)| WeekdayBox {
                field,
                label: labels.get(bit).copied().unwrap_or_default().to_string(),
                checked: data.weekdays[bit],
            })
            .collect();
        Self {
            from: data.from.clone(),
            to: data.to.clone(),
            start: data.start.clone(),
            end: data.end.clone(),
            weekdays,
        }
    }
}

/// The age of a live-board card (W7): whole minutes
/// since `at`, rendered in the staff language, plus the
/// escalation class the live boards colour by
/// (< 5 min normal, 5-9 "age-warn", >= 10 "age-late").
pub fn age_badge(
    text: &crate::staff_text::StaffText,
    at: chrono::DateTime<chrono::Utc>,
) -> (String, &'static str) {
    let minutes = (chrono::Utc::now() - at).num_minutes().max(0);
    // Ages past an hour read as h:mm ("1 h 05"), never
    // as a bare minute count nobody can judge at a
    // glance (HTMX build, audit §3.5).
    let label = if minutes >= 60 {
        let hours = minutes / 60;
        let rest = minutes % 60;
        if text.ja {
            format!("{hours}{}{rest:02}{}", text.kds_hour, text.kds_min)
        } else {
            format!("{hours} {} {rest:02}", text.kds_hour)
        }
    } else if text.ja {
        format!("{minutes}{}", text.kds_min)
    } else {
        format!("{minutes} {}", text.kds_min)
    };
    let class = if minutes >= 10 {
        "age-late"
    } else if minutes >= 5 {
        "age-warn"
    } else {
        ""
    };
    (label, class)
}

/// A duration in the staff language (W7): whole
/// minutes, with the catalogue's sub-minute label under
/// a minute.
pub fn duration_badge(text: &crate::staff_text::StaffText, secs: i64) -> String {
    if secs < 60 {
        text.kds_under_minute.to_string()
    } else if text.ja {
        format!("{}{}", secs / 60, text.kds_min)
    } else {
        format!("{} {}", secs / 60, text.kds_min)
    }
}

/// The change card (UX-C2, README §1.4): a full-width card
/// after a cash payment, so the cashier can read the change
/// out. Display only: every figure is the one the server
/// recorded on the payment row.
#[derive(askama::Template)]
#[template(path = "staff/parts/change_card.html")]
pub struct ChangeCardTemplate {
    /// "Change" / "お釣り".
    pub label: &'static str,
    /// The change ("¥246"), or "No change" when it is ¥0.
    pub amount_text: String,
    /// Whether the change is ¥0 (the amount is a word).
    pub is_none: bool,
    /// "Tendered ¥3,000".
    pub tendered_text: String,
    /// The separator between the two figures.
    pub sep: &'static str,
    /// "Paid ¥2,754".
    pub paid_text: String,
    /// "Tap to close".
    pub close_hint: &'static str,
}

impl ChangeCardTemplate {
    /// The card for a recorded payment: only a captured cash
    /// payment that recorded its tendered amount earns one
    /// (a card payment shows none).
    pub fn for_payment(
        text: &crate::staff_text::StaffText,
        payment: &crate::models::ordering::Payment,
    ) -> Option<Self> {
        if payment.method != crate::models::ordering::PaymentMethod::Cash
            || payment.status != crate::models::ordering::PaymentStatus::Captured
        {
            return None;
        }
        let tendered = payment.tendered_yen?;
        let change = payment.change_yen.unwrap_or(0);
        Some(Self {
            label: text.change_card_label,
            amount_text: if change > 0 {
                crate::pricing::display_price(change)
            } else {
                text.billing_no_change.to_string()
            },
            is_none: change <= 0,
            tendered_text: text.change_card_tendered.replacen(
                "{}",
                &crate::pricing::display_price(tendered),
                1,
            ),
            sep: text.change_card_sep,
            paid_text: text.change_card_paid.replacen(
                "{}",
                &crate::pricing::display_price(payment.amount_yen),
                1,
            ),
            close_hint: text.change_card_close,
        })
    }
}

/// What the staff layout shows on every page. A page holds one
/// and `shows!` lets its template read these fields as its own.
pub struct StaffPage {
    /// Fingerprint query value for first-party CSS/JS URLs.
    pub asset_version: String,
    /// The resolved staff strings (W3).
    pub text: crate::staff_text::StaffText,
    /// The signed-in staff member's display name.
    pub staff_name: String,
    /// Whether the sidebar shows the Counter Entry link.
    pub can_counter_entry: bool,
    /// Whether the sidebar shows the Printers link.
    pub can_settings: bool,
    /// Which gated sections the layout shows this member (W2).
    pub nav_access: NavAccess,
    /// Sidebar section key for the layout's active nav state.
    pub nav: &'static str,
    /// The working branch (W1): the switcher's current value.
    pub branch_id: i64,
    /// The active branches (W1): the switcher shows only when
    /// this holds more than one.
    pub branches: Vec<crate::models::branch::BranchOption>,
}

impl StaffPage {
    /// The layout's data for one member, section and branch.
    pub fn new(
        staff: &crate::models::staff::StaffIdentity,
        text: crate::staff_text::StaffText,
        nav: &'static str,
        (branch_id, branches): (i64, Vec<crate::models::branch::BranchOption>),
    ) -> Self {
        use crate::models::staff::{PERMISSION_ORDER_UPDATE, PERMISSION_SETTINGS};
        Self {
            asset_version: crate::asset_fingerprint().to_string(),
            text,
            staff_name: staff.display_name.clone(),
            can_counter_entry: staff.has_permission(PERMISSION_ORDER_UPDATE),
            can_settings: staff.has_permission(PERMISSION_SETTINGS),
            nav_access: NavAccess::from_identity(staff),
            nav,
            branch_id,
            branches,
        }
    }
}

/// Lets a view read the fields of the view it holds as its own.
macro_rules! shows {
    ($view:ty, $field:tt: $held:ty) => {
        impl std::ops::Deref for $view {
            type Target = $held;
            fn deref(&self) -> &$held {
                &self.$field
            }
        }
    };
}
use shows;
