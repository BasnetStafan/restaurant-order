//! Template structs for the staff surface (English).
//!
//! Every staff page struct carries the signed-in staff member's
//! display name and the asset fingerprint: the shared layout
//! renders both, and Askama resolves the layout's fields from
//! the page's own struct.

pub mod auth;
pub mod categories;
pub mod dashboard;
pub mod items;
pub mod tables;

use chrono::{DateTime, FixedOffset, Utc};

/// Formats a stored UTC timestamp as Japan Standard Time
/// wall-clock text for staff pages.
pub fn jst_text(ts: DateTime<Utc>) -> String {
    let jst = FixedOffset::east_opt(9 * 3600).expect("a 9-hour offset is always valid");
    ts.with_timezone(&jst).format("%Y-%m-%d %H:%M").to_string()
}
