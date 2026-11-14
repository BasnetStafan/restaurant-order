//! Askama template structs, one module per page or surface part.

pub mod customer;
pub mod home;
pub mod staff;

use chrono::{DateTime, FixedOffset, Utc};

/// Formats a stored UTC timestamp as Japan Standard Time
/// wall-clock text for HTML pages (both surfaces).
pub fn jst_text(ts: DateTime<Utc>) -> String {
    let jst = FixedOffset::east_opt(9 * 3600).expect("a 9-hour offset is always valid");
    ts.with_timezone(&jst).format("%Y-%m-%d %H:%M").to_string()
}
