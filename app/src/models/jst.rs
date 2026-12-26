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

/// The cutoff of ONE branch as a SQL expression: its shop
/// profile's business-day start, midnight when absent (W1).
/// The branch ID is server-resolved, never a request value,
/// so inlining it is safe.
pub fn branch_cutoff_sql(branch_id: i64) -> String {
    format!(
        "COALESCE((SELECT business_day_start FROM shop_profile WHERE branch_id = {branch_id}), '00:00'::time)"
    )
}

/// The business date of a timestamp for one branch: the one
/// SQL form of the rule (app review M8), for SELECT lists,
/// GROUP BY and stored dates. Filters use
/// [`business_days_range_sql`] instead.
pub fn branch_business_date_sql(timestamp_column: &str, branch_id: i64) -> String {
    business_date_sql(timestamp_column, &branch_cutoff_sql(branch_id))
}

/// A filter "the timestamp falls on business dates
/// `first`..=`last`" as a half-open instant range (app review
/// M8): `[first + cutoff, last + 1 day + cutoff)` in JST. It is
/// exactly [`business_date_sql`] `BETWEEN first AND last`
/// (Japan keeps no daylight saving), but leaves the column
/// bare, so an index on it narrows the scan. `first` and
/// `last` are SQL date expressions, usually parameters.
pub fn business_days_range_sql(
    timestamp_column: &str,
    branch_id: i64,
    first: &str,
    last: &str,
) -> String {
    let cutoff = branch_cutoff_sql(branch_id);
    format!(
        "({timestamp_column} >= (({first})::date + {cutoff}) AT TIME ZONE 'Asia/Tokyo' \
         AND {timestamp_column} < (({last})::date + 1 + {cutoff}) AT TIME ZONE 'Asia/Tokyo')"
    )
}

/// [`business_days_range_sql`] for one business date.
pub fn business_day_sql(timestamp_column: &str, branch_id: i64, date: &str) -> String {
    business_days_range_sql(timestamp_column, branch_id, date, date)
}

/// The instant the CURRENT business date began for one branch,
/// as a TIMESTAMPTZ expression: the branch's cutoff on today's
/// business date (ROB-3). The floor's "today" (kitchen,
/// service board, orders board, billing list, printing
/// problems, takeout lookups) uses this, so an order placed
/// after midnight under a 05:00 cutoff stays on the night it
/// belongs to. The value is one constant per query, so a
/// `(branch_id, created_at)` index still range-scans.
pub fn current_business_day_start_sql(branch_id: i64) -> String {
    let cutoff = branch_cutoff_sql(branch_id);
    let today = business_date_sql("now()", &cutoff);
    format!("(({today} + {cutoff}) AT TIME ZONE 'Asia/Tokyo')")
}

/// "The timestamp falls on the branch's current business
/// date": [`current_business_day_start_sql`] as a lower bound
/// (nothing is stamped in the future).
pub fn since_business_day_start_sql(timestamp_column: &str, branch_id: i64) -> String {
    format!(
        "{timestamp_column} >= {}",
        current_business_day_start_sql(branch_id)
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
