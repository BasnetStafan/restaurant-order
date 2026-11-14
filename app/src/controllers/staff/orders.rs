//! Staff orders (floor) page: today's orders with filters,
//! status advance and cancel. The transitions are the spec's
//! state machine; anything else is refused with a page error.

use axum::Form;
use axum::extract::{Path, Query, State};
use axum::response::{IntoResponse, Redirect, Response};
use serde::Deserialize;
use sqlx::PgPool;

use crate::controllers::render;
use crate::pricing::display_price;
use crate::repositories::{order_repository, print_job_repository, staff_call_repository};
use crate::session::CurrentStaff;
use crate::views::staff::items::SelectOption;
use crate::views::staff::jst_text;
use crate::views::staff::orders::{
    FailedPrintRow, OpenCallView, StaffOrderRowView, StaffOrdersTemplate,
};

/// Query of the orders page: the filters.
#[derive(Deserialize)]
pub struct ListQuery {
    /// Kind filter: "dine_in" / "takeout" / absent.
    pub kind: Option<String>,
    /// Status filter / absent.
    pub status: Option<String>,
    /// Table session filter / absent.
    pub table_session: Option<i64>,
    /// A page error carried over a redirect.
    pub error: Option<String>,
}

/// The advance form.
#[derive(Deserialize)]
pub struct AdvanceForm {
    /// The status to move to.
    pub to: String,
}

/// The cancel form.
#[derive(Deserialize)]
pub struct CancelForm {
    /// Why the order is cancelled (goes to the audit log).
    pub reason: String,
}

/// The next status allowed from `status` for `kind`, with its
/// button label; None when the order is in a final state.
fn next_status(kind: &str, status: &str) -> Option<(String, String)> {
    let next = match (kind, status) {
        (_, "placed") => Some("cooking"),
        ("dine_in", "cooking") => Some("served"),
        ("takeout", "cooking") => Some("ready"),
        ("takeout", "ready") => Some("picked_up"),
        _ => None,
    };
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

/// Whether an order may still be cancelled.
fn can_cancel(status: &str) -> bool {
    matches!(status, "placed" | "cooking" | "awaiting_payment")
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

/// The orders page.
pub async fn list(
    State(pool): State<PgPool>,
    CurrentStaff(staff): CurrentStaff,
    Query(query): Query<ListQuery>,
) -> Response {
    // The table filter options come from today's full list:
    // a table with no orders today is not a useful filter.
    let all_today = match order_repository::list_today(&pool, None, None, None).await {
        Ok(rows) => rows,
        Err(e) => return super::server_error("orders load failed", &e),
    };
    let mut table_options = vec![SelectOption {
        value: String::new(),
        label: "All tables".to_string(),
        selected: query.table_session.is_none(),
    }];
    let mut seen: Vec<i64> = Vec::new();
    for row in &all_today {
        if let (Some(ts_id), Some(label)) = (row.table_session_id, &row.table_label)
            && !seen.contains(&ts_id)
        {
            seen.push(ts_id);
            table_options.push(SelectOption {
                value: ts_id.to_string(),
                label: format!("Table {label}"),
                selected: query.table_session == Some(ts_id),
            });
        }
    }

    let rows = match order_repository::list_today(
        &pool,
        query.kind.as_deref(),
        query.status.as_deref(),
        query.table_session,
    )
    .await
    {
        Ok(rows) => rows,
        Err(e) => return super::server_error("orders load failed", &e),
    };
    let mut views: Vec<StaffOrderRowView> = Vec::new();
    for row in rows {
        let failed_jobs = print_job_repository::list_for_order(&pool, row.id)
            .await
            .map(|jobs| {
                jobs.iter()
                    .filter(|j| j.status == "failed")
                    .map(|j| j.id)
                    .collect::<Vec<i64>>()
            })
            .unwrap_or_default();
        views.push(StaffOrderRowView {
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
            status_class: match row.status.as_str() {
                "cancelled" => "status-cancelled",
                "served" | "picked_up" => "status-delivered",
                _ => "",
            },
            total_text: display_price(row.total_yen),
            time_text: jst_text(row.created_at),
            next: next_status(&row.kind, &row.status),
            can_cancel: can_cancel(&row.status),
            failed_jobs,
        });
    }

    let failed_print_jobs = match print_job_repository::list_failed(&pool, 20).await {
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
        Err(e) => return super::server_error("failed print jobs load failed", &e),
    };

    let open_calls = match staff_call_repository::list_open(&pool).await {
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

    render(StaffOrdersTemplate {
        asset_version: crate::asset_fingerprint().to_string(),
        staff_name: staff.display_name,
        nav: "orders",
        kind_options: options(
            vec![
                ("", "All kinds"),
                ("dine_in", "Dine-in"),
                ("takeout", "Takeout"),
            ],
            query.kind.as_deref().unwrap_or(""),
        ),
        status_options: options(
            vec![
                ("", "All statuses"),
                ("placed", "placed"),
                ("cooking", "cooking"),
                ("served", "served"),
                ("ready", "ready"),
                ("picked_up", "picked_up"),
                ("awaiting_payment", "awaiting_payment"),
                ("cancelled", "cancelled"),
            ],
            query.status.as_deref().unwrap_or(""),
        ),
        table_options,
        kind_value: query.kind.unwrap_or_default(),
        status_value: query.status.unwrap_or_default(),
        table_value: query
            .table_session
            .map(|id| id.to_string())
            .unwrap_or_default(),
        rows: views,
        page_error: query.error,
        failed_print_jobs,
        open_calls,
    })
}

/// Redirects back to the orders page, carrying an error when
/// the transition was refused.
fn back(error: Option<String>) -> Response {
    match error {
        Some(message) => {
            let encoded = urlencoding(&message);
            Redirect::to(&format!("/admin/orders?error={encoded}")).into_response()
        }
        None => Redirect::to("/admin/orders").into_response(),
    }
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
    CurrentStaff(staff): CurrentStaff,
    Path(id): Path<i64>,
    Form(form): Form<AdvanceForm>,
) -> Response {
    let order = match order_repository::find(&pool, id).await {
        Ok(Some(order)) => order,
        Ok(None) => return super::not_found(),
        Err(e) => return super::server_error("order load failed", &e),
    };
    let allowed = next_status(&order.kind, &order.status).map(|(status, _)| status);
    if allowed.as_deref() != Some(form.to.as_str()) {
        return back(Some(format!(
            "Order #{id} cannot move from {} to {}.",
            order.status, form.to
        )));
    }
    if let Err(e) = order_repository::set_status(&pool, id, &form.to, Some(staff.id)).await {
        return super::server_error("order advance failed", &e);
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
    back(None)
}

/// Cancels one order with a reason (audited). A cancellation
/// ticket is the kitchen's copy of this decision — Session 3
/// prints it from the audit trail's companion job (see the
/// print service); here the status and audit are the record.
pub async fn cancel(
    State(pool): State<PgPool>,
    CurrentStaff(staff): CurrentStaff,
    Path(id): Path<i64>,
    Form(form): Form<CancelForm>,
) -> Response {
    let reason = form.reason.trim();
    if reason.is_empty() {
        return back(Some("A cancellation needs a reason.".to_string()));
    }
    let order = match order_repository::find(&pool, id).await {
        Ok(Some(order)) => order,
        Ok(None) => return super::not_found(),
        Err(e) => return super::server_error("order load failed", &e),
    };
    if !can_cancel(&order.status) {
        return back(Some(format!(
            "Order #{id} in status {} cannot be cancelled.",
            order.status
        )));
    }
    if let Err(e) = order_repository::set_status(&pool, id, "cancelled", Some(staff.id)).await {
        return super::server_error("order cancel failed", &e);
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
    // Tell the kitchen on paper too: a cancellation ticket job
    // for every target the order originally printed to.
    if let Err(e) = crate::services::print_service::queue_cancellation_tickets(&pool, id).await {
        tracing::warn!("cancellation ticket queue failed for order {id}: {e}");
    }
    back(None)
}

/// Reprints one failed (or any) print job: a NEW job stamped
/// as a reprint, targeting the same printer. The old row is
/// never mutated (Session 3's rule).
pub async fn reprint(
    State(pool): State<PgPool>,
    CurrentStaff(staff): CurrentStaff,
    Path(job_id): Path<i64>,
) -> Response {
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
            back(None)
        }
        Err(crate::error::AppError::NotFound) => super::not_found(),
        Err(e) => super::server_error("reprint queue failed", &e),
    }
}

/// Resolves one staff call (a member is on their way) and
/// returns to the floor screen.
pub async fn resolve_call(
    State(pool): State<PgPool>,
    CurrentStaff(_staff): CurrentStaff,
    Path(id): Path<i64>,
) -> Response {
    match staff_call_repository::resolve(&pool, id).await {
        Ok(()) => Redirect::to("/admin/orders").into_response(),
        Err(e) => super::server_error("staff call resolve failed", &e),
    }
}
