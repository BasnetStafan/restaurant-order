//! Cancelling one dish of an order (WORKBOOK_LINE_CANCEL).
//!
//! The dish moves into an order of its own, which the caller then
//! cancels like any other. The bill, the reports and the stock
//! already leave cancelled orders out, so no figure needs a rule
//! of its own here.

use sqlx::PgConnection;

use crate::error::AppError;
use crate::models::ordering::{Order, OrderItem};
use crate::repositories::order_repository;
use crate::services::{billing_service::distribute_bill_discount, discount_shares};

/// What staff chose to cancel: `quantity` of the `shown` portions
/// the page listed on one order line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LinePick {
    /// The order line.
    pub line_id: i64,
    /// How many portions to cancel.
    pub quantity: i32,
    /// How many the page showed: a line that changed since is
    /// refused, so a repeated post cancels nothing twice.
    pub shown: i32,
}

impl LinePick {
    /// Reads the form's "line:shown" and its quantity; left out,
    /// that is every portion shown.
    pub fn parse(what: &str, quantity: &str) -> Option<Self> {
        let (line_id, shown) = what.split_once(':')?;
        let shown = shown.parse().ok()?;
        let quantity = match quantity.trim() {
            "" => shown,
            typed => typed.parse().ok()?,
        };
        let line_id = line_id.parse().ok()?;
        (1..=shown).contains(&quantity).then_some(Self {
            line_id,
            quantity,
            shown,
        })
    }
}

/// The Cancel button beside a dish.
#[derive(Debug, Clone)]
pub struct DishCancel {
    /// The form's "line:shown".
    pub what: String,
    /// The portions to choose from; 0 when it is all or nothing (a
    /// single portion, or a dish with its own discount).
    pub portions: i32,
}

/// The dish's Cancel button, when its order's status allows one.
pub fn offer(status: &str, item: &OrderItem) -> Option<DishCancel> {
    can_split(status).then(|| DishCancel {
        what: format!("{}:{}", item.id, item.quantity),
        portions: if item.quantity > 1 && item.discount_yen == 0 {
            item.quantity
        } else {
            0
        },
    })
}

/// The dish taken out of an order.
pub struct SplitLine {
    /// The order to cancel: the dish's own, or the original when
    /// nothing else was on it.
    pub order_id: i64,
    /// The station the dish prints at.
    pub printer_target: String,
    /// "1 × Samosa Chaat", for the audit log.
    pub label: String,
}

/// Whether one dish can leave an order of this status. Not while
/// an online payment for the whole amount is on its way.
fn can_split(status: &str) -> bool {
    matches!(status, "placed" | "cooking")
}

/// Takes the chosen portions out of `order` inside the caller's
/// transaction; its price leaves the total with it. None when the order
/// or the line is no longer as the page showed it.
pub async fn split_in_tx(
    conn: &mut PgConnection,
    order: &Order,
    pick: LinePick,
) -> Result<Option<SplitLine>, AppError> {
    let status: Option<String> =
        sqlx::query_scalar("SELECT status FROM orders WHERE id = $1 FOR UPDATE")
            .bind(order.id)
            .fetch_optional(&mut *conn)
            .await?;
    let line: Option<(i32, i64, String, String, i64)> = sqlx::query_as(
        "SELECT quantity, discount_yen, printer_target, name, \
                (SELECT SUM(quantity) FROM order_items WHERE order_id = $2) \
         FROM order_items WHERE id = $1 AND order_id = $2",
    )
    .bind(pick.line_id)
    .bind(order.id)
    .fetch_optional(&mut *conn)
    .await?;
    let Some((quantity, discount_yen, printer_target, name, portions)) = line else {
        return Ok(None);
    };
    let whole_line = pick.quantity == quantity;
    if !can_split(&order.status)
        || status.as_deref() != Some(order.status.as_str())
        || pick.shown != quantity
        || (!whole_line && discount_yen != 0)
    {
        return Ok(None);
    }
    let label = format!("{} × {name}", pick.quantity);
    let mut order_id = order.id;
    if portions > i64::from(pick.quantity) {
        order_id = order_repository::split_line_in_tx(
            conn,
            order.id,
            pick.line_id,
            pick.quantity,
            whole_line,
        )
        .await?;
        move_total(conn, order.id, order_id).await?;
        // Only a takeout order has a discount of its own; a
        // table's belongs to its bill.
        if order.kind == "takeout"
            && let (Some(kind), Some(value)) = (
                order.bill_discount_kind.as_deref(),
                order.bill_discount_value,
            )
        {
            rediscount(conn, order.id, kind, value).await?;
        }
    }
    Ok(Some(SplitLine {
        order_id,
        printer_target,
        label,
    }))
}

/// Moves the split dish's price from one order's total to the
/// other's, and nothing else: a total is never worked out afresh.
async fn move_total(conn: &mut PgConnection, from: i64, to: i64) -> Result<(), AppError> {
    sqlx::query(
        "UPDATE orders o SET total_yen = CASE WHEN o.id = $2 THEN moved.yen \
                                              ELSE o.total_yen - moved.yen END \
         FROM (SELECT SUM(line_total_yen)::bigint AS yen FROM order_items WHERE order_id = $2) moved \
         WHERE o.id IN ($1, $2)",
    )
    .bind(from)
    .bind(to)
    .execute(&mut *conn)
    .await?;
    Ok(())
}

/// Works a takeout order's own bill discount out on the lines
/// left, by the rule its placement used.
async fn rediscount(
    conn: &mut PgConnection,
    order_id: i64,
    kind: &str,
    value: i64,
) -> Result<(), AppError> {
    let groups: Vec<(i32, i64)> = sqlx::query_as(
        "SELECT tax_rate, SUM(line_total_yen)::bigint FROM order_items \
         WHERE order_id = $1 GROUP BY tax_rate ORDER BY tax_rate",
    )
    .bind(order_id)
    .fetch_all(&mut *conn)
    .await?;
    let (distributed, discount) = distribute_bill_discount(&groups, Some(kind), Some(value));
    let by_rate: Vec<(i32, i64)> = distributed.iter().map(|(r, d, _)| (*r, *d)).collect();
    sqlx::query("DELETE FROM order_discount_shares WHERE order_id = $1")
        .bind(order_id)
        .execute(&mut *conn)
        .await?;
    discount_shares::write_for_order_in_tx(conn, order_id, &by_rate).await?;
    let gross: i64 = groups.iter().map(|(_, subtotal)| subtotal).sum();
    sqlx::query("UPDATE orders SET total_yen = $2, bill_discount_yen = $3 WHERE id = $1")
        .bind(order_id)
        .bind(gross - discount)
        .bind(discount)
        .execute(&mut *conn)
        .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::LinePick;

    #[test]
    fn a_pick_reads_only_a_possible_choice() {
        let read = |what, quantity| {
            LinePick::parse(what, quantity).map(|p| (p.line_id, p.quantity, p.shown))
        };
        assert_eq!(read("41:3", "1"), Some((41, 1, 3)));
        assert_eq!(read("41:3", ""), Some((41, 3, 3)));
        for (what, quantity) in [
            ("", ""),
            ("all", ""),
            ("41", "1"),
            ("41:3", "0"),
            ("41:3", "4"),
            ("41:3", "-1"),
            ("41:3", "x"),
            ("x:1", "1"),
            ("41:3:9", "1"),
        ] {
            assert_eq!(read(what, quantity), None, "{what} {quantity}");
        }
    }
}
