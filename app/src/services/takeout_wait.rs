//! Typical takeout wait (UX-G9, spec §5.3 step 5; UQ5-1
//! answered 2026-12-12).
//!
//! "Usually ready in about N min": N is the median prep time
//! (placement → first move to Ready) of the branch's takeout
//! orders whose first Ready fell in the last 7 days, cancelled
//! and voided orders excluded, drink-only and counter-entered
//! orders included. Shown only once at least
//! [`MIN_COMPLETED`] such orders exist; rounded to the nearest
//! 5 minutes and never below 5. It is wording, never a clock
//! time. Worked out at most once every 5 minutes per branch.

use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use sqlx::PgPool;

use crate::error::AppError;

/// Completed orders needed before the wait is shown.
pub const MIN_COMPLETED: i64 = 10;

/// How long one branch's figure is reused.
const CACHE_FOR: Duration = Duration::from_secs(5 * 60);

/// One branch's cached typical wait: when it was worked out,
/// and the minutes (None below the sample floor).
type CachedWait = (Instant, Option<i64>);

/// The per-branch cache, filled lazily.
static CACHE: Mutex<Option<HashMap<i64, CachedWait>>> = Mutex::new(None);

/// Rounds a median prep time in seconds to the shown minutes:
/// the nearest 5, at least 5.
pub fn shown_minutes(median_secs: f64) -> i64 {
    let minutes = median_secs / 60.0;
    let rounded = ((minutes / 5.0).round() * 5.0) as i64;
    rounded.max(5)
}

/// The figure straight from the database (no cache): None
/// below the threshold.
pub async fn compute(pool: &PgPool, branch_id: i64) -> Result<Option<i64>, AppError> {
    let row: (i64, Option<f64>) = sqlx::query_as(
        "SELECT count(*), percentile_cont(0.5) WITHIN GROUP (ORDER BY prep_secs) \
         FROM ( \
             SELECT EXTRACT(EPOCH FROM (min(e.created_at) - o.created_at))::float8 AS prep_secs \
             FROM orders o \
             JOIN order_status_events e ON e.order_id = o.id AND e.to_status = 'ready' \
             WHERE o.branch_id = $1 AND o.kind = 'takeout' \
               AND o.status NOT IN ('cancelled', 'voided', 'awaiting_payment') \
             GROUP BY o.id, o.created_at \
             HAVING min(e.created_at) >= now() - interval '7 days' \
         ) completed",
    )
    .bind(branch_id)
    .fetch_one(pool)
    .await?;
    let (count, median) = row;
    Ok(match median {
        Some(secs) if count >= MIN_COMPLETED => Some(shown_minutes(secs)),
        _ => None,
    })
}

/// The shown minutes for a branch, cached 5 minutes; None
/// below the threshold or when the figure cannot be read (the
/// line is simply not shown).
pub async fn typical_minutes(pool: &PgPool, branch_id: i64) -> Option<i64> {
    if let Ok(guard) = CACHE.lock()
        && let Some((at, value)) = guard.as_ref().and_then(|map| map.get(&branch_id))
        && at.elapsed() < CACHE_FOR
    {
        return *value;
    }
    let value = match compute(pool, branch_id).await {
        Ok(value) => value,
        Err(e) => {
            tracing::warn!("typical takeout wait failed: {e}");
            return None;
        }
    };
    if let Ok(mut guard) = CACHE.lock() {
        guard
            .get_or_insert_with(HashMap::new)
            .insert(branch_id, (Instant::now(), value));
    }
    value
}

/// The wait line for an order in `status`, in the guest's
/// language: shown only while the order is not yet ready.
pub async fn wait_line(
    pool: &PgPool,
    branch_id: i64,
    status: &str,
    t: &crate::customer_text::UiText,
) -> Option<String> {
    if !matches!(status, "placed" | "cooking") {
        return None;
    }
    typical_minutes(pool, branch_id)
        .await
        .map(|minutes| t.wait_line.replacen("{}", &minutes.to_string(), 1))
}

#[cfg(test)]
mod tests {
    use super::shown_minutes;

    #[test]
    fn nearest_five_with_a_floor() {
        assert_eq!(shown_minutes(13.0 * 60.0), 15);
        assert_eq!(shown_minutes(22.5 * 60.0), 25);
        assert_eq!(shown_minutes(12.4 * 60.0), 10);
        assert_eq!(shown_minutes(2.0 * 60.0), 5);
        assert_eq!(shown_minutes(0.0), 5);
        assert_eq!(shown_minutes(41.0 * 60.0), 40);
    }
}
