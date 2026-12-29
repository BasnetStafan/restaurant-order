//! UX-K3 all-day counts: how many of each item the kitchen
//! still owes today, so it can batch. Today's Placed and
//! Cooking orders only (never Ready, never the leftovers
//! from before the business day), kitchen-target lines only,
//! summed per menu item with the options rolled in, most
//! first. Shown on the kitchen display and on the orders
//! board under the All and Kitchen presets (W4-R1).

use std::collections::HashMap;

use chrono::{DateTime, Utc};
use sqlx::PgPool;

use crate::error::AppError;
use crate::models::ordering::OrderItem;
use crate::repositories::order_repository;

/// One item's all-day count.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AllDayCount {
    /// The item's name in the display language.
    pub name: String,
    /// Units owed across today's Placed and Cooking orders.
    pub quantity: i64,
}

/// The start of the branch's current business day (the shop
/// profile's day-start, JST), as a UTC instant. Orders before
/// it are the kitchen display's leftovers, which may be closed
/// outside the status machine, so a failed lookup is an error,
/// never a guessed midnight start (UW1-81).
pub async fn business_day_start(pool: &PgPool, branch_id: i64) -> Result<DateTime<Utc>, AppError> {
    let cutoff =
        crate::repositories::register_repository::business_day_start(pool, branch_id).await?;
    let business_today = crate::models::jst::business_date_of(Utc::now(), cutoff);
    Ok(chrono::TimeZone::from_local_datetime(
        &crate::models::jst::jst(),
        &business_today.and_time(cutoff),
    )
    .single()
    .map(|local| local.with_timezone(&Utc))
    .unwrap_or_else(Utc::now))
}

/// The display name of a line: English (the stored name when
/// none is set) or the stored Japanese name.
pub(crate) fn line_name(line: &OrderItem, english: bool) -> String {
    if english {
        line.name_en
            .as_deref()
            .map(str::trim)
            .filter(|name| !name.is_empty())
            .unwrap_or(&line.name)
            .to_string()
    } else {
        line.name.clone()
    }
}

/// Sums kitchen-target lines per menu item (a custom line,
/// which has no item, counts under its own name), most first,
/// then by name.
pub fn tally<'a>(
    lines: impl IntoIterator<Item = &'a OrderItem>,
    english: bool,
) -> Vec<AllDayCount> {
    let mut order: Vec<(Option<i64>, String)> = Vec::new();
    let mut counts: HashMap<(Option<i64>, String), AllDayCount> = HashMap::new();
    for line in lines {
        if line.printer_target != "kitchen" || line.quantity <= 0 {
            continue;
        }
        let name = line_name(line, english);
        let key = match line.item_id {
            Some(id) => (Some(id), String::new()),
            None => (None, name.clone()),
        };
        let entry = counts.entry(key.clone()).or_insert_with(|| {
            order.push(key.clone());
            AllDayCount { name, quantity: 0 }
        });
        entry.quantity += i64::from(line.quantity);
    }
    let mut out: Vec<AllDayCount> = order
        .into_iter()
        .filter_map(|key| counts.remove(&key))
        .collect();
    out.sort_by(|a, b| {
        b.quantity
            .cmp(&a.quantity)
            .then_with(|| a.name.cmp(&b.name))
    });
    out
}

/// The branch's all-day counts, loaded on their own (the
/// orders board pages its rows, so it cannot count from them).
pub async fn load(
    pool: &PgPool,
    branch_id: i64,
    english: bool,
) -> Result<Vec<AllDayCount>, AppError> {
    let start = business_day_start(pool, branch_id).await?;
    let rows = order_repository::list_floor_orders(pool, branch_id, &["placed", "cooking"]).await?;
    let ids: Vec<i64> = rows
        .iter()
        .filter(|row| row.created_at >= start)
        .map(|row| row.id)
        .collect();
    if ids.is_empty() {
        return Ok(Vec::new());
    }
    let items = order_repository::list_items_for_orders(pool, &ids).await?;
    Ok(tally(
        ids.iter()
            .filter_map(|id| items.get(id))
            .flat_map(|lines| lines.iter().map(|line| &line.item)),
        english,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(
        item_id: Option<i64>,
        name: &str,
        name_en: Option<&str>,
        qty: i32,
        target: &str,
    ) -> OrderItem {
        OrderItem {
            id: 0,
            item_id,
            name: name.to_string(),
            name_en: name_en.map(str::to_string),
            unit_price_yen: 100,
            quantity: qty,
            tax_rate: 10,
            printer_target: target.to_string(),
            line_total_yen: 100,
            note: None,
            discount_kind: None,
            discount_value: None,
            discount_yen: 0,
            allergen_tags: Vec::new(),
        }
    }

    /// UW1-81: a database that cannot answer gives an error,
    /// not a midnight day start.
    #[tokio::test]
    async fn unreadable_day_start_is_an_error() {
        let pool = sqlx::postgres::PgPoolOptions::new()
            .acquire_timeout(std::time::Duration::from_millis(200))
            .connect_lazy("postgres://nobody@127.0.0.1:1/none")
            .expect("a lazy pool needs no server");
        assert!(business_day_start(&pool, 1).await.is_err());
    }

    #[test]
    fn sums_per_item_most_first_kitchen_only() {
        let lines = [
            line(
                Some(1),
                "バターチキン",
                Some("Butter chicken"),
                2,
                "kitchen",
            ),
            line(Some(2), "ナン", Some("Naan"), 12, "kitchen"),
            line(
                Some(1),
                "バターチキン",
                Some("Butter chicken"),
                5,
                "kitchen",
            ),
            line(Some(3), "ラッシー", Some("Lassi"), 9, "counter"),
            line(Some(2), "ナン", Some("Naan"), 1, "kitchen"),
        ];
        let got = tally(lines.iter(), true);
        assert_eq!(
            got,
            vec![
                AllDayCount {
                    name: "Naan".into(),
                    quantity: 13
                },
                AllDayCount {
                    name: "Butter chicken".into(),
                    quantity: 7
                },
            ]
        );
        let ja = tally(lines.iter(), false);
        assert_eq!(ja[0].name, "ナン");
    }

    #[test]
    fn english_falls_back_and_ties_sort_by_name() {
        let lines = [
            line(Some(5), "ダル", Some("  "), 2, "kitchen"),
            line(None, "特製", None, 2, "kitchen"),
        ];
        let got = tally(lines.iter(), true);
        assert_eq!(
            got.iter().map(|c| c.name.as_str()).collect::<Vec<_>>(),
            ["ダル", "特製"]
        );
    }
}
