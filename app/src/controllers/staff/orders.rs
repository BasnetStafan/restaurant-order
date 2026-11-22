//! Staff orders (floor) page: today's orders with filters,
//! status advance and cancel. The transitions are the spec's
//! state machine; anything else is refused with a page error.

use axum::Form;
use axum::extract::{Path, Query, State};
use axum::response::{IntoResponse, Redirect, Response};
use serde::Deserialize;
use sqlx::PgPool;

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
    FailedPrintRow, InFlightPrintRow, OpenCallView, PaymentAlertRow, StaffOrderRowView,
    StaffOrdersTemplate,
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
    /// The board's kind filter, carried home (U7).
    pub f_kind: Option<String>,
    /// The board's status filter, carried home (U7).
    pub f_status: Option<String>,
    /// The board's table filter, carried home (U7).
    pub f_table: Option<String>,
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
}

impl BoardReturn {
    /// The board URL carrying these filters (and an error
    /// when given).
    fn url(&self, error: Option<&str>) -> String {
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

/// The orders page.
pub async fn list(
    State(pool): State<PgPool>,
    CurrentStaff(staff): CurrentStaff,
    Query(mut query): Query<ListQuery>,
) -> Response {
    // The filter form's "All" options submit empty strings;
    // unset filters must reach the repository as None, not
    // as values that match nothing (NEW-BTN-2).
    query.kind = non_empty_filter(query.kind);
    query.status = non_empty_filter(query.status);

    // The table filter options come from one DISTINCT query
    // (D3): a table with no orders today is not a useful
    // filter, and the full list no longer loads twice.
    let table_pairs = match order_repository::list_today_table_options(&pool).await {
        Ok(pairs) => pairs,
        Err(e) => return super::server_error("orders load failed", &e),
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
        &pool,
        query.kind.as_deref(),
        query.status.as_deref(),
        query.table_session,
    )
    .await
    {
        Ok(total) => total,
        Err(e) => return super::server_error("orders count failed", &e),
    };
    let (limit, offset) = crate::pagination::page_window(query.page.unwrap_or(1), total, per_page);
    let rows = match order_repository::list_today_paged(
        &pool,
        query.kind.as_deref(),
        query.status.as_deref(),
        query.table_session,
        limit,
        offset,
    )
    .await
    {
        Ok(rows) => rows,
        Err(e) => return super::server_error("orders load failed", &e),
    };
    let order_ids: Vec<i64> = rows.iter().map(|row| row.id).collect();
    let mut failed_by_order: std::collections::HashMap<i64, Vec<i64>> =
        std::collections::HashMap::new();
    match print_job_repository::failed_ids_for_orders(&pool, &order_ids).await {
        Ok(pairs) => {
            for (order_id, job_id) in pairs {
                failed_by_order.entry(order_id).or_default().push(job_id);
            }
        }
        Err(e) => return super::server_error("failed print jobs load failed", &e),
    }
    let pager = crate::pagination::pager(query.page.unwrap_or(1), total, per_page, |page| {
        orders_href(&query, page)
    });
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
            status_class: match row.status.as_str() {
                "cancelled" => "status-cancelled",
                "served" | "picked_up" => "status-delivered",
                _ => "",
            },
            total_text: display_price(row.total_yen),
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

    let inflight_print_jobs = match print_job_repository::list_in_flight(&pool, 20).await {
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
        Err(e) => return super::server_error("in-flight print jobs load failed", &e),
    };

    let payment_alerts = match payment_alert_repository::list_open(&pool, 20).await {
        Ok(alerts) => {
            let mut rows = Vec::new();
            for alert in alerts {
                let payment_text = match payment_repository::find(&pool, alert.payment_id).await {
                    Ok(Some(payment)) => format!(
                        "#{} · {} · {}",
                        payment.id,
                        payment.method,
                        display_price(payment.amount_yen)
                    ),
                    _ => format!("#{}", alert.payment_id),
                };
                rows.push(PaymentAlertRow {
                    id: alert.id,
                    payment_text,
                    reason_text: match alert.reason.as_str() {
                        "amount_mismatch" => "Amount mismatch".to_string(),
                        "binding_mismatch" => {
                            "Capture reported for a different payment".to_string()
                        }
                        "capture_after_cancel" => "Capture after cancellation".to_string(),
                        "capture_on_failed_payment" => "Capture on a failed payment".to_string(),
                        other => other.to_string(),
                    },
                    detail: alert.detail,
                    time_text: jst_text(alert.created_at),
                });
            }
            rows
        }
        Err(e) => return super::server_error("payment alerts load failed", &e),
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
        can_counter_entry: staff.has_permission(crate::models::staff::PERMISSION_ORDER_UPDATE),
        can_settings: staff.has_permission(crate::models::staff::PERMISSION_SETTINGS),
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
        pager,
        payment_alerts,
        failed_print_jobs,
        inflight_print_jobs,
        open_calls,
    })
}

/// Redirects back to the orders page, carrying an error when
/// the transition was refused.
fn back(error: Option<String>, ret: &BoardReturn) -> Response {
    Redirect::to(&ret.url(error.as_deref())).into_response()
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
    CurrentStaff(staff): CurrentStaff,
    Path(id): Path<i64>,
    Form(form): Form<AdvanceForm>,
) -> Response {
    let ret = BoardReturn {
        f_kind: form.f_kind.clone(),
        f_status: form.f_status.clone(),
        f_table: form.f_table.clone(),
    };
    let order = match order_repository::find(&pool, id).await {
        Ok(Some(order)) => order,
        Ok(None) => return super::not_found(),
        Err(e) => return super::server_error("order load failed", &e),
    };
    let allowed = next_status(&order.kind, &order.status).map(|(status, _)| status);
    if allowed.as_deref() != Some(form.to.as_str()) {
        return back(
            Some(format!(
                "Order #{id} cannot move from {} to {}.",
                order.status, form.to
            )),
            &ret,
        );
    }
    // Conditional on the status just read (M9): if another
    // action moved the order first, this one is refused
    // instead of overwriting it.
    match order_repository::set_status(&pool, id, &order.status, &form.to, Some(staff.id)).await {
        Ok(true) => {}
        Ok(false) => {
            return back(
                Some(format!(
                    "Order #{id} has already moved from {}; reload the board.",
                    order.status
                )),
                &ret,
            );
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
    back(None, &ret)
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
    let ret = BoardReturn {
        f_kind: form.f_kind.clone(),
        f_status: form.f_status.clone(),
        f_table: form.f_table.clone(),
    };
    let reason = form.reason.trim();
    if reason.is_empty() {
        return back(Some("A cancellation needs a reason.".to_string()), &ret);
    }
    let order = match order_repository::find(&pool, id).await {
        Ok(Some(order)) => order,
        Ok(None) => return super::not_found(),
        Err(e) => return super::server_error("order load failed", &e),
    };
    if !can_cancel(&order.status) {
        return back(
            Some(format!(
                "Order #{id} in status {} cannot be cancelled.",
                order.status
            )),
            &ret,
        );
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
        // Tell the kitchen on paper too, in the same
        // transaction: a cancellation ticket job for every
        // target the order originally printed to.
        crate::services::print_service::queue_cancellation_tickets_in_tx(
            &mut tx,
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
                Some(format!(
                    "Order #{id} is on a frozen bill; unlock the bill before cancelling it."
                )),
                &ret,
            );
        }
        Ok(CancelOutcome::Closed) => {
            return back(
                Some(format!(
                    "Order #{id} is on a closed bill and can no longer be cancelled."
                )),
                &ret,
            );
        }
        Ok(CancelOutcome::AlreadyMoved) => {
            return back(
                Some(format!(
                    "Order #{id} has already moved from {}; reload the board.",
                    order.status
                )),
                &ret,
            );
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
    back(None, &ret)
}

/// Reprints one failed (or any) print job: a NEW job stamped
/// as a reprint, targeting the same printer. The old row is
/// never mutated (Session 3's rule).
pub async fn reprint(
    State(pool): State<PgPool>,
    CurrentStaff(staff): CurrentStaff,
    Path(job_id): Path<i64>,
    Form(ret): Form<BoardReturn>,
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
            back(None, &ret)
        }
        Err(crate::error::AppError::NotFound) => super::not_found(),
        Err(e) => super::server_error("reprint queue failed", &e),
    }
}

/// Resolves one staff call (a member is on their way) and
/// returns to the floor screen.
pub async fn resolve_call(
    State(pool): State<PgPool>,
    CurrentStaff(staff): CurrentStaff,
    Path(id): Path<i64>,
    Form(ret): Form<BoardReturn>,
) -> Response {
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
            Redirect::to(&ret.url(None)).into_response()
        }
        Err(e) => super::server_error("staff call resolve failed", &e),
    }
}

/// Resolves one payment alert (M7): staff have checked the
/// payment with the provider (and refunded there if the
/// money was taken); the resolution is audited.
pub async fn resolve_payment_alert(
    State(pool): State<PgPool>,
    CurrentStaff(staff): CurrentStaff,
    Path(id): Path<i64>,
    Form(ret): Form<BoardReturn>,
) -> Response {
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
            Redirect::to(&ret.url(None)).into_response()
        }
        Err(e) => super::server_error("payment alert resolve failed", &e),
    }
}
