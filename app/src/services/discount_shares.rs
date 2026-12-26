//! Saved bill-discount shares (spec section 8.3, DV-1).
//!
//! A table bill's discount is resolved per tax rate exactly
//! as the receipt shows it (`D_r`, from
//! [`billing_service::distribute_bill_discount`]). Each
//! `D_r` is then divided across the session's live orders in
//! proportion to their line subtotal at that rate, by
//! largest remainder with ties going to the lower order id
//! ([`split`]). The shares are saved in
//! `order_discount_shares`, so the Day report, the register
//! closing and the dashboard read the receipt's own split
//! instead of re-deriving one.
//!
//! Writers run inside the caller's transaction, after the
//! session row is locked:
//!
//! 1. load the live orders' lines per (order, rate);
//! 2. compute `D_r` and the shares;
//! 3. delete the session's old shares;
//! 4. insert the new ones (zero shares are not written);
//! 5. copy each order's share total to
//!    `orders.bill_discount_yen` (informational).
//!
//! `orders.total_yen` is never touched here: it stays the
//! display figure it always was, and no report derives net
//! sales from it.
//!
//! [`billing_service::distribute_bill_discount`]: crate::services::billing_service::distribute_bill_discount

use std::collections::BTreeMap;

use sqlx::{PgConnection, PgPool};

use crate::error::AppError;
use crate::services::billing_service::distribute_bill_discount;

/// One saved share: the part of a bill discount that falls
/// on one order at one tax rate.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Share {
    /// The order the share belongs to.
    pub order_id: i64,
    /// The tax rate (percent) of the lines it discounts.
    pub tax_rate: i32,
    /// The share in yen (always positive).
    pub discount_yen: i64,
}

/// Divides each rate's discount across the orders that have
/// lines at that rate.
///
/// `discount_by_rate` is (rate, `D_r`); `order_groups` is
/// (order id, rate, `S_{o,r}`), the order's line subtotal at
/// that rate (after item discounts). For each rate every
/// order first gets `floor(D_r × S_{o,r} / S_r)`; the
/// leftover yen go one at a time to the largest remainders,
/// ties to the lower order id. The shares of a rate always
/// sum to `D_r` (capped at `S_r`), and a share never exceeds
/// its order's subtotal. Zero shares are omitted; the result
/// is sorted by (order id, rate).
pub fn split(discount_by_rate: &[(i32, i64)], order_groups: &[(i64, i32, i64)]) -> Vec<Share> {
    let mut shares: Vec<Share> = Vec::new();
    for &(rate, discount) in discount_by_rate {
        let groups: Vec<(i64, i64)> = order_groups
            .iter()
            .filter(|(_, group_rate, subtotal)| *group_rate == rate && *subtotal > 0)
            .map(|(order_id, _, subtotal)| (*order_id, *subtotal))
            .collect();
        let total: i64 = groups.iter().map(|(_, subtotal)| subtotal).sum();
        if discount <= 0 || total <= 0 {
            continue;
        }
        let discount = discount.min(total);
        // (order id, floored share, remainder numerator)
        let mut rows: Vec<(i64, i64, i64)> = groups
            .iter()
            .map(|(order_id, subtotal)| {
                let raw = discount * subtotal;
                (*order_id, raw / total, raw % total)
            })
            .collect();
        let mut residual = discount - rows.iter().map(|(_, share, _)| share).sum::<i64>();
        let mut by_remainder: Vec<usize> = (0..rows.len()).collect();
        by_remainder.sort_by(|&a, &b| rows[b].2.cmp(&rows[a].2).then(rows[a].0.cmp(&rows[b].0)));
        for idx in by_remainder {
            if residual == 0 {
                break;
            }
            rows[idx].1 += 1;
            residual -= 1;
        }
        shares.extend(rows.into_iter().filter(|(_, share, _)| *share > 0).map(
            |(order_id, share, _)| Share {
                order_id,
                tax_rate: rate,
                discount_yen: share,
            },
        ));
    }
    shares.sort_by_key(|share| (share.order_id, share.tax_rate));
    shares
}

/// The session's live orders' line subtotals per (order,
/// rate): the bill's own input, cancelled and voided orders
/// excluded.
async fn session_order_groups(
    conn: &mut PgConnection,
    table_session_id: i64,
) -> Result<Vec<(i64, i32, i64)>, AppError> {
    let rows: Vec<(i64, i32, i64)> = sqlx::query_as(
        "SELECT o.id, oi.tax_rate, COALESCE(SUM(oi.line_total_yen), 0)::bigint \
         FROM orders o JOIN order_items oi ON oi.order_id = o.id \
         WHERE o.table_session_id = $1 AND o.status NOT IN ('cancelled', 'voided') \
         GROUP BY o.id, oi.tax_rate ORDER BY o.id, oi.tax_rate",
    )
    .bind(table_session_id)
    .fetch_all(&mut *conn)
    .await?;
    Ok(rows)
}

/// Rewrites a session's shares from its bill discount
/// (`kind` / `value` as entered; `None` clears them). Runs
/// in the caller's transaction, which must already hold the
/// session row lock. Returns the per-rate discounts `D_r`
/// the shares were cut from.
pub async fn rewrite_for_session_in_tx(
    conn: &mut PgConnection,
    table_session_id: i64,
    kind: Option<&str>,
    value: Option<i64>,
) -> Result<Vec<(i32, i64)>, AppError> {
    let order_groups = session_order_groups(conn, table_session_id).await?;
    let mut by_rate: BTreeMap<i32, i64> = BTreeMap::new();
    for (_, rate, subtotal) in &order_groups {
        *by_rate.entry(*rate).or_default() += subtotal;
    }
    let rate_groups: Vec<(i32, i64)> = by_rate.into_iter().collect();
    let (distributed, _) = distribute_bill_discount(&rate_groups, kind, value);
    let discount_by_rate: Vec<(i32, i64)> = distributed
        .iter()
        .map(|(rate, discount, _)| (*rate, *discount))
        .collect();
    let shares = split(&discount_by_rate, &order_groups);
    clear_for_session_in_tx(conn, table_session_id).await?;
    for share in &shares {
        insert_in_tx(conn, share).await?;
    }
    sqlx::query(
        "UPDATE orders SET bill_discount_yen = COALESCE(( \
             SELECT SUM(s.discount_yen) FROM order_discount_shares s \
              WHERE s.order_id = orders.id), 0) \
         WHERE table_session_id = $1",
    )
    .bind(table_session_id)
    .execute(&mut *conn)
    .await?;
    Ok(discount_by_rate)
}

/// Deletes every share of a session's orders and resets
/// their informational discount copy (the unlock path, and
/// the first step of a rewrite).
pub async fn clear_for_session_in_tx(
    conn: &mut PgConnection,
    table_session_id: i64,
) -> Result<(), AppError> {
    sqlx::query(
        "DELETE FROM order_discount_shares \
         WHERE order_id IN (SELECT id FROM orders WHERE table_session_id = $1)",
    )
    .bind(table_session_id)
    .execute(&mut *conn)
    .await?;
    sqlx::query("UPDATE orders SET bill_discount_yen = 0 WHERE table_session_id = $1")
        .bind(table_session_id)
        .execute(&mut *conn)
        .await?;
    Ok(())
}

/// Writes one takeout order's shares at placement: the order
/// is its own bill, so each rate's `D_r` is its share.
pub async fn write_for_order_in_tx(
    conn: &mut PgConnection,
    order_id: i64,
    discount_by_rate: &[(i32, i64)],
) -> Result<(), AppError> {
    for &(tax_rate, discount_yen) in discount_by_rate {
        if discount_yen > 0 {
            insert_in_tx(
                conn,
                &Share {
                    order_id,
                    tax_rate,
                    discount_yen,
                },
            )
            .await?;
        }
    }
    Ok(())
}

async fn insert_in_tx(conn: &mut PgConnection, share: &Share) -> Result<(), AppError> {
    sqlx::query(
        "INSERT INTO order_discount_shares (order_id, tax_rate, discount_yen) \
         VALUES ($1, $2, $3)",
    )
    .bind(share.order_id)
    .bind(share.tax_rate)
    .bind(share.discount_yen)
    .execute(&mut *conn)
    .await?;
    Ok(())
}

/// What the one-off history backfill would write, or wrote.
#[derive(Debug, Default)]
pub struct BackfillReport {
    /// Takeout orders given shares.
    pub takeout_orders: usize,
    /// Table sessions given shares.
    pub sessions: usize,
    /// Share rows written (or that would be written).
    pub share_rows: usize,
    /// Σ of the shares written, in yen.
    pub share_yen: i64,
    /// Sessions skipped because their business date is
    /// already Z-closed (WQ-3).
    pub skipped_closed: usize,
    /// One line per owner, for the record.
    pub lines: Vec<String>,
}

/// The one-off history backfill (workbook §6.3, "History").
///
/// - Every takeout order with a bill discount and no shares
///   gets the split its placement used (the receipt's
///   `D_r`). Its figures do not change: a takeout order's
///   discount was always stored per order.
/// - Every closed table session with a bill discount and no
///   shares gets them, unless the business date of its
///   orders is already Z-closed (WQ-3: closed days are not
///   recalculated).
///
/// With `apply = false` nothing is written (dry run).
pub async fn backfill(pool: &PgPool, apply: bool) -> Result<BackfillReport, AppError> {
    let mut report = BackfillReport::default();
    let mut tx = pool.begin().await?;

    let takeouts: Vec<(i64, Option<String>, Option<i64>)> = sqlx::query_as(
        "SELECT o.id, o.bill_discount_kind, o.bill_discount_value FROM orders o \
         WHERE o.kind = 'takeout' AND o.bill_discount_yen > 0 AND o.bill_discount_kind IS NOT NULL \
           AND NOT EXISTS (SELECT 1 FROM order_discount_shares s WHERE s.order_id = o.id) \
         ORDER BY o.id",
    )
    .fetch_all(&mut *tx)
    .await?;
    for (order_id, kind, value) in takeouts {
        let groups: Vec<(i32, i64)> = sqlx::query_as(
            "SELECT tax_rate, COALESCE(SUM(line_total_yen), 0)::bigint FROM order_items \
             WHERE order_id = $1 GROUP BY tax_rate ORDER BY tax_rate",
        )
        .bind(order_id)
        .fetch_all(&mut *tx)
        .await?;
        let (distributed, resolved) = distribute_bill_discount(&groups, kind.as_deref(), value);
        let by_rate: Vec<(i32, i64)> = distributed.iter().map(|(r, d, _)| (*r, *d)).collect();
        let rows = by_rate.iter().filter(|(_, d)| *d > 0).count();
        report.takeout_orders += 1;
        report.share_rows += rows;
        report.share_yen += resolved;
        report.lines.push(format!(
            "takeout order #{order_id}: {by_rate:?} (total {resolved})"
        ));
        if apply {
            write_for_order_in_tx(&mut tx, order_id, &by_rate).await?;
        }
    }

    let sessions: Vec<(i64, i64, Option<String>, Option<i64>)> = sqlx::query_as(
        "SELECT ts.id, ts.branch_id, ts.bill_discount_kind, ts.bill_discount_value \
         FROM table_sessions ts \
         WHERE ts.status = 'closed' AND ts.bill_discount_yen > 0 \
           AND ts.bill_discount_kind IS NOT NULL \
           AND NOT EXISTS (SELECT 1 FROM order_discount_shares s JOIN orders o \
                            ON o.id = s.order_id WHERE o.table_session_id = ts.id) \
         ORDER BY ts.id",
    )
    .fetch_all(&mut *tx)
    .await?;
    for (session_id, branch_id, kind, value) in sessions {
        let date_expr = crate::repositories::report_repository::business_date_expr(
            "COALESCE(o.sales_at, o.created_at)",
            branch_id,
        );
        let closed: bool = sqlx::query_scalar(&format!(
            "SELECT EXISTS (SELECT 1 FROM orders o JOIN register_closings rc \
                ON rc.branch_id = o.branch_id AND rc.kind = 'close' \
               AND rc.business_date = {date_expr} \
             WHERE o.table_session_id = $1)"
        ))
        .bind(session_id)
        .fetch_one(&mut *tx)
        .await?;
        if closed {
            report.skipped_closed += 1;
            report.lines.push(format!(
                "session #{session_id}: skipped (date already Z-closed)"
            ));
            continue;
        }
        let order_groups = session_order_groups(&mut tx, session_id).await?;
        let mut by_rate: BTreeMap<i32, i64> = BTreeMap::new();
        for (_, rate, subtotal) in &order_groups {
            *by_rate.entry(*rate).or_default() += subtotal;
        }
        let rate_groups: Vec<(i32, i64)> = by_rate.into_iter().collect();
        let (distributed, resolved) =
            distribute_bill_discount(&rate_groups, kind.as_deref(), value);
        let discount_by_rate: Vec<(i32, i64)> =
            distributed.iter().map(|(r, d, _)| (*r, *d)).collect();
        let shares = split(&discount_by_rate, &order_groups);
        report.sessions += 1;
        report.share_rows += shares.len();
        report.share_yen += resolved;
        report.lines.push(format!(
            "session #{session_id}: D_r {discount_by_rate:?} -> {} share rows",
            shares.len()
        ));
        if apply {
            rewrite_for_session_in_tx(&mut tx, session_id, kind.as_deref(), value).await?;
        }
    }

    if apply {
        tx.commit().await?;
    } else {
        tx.rollback().await?;
    }
    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::{Share, split};

    fn share(order_id: i64, tax_rate: i32, discount_yen: i64) -> Share {
        Share {
            order_id,
            tax_rate,
            discount_yen,
        }
    }

    /// SA-1-01: 8% orders ¥690 + ¥500, 10% off → D₈ = 119,
    /// shares 69 / 50.
    #[test]
    fn percent_case_splits_exactly() {
        let shares = split(&[(8, 119)], &[(1, 8, 690), (2, 8, 500)]);
        assert_eq!(shares, vec![share(1, 8, 69), share(2, 8, 50)]);
    }

    /// SA-1-02: ¥500 off; A: 8% ¥1,000 + 10% ¥600, B: 8% ¥400
    /// → D₈ 350, D₁₀ 150 → A₈ 250, A₁₀ 150, B₈ 100.
    #[test]
    fn two_rates_two_orders() {
        let shares = split(
            &[(8, 350), (10, 150)],
            &[(1, 8, 1000), (1, 10, 600), (2, 8, 400)],
        );
        assert_eq!(
            shares,
            vec![share(1, 8, 250), share(1, 10, 150), share(2, 8, 100)]
        );
        assert_eq!(shares.iter().map(|s| s.discount_yen).sum::<i64>(), 500);
    }

    /// SA-1-03: ¥100 over ¥333 / ¥333 / ¥334 → 33 / 33 / 34.
    #[test]
    fn largest_remainder_wins_the_leftover() {
        let shares = split(&[(10, 100)], &[(1, 10, 333), (2, 10, 333), (3, 10, 334)]);
        assert_eq!(
            shares,
            vec![share(1, 10, 33), share(2, 10, 33), share(3, 10, 34)]
        );
    }

    /// Equal remainders: the leftover goes to the lower id.
    #[test]
    fn ties_go_to_the_lower_order_id() {
        let shares = split(&[(10, 100)], &[(7, 10, 100), (3, 10, 100), (5, 10, 100)]);
        // floors 33 each, one yen left, all remainders equal.
        assert_eq!(
            shares,
            vec![share(3, 10, 34), share(5, 10, 33), share(7, 10, 33)]
        );
    }

    /// Nothing to split, a zero subtotal, and a discount
    /// larger than the rate's lines (capped).
    #[test]
    fn edges() {
        assert!(split(&[], &[(1, 10, 500)]).is_empty());
        assert!(split(&[(10, 0)], &[(1, 10, 500)]).is_empty());
        assert!(split(&[(8, 50)], &[(1, 10, 500)]).is_empty());
        let capped = split(&[(10, 900)], &[(1, 10, 300), (2, 10, 200)]);
        assert_eq!(capped, vec![share(1, 10, 300), share(2, 10, 200)]);
    }

    /// Property: for many awkward inputs the shares of each
    /// rate sum to D_r and never exceed a subtotal.
    #[test]
    fn shares_always_sum_to_the_rate_discount() {
        for d in 1..=97i64 {
            let groups = [(1, 10, 37), (2, 10, 41), (3, 10, 19), (4, 8, 55), (5, 8, 3)];
            let shares = split(&[(10, d), (8, d.min(58))], &groups);
            let sum10: i64 = shares
                .iter()
                .filter(|s| s.tax_rate == 10)
                .map(|s| s.discount_yen)
                .sum();
            let sum8: i64 = shares
                .iter()
                .filter(|s| s.tax_rate == 8)
                .map(|s| s.discount_yen)
                .sum();
            assert_eq!(sum10, d.min(97));
            assert_eq!(sum8, d.min(58));
            for s in &shares {
                let subtotal = groups
                    .iter()
                    .find(|(o, r, _)| *o == s.order_id && *r == s.tax_rate)
                    .map(|g| g.2)
                    .unwrap();
                assert!(s.discount_yen <= subtotal);
            }
        }
    }
}
