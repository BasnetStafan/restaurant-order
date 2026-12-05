//! Staff orders (floor) page: today's orders with filters,
//! status advance and cancel. The transitions are the spec's
//! state machine; anything else is refused with a page error.

use axum::Form;
use axum::extract::{Path, Query, State};
use axum::response::{IntoResponse, Redirect, Response};
use serde::Deserialize;
use sqlx::PgPool;
use tower_sessions::Session;

use crate::controllers::render;
use crate::error::AppError;
use crate::pricing::display_price;
use crate::repositories::{
    order_repository, payment_alert_repository, payment_repository, print_job_repository,
    staff_call_repository, table_session_repository,
};
use crate::session::CurrentStaff;
use crate::views::staff::items::SelectOption;
use crate::views::staff::jst_text;
use crate::views::staff::orders::{
    FailedPrintRow, InFlightPrintRow, OpenCallView, OrdersBoardTemplate, PaymentAlertRow,
    StaffOrderRowView, StaffOrdersTemplate,
};

/// Query of the orders page: the filters.
#[derive(Deserialize)]
pub struct ListQuery {
    /// Kind filter: "dine_in" / "takeout" / absent (an
    /// empty value counts as absent: the form's "All").
    pub kind: Option<String>,
    /// Status filter / absent (empty counts as absent).
    pub status: Option<String>,
    /// Table session filter / absent (an empty value
    /// counts as absent: the form's "All tables").
    #[serde(default, deserialize_with = "super::empty_as_none_i64")]
    pub table_session: Option<i64>,
    /// Free-text search (W7): pickup number substring,
    /// customer phone suffix, or the exact order ID.
    pub q: Option<String>,
    /// A page error carried over a redirect.
    pub error: Option<String>,
    /// The list page (1-based; clamped by the pager).
    #[serde(default, deserialize_with = "super::empty_as_none_i64")]
    pub page: Option<i64>,
}

/// The advance form.
#[derive(Deserialize)]
pub struct AdvanceForm {
    /// The status to move to.
    pub to: String,
    /// Pickup payment method (takeout pay-at-pickup
    /// advancing to picked_up, design section 5.4):
    /// cash / card_external.
    pub method: Option<String>,
    /// Tendered amount for a cash pickup payment.
    #[serde(default, deserialize_with = "super::empty_as_none_i64")]
    pub tendered_yen: Option<i64>,
    /// The board's kind filter, carried home (U7).
    pub f_kind: Option<String>,
    /// The board's status filter, carried home (U7).
    pub f_status: Option<String>,
    /// The board's table filter, carried home (U7).
    pub f_table: Option<String>,
    /// The originating live screen (W7): "kitchen" or
    /// "service" returns there instead of the board.
    pub ret: Option<String>,
}

/// The cancel form.
#[derive(Deserialize)]
pub struct CancelForm {
    /// Why the order is cancelled (goes to the audit log).
    pub reason: String,
    /// The board's kind filter, carried home (U7).
    pub f_kind: Option<String>,
    /// The board's status filter, carried home (U7).
    pub f_status: Option<String>,
    /// The board's table filter, carried home (U7).
    pub f_table: Option<String>,
    /// The originating live screen (W7): "kitchen" or
    /// "service" returns there instead of the board.
    pub ret: Option<String>,
}

/// The board's active filters, posted back by every row
/// form so an action returns to the same filtered list
/// (U7 — the house rule for list work).
#[derive(Deserialize, Default)]
pub struct BoardReturn {
    /// Kind filter value ("" when unset).
    pub f_kind: Option<String>,
    /// Status filter value ("" when unset).
    pub f_status: Option<String>,
    /// Table session filter value ("" when unset).
    pub f_table: Option<String>,
    /// The originating live screen (W7): "kitchen" or
    /// "service" returns there instead of the board.
    pub ret: Option<String>,
}

impl BoardReturn {
    /// The board URL carrying these filters (and an error
    /// when given).
    fn url(&self, error: Option<&str>) -> String {
        // W7: actions taken from a live screen (the KDS,
        // the service view) return to that screen, not to
        // the board they were borrowed from.
        if let Some(home) = match self.ret.as_deref() {
            Some("kitchen") => Some("/admin/kitchen"),
            Some("service") => Some("/admin/service"),
            _ => None,
        } {
            return match error {
                Some(message) => format!("{home}?error={}", urlencoding(message)),
                None => home.to_string(),
            };
        }
        let mut params: Vec<String> = Vec::new();
        if let Some(value) = self.f_kind.as_deref().filter(|v| !v.is_empty()) {
            params.push(format!("kind={}", urlencoding(value)));
        }
        if let Some(value) = self.f_status.as_deref().filter(|v| !v.is_empty()) {
            params.push(format!("status={}", urlencoding(value)));
        }
        if let Some(value) = self.f_table.as_deref().filter(|v| !v.is_empty()) {
            params.push(format!("table_session={}", urlencoding(value)));
        }
        if let Some(message) = error {
            params.push(format!("error={}", urlencoding(message)));
        }
        if params.is_empty() {
            "/admin/orders".to_string()
        } else {
            format!("/admin/orders?{}", params.join("&"))
        }
    }
}

/// The next status allowed from `status` for `kind`, with its
/// button label; None when the order is in a final state.
fn next_status(kind: &str, status: &str) -> Option<(String, String)> {
    // The transition table itself is the ONE machine
    // definition in models::ordering (W7); this wrapper
    // only attaches the board's button labels.
    let next = crate::models::ordering::next_status(kind, status);
    next.map(|status| {
        let label = match status {
            "cooking" => "Start cooking",
            "served" => "Mark served",
            "ready" => "Mark ready",
            "picked_up" => "Mark picked up",
            _ => "Advance",
        };
        (status.to_string(), label.to_string())
    })
}

/// Whether an order may still be cancelled. Served and
/// ready orders join the list (design section 2.2): the
/// cancel handler additionally proves the owner has no
/// captured payment and no started KOMOJU payment before
/// it lets one of those through.
fn can_cancel(status: &str) -> bool {
    matches!(
        status,
        "placed" | "cooking" | "awaiting_payment" | "served" | "ready"
    )
}

/// A filter value as the repository expects it: the board
/// form's "All" options arrive as empty strings, and an
/// empty (or whitespace-only) value means the filter is
/// unset, never a value to match. Real values pass through
/// untouched.
fn non_empty_filter(value: Option<String>) -> Option<String> {
    value.filter(|v| !v.trim().is_empty())
}

/// Select options helper.
fn options(values: Vec<(&str, &str)>, current: &str) -> Vec<SelectOption> {
    values
        .into_iter()
        .map(|(value, label)| SelectOption {
            value: value.to_string(),
            label: label.to_string(),
            selected: value == current,
        })
        .collect()
}

/// The display label for an order status: the same
/// catalogue words the board's status chips use, so one
/// state reads one way across the chips, the row pills and
/// the Status filter. Unknown codes fall back to the code.
fn status_label(text: &crate::staff_text::StaffText, status: &str) -> String {
    match status {
        "placed" => text.dash_status_pending,
        "cooking" => text.dash_status_preparing,
        "ready" => text.dash_status_ready,
        "served" => text.dash_status_served,
        "picked_up" => text.dash_status_picked_up,
        "awaiting_payment" => text.dash_status_awaiting,
        "cancelled" => text.dash_status_cancelled,
        "voided" => text.billing_state_voided,
        other => return other.to_string(),
    }
    .to_string()
}

/// Refuses an order-scoped handler when the order
/// belongs to another branch (W1): cross-branch orders
/// read as absent on the staff surface.
#[allow(clippy::result_large_err)]
async fn guard_order(
    pool: &PgPool,
    http_session: &Session,
    staff: &crate::models::staff::StaffIdentity,
    id: i64,
) -> Result<crate::models::ordering::Order, Response> {
    let (branch_id, _b) = crate::session::branch_context(pool, http_session, staff).await;
    match order_repository::find(pool, id).await {
        Ok(Some(order)) if order.branch_id == branch_id => Ok(order),
        Ok(_) => Err(super::not_found()),
        Err(e) => Err(super::server_error("order load failed", &e)),
    }
}

/// The orders page.
/// The board's gate (W2): the orders board opens to any
/// of the orders, service and kitchen permissions — the
/// floor and the kitchen work from the same list until
/// W7 gives them their own screens. Read fresh from the
/// account row on every request; voiding and refunding
/// keep their own register_admin gate below.
async fn board_gate(pool: &PgPool, staff_id: i64) -> Option<Response> {
    match crate::services::staff_auth::has_any_permission(
        pool,
        staff_id,
        &[
            crate::models::staff::PERMISSION_ORDERS,
            crate::models::staff::PERMISSION_SERVICE,
            crate::models::staff::PERMISSION_KITCHEN,
        ],
    )
    .await
    {
        Ok(true) => None,
        Ok(false) => Some(super::forbidden(
            "The orders board is not permitted",
            "Your staff account does not hold the orders, service or kitchen \
             permission, one of which the orders board requires. It can be \
             granted by an account that holds the settings permission \
             (Staff Accounts \u{2192} Edit \u{2192} Permissions).",
        )),
        Err(e) => Some(super::server_error("permission check failed", &e)),
    }
}

/// The board's data, built once for the full page and
/// the fragment answers (HTMX build). An early refusal
/// rides Err as the response the page would have
/// returned.
#[allow(clippy::result_large_err)]
async fn build_list(
    pool: &PgPool,
    session: &Session,
    staff: &crate::models::staff::StaffIdentity,
    mut query: ListQuery,
) -> Result<StaffOrdersTemplate, Response> {
    if let Some(response) = board_gate(pool, staff.id).await {
        return Err(response);
    }
    let (branch_id, branches) = crate::session::branch_context(pool, session, staff).await;
    // The filter form's "All" options submit empty strings;
    // unset filters must reach the repository as None, not
    // as values that match nothing (NEW-BTN-2).
    query.kind = non_empty_filter(query.kind);
    query.status = non_empty_filter(query.status);
    query.q = non_empty_filter(query.q);

    // The table filter options come from one DISTINCT query
    // (D3): a table with no orders today is not a useful
    // filter, and the full list no longer loads twice.
    let table_pairs = match order_repository::list_today_table_options(pool, branch_id).await {
        Ok(pairs) => pairs,
        Err(e) => return Err(super::server_error("orders load failed", &e)),
    };
    let mut table_options = vec![SelectOption {
        value: String::new(),
        label: "All tables".to_string(),
        selected: query.table_session.is_none(),
    }];
    for (ts_id, label) in table_pairs {
        table_options.push(SelectOption {
            value: ts_id.to_string(),
            label: format!("Table {label}"),
            selected: query.table_session == Some(ts_id),
        });
    }

    // One page of today's orders (D1), with the failed
    // print jobs of the whole page fetched as one set
    // query (D3).
    let per_page = crate::config::CONFIG.staff_per_page;
    let total = match order_repository::count_today(
        pool,
        branch_id,
        query.kind.as_deref(),
        query.status.as_deref(),
        query.table_session,
        query.q.as_deref(),
    )
    .await
    {
        Ok(total) => total,
        Err(e) => return Err(super::server_error("orders count failed", &e)),
    };
    let (limit, offset) = crate::pagination::page_window(query.page.unwrap_or(1), total, per_page);
    let rows = match order_repository::list_today_paged(
        pool,
        branch_id,
        query.kind.as_deref(),
        query.status.as_deref(),
        query.table_session,
        limit,
        offset,
        query.q.as_deref(),
    )
    .await
    {
        Ok(rows) => rows,
        Err(e) => return Err(super::server_error("orders load failed", &e)),
    };
    let order_ids: Vec<i64> = rows.iter().map(|row| row.id).collect();
    let mut failed_by_order: std::collections::HashMap<i64, Vec<i64>> =
        std::collections::HashMap::new();
    match print_job_repository::failed_ids_for_orders(pool, &order_ids).await {
        Ok(pairs) => {
            for (order_id, job_id) in pairs {
                failed_by_order.entry(order_id).or_default().push(job_id);
            }
        }
        Err(e) => return Err(super::server_error("failed print jobs load failed", &e)),
    }
    // W7: the page's status histories in one set query —
    // the rows show the preparation durations they prove.
    let events_by_order =
        match order_repository::list_status_events_for_orders(pool, &order_ids).await {
            Ok(map) => map,
            Err(e) => return Err(super::server_error("order history load failed", &e)),
        };
    let pager = crate::pagination::pager(query.page.unwrap_or(1), total, per_page, |page| {
        orders_href(&query, page)
    });
    let text = crate::session::staff_text(session).await;
    let mut views: Vec<StaffOrderRowView> = Vec::new();
    for row in rows {
        let failed_jobs = failed_by_order.get(&row.id).cloned().unwrap_or_default();
        views.push(StaffOrderRowView {
            entered_by_label: row
                .entered_by_name
                .as_ref()
                .map(|name| format!("Staff entry · {name}")),
            id: row.id,
            kind_label: if row.kind == "dine_in" {
                "Dine-in"
            } else {
                "Takeout"
            }
            .to_string(),
            place_label: row
                .pickup_number
                .clone()
                .or(row.table_label)
                .unwrap_or_else(|| "-".to_string()),
            status: row.status.clone(),
            status_label: status_label(&text, &row.status),
            status_class: match row.status.as_str() {
                "cancelled" => "status-cancelled",
                "served" | "picked_up" => "status-delivered",
                _ => "",
            },
            total_text: display_price(row.total_yen),
            total_yen: row.total_yen,
            time_text: jst_text(row.created_at),
            next: next_status(&row.kind, &row.status),
            can_cancel: can_cancel(&row.status),
            payment_label: match (row.kind.as_str(), row.payment_method.as_deref()) {
                ("takeout", Some("komoju")) => Some("Prepaid".to_string()),
                ("takeout", Some("pickup")) => Some("Pay at pickup".to_string()),
                _ => None,
            },
            payment_class: match row.payment_method.as_deref() {
                Some("komoju") => "status-public",
                _ => "",
            },
            failed_jobs,
            urgent: row.priority == "urgent",
            prep_text: events_by_order
                .get(&row.id)
                .map(|events| crate::models::ordering::prep_durations(events))
                .and_then(|d| d.prep_secs)
                .map(|secs| crate::views::staff::duration_badge(&text, secs)),
            needs_pickup_payment: row.kind == "takeout"
                && row.payment_method.as_deref() == Some("pickup")
                && row.status == "ready",
            in_flight: !matches!(
                row.status.as_str(),
                "served" | "picked_up" | "cancelled" | "voided"
            ),
        });
    }

    // Board tab counts over the rendered rows: All, the
    // In flight membership (the row's own derivation) and
    // the Printing problems membership (the row's failed
    // print jobs — the same signal as its badge).
    let tab_all_count = views.len();
    let tab_inflight_count = views.iter().filter(|view| view.in_flight).count();
    let tab_print_count = views
        .iter()
        .filter(|view| !view.failed_jobs.is_empty())
        .count();

    let failed_print_jobs = match print_job_repository::list_failed(pool, branch_id, 20).await {
        Ok(jobs) => jobs
            .into_iter()
            .map(|job| FailedPrintRow {
                id: job.id,
                target: job.target,
                kind: job.kind,
                order_text: job
                    .order_id
                    .map(|id| format!("#{id}"))
                    .unwrap_or_else(|| "-".to_string()),
                attempts: job.attempts,
                last_error: job.last_error.unwrap_or_default(),
            })
            .collect(),
        Err(e) => return Err(super::server_error("failed print jobs load failed", &e)),
    };

    let inflight_print_jobs = match print_job_repository::list_in_flight(pool, branch_id, 20).await
    {
        Ok(jobs) => jobs
            .into_iter()
            .map(|job| InFlightPrintRow {
                id: job.id,
                target: job.target,
                kind: job.kind,
                order_text: job
                    .order_id
                    .map(|id| format!("#{id}"))
                    .unwrap_or_else(|| "-".to_string()),
                status: job.status,
                attempts: job.attempts,
                queued_text: jst_text(job.created_at),
            })
            .collect(),
        Err(e) => return Err(super::server_error("in-flight print jobs load failed", &e)),
    };

    let payment_alerts = match payment_alert_repository::list_open(pool, 20).await {
        Ok(alerts) => {
            let mut rows = Vec::new();
            for alert in alerts {
                let payment = payment_repository::find(pool, alert.payment_id)
                    .await
                    .ok()
                    .flatten();
                let payment_text = match &payment {
                    Some(payment) => format!(
                        "#{} · {} · {}",
                        payment.id,
                        payment.method,
                        display_price(payment.amount_yen)
                    ),
                    None => format!("#{}", alert.payment_id),
                };
                let amount_text = payment
                    .as_ref()
                    .map(|payment| display_price(payment.amount_yen))
                    .unwrap_or_else(|| "A card payment".to_string());
                // Floor language (audit §3.4): what may
                // have happened and what to do, with the
                // provider's own words kept as the small
                // print (the detail field).
                let (reason_text, headline, guidance) = match alert.reason.as_str() {
                    "amount_mismatch" => (
                        "Amount mismatch",
                        format!(
                            "{amount_text} was captured, but it does not match the bill it was reported for."
                        ),
                        "No money was taken here. The provider may be holding the customer's money — check the payment in the KOMOJU dashboard and refund it there if it was taken.",
                    ),
                    "binding_mismatch" => (
                        "Capture reported for a different payment",
                        format!(
                            "A capture for {amount_text} arrived naming a different payment than the one it belongs to."
                        ),
                        "No money was taken here. Check the payment in the KOMOJU dashboard; if the money was taken there, refund it there.",
                    ),
                    "capture_after_cancel" => (
                        "Capture after cancellation",
                        format!("{amount_text} was captured after its order had been cancelled."),
                        "No money was taken here, and the order stays cancelled. If the provider took the money, refund it in the KOMOJU dashboard.",
                    ),
                    "capture_on_failed_payment" => (
                        "Capture on a failed payment",
                        format!(
                            "A capture for {amount_text} arrived on a payment that had already failed."
                        ),
                        "No money was taken here. Check the payment in the KOMOJU dashboard; if the money was taken there, refund it there.",
                    ),
                    other => (
                        other,
                        format!("A payment problem was reported for {amount_text}."),
                        "No money was taken here. Check the payment in the KOMOJU dashboard before resolving.",
                    ),
                };
                rows.push(PaymentAlertRow {
                    id: alert.id,
                    payment_text,
                    reason_text: reason_text.to_string(),
                    detail: alert.detail,
                    time_text: jst_text(alert.created_at),
                    headline,
                    guidance: guidance.to_string(),
                });
            }
            rows
        }
        Err(e) => return Err(super::server_error("payment alerts load failed", &e)),
    };
    let alerts_summary = if payment_alerts.is_empty() {
        String::new()
    } else {
        // The banner counts the open problems and ages
        // the newest one (list_open is oldest first).
        let newest_age = payment_alerts
            .last()
            .map(|row| row.time_text.clone())
            .unwrap_or_default();
        format!(
            "{} payment{} need{} checking — newest raised {}",
            payment_alerts.len(),
            if payment_alerts.len() == 1 { "" } else { "s" },
            if payment_alerts.len() == 1 { "s" } else { "" },
            newest_age
        )
    };

    let open_calls = match staff_call_repository::list_open(pool, branch_id).await {
        Ok(calls) => calls
            .into_iter()
            .map(|call| OpenCallView {
                id: call.id,
                table_label: call.table_label,
                time_text: jst_text(call.created_at),
            })
            .collect(),
        Err(e) => return Err(super::server_error("staff calls load failed", &e)),
    };

    // The board's status chips: counts of today's
    // orders under the kind/table/search filters (not
    // the status filter).
    let counts = match order_repository::count_today_by_status(
        pool,
        branch_id,
        query.kind.as_deref(),
        query.table_session,
        query.q.as_deref(),
    )
    .await
    {
        Ok(counts) => counts,
        Err(e) => return Err(super::server_error("board counts load failed", &e)),
    };
    let status_chips = vec![
        crate::views::staff::orders::StatusChip {
            label: text.board_active.to_string(),
            count: counts.pending + counts.preparing + counts.ready,
        },
        crate::views::staff::orders::StatusChip {
            label: text.dash_status_pending.to_string(),
            count: counts.pending,
        },
        crate::views::staff::orders::StatusChip {
            label: text.dash_status_preparing.to_string(),
            count: counts.preparing,
        },
        crate::views::staff::orders::StatusChip {
            label: text.dash_status_ready.to_string(),
            count: counts.ready,
        },
        crate::views::staff::orders::StatusChip {
            label: text.dash_status_completed.to_string(),
            count: counts.completed,
        },
        crate::views::staff::orders::StatusChip {
            label: text.dash_status_awaiting.to_string(),
            count: counts.awaiting_payment,
        },
        crate::views::staff::orders::StatusChip {
            label: text.dash_status_cancelled.to_string(),
            count: counts.cancelled,
        },
    ];
    let board_poll_url = orders_href(&query, query.page.unwrap_or(1));
    let no_change_label = text.billing_no_change.to_string();
    let change_label = text.billing_change.to_string();
    let status_options = {
        let mut status_options = options(
            vec![("", "All statuses")],
            query.status.as_deref().unwrap_or(""),
        );
        status_options.extend(
            [
                "placed",
                "cooking",
                "served",
                "ready",
                "picked_up",
                "awaiting_payment",
                "cancelled",
                "voided",
            ]
            .into_iter()
            .map(|code| SelectOption {
                value: code.to_string(),
                label: status_label(&text, code),
                selected: query.status.as_deref() == Some(code),
            }),
        );
        status_options
    };
    Ok(StaffOrdersTemplate {
        asset_version: crate::asset_fingerprint().to_string(),
        no_change_label,
        change_label,
        text,
        can_counter_entry: staff.has_permission(crate::models::staff::PERMISSION_ORDER_UPDATE),
        can_settings: staff.has_permission(crate::models::staff::PERMISSION_SETTINGS),
        nav_access: crate::views::staff::NavAccess::from_identity(staff),
        staff_name: staff.display_name.clone(),
        nav: "orders",
        branch_id,
        branches,
        kind_options: options(
            vec![
                ("", "All kinds"),
                ("dine_in", "Dine-in"),
                ("takeout", "Takeout"),
            ],
            query.kind.as_deref().unwrap_or(""),
        ),
        status_options,
        table_options,
        q_value: query.q.clone().unwrap_or_default(),
        kind_value: query.kind.unwrap_or_default(),
        status_value: query.status.unwrap_or_default(),
        table_value: query
            .table_session
            .map(|id| id.to_string())
            .unwrap_or_default(),
        rows: views,
        tab_all_count,
        tab_inflight_count,
        tab_print_count,
        page_error: query.error,
        alerts_summary,
        board_poll_url,
        status_chips,
        pager,
        payment_alerts,
        failed_print_jobs,
        inflight_print_jobs,
        open_calls,
    })
}

/// The board fragment for a built page (the poll and
/// action answers).
fn board_html(template: StaffOrdersTemplate) -> String {
    let board = OrdersBoardTemplate {
        page_error: template.page_error,
        payment_alerts: template.payment_alerts,
        alerts_summary: template.alerts_summary,
        failed_print_jobs: template.failed_print_jobs,
        inflight_print_jobs: template.inflight_print_jobs,
        open_calls: template.open_calls,
        rows: template.rows,
        pager: template.pager,
        kind_value: template.kind_value,
        status_value: template.status_value,
        table_value: template.table_value,
        board_poll_url: template.board_poll_url,
        status_chips: template.status_chips,
        tab_all_count: template.tab_all_count,
        tab_inflight_count: template.tab_inflight_count,
        tab_print_count: template.tab_print_count,
        no_change_label: template.text.billing_no_change.to_string(),
        change_label: template.text.billing_change.to_string(),
        text: template.text,
    };
    super::fragment(board)
}

/// The orders page. An htmx request (the board poll,
/// the filter form) gets the board fragment; anything
/// else gets the full page.
pub async fn list(
    State(pool): State<PgPool>,
    session: Session,
    CurrentStaff(staff): CurrentStaff,
    headers: axum::http::HeaderMap,
    Query(query): Query<ListQuery>,
) -> Response {
    match build_list(&pool, &session, &staff, query).await {
        Ok(template) => {
            if super::is_hx(&headers) {
                super::fragment_response(board_html(template))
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

/// Returns to the originating board, carrying an
/// error when the transition was refused. A plain
/// postback redirects, as always; an htmx post gets
/// the re-rendered fragment of the surface the action
/// came from (orders, kitchen or service), the
/// refusal line riding the fragment.
async fn back(
    pool: &PgPool,
    session: &Session,
    staff: &crate::models::staff::StaffIdentity,
    hx: bool,
    error: Option<String>,
    ret: &BoardReturn,
) -> Response {
    if !hx {
        return Redirect::to(&ret.url(error.as_deref())).into_response();
    }
    match ret.ret.as_deref() {
        Some("kitchen") => super::kitchen::board_fragment(pool, session, staff, error).await,
        Some("service") => super::service::board_fragment(pool, session, staff, error).await,
        _ => {
            let query = ListQuery {
                kind: non_empty_filter(ret.f_kind.clone()),
                status: non_empty_filter(ret.f_status.clone()),
                table_session: ret
                    .f_table
                    .as_deref()
                    .filter(|value| !value.is_empty())
                    .and_then(|value| value.parse().ok()),
                q: None,
                error,
                page: None,
            };
            match build_list(pool, session, staff, query).await {
                Ok(template) => super::fragment_response(board_html(template)),
                Err(response) => super::hx_full_redirect(response),
            }
        }
    }
}

/// Builds a list href for one page, preserving the
/// active filters (Batch 5's pager links).
fn orders_href(query: &ListQuery, page: i64) -> String {
    let mut parts: Vec<String> = Vec::new();
    if let Some(kind) = &query.kind {
        parts.push(format!("kind={}", urlencoding(kind)));
    }
    if let Some(status) = &query.status {
        parts.push(format!("status={}", urlencoding(status)));
    }
    if let Some(table_session) = query.table_session {
        parts.push(format!("table_session={table_session}"));
    }
    if let Some(q) = &query.q {
        parts.push(format!("q={}", urlencoding(q)));
    }
    parts.push(format!("page={page}"));
    format!("/admin/orders?{}", parts.join("&"))
}

/// Minimal percent-encoding for the error query value.
fn urlencoding(text: &str) -> String {
    let mut out = String::new();
    for byte in text.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' => out.push(byte as char),
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
}

/// Advances one order along its state machine.
pub async fn advance(
    State(pool): State<PgPool>,
    session: Session,
    CurrentStaff(staff): CurrentStaff,
    headers: axum::http::HeaderMap,
    Path(id): Path<i64>,
    Form(form): Form<AdvanceForm>,
) -> Response {
    if let Some(response) = board_gate(&pool, staff.id).await {
        return response;
    }
    let hx = super::is_hx(&headers);
    let ret = BoardReturn {
        f_kind: form.f_kind.clone(),
        f_status: form.f_status.clone(),
        f_table: form.f_table.clone(),
        ret: form.ret.clone(),
    };
    let order = match guard_order(&pool, &session, &staff, id).await {
        Ok(order) => order,
        Err(response) => return response,
    };
    let allowed = next_status(&order.kind, &order.status).map(|(status, _)| status);
    if allowed.as_deref() != Some(form.to.as_str()) {
        return back(
            &pool,
            &session,
            &staff,
            hx,
            Some(format!(
                "Order #{id} cannot move from {} to {}.",
                order.status, form.to
            )),
            &ret,
        )
        .await;
    }
    // W7: the transition's area gate. Holding the orders
    // permission covers every advance (the board's
    // traditional user); an area-only account (kitchen
    // only, service only) may make only its own area's
    // transitions. The machine above said the move
    // exists; this says WHO may make it. A refusal here
    // writes nothing — no status change, no event.
    let area = crate::models::ordering::transition_area(&order.kind, &order.status, &form.to);
    let area_ok = match area {
        Some(crate::models::ordering::TransitionArea::Kitchen) => {
            crate::services::staff_auth::has_permission(
                &pool,
                staff.id,
                crate::models::staff::PERMISSION_KITCHEN,
            )
            .await
        }
        Some(crate::models::ordering::TransitionArea::Service) => {
            crate::services::staff_auth::has_permission(
                &pool,
                staff.id,
                crate::models::staff::PERMISSION_SERVICE,
            )
            .await
        }
        None => Ok(false),
    };
    let orders_ok = crate::services::staff_auth::has_permission(
        &pool,
        staff.id,
        crate::models::staff::PERMISSION_ORDERS,
    )
    .await;
    match (orders_ok, area_ok) {
        (Ok(true), _) | (_, Ok(true)) => {}
        (Err(e), _) | (_, Err(e)) => {
            return super::server_error("permission check failed", &e);
        }
        _ => {
            let locale = crate::session::staff_locale(&session).await;
            let text = crate::staff_text::texts(locale);
            return back(
                &pool,
                &session,
                &staff,
                hx,
                Some(text.msg_transition_forbidden.to_string()),
                &ret,
            )
            .await;
        }
    }
    // Takeout pay-at-pickup (design section 5.4): picking
    // the order up IS the payment moment — record the
    // captured counter payment against the order in the
    // same transaction as the status flip, so the day's
    // pickup cash exists in the payments ledger.
    if order.kind == "takeout"
        && order.payment_method.as_deref() == Some("pickup")
        && form.to == "picked_up"
    {
        let method = form.method.as_deref().unwrap_or("");
        if !matches!(method, "cash" | "card_external") {
            return back(&pool, &session, &staff, hx,
                Some("Choose how the customer paid (cash or card) before marking the order picked up.".to_string()),
                &ret,
            ).await;
        }
        let (tendered, change) = if method == "cash" {
            let Some(tendered) = form.tendered_yen else {
                return back(
                    &pool,
                    &session,
                    &staff,
                    hx,
                    Some("Enter the tendered amount for a cash pickup payment.".to_string()),
                    &ret,
                )
                .await;
            };
            if tendered < order.total_yen {
                return back(
                    &pool,
                    &session,
                    &staff,
                    hx,
                    Some(format!(
                        "Tendered {tendered} is short of the {} due.",
                        order.total_yen
                    )),
                    &ret,
                )
                .await;
            }
            (Some(tendered), Some(tendered - order.total_yen))
        } else {
            (None, Some(0))
        };
        let flipped = async {
            let mut tx = pool.begin().await?;
            let moved = order_repository::set_status_in_tx(
                &mut tx,
                id,
                &order.status,
                "picked_up",
                Some(staff.id),
            )
            .await?;
            if !moved {
                tx.rollback().await?;
                return Ok::<bool, AppError>(false);
            }
            payment_repository::insert_captured_counter_for_order(
                &mut tx,
                id,
                method,
                order.total_yen,
                tendered,
                change,
            )
            .await?;
            tx.commit().await?;
            Ok(true)
        }
        .await;
        return match flipped {
            Ok(true) => {
                super::audit(
                    &pool,
                    Some(staff.id),
                    "order.pickup_payment",
                    Some("order"),
                    Some(id),
                    Some(&format!(
                        "{method} {} tendered {} change {}",
                        order.total_yen,
                        tendered.unwrap_or_default(),
                        change.unwrap_or_default()
                    )),
                )
                .await;
                super::audit(
                    &pool,
                    Some(staff.id),
                    "order.advance",
                    Some("order"),
                    Some(id),
                    Some(&format!("{} -> picked_up", order.status)),
                )
                .await;
                back(&pool, &session, &staff, hx, None, &ret).await
            }
            Ok(false) => {
                back(
                    &pool,
                    &session,
                    &staff,
                    hx,
                    Some(format!(
                        "Order #{id} has already moved from {}; reload the board.",
                        order.status
                    )),
                    &ret,
                )
                .await
            }
            Err(e) => super::server_error("pickup payment failed", &e),
        };
    }
    // Conditional on the status just read (M9): if another
    // action moved the order first, this one is refused
    // instead of overwriting it.
    match order_repository::set_status(&pool, id, &order.status, &form.to, Some(staff.id)).await {
        Ok(true) => {}
        Ok(false) => {
            return back(
                &pool,
                &session,
                &staff,
                hx,
                Some(format!(
                    "Order #{id} has already moved from {}; reload the board.",
                    order.status
                )),
                &ret,
            )
            .await;
        }
        Err(e) => return super::server_error("order advance failed", &e),
    }
    super::audit(
        &pool,
        Some(staff.id),
        "order.advance",
        Some("order"),
        Some(id),
        Some(&format!("{} -> {}", order.status, form.to)),
    )
    .await;
    back(&pool, &session, &staff, hx, None, &ret).await
}

/// Cancels one order with a reason (audited). A cancellation
/// ticket is the kitchen's copy of this decision — Session 3
/// prints it from the audit trail's companion job (see the
/// print service); here the status and audit are the record.
pub async fn cancel(
    State(pool): State<PgPool>,
    session: Session,
    CurrentStaff(staff): CurrentStaff,
    headers: axum::http::HeaderMap,
    Path(id): Path<i64>,
    Form(form): Form<CancelForm>,
) -> Response {
    if let Some(response) = board_gate(&pool, staff.id).await {
        return response;
    }
    let hx = super::is_hx(&headers);
    let ret = BoardReturn {
        f_kind: form.f_kind.clone(),
        f_status: form.f_status.clone(),
        f_table: form.f_table.clone(),
        ret: form.ret.clone(),
    };
    let reason = form.reason.trim();
    if reason.is_empty() {
        return back(
            &pool,
            &session,
            &staff,
            hx,
            Some("A cancellation needs a reason.".to_string()),
            &ret,
        )
        .await;
    }
    let order = match guard_order(&pool, &session, &staff, id).await {
        Ok(order) => order,
        Err(response) => return response,
    };
    if !can_cancel(&order.status) {
        return back(
            &pool,
            &session,
            &staff,
            hx,
            Some(format!(
                "Order #{id} in status {} cannot be cancelled.",
                order.status
            )),
            &ret,
        )
        .await;
    }
    // Design section 2.2's payment guards. The captured
    // payment refusal applies to every cancel: a captured
    // payment makes this a refund/void, never a cancel.
    // The presented-KOMOJU refusal is scoped to the newly
    // cancellable served/ready states, exactly as section
    // 2.2 scopes it: a KOMOJU payment already presented
    // to a customer (it carries a hosted session) is left
    // to expire -- cancelling under a customer who may be
    // mid-payment on their phone is how double money
    // happens. Earlier states keep the M1 behaviour: the
    // cancel transaction below fails the pending payment,
    // so it can never capture against a cancelled order.
    // A pending row that was never started stays
    // killable, as before.
    let owner_payments = match (order.table_session_id, order.kind.as_str()) {
        (Some(session_id), _) => {
            match payment_repository::list_for_session(&pool, session_id).await {
                Ok(payments) => payments,
                Err(e) => return super::server_error("cancel payment load failed", &e),
            }
        }
        (None, _) => match payment_repository::list_for_order(&pool, id).await {
            Ok(payments) => payments,
            Err(e) => return super::server_error("cancel payment load failed", &e),
        },
    };
    if owner_payments.iter().any(|p| p.status == "captured") {
        return back(&pool, &session, &staff, hx,
            Some(format!(
                "Order #{id} has a captured payment; it can no longer be cancelled.                  Use a refund or a whole-bill void instead."
            )),
            &ret,
        ).await;
    }
    if matches!(order.status.as_str(), "served" | "ready")
        && owner_payments
            .iter()
            .any(|p| p.status == "pending" && p.method == "komoju" && p.komoju_session_id.is_some())
    {
        return back(&pool, &session, &staff, hx,
            Some(format!(
                "Order #{id} has a KOMOJU payment already presented to the customer;                  it cannot be cancelled while that payment may still be in progress.                  Let it expire, or settle the bill first."
            )),
            &ret,
        ).await;
    }
    // The cancellation ticket's destinations, read from
    // the order's job history before the transaction (the
    // history never changes, so the read is safe here).
    let ticket_targets = match print_job_repository::list_for_order(&pool, id).await {
        Ok(jobs) => crate::services::print_service::cancellation_targets(&jobs),
        Err(e) => return super::server_error("cancellation ticket load failed", &e),
    };
    // The order and its live payments die in ONE transaction
    // (M1): a pending prepay payment must not outlive its
    // order, or a capture landing later would take money for
    // an order that will never be fulfilled. The prepay
    // sweeper performs the same pairing when IT cancels.
    //
    // S3-09: the M6 frozen-bill check happens INSIDE this
    // transaction, under the session row's lock. It used to
    // be read before the transaction began, so a bill
    // requested in the gap (the customer asks for the bill
    // while the cancel is in flight) was frozen around an
    // order that then cancelled out from under it. And the
    // cancellation kitchen ticket is queued inside the
    // same transaction: queued after the commit, a failed
    // insert silently lost the kitchen's only notice.
    enum CancelOutcome {
        Moved,
        Frozen,
        Closed,
        AlreadyMoved,
    }
    let cancelled = async {
        let mut tx = pool.begin().await?;
        // Payments before the order row: the same lock
        // order the capture path takes, so a racing capture
        // and cancel serialise instead of deadlocking.
        payment_repository::fail_pending_for_order_in_tx(&mut tx, id).await?;
        // M6, checked in-transaction (S3-09): an order on a
        // frozen bill is not cancellable — the customer has
        // already been shown the total, and the freeze
        // promises it cannot move. Staff unlock the bill
        // first (which clears the freeze), then cancel. A
        // closed bill is final for the same reason. The
        // refusal rolls everything back, payments included.
        if let Some(session_id) = order.table_session_id
            && let Some(session) =
                table_session_repository::find_by_id_in_tx(&mut tx, session_id).await?
        {
            match session.status.as_str() {
                "bill_requested" => {
                    tx.rollback().await?;
                    return Ok(CancelOutcome::Frozen);
                }
                "closed" => {
                    tx.rollback().await?;
                    return Ok(CancelOutcome::Closed);
                }
                _ => {}
            }
        }
        // Conditional on the status read above (M9): a
        // racing advance wins and this cancel is refused,
        // the transaction rolling back uncommitted.
        let moved = order_repository::set_status_in_tx(
            &mut tx,
            id,
            &order.status,
            "cancelled",
            Some(staff.id),
        )
        .await?;
        if !moved {
            tx.rollback().await?;
            return Ok(CancelOutcome::AlreadyMoved);
        }
        // Persist the reason on the order row (design
        // section 2.2). A served/ready order's stored
        // reason carries the served marker the
        // cancellation ticket prints (取消（提供済）).
        let stored_reason = if matches!(order.status.as_str(), "served" | "ready") {
            format!("（提供済）{reason}")
        } else {
            reason.to_string()
        };
        order_repository::set_cancel_reason_in_tx(&mut tx, id, &stored_reason).await?;
        // W6: an unserved order's stock returns to the
        // shelf inside this same transaction (workbook
        // STOCK section 4); a served/ready order's does
        // not — the food is made, the same boundary as
        // the refund rules. The status read here is the
        // pre-cancel status the conditional move above
        // just proved, so a racing second cancel restores
        // nothing twice.
        if matches!(
            order.status.as_str(),
            "placed" | "cooking" | "awaiting_payment"
        ) {
            crate::repositories::stock_repository::restore_order_in_tx(
                &mut tx,
                order.branch_id,
                id,
                Some(staff.id),
            )
            .await?;
        }
        // Tell the kitchen on paper too, in the same
        // transaction: a cancellation ticket job for every
        // target the order originally printed to.
        crate::services::print_service::queue_cancellation_tickets_in_tx(
            &mut tx,
            order.branch_id,
            id,
            &ticket_targets,
        )
        .await?;
        tx.commit().await?;
        Ok::<CancelOutcome, AppError>(CancelOutcome::Moved)
    }
    .await;
    match cancelled {
        Ok(CancelOutcome::Moved) => {}
        Ok(CancelOutcome::Frozen) => {
            return back(
                &pool,
                &session,
                &staff,
                hx,
                Some(format!(
                    "Order #{id} is on a frozen bill; unlock the bill before cancelling it."
                )),
                &ret,
            )
            .await;
        }
        Ok(CancelOutcome::Closed) => {
            return back(
                &pool,
                &session,
                &staff,
                hx,
                Some(format!(
                    "Order #{id} is on a closed bill and can no longer be cancelled."
                )),
                &ret,
            )
            .await;
        }
        Ok(CancelOutcome::AlreadyMoved) => {
            return back(
                &pool,
                &session,
                &staff,
                hx,
                Some(format!(
                    "Order #{id} has already moved from {}; reload the board.",
                    order.status
                )),
                &ret,
            )
            .await;
        }
        Err(e) => return super::server_error("order cancel failed", &e),
    }
    super::audit(
        &pool,
        Some(staff.id),
        "order.cancel",
        Some("order"),
        Some(id),
        Some(reason),
    )
    .await;
    back(&pool, &session, &staff, hx, None, &ret).await
}

/// Reprints one failed (or any) print job: a NEW job stamped
/// as a reprint, targeting the same printer. The old row is
/// never mutated (Session 3's rule).
pub async fn reprint(
    State(pool): State<PgPool>,
    session: Session,
    CurrentStaff(staff): CurrentStaff,
    headers: axum::http::HeaderMap,
    Path(job_id): Path<i64>,
    Form(ret): Form<BoardReturn>,
) -> Response {
    if let Some(response) = board_gate(&pool, staff.id).await {
        return response;
    }
    let hx = super::is_hx(&headers);
    // A print job of another branch reads as absent
    // (W1): jobs carry their branch since migration 32.
    let (branch_id, _b) = crate::session::branch_context(&pool, &session, &staff).await;
    match crate::repositories::print_job_repository::find(&pool, job_id).await {
        Ok(Some(job)) if job.branch_id == branch_id => {}
        Ok(_) => return super::not_found(),
        Err(e) => return super::server_error("print job load failed", &e),
    }
    match crate::services::print_service::queue_reprint(&pool, job_id).await {
        Ok(new_id) => {
            super::audit(
                &pool,
                Some(staff.id),
                "print.reprint",
                Some("print_job"),
                Some(new_id),
                Some(&format!("reprint of job #{job_id}")),
            )
            .await;
            back(&pool, &session, &staff, hx, None, &ret).await
        }
        Err(crate::error::AppError::NotFound) => super::not_found(),
        Err(e) => super::server_error("reprint queue failed", &e),
    }
}

/// Resolves one staff call (a member is on their way) and
/// returns to the floor screen.
pub async fn resolve_call(
    State(pool): State<PgPool>,
    session: Session,
    CurrentStaff(staff): CurrentStaff,
    headers: axum::http::HeaderMap,
    Path(id): Path<i64>,
    Form(ret): Form<BoardReturn>,
) -> Response {
    if let Some(response) = board_gate(&pool, staff.id).await {
        return response;
    }
    let hx = super::is_hx(&headers);
    // A call of another branch reads as absent (W1).
    let (branch_id, _b) = crate::session::branch_context(&pool, &session, &staff).await;
    match staff_call_repository::branch_of_call(&pool, id).await {
        Ok(Some(branch)) if branch == branch_id => {}
        Ok(_) => {
            // An htmx post must not swap a full 404 page
            // into the board region: the refusal rides the
            // board fragment as an error line instead.
            if hx {
                return back(
                    &pool,
                    &session,
                    &staff,
                    hx,
                    Some("That staff call is not on this board.".to_string()),
                    &ret,
                )
                .await;
            }
            return super::not_found();
        }
        Err(e) => return super::server_error("staff call load failed", &e),
    }
    match staff_call_repository::resolve(&pool, id).await {
        Ok(()) => {
            // The actor is part of the record (D12): who
            // answered the table's call matters later.
            super::audit(
                &pool,
                Some(staff.id),
                "staff_call.resolve",
                Some("staff_call"),
                Some(id),
                None,
            )
            .await;
            back(&pool, &session, &staff, hx, None, &ret).await
        }
        Err(e) => super::server_error("staff call resolve failed", &e),
    }
}

/// Resolves one payment alert (M7): staff have checked the
/// payment with the provider (and refunded there if the
/// money was taken); the resolution is audited.
pub async fn resolve_payment_alert(
    State(pool): State<PgPool>,
    session: Session,
    CurrentStaff(staff): CurrentStaff,
    headers: axum::http::HeaderMap,
    Path(id): Path<i64>,
    Form(ret): Form<BoardReturn>,
) -> Response {
    if let Some(response) = board_gate(&pool, staff.id).await {
        return response;
    }
    let hx = super::is_hx(&headers);
    match payment_alert_repository::resolve(&pool, id, staff.id).await {
        Ok(()) => {
            super::audit(
                &pool,
                Some(staff.id),
                "payment_alert.resolve",
                Some("payment_alert"),
                Some(id),
                None,
            )
            .await;
            back(&pool, &session, &staff, hx, None, &ret).await
        }
        Err(e) => super::server_error("payment alert resolve failed", &e),
    }
}

/// The whole-bill void form (takeout order detail action
/// on the board).
#[derive(Deserialize)]
pub struct VoidForm {
    /// Why the bill is voided (required).
    pub reason: String,
    /// The originating live screen (W7).
    pub ret: Option<String>,
    /// The board's kind filter, carried home (U7).
    pub f_kind: Option<String>,
    /// The board's status filter, carried home (U7).
    pub f_status: Option<String>,
    /// The board's table filter, carried home (U7).
    pub f_table: Option<String>,
}

/// The register_admin gate for the refund actions:
/// refunds are where money leaves the till (design
/// section 2.3). Returns the refusal message when the
/// signed-in member does not hold the permission.
async fn refund_gate(pool: &PgPool, staff_id: i64) -> Result<(), String> {
    match crate::services::staff_auth::has_permission(
        pool,
        staff_id,
        crate::models::staff::PERMISSION_REGISTER_ADMIN,
    )
    .await
    {
        Ok(true) => Ok(()),
        Ok(false) => Err(
            "Refunds need the register admin permission (Register closing, cash & refunds)."
                .to_string(),
        ),
        Err(e) => Err(format!("permission check failed: {e}")),
    }
}

/// POST /admin/orders/{id}/void — voids a paid takeout
/// order's bill: full-remainder void refunds on every
/// refundable payment, the order stamped voided.
pub async fn void_order(
    State(pool): State<PgPool>,
    session: Session,
    CurrentStaff(staff): CurrentStaff,
    headers: axum::http::HeaderMap,
    Path(id): Path<i64>,
    Form(form): Form<VoidForm>,
) -> Response {
    let ret = BoardReturn {
        f_kind: form.f_kind.clone(),
        f_status: form.f_status.clone(),
        f_table: form.f_table.clone(),
        ret: form.ret.clone(),
    };
    let hx = super::is_hx(&headers);
    if let Err(message) = refund_gate(&pool, staff.id).await {
        return back(&pool, &session, &staff, hx, Some(message), &ret).await;
    }
    if let Err(response) = guard_order(&pool, &session, &staff, id).await {
        return response;
    }
    match crate::services::refund_service::void_bill(
        &pool,
        staff.id,
        crate::services::refund_service::RefundOwner::Order(id),
        &form.reason,
    )
    .await
    {
        Ok(refund_ids) => {
            super::audit(
                &pool,
                Some(staff.id),
                "refund.void",
                Some("order"),
                Some(id),
                Some(&format!(
                    "{} ({} refund(s))",
                    form.reason.trim(),
                    refund_ids.len()
                )),
            )
            .await;
            back(&pool, &session, &staff, hx, None, &ret).await
        }
        Err(AppError::Conflict(message)) => {
            back(&pool, &session, &staff, hx, Some(message), &ret).await
        }
        Err(AppError::NotFound) => super::not_found(),
        Err(e) => super::server_error("order void failed", &e),
    }
}

/// POST /admin/orders/{id}/refund — an item return
/// against a paid takeout order. The form carries
/// payment_id, reason, and qty_{order_item_id} fields.
pub async fn refund_order(
    State(pool): State<PgPool>,
    session: Session,
    CurrentStaff(staff): CurrentStaff,
    headers: axum::http::HeaderMap,
    Path(id): Path<i64>,
    Form(form): Form<std::collections::HashMap<String, String>>,
) -> Response {
    let ret = BoardReturn {
        f_kind: form.get("f_kind").cloned(),
        f_status: form.get("f_status").cloned(),
        f_table: form.get("f_table").cloned(),
        ret: form.get("ret").cloned(),
    };
    let hx = super::is_hx(&headers);
    if let Err(message) = refund_gate(&pool, staff.id).await {
        return back(&pool, &session, &staff, hx, Some(message), &ret).await;
    }
    if let Err(response) = guard_order(&pool, &session, &staff, id).await {
        return response;
    }
    let Some(payment_id) = form
        .get("payment_id")
        .and_then(|value| value.parse::<i64>().ok())
    else {
        return back(
            &pool,
            &session,
            &staff,
            hx,
            Some("Choose the payment the money goes back through.".to_string()),
            &ret,
        )
        .await;
    };
    let reason = form.get("reason").map(String::as_str).unwrap_or("");
    let mut lines: Vec<crate::services::refund_service::ReturnLine> = Vec::new();
    for (key, value) in &form {
        if let Some(item_id) = key
            .strip_prefix("qty_")
            .and_then(|rest| rest.parse::<i64>().ok())
            && let Ok(quantity) = value.parse::<i32>()
            && quantity > 0
        {
            lines.push(crate::services::refund_service::ReturnLine {
                order_item_id: item_id,
                quantity,
            });
        }
    }
    match crate::services::refund_service::create_item_return(
        &pool, staff.id, payment_id, reason, &lines,
    )
    .await
    {
        Ok(refund_id) => {
            super::audit(
                &pool,
                Some(staff.id),
                "refund.return",
                Some("order"),
                Some(id),
                Some(&format!("refund #{refund_id}: {}", reason.trim())),
            )
            .await;
            back(&pool, &session, &staff, hx, None, &ret).await
        }
        Err(AppError::Conflict(message)) => {
            back(&pool, &session, &staff, hx, Some(message), &ret).await
        }
        Err(AppError::NotFound) => super::not_found(),
        Err(e) => super::server_error("order refund failed", &e),
    }
}

/// The priority form (W7): the staff urgency flag on one
/// order, set from the board, the KDS or the service view.
#[derive(Deserialize)]
pub struct PriorityForm {
    /// "urgent" or "normal".
    pub priority: String,
    /// The board's kind filter, carried home (U7).
    pub f_kind: Option<String>,
    /// The board's status filter, carried home (U7).
    pub f_status: Option<String>,
    /// The board's table filter, carried home (U7).
    pub f_table: Option<String>,
    /// The originating live screen (W7).
    pub ret: Option<String>,
}

/// Sets (or clears) one order's urgency flag. Audited:
/// who marked an order urgent is part of the record.
pub async fn set_priority(
    State(pool): State<PgPool>,
    session: Session,
    CurrentStaff(staff): CurrentStaff,
    headers: axum::http::HeaderMap,
    Path(id): Path<i64>,
    Form(form): Form<PriorityForm>,
) -> Response {
    if let Some(response) = board_gate(&pool, staff.id).await {
        return response;
    }
    let hx = super::is_hx(&headers);
    let ret = BoardReturn {
        f_kind: form.f_kind.clone(),
        f_status: form.f_status.clone(),
        f_table: form.f_table.clone(),
        ret: form.ret.clone(),
    };
    if !matches!(form.priority.as_str(), "urgent" | "normal") {
        return back(
            &pool,
            &session,
            &staff,
            hx,
            Some(format!("Unknown priority {}.", form.priority)),
            &ret,
        )
        .await;
    }
    let order = match guard_order(&pool, &session, &staff, id).await {
        Ok(order) => order,
        Err(response) => return response,
    };
    match order_repository::set_priority(&pool, id, &form.priority).await {
        Ok(true) => {}
        Ok(false) => {
            return back(
                &pool,
                &session,
                &staff,
                hx,
                Some(format!("Order #{id} no longer exists.")),
                &ret,
            )
            .await;
        }
        Err(e) => return super::server_error("priority update failed", &e),
    }
    if order.priority != form.priority {
        super::audit(
            &pool,
            Some(staff.id),
            "order.priority",
            Some("order"),
            Some(id),
            Some(&format!("{} -> {}", order.priority, form.priority)),
        )
        .await;
    }
    back(&pool, &session, &staff, hx, None, &ret).await
}
