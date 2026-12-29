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
use crate::services::all_day::line_name;
use crate::session::CurrentStaff;
use crate::views::staff::jst_text;
use crate::views::staff::orders::{OpenCallView, RefusalView, RowRefusal};
use crate::views::staff::service::TableCard;
use crate::views::staff::service::{ServiceRow, ServiceTemplate};

/// The service view query: only a refusal carried over
/// a redirect.
#[derive(Deserialize)]
pub struct ServiceQuery {
    /// Page error from a refused action.
    pub error: Option<String>,
}

/// The service view's data, built once for the full
/// page and the fragment answers (HTMX build). An
/// early refusal rides Err as the response the page
/// would have returned.
#[allow(clippy::result_large_err)]
async fn build_view(
    pool: &PgPool,
    session: &Session,
    staff: &crate::models::staff::StaffIdentity,
    mut error: Option<String>,
    mut refusal: Option<RefusalView>,
) -> Result<ServiceTemplate, Response> {
    match crate::services::staff_auth::has_permission(
        pool,
        staff.id,
        crate::models::staff::PERMISSION_SERVICE,
    )
    .await
    {
        Ok(true) => {}
        Ok(false) => {
            return Err(super::forbidden(
                crate::staff_text::current().msg_service,
                crate::staff_text::current().msg_service_forbidden,
            ));
        }
        Err(e) => return Err(super::server_error("permission check failed", &e)),
    }
    let (branch_id, branches) = crate::session::branch_context(pool, session, staff).await;
    let text = crate::session::staff_text(session).await;

    let ready_rows = match order_repository::list_floor_orders(pool, branch_id, &["ready"]).await {
        Ok(rows) => rows,
        Err(e) => return Err(super::server_error("service pickups load failed", &e)),
    };
    let cooking_rows =
        match order_repository::list_floor_orders(pool, branch_id, &["cooking"]).await {
            Ok(rows) => rows,
            Err(e) => return Err(super::server_error("service serve list load failed", &e)),
        };
    // Orders with nothing for the kitchen never reach the
    // kitchen display: they are the floor's from placement
    // until they are served or handed over, whatever the day.
    let counter_rows = match order_repository::list_open_counter_only(pool, branch_id).await {
        Ok(rows) => rows,
        Err(e) => {
            return Err(super::server_error(
                "service counter orders load failed",
                &e,
            ));
        }
    };
    let day_start = match crate::services::all_day::business_day_start(pool, branch_id).await {
        Ok(start) => start,
        Err(e) => return Err(super::server_error("service day start load failed", &e)),
    };
    let served_rows = match order_repository::list_just_served(pool, branch_id, 10).await {
        Ok(rows) => rows,
        Err(e) => return Err(super::server_error("service served list load failed", &e)),
    };
    let counter_ids: std::collections::HashSet<i64> = counter_rows.iter().map(|r| r.id).collect();
    let listed: std::collections::HashSet<i64> = ready_rows
        .iter()
        .chain(&cooking_rows)
        .filter(|r| r.kind == "dine_in" || r.status == "ready")
        .map(|r| r.id)
        .collect();

    let mut order_ids: Vec<i64> = Vec::new();
    order_ids.extend(ready_rows.iter().map(|r| r.id));
    order_ids.extend(cooking_rows.iter().map(|r| r.id));
    order_ids.extend(counter_rows.iter().map(|r| r.id));
    order_ids.extend(served_rows.iter().map(|r| r.order.id));
    let items_by_order = match order_repository::list_items_for_orders(pool, &order_ids).await {
        Ok(map) => map,
        Err(e) => return Err(super::server_error("service lines load failed", &e)),
    };
    let events_by_order =
        match order_repository::list_status_events_for_orders(pool, &order_ids).await {
            Ok(map) => map,
            Err(e) => return Err(super::server_error("service history load failed", &e)),
        };
    // DV-19: Pay-now orders were paid at the register; their
    // pickup row shows Paid and collects nothing.
    let paid_orders =
        match crate::repositories::payment_repository::paid_order_ids(pool, &order_ids).await {
            Ok(paid) => paid,
            Err(e) => return Err(super::server_error("service paid orders load failed", &e)),
        };
    let can_comp = staff.has_permission(crate::models::staff::PERMISSION_REGISTER_ADMIN);
    let items_text = |id: i64| -> String {
        items_by_order
            .get(&id)
            .map(|items| {
                items
                    .iter()
                    .map(|line| {
                        format!(
                            "{}× {}",
                            line.item.quantity,
                            line_name(&line.item, !text.ja)
                        )
                    })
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
        .chain(counter_rows.iter().filter(|row| !listed.contains(&row.id)))
        .filter(|row| row.kind == "takeout")
        .map(|row| {
            let ready = row.status == "ready";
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
                ready_to_serve: false,
                from_counter: counter_ids.contains(&row.id),
                status: row.status.clone(),
                next: if ready { "picked_up" } else { "ready" },
                alert: true,
                refusal: RowRefusal(refusal.take_if(|r| r.order_id == row.id)),
                payment_label: if paid_orders.contains(&row.id) {
                    Some(text.order_paid_badge.to_string())
                } else {
                    match row.payment_method.as_deref() {
                        Some("pickup") => Some(text.svc_pay_at_pickup.to_string()),
                        _ => None,
                    }
                },
                needs_pickup_payment: ready
                    && row.payment_method.as_deref() == Some("pickup")
                    && !paid_orders.contains(&row.id),
                can_comp: ready && can_comp && !paid_orders.contains(&row.id),
                prep_text: prep_text(row.id),
                time_text: jst_text(row.created_at),
                due_text: crate::pricing::display_price(row.total_yen),
                due_yen: row.total_yen,
            }
        })
        .collect();

    // Marking a dine-in order ready is the kitchen's option,
    // so service can serve it from ready or from cooking; one
    // with nothing for the kitchen from placement.
    let mut to_serve: Vec<(chrono::DateTime<chrono::Utc>, ServiceRow)> = Vec::new();
    let mut leftovers: Vec<ServiceRow> = Vec::new();
    for row in ready_rows
        .iter()
        .chain(&cooking_rows)
        .chain(counter_rows.iter().filter(|row| !listed.contains(&row.id)))
        .filter(|row| row.kind == "dine_in")
    {
        let from_counter = counter_ids.contains(&row.id);
        let leftover = from_counter && row.created_at < day_start;
        let ready_to_serve = row.status == "ready";
        let (age_text, _) = crate::views::staff::age_badge(&text, row.created_at);
        let items = items_text(row.id);
        let view = ServiceRow {
            id: row.id,
            place_label: row.table_label.clone().unwrap_or_else(|| "-".to_string()),
            customer_name: None,
            // A leftover has no table card to stand in, so its
            // line names the table.
            items_text: match row.table_label.as_deref() {
                Some(label) if leftover => format!("{}: {items}", text.table_name(label)),
                _ => items,
            },
            age_text,
            urgent: row.priority == "urgent",
            ready_to_serve,
            from_counter,
            status: row.status.clone(),
            next: "served",
            alert: !leftover && (ready_to_serve || from_counter),
            refusal: RowRefusal(refusal.take_if(|r| r.order_id == row.id)),
            payment_label: None,
            needs_pickup_payment: false,
            can_comp: false,
            prep_text: None,
            time_text: jst_text(row.created_at),
            due_text: String::new(),
            due_yen: 0,
        };
        if leftover {
            leftovers.push(view);
        } else {
            to_serve.push((row.created_at, view));
        }
    }
    // The refused order is no longer on this screen: the
    // message leads it.
    if let Some(refusal) = refusal {
        error = Some(refusal.message);
    }

    let just_served: Vec<ServiceRow> = served_rows
        .iter()
        .map(|served| (&served.order, jst_text(served.served_at)))
        .map(|(row, served_text)| ServiceRow {
            id: row.id,
            place_label: row.table_label.clone().unwrap_or_else(|| "-".to_string()),
            customer_name: None,
            items_text: items_text(row.id),
            age_text: String::new(),
            urgent: row.priority == "urgent",
            ready_to_serve: false,
            from_counter: false,
            status: row.status.clone(),
            next: "",
            alert: false,
            refusal: RowRefusal::default(),
            payment_label: None,
            needs_pickup_payment: false,
            can_comp: false,
            prep_text: prep_text(row.id),
            time_text: served_text.get(11..16).unwrap_or(&served_text).to_string(),
            due_text: String::new(),
            due_yen: 0,
        })
        .collect();

    let open_calls: Vec<(chrono::DateTime<chrono::Utc>, OpenCallView)> =
        match staff_call_repository::list_open(pool, branch_id).await {
            Ok(calls) => calls
                .into_iter()
                .map(|call| {
                    let at = call.created_at;
                    let time_text = jst_text(at);
                    (at, OpenCallView::from_call(call, time_text))
                })
                .collect(),
            Err(e) => return Err(super::server_error("staff calls load failed", &e)),
        };
    let tables = table_cards(&text, open_calls, to_serve);

    let can_counter_entry = staff.has_permission(crate::models::staff::PERMISSION_ORDER_UPDATE);
    let can_settings = staff.has_permission(crate::models::staff::PERMISSION_SETTINGS);
    let nav_access = crate::views::staff::NavAccess::from_identity(staff);
    Ok(ServiceTemplate {
        asset_version: crate::asset_fingerprint().to_string(),
        text,
        staff_name: staff.display_name.clone(),
        can_counter_entry,
        can_settings,
        nav_access,
        nav: "service",
        branch_id,
        branches,
        page_error: error,
        show_pickups: !pickups.is_empty()
            || crate::repositories::cms_repository::takeout_enabled(pool, branch_id).await,
        pickups,
        tables,
        leftovers,
        just_served,
    })
}

/// UX-K5 (W4-R2): groups the open calls and the dine-in
/// orders to serve by table, one card each, the card with
/// the oldest unhandled event (a call's time, an order's
/// placement) first; inside a card, oldest first.
fn table_cards(
    text: &crate::staff_text::StaffText,
    calls: Vec<(chrono::DateTime<chrono::Utc>, OpenCallView)>,
    orders: Vec<(chrono::DateTime<chrono::Utc>, ServiceRow)>,
) -> Vec<TableCard> {
    type Group = (
        chrono::DateTime<chrono::Utc>,
        Vec<(chrono::DateTime<chrono::Utc>, OpenCallView)>,
        Vec<(chrono::DateTime<chrono::Utc>, ServiceRow)>,
    );
    let mut groups: Vec<(String, Group)> = Vec::new();
    fn slot<'a>(
        groups: &'a mut Vec<(String, Group)>,
        label: &str,
        at: chrono::DateTime<chrono::Utc>,
    ) -> &'a mut Group {
        let index = match groups.iter().position(|(key, _)| key == label) {
            Some(index) => index,
            None => {
                groups.push((label.to_string(), (at, Vec::new(), Vec::new())));
                groups.len() - 1
            }
        };
        let group = &mut groups[index].1;
        if at < group.0 {
            group.0 = at;
        }
        group
    }
    for (at, call) in calls {
        let label = call.table_label.clone();
        slot(&mut groups, &label, at).1.push((at, call));
    }
    for (at, row) in orders {
        let label = row.place_label.clone();
        slot(&mut groups, &label, at).2.push((at, row));
    }
    groups.sort_by(|a, b| a.1.0.cmp(&b.1.0).then_with(|| a.0.cmp(&b.0)));
    groups
        .into_iter()
        .map(|(table_label, (_, mut calls, mut orders))| {
            calls.sort_by_key(|(at, call)| (*at, call.id));
            orders.sort_by_key(|(at, row)| (*at, row.id));
            let mut parts: Vec<String> = Vec::new();
            if !orders.is_empty() {
                parts.push(
                    text.svc_card_serve
                        .replacen("{}", &orders.len().to_string(), 1),
                );
            }
            if !calls.is_empty() {
                let reasons: Vec<&str> = calls
                    .iter()
                    .map(|(_, call)| call.reasons_text.as_str())
                    .collect();
                parts.push(text.svc_card_call.replacen("{}", &reasons.join(" · "), 1));
            }
            TableCard {
                table_label,
                summary: parts.join(" · "),
                calls: calls.into_iter().map(|(_, call)| call).collect(),
                orders: orders.into_iter().map(|(_, row)| row).collect(),
            }
        })
        .collect()
}

/// The board fragment for a built view (the poll and
/// action answers, and the orders handlers' service
/// returns).
fn board_html(template: &ServiceTemplate) -> String {
    super::fragment(crate::views::staff::service::ServiceBoardTemplate {
        text: template.text.clone(),
        page_error: template.page_error.clone(),
        pickups: template.pickups.clone(),
        show_pickups: template.show_pickups,
        tables: template.tables.clone(),
        leftovers: template.leftovers.clone(),
        just_served: template.just_served.clone(),
    })
}

/// The fragment answer other handlers reuse when an
/// action taken from the service view returns there.
pub async fn board_fragment(
    pool: &PgPool,
    session: &Session,
    staff: &crate::models::staff::StaffIdentity,
    error: Option<String>,
    refusal: Option<RefusalView>,
) -> Response {
    match build_view(pool, session, staff, error, refusal).await {
        Ok(template) => super::fragment_response(board_html(&template)),
        Err(response) => super::hx_full_redirect(response),
    }
}

/// Renders the service view. Gated by the `service`
/// permission, checked fresh from the database. An
/// htmx request (the board poll) gets the board
/// fragment.
pub async fn view(
    State(pool): State<PgPool>,
    session: Session,
    CurrentStaff(staff): CurrentStaff,
    headers: axum::http::HeaderMap,
    Query(query): Query<ServiceQuery>,
) -> Response {
    match build_view(&pool, &session, &staff, query.error, None).await {
        Ok(template) => {
            if super::is_hx(&headers) {
                super::fragment_response(board_html(&template))
            } else {
                render(template)
            }
        }
        Err(response) => {
            if super::is_hx(&headers) {
                super::hx_full_redirect(response)
            } else {
                response
            }
        }
    }
}
