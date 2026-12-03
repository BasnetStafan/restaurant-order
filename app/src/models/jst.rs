//! Japan Standard Time date labels: the app-wide
//! helpers that render stored UTC timestamps as JST
//! dates for display.

use chrono::{DateTime, FixedOffset, NaiveDate, NaiveTime, TimeDelta, Timelike, Utc};

/// The current instant in Japan Standard Time: the "now"
/// every JST-relative rule (availability windows, business
/// dates) is evaluated against.
pub fn jst_now() -> DateTime<FixedOffset> {
    Utc::now().with_timezone(&jst())
}

/// Returns today's calendar date in Japan: the base every
/// delivery window is computed from.
pub fn jst_today() -> NaiveDate {
    chrono::Utc::now().with_timezone(&jst()).date_naive()
}

/// Formats an instant as a JST date-and-time label
/// (`2026/11/04 11:30`): the timestamp shape the admin lists
/// and detail pages share.
pub fn jst_datetime_label(at: DateTime<Utc>) -> String {
    at.with_timezone(&jst())
        .format("%Y/%m/%d %H:%M")
        .to_string()
}

/// Formats an instant as a JST date label (`2026/11/04`).
pub fn jst_date_label(at: DateTime<Utc>) -> String {
    at.with_timezone(&jst()).format("%Y/%m/%d").to_string()
}

/// Formats an instant as a JST date-and-time label in the long
/// Japanese form (`2026年11月4日 11:30`) the order and payment
/// detail pages show.
pub fn jst_long_datetime_label(at: DateTime<Utc>) -> String {
    at.with_timezone(&jst())
        .format("%Y年%-m月%-d日 %H:%M")
        .to_string()
}

/// The store's display timezone: Japan Standard Time.
///
/// Applied explicitly instead of `chrono::Local`: the process
/// timezone is UTC on ECS, so Local would show every order time
/// 9 hours early there.
pub(crate) fn jst() -> chrono::FixedOffset {
    chrono::FixedOffset::east_opt(9 * 3600).expect("9 hours is a valid offset")
}

/// The business date of an instant under a business-day
/// cutoff (design section 5.2): the JST calendar date of
/// `instant - cutoff`. With a 05:00 cutoff, 04:59 JST still
/// belongs to the previous business date and 05:00 JST opens
/// the new one; with the default 00:00 cutoff this is exactly
/// the plain JST calendar date.
pub fn business_date_of(instant: DateTime<Utc>, cutoff: NaiveTime) -> NaiveDate {
    let local = instant.with_timezone(&jst()).naive_local();
    let shift = TimeDelta::seconds(i64::from(cutoff.num_seconds_from_midnight()));
    (local - shift).date()
}

/// The SQL twin of [`business_date_of`]: an expression over a
/// TIMESTAMPTZ column and the shop profile's cutoff column
/// (for example `business_date_sql("p.created_at",
/// "(SELECT business_day_start FROM shop_profile WHERE id = 1)")`).
/// Report and register queries build their business-date
/// predicates from this one fragment so SQL and Rust can
/// never disagree about which date a timestamp belongs to:
/// the JST date of the timestamp, minus one day when its JST
/// time-of-day is before the cutoff.
pub fn business_date_sql(timestamp_column: &str, cutoff_column: &str) -> String {
    format!(
        "(({timestamp_column} AT TIME ZONE 'Asia/Tokyo')::date \
         - CASE WHEN ({timestamp_column} AT TIME ZONE 'Asia/Tokyo')::time < {cutoff_column} \
                THEN 1 ELSE 0 END)"
    )
}

#[cfg(test)]
mod tests {
    use super::business_date_of;
    use chrono::{NaiveDate, NaiveTime, TimeZone, Utc};

    #[test]
    fn business_date_cutoff_boundary() {
        let cutoff = NaiveTime::from_hms_opt(5, 0, 0).unwrap();
        // 04:59 JST on 2026-11-04 is 19:59 UTC on 2026-11-03:
        // still the previous business date under a 05:00 cutoff.
        let before = Utc.with_ymd_and_hms(2026, 11, 3, 19, 59, 0).unwrap();
        assert_eq!(
            business_date_of(before, cutoff),
            NaiveDate::from_ymd_opt(2026, 11, 3).unwrap()
        );
        // 05:00 JST opens the new business date.
        let at = Utc.with_ymd_and_hms(2026, 11, 3, 20, 0, 0).unwrap();
        assert_eq!(
            business_date_of(at, cutoff),
            NaiveDate::from_ymd_opt(2026, 11, 4).unwrap()
        );
        // The default 00:00 cutoff is the plain JST date.
        let midnight = NaiveTime::from_hms_opt(0, 0, 0).unwrap();
        assert_eq!(
            business_date_of(before, midnight),
            NaiveDate::from_ymd_opt(2026, 11, 4).unwrap()
        );
    }
}
