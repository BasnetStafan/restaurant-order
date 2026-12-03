//! The kitchen display (W7, workbook KITCHEN section 4):
//! a full-screen board of the orders the kitchen owes,
//! in Placed / Cooking / Ready columns. Cards carry the
//! kitchen-target lines only; the advance buttons post
//! to the orders board's own advance endpoint (with
//! ret=kitchen), so the state machine, the area gate and
//! the pickup-payment rules exist exactly once.

use axum::extract::{Query, State};
use axum::response::Response;
use serde::Deserialize;
use sqlx::PgPool;
use tower_sessions::Session;

use crate::controllers::render;
use crate::models::ordering::prep_durations;
use crate::repositories::order_repository;
use crate::session::CurrentStaff;
use crate::views::staff::kitchen::{KdsAction, KdsCard, KdsLine, KitchenTemplate};

/// The KDS query: only a refusal carried over a redirect.
#[derive(Deserialize)]
pub struct KitchenQuery {
    /// Page error from a refused action.
    pub error: Option<String>,
}

/// Renders the kitchen display. Gated by the `kitchen`
/// permission, checked fresh from the database like
/// every staff gate (the session's identity snapshot is
/// never the authority).
pub async fn board(
    State(pool): State<PgPool>,
    session: Session,
    CurrentStaff(staff): CurrentStaff,
    Query(query): Query<KitchenQuery>,
) -> Response {
    match crate::services::staff_auth::has_permission(
        &pool,
        staff.id,
        crate::models::staff::PERMISSION_KITCHEN,
    )
    .await
    {
        Ok(true) => {}
        Ok(false) => {
            return super::forbidden(
                "Kitchen display",
                "The kitchen display needs the kitchen permission (Kitchen display). \\
                 It can be granted by an account that holds the settings permission \\
                 (Settings & staff accounts).",
            );
        }
        Err(e) => return super::server_error("permission check failed", &e),
    }
    let (branch_id, branches) = crate::session::branch_context(&pool, &session, &staff).await;
    let branch_name = branches
        .iter()
        .find(|b| b.id == branch_id)
        .map(|b| b.name.clone())
        .unwrap_or_default();
    let text = crate::session::staff_text(&session).await;

    let rows = match order_repository::list_floor_orders(
        &pool,
        branch_id,
        &["placed", "cooking", "ready"],
    )
    .await
    {
        Ok(rows) => rows,
        Err(e) => return super::server_error("kitchen board load failed", &e),
    };
    let order_ids: Vec<i64> = rows.iter().map(|row| row.id).collect();
    let items_by_order = match order_repository::list_items_for_orders(&pool, &order_ids).await {
        Ok(map) => map,
        Err(e) => return super::server_error("kitchen lines load failed", &e),
    };
    let events_by_order =
        match order_repository::list_status_events_for_orders(&pool, &order_ids).await {
            Ok(map) => map,
            Err(e) => return super::server_error("kitchen history load failed", &e),
        };

    let mut placed = Vec::new();
    let mut cooking = Vec::new();
    let mut ready = Vec::new();
    for row in rows {
        // The kitchen cooks kitchen-target lines; an
        // order with none is the counter's business and
        // never reaches this board.
        let lines: Vec<KdsLine> = items_by_order
            .get(&row.id)
            .map(|items| {
                items
                    .iter()
                    .filter(|line| line.item.printer_target == "kitchen")
                    .map(|line| KdsLine {
                        name: line.item.name.clone(),
                        quantity: line.item.quantity,
                        options: line
                            .options
                            .iter()
                            .map(|o| format!("{}: {}", o.option_name, o.value_name))
                            .collect(),
                        note: line.item.note.clone(),
                    })
                    .collect()
            })
            .unwrap_or_default();
        if lines.is_empty() {
            continue;
        }
        let (age_text, age_class) = crate::views::staff::age_badge(&text, row.created_at);
        let action = match (row.kind.as_str(), row.status.as_str()) {
            (_, "placed") => Some(KdsAction {
                to: "cooking".to_string(),
                label: text.kds_start_cooking.to_string(),
            }),
            ("takeout", "cooking") => Some(KdsAction {
                to: "ready".to_string(),
                label: text.kds_mark_ready.to_string(),
            }),
            _ => None,
        };
        let card = KdsCard {
            id: row.id,
            kind_label: if row.kind == "dine_in" {
                text.kds_dine_in.to_string()
            } else {
                text.kds_takeout.to_string()
            },
            place_label: row
                .pickup_number
                .clone()
                .or(row.table_label.clone())
                .unwrap_or_else(|| "-".to_string()),
            customer_name: row.customer_name.clone(),
            urgent: row.priority == "urgent",
            age_text,
            age_class,
            lines,
            action,
            with_service: row.kind == "dine_in" && row.status == "cooking",
            ready_chip: row.status == "ready",
            prep_text: if row.status == "ready" {
                events_by_order
                    .get(&row.id)
                    .map(|events| prep_durations(events))
                    .and_then(|d| d.prep_secs)
                    .map(|secs| crate::views::staff::duration_badge(&text, secs))
            } else {
                None
            },
            can_cancel: matches!(row.status.as_str(), "placed" | "cooking"),
        };
        match row.status.as_str() {
            "placed" => placed.push(card),
            "cooking" => cooking.push(card),
            _ => ready.push(card),
        }
    }

    render(KitchenTemplate {
        asset_version: crate::asset_fingerprint().to_string(),
        text,
        staff_name: staff.display_name,
        branch_name,
        page_error: query.error,
        placed,
        cooking,
        ready,
    })
}
