//! The service view (W7, workbook KITCHEN section 5):
//! the floor staff's focused page — takeout orders
//! ready for pickup (the hand-over collects pay-at-
//! pickup money through the board's own advance
//! endpoint), dine-in orders to serve, what was just
//! served, and the open staff calls.

use axum::extract::{Query, State};
use axum::response::Response;
use serde::Deserialize;
use sqlx::PgPool;
use tower_sessions::Session;

use crate::controllers::render;
use crate::models::ordering::prep_durations;
use crate::repositories::{order_repository, staff_call_repository};
use crate::session::CurrentStaff;
use crate::views::staff::jst_text;
use crate::views::staff::orders::OpenCallView;
use crate::views::staff::service::{ServiceRow, ServiceTemplate};

/// The service view query: only a refusal carried over
/// a redirect.
#[derive(Deserialize)]
pub struct ServiceQuery {
    /// Page error from a refused action.
    pub error: Option<String>,
}

/// Renders the service view. Gated by the `service`
/// permission, checked fresh from the database.
pub async fn view(
    State(pool): State<PgPool>,
    session: Session,
    CurrentStaff(staff): CurrentStaff,
    Query(query): Query<ServiceQuery>,
) -> Response {
    match crate::services::staff_auth::has_permission(
        &pool,
        staff.id,
        crate::models::staff::PERMISSION_SERVICE,
    )
    .await
    {
        Ok(true) => {}
        Ok(false) => {
            return super::forbidden(
                "Service",
                "The service view needs the service permission (Service (floor)). \\
                 It can be granted by an account that holds the settings permission \\
                 (Settings & staff accounts).",
            );
        }
        Err(e) => return super::server_error("permission check failed", &e),
    }
    let (branch_id, branches) = crate::session::branch_context(&pool, &session, &staff).await;
    let text = crate::session::staff_text(&session).await;

    let ready_rows = match order_repository::list_floor_orders(&pool, branch_id, &["ready"]).await {
        Ok(rows) => rows,
        Err(e) => return super::server_error("service pickups load failed", &e),
    };
    let cooking_rows =
        match order_repository::list_floor_orders(&pool, branch_id, &["cooking"]).await {
            Ok(rows) => rows,
            Err(e) => return super::server_error("service serve list load failed", &e),
        };
    let mut served_rows =
        match order_repository::list_floor_orders(&pool, branch_id, &["served"]).await {
            Ok(rows) => rows,
            Err(e) => return super::server_error("service served list load failed", &e),
        };
    served_rows.retain(|row| row.kind == "dine_in");
    served_rows.sort_by_key(|row| std::cmp::Reverse(row.created_at));
    served_rows.truncate(10);

    let mut order_ids: Vec<i64> = Vec::new();
    order_ids.extend(ready_rows.iter().map(|r| r.id));
    order_ids.extend(cooking_rows.iter().map(|r| r.id));
    order_ids.extend(served_rows.iter().map(|r| r.id));
    let items_by_order = match order_repository::list_items_for_orders(&pool, &order_ids).await {
        Ok(map) => map,
        Err(e) => return super::server_error("service lines load failed", &e),
    };
    let events_by_order =
        match order_repository::list_status_events_for_orders(&pool, &order_ids).await {
            Ok(map) => map,
            Err(e) => return super::server_error("service history load failed", &e),
        };
    let items_text = |id: i64| -> String {
        items_by_order
            .get(&id)
            .map(|items| {
                items
                    .iter()
                    .map(|line| format!("{}× {}", line.item.quantity, line.item.name))
                    .collect::<Vec<_>>()
                    .join(", ")
            })
            .unwrap_or_default()
    };
    let prep_text = |id: i64| -> Option<String> {
        events_by_order
            .get(&id)
            .map(|events| prep_durations(events))
            .and_then(|d| d.prep_secs)
            .map(|secs| crate::views::staff::duration_badge(&text, secs))
    };

    let pickups: Vec<ServiceRow> = ready_rows
        .iter()
        .filter(|row| row.kind == "takeout")
        .map(|row| {
            // The pickup wait is measured from the ready
            // event — that is when the customer's food
            // started waiting — falling back to placement.
            let ready_at = events_by_order
                .get(&row.id)
                .and_then(|events| {
                    events
                        .iter()
                        .find(|e| e.to_status == "ready")
                        .map(|e| e.created_at)
                })
                .unwrap_or(row.created_at);
            let (age_text, _) = crate::views::staff::age_badge(&text, ready_at);
            ServiceRow {
                id: row.id,
                place_label: row.pickup_number.clone().unwrap_or_else(|| "-".to_string()),
                customer_name: row.customer_name.clone(),
                items_text: items_text(row.id),
                age_text,
                urgent: row.priority == "urgent",
                payment_label: match row.payment_method.as_deref() {
                    Some("komoju") => Some(text.svc_prepaid.to_string()),
                    Some("pickup") => Some(text.svc_pay_at_pickup.to_string()),
                    _ => None,
                },
                needs_pickup_payment: row.payment_method.as_deref() == Some("pickup"),
                prep_text: prep_text(row.id),
                time_text: jst_text(row.created_at),
            }
        })
        .collect();

    let to_serve: Vec<ServiceRow> = cooking_rows
        .iter()
        .filter(|row| row.kind == "dine_in")
        .map(|row| {
            let (age_text, _) = crate::views::staff::age_badge(&text, row.created_at);
            ServiceRow {
                id: row.id,
                place_label: row.table_label.clone().unwrap_or_else(|| "-".to_string()),
                customer_name: None,
                items_text: items_text(row.id),
                age_text,
                urgent: row.priority == "urgent",
                payment_label: None,
                needs_pickup_payment: false,
                prep_text: None,
                time_text: jst_text(row.created_at),
            }
        })
        .collect();

    let just_served: Vec<ServiceRow> = served_rows
        .iter()
        .map(|row| ServiceRow {
            id: row.id,
            place_label: row.table_label.clone().unwrap_or_else(|| "-".to_string()),
            customer_name: None,
            items_text: items_text(row.id),
            age_text: String::new(),
            urgent: row.priority == "urgent",
            payment_label: None,
            needs_pickup_payment: false,
            prep_text: prep_text(row.id),
            time_text: jst_text(row.created_at),
        })
        .collect();

    let open_calls = match staff_call_repository::list_open(&pool, branch_id).await {
        Ok(calls) => calls
            .into_iter()
            .map(|call| OpenCallView {
                id: call.id,
                table_label: call.table_label,
                time_text: jst_text(call.created_at),
            })
            .collect(),
        Err(e) => return super::server_error("staff calls load failed", &e),
    };

    let can_counter_entry = staff.has_permission(crate::models::staff::PERMISSION_ORDER_UPDATE);
    let can_settings = staff.has_permission(crate::models::staff::PERMISSION_SETTINGS);
    let nav_access = crate::views::staff::NavAccess::from_identity(&staff);
    render(ServiceTemplate {
        asset_version: crate::asset_fingerprint().to_string(),
        text,
        staff_name: staff.display_name,
        can_counter_entry,
        can_settings,
        nav_access,
        nav: "service",
        branch_id,
        branches,
        page_error: query.error,
        pickups,
        to_serve,
        just_served,
        open_calls,
    })
}
