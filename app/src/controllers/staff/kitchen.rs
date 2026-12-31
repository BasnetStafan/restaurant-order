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
use crate::repositories::{order_repository, print_job_repository};
use crate::session::CurrentStaff;
use crate::views::staff::kitchen::{KdsAction, KdsCard, KdsLine, KitchenTemplate};

/// The KDS query: only a refusal carried over a redirect.
#[derive(Deserialize)]
pub struct KitchenQuery {
    /// Page error from a refused action.
    pub error: Option<String>,
}

/// The board's data, built once for the full page and
/// the fragment answers (HTMX build). An early refusal
/// rides Err as the response the page would have
/// returned.
#[allow(clippy::result_large_err)]
async fn build_board(
    pool: &PgPool,
    session: &Session,
    staff: &crate::models::staff::StaffIdentity,
    error: Option<String>,
) -> Result<KitchenTemplate, Response> {
    match crate::services::staff_auth::has_permission(
        pool,
        staff.id,
        crate::models::staff::PERMISSION_KITCHEN,
    )
    .await
    {
        Ok(true) => {}
        Ok(false) => {
            return Err(super::forbidden(
                crate::staff_text::current().msg_kitchen_display,
                crate::staff_text::current().msg_kitchen_forbidden,
            ));
        }
        Err(e) => return Err(super::server_error("permission check failed", &e)),
    }
    let (branch_id, branches) = crate::session::branch_context(pool, session, staff).await;
    let branch_name = branches
        .iter()
        .find(|b| b.id == branch_id)
        .map(|b| b.name.clone())
        .unwrap_or_default();
    // The kitchen screen is English for everyone (owner
    // decision 2026-12-12), whatever the account's language.
    let text = crate::staff_text::texts(crate::staff_text::Locale::En);

    let rows =
        match order_repository::list_floor_orders(pool, branch_id, &["placed", "cooking", "ready"])
            .await
        {
            Ok(rows) => rows,
            Err(e) => return Err(super::server_error("kitchen board load failed", &e)),
        };
    // HTMX build (audit §3.5): the columns show the
    // current BUSINESS day (the shop profile's
    // day-start). Open orders from before it — last
    // night's pre-cutoff orders and anything older —
    // collect in the leftovers strip instead of ageing
    // inside today's columns.
    let business_start = match crate::services::all_day::business_day_start(pool, branch_id).await {
        Ok(start) => start,
        Err(e) => return Err(super::server_error("kitchen day start load failed", &e)),
    };
    let older_rows = match order_repository::list_open_orders_before(
        pool,
        branch_id,
        &["placed", "cooking", "ready"],
        business_start,
    )
    .await
    {
        Ok(rows) => rows,
        Err(e) => return Err(super::server_error("kitchen leftovers load failed", &e)),
    };
    let mut all_rows = rows;
    {
        let mut seen: std::collections::HashSet<i64> = all_rows.iter().map(|row| row.id).collect();
        for row in older_rows {
            if seen.insert(row.id) {
                all_rows.push(row);
            }
        }
    }
    let rows = all_rows;
    let order_ids: Vec<i64> = rows.iter().map(|row| row.id).collect();
    let items_by_order = match order_repository::list_items_for_orders(pool, &order_ids).await {
        Ok(map) => map,
        Err(e) => return Err(super::server_error("kitchen lines load failed", &e)),
    };
    let events_by_order =
        match order_repository::list_status_events_for_orders(pool, &order_ids).await {
            Ok(map) => map,
            Err(e) => return Err(super::server_error("kitchen history load failed", &e)),
        };

    let mut placed = Vec::new();
    let mut cooking = Vec::new();
    let mut ready = Vec::new();
    let mut leftovers = Vec::new();
    // UX-K3: today's Placed + Cooking lines for the all-day
    // strip (leftovers and Ready are never counted).
    let all_day = crate::services::all_day::tally(
        rows.iter()
            .filter(|row| {
                row.created_at >= business_start
                    && matches!(row.status.as_str(), "placed" | "cooking")
            })
            .filter_map(|row| items_by_order.get(&row.id))
            .flat_map(|lines| lines.iter().map(|line| &line.item)),
        true,
    );
    for row in rows {
        let is_leftover = row.created_at < business_start;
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
                        cancel: crate::services::line_cancel::offer(&row.status, &line.item),
                        // English name, the stored name when
                        // none is set (as on the order slip).
                        name: crate::services::all_day::line_name(&line.item, true),
                        quantity: line.item.quantity,
                        options: line.options.iter().map(|o| o.english_text()).collect(),
                        note: line.item.note.clone(),
                        allergens: (!line.item.allergen_tags.is_empty()).then(|| {
                            let names: Vec<&str> = line
                                .item
                                .allergen_tags
                                .iter()
                                .map(|tag| text.tag_label(tag))
                                .collect();
                            text.kds_allergens.replacen("{}", &names.join(", "), 1)
                        }),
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
            (_, "cooking") => Some(KdsAction {
                to: "ready".to_string(),
                label: text.kds_mark_ready.to_string(),
            }),
            _ => None,
        };
        let card = KdsCard {
            id: row.id,
            status: row.status.clone(),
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
            with_service: row.kind == "dine_in" && row.status == "ready" && !is_leftover,
            ready_chip: row.kind != "dine_in" && row.status == "ready",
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
            alert: row.status == "placed" && !is_leftover,
            can_mark_served: is_leftover
                && crate::models::ordering::can_close_leftover(&row.kind, &row.status),
        };
        if is_leftover {
            leftovers.push(card);
        } else {
            match row.status.as_str() {
                "placed" => placed.push(card),
                "cooking" => cooking.push(card),
                _ => ready.push(card),
            }
        }
    }

    let leftovers_hidden = if leftovers.len() > 100 {
        let hidden = (leftovers.len() - 100) as i64;
        leftovers.truncate(100);
        hidden
    } else {
        0
    };

    // The kitchen works from paper too: a printer that is not
    // printing is said here, where the kitchen looks.
    let (failed, waiting) = match print_job_repository::kitchen_trouble(pool, branch_id).await {
        Ok(counts) => counts,
        Err(e) => return Err(super::server_error("kitchen print check failed", &e)),
    };
    let mut print_trouble = Vec::new();
    match failed {
        0 => {}
        1 => print_trouble.push(text.kds_print_failed_one.to_string()),
        n => print_trouble.push(text.fill1(text.kds_print_failed_many, n)),
    }
    match waiting {
        0 => {}
        1 => print_trouble.push(text.kds_print_waiting_one.to_string()),
        n => print_trouble.push(text.fill1(text.kds_print_waiting_many, n)),
    }

    Ok(KitchenTemplate {
        asset_version: crate::asset_fingerprint().to_string(),
        text,
        staff_name: staff.display_name.clone(),
        branch_name,
        page_error: error,
        placed,
        cooking,
        ready,
        leftovers,
        leftovers_hidden,
        all_day,
        print_trouble,
    })
}

/// The board fragment for a built page (the poll and
/// action answers, and the orders handlers' kitchen
/// returns).
fn board_html(template: &KitchenTemplate) -> String {
    super::fragment(crate::views::staff::kitchen::KdsBoardTemplate {
        text: template.text.clone(),
        page_error: template.page_error.clone(),
        placed: template.placed.clone(),
        cooking: template.cooking.clone(),
        ready: template.ready.clone(),
        leftovers: template.leftovers.clone(),
        leftovers_hidden: template.leftovers_hidden,
        all_day: template.all_day.clone(),
        print_trouble: template.print_trouble.clone(),
    })
}

/// The fragment answer other handlers reuse when an
/// action taken from the kitchen returns there.
pub async fn board_fragment(
    pool: &PgPool,
    session: &Session,
    staff: &crate::models::staff::StaffIdentity,
    error: Option<String>,
) -> Response {
    match build_board(pool, session, staff, error).await {
        Ok(template) => super::fragment_response(board_html(&template)),
        Err(response) => super::hx_full_redirect(response),
    }
}

/// Renders the kitchen display. Gated by the `kitchen`
/// permission, checked fresh from the database like
/// every staff gate (the session's identity snapshot is
/// never the authority). An htmx request (the board
/// poll) gets the board fragment.
pub async fn board(
    State(pool): State<PgPool>,
    session: Session,
    CurrentStaff(staff): CurrentStaff,
    headers: axum::http::HeaderMap,
    Query(query): Query<KitchenQuery>,
) -> Response {
    match build_board(&pool, &session, &staff, query.error).await {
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
