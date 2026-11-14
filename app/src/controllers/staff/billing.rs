//! Staff billing (Session 5): the sessions awaiting
//! payment, the counter fallback (cash with tendered/change,
//! external card), and the unlock back to open.

use axum::Form;
use axum::extract::{Path, Query, State};
use axum::response::{IntoResponse, Redirect, Response};
use serde::Deserialize;
use sqlx::PgPool;

use crate::controllers::render;
use crate::pricing::display_price;
use crate::repositories::{table_repository, table_session_repository};
use crate::services::billing_service;
use crate::session::CurrentStaff;
use crate::views::staff::billing::{BillingDetailTemplate, BillingListTemplate, BillingRow};
use crate::views::staff::jst_text;

/// The list/detail query (an error carried over a redirect).
#[derive(Deserialize)]
pub struct BillingQuery {
    /// Page error text.
    pub error: Option<String>,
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

/// Redirects to a billing page, carrying an error when set.
fn back(path: &str, error: Option<String>) -> Response {
    match error {
        Some(message) => {
            Redirect::to(&format!("{path}?error={}", urlencoding(&message))).into_response()
        }
        None => Redirect::to(path).into_response(),
    }
}

/// GET /admin/billing — sessions with something to bill:
/// open ones with orders, bill_requested, and today's closed.
pub async fn list(
    State(pool): State<PgPool>,
    CurrentStaff(staff): CurrentStaff,
    Query(query): Query<BillingQuery>,
) -> Response {
    let sessions = match table_session_repository::list_billable(&pool).await {
        Ok(sessions) => sessions,
        Err(e) => return super::server_error("billing list load failed", &e),
    };
    let mut rows: Vec<BillingRow> = Vec::new();
    for session in sessions {
        let bill = match billing_service::compute_bill(&pool, session.id).await {
            Ok(bill) => bill,
            Err(e) => return super::server_error("bill load failed", &e),
        };
        if bill.total == 0 && session.status == "open" {
            continue;
        }
        let table_label = table_repository::find_table(&pool, session.table_id)
            .await
            .map(|t| t.map(|t| t.label).unwrap_or_default())
            .unwrap_or_default();
        rows.push(BillingRow {
            session_id: session.id,
            table_label,
            state: session.status.clone(),
            state_class: match session.status.as_str() {
                "bill_requested" => "pay-awaiting",
                "closed" => "pay-muted",
                _ => "",
            },
            total_text: display_price(bill.total),
            paid_text: display_price(bill.paid),
            remaining_text: display_price(bill.remaining),
            register_note: if session.register_pay_at.is_some() {
                "Paying at register".to_string()
            } else {
                String::new()
            },
        });
    }
    render(BillingListTemplate {
        asset_version: crate::asset_fingerprint().to_string(),
        staff_name: staff.display_name,
        nav: "billing",
        rows,
        page_error: query.error,
    })
}

/// GET /admin/billing/{id} — the detail with the counter
/// payment form.
pub async fn detail(
    State(pool): State<PgPool>,
    CurrentStaff(staff): CurrentStaff,
    Path(id): Path<i64>,
    Query(query): Query<BillingQuery>,
) -> Response {
    let session = match table_session_repository::find_by_id(&pool, id).await {
        Ok(Some(session)) => session,
        Ok(None) => return super::not_found(),
        Err(e) => return super::server_error("session load failed", &e),
    };
    let table_label = table_repository::find_table(&pool, session.table_id)
        .await
        .map(|t| t.map(|t| t.label).unwrap_or_default())
        .unwrap_or_default();
    let bill = match billing_service::compute_bill(&pool, id).await {
        Ok(bill) => bill,
        Err(e) => return super::server_error("bill load failed", &e),
    };
    let mut lines: Vec<String> = Vec::new();
    for order in &bill.orders {
        for line in &order.items {
            let mut text = format!(
                "#{} {} ×{} — {}",
                order.order.id,
                line.item.name,
                line.item.quantity,
                display_price(line.item.line_total_yen)
            );
            if !line.options.is_empty() {
                let options: Vec<String> = line
                    .options
                    .iter()
                    .map(|o| format!("{}: {}", o.option_name, o.value_name))
                    .collect();
                text.push_str(&format!(" ({})", options.join(" / ")));
            }
            lines.push(text);
        }
    }
    let register_text = match (session.register_pay_at, session.register_pay_amount_yen) {
        (Some(at), Some(amount)) => Some(format!(
            "Paying at register - {} due at the register (chosen {})",
            display_price(amount),
            jst_text(at)
        )),
        (Some(at), None) => Some(format!("Paying at register (chosen {})", jst_text(at))),
        _ => None,
    };
    render(BillingDetailTemplate {
        asset_version: crate::asset_fingerprint().to_string(),
        staff_name: staff.display_name,
        nav: "billing",
        session_id: id,
        table_label,
        state: session.status,
        lines,
        tax_rows: bill
            .tax_rows
            .iter()
            .map(|(rate, subtotal, tax)| {
                (
                    format!("{rate}%"),
                    display_price(*subtotal),
                    display_price(*tax),
                )
            })
            .collect(),
        total_text: display_price(bill.total),
        payments: bill
            .payments
            .iter()
            .map(|p| {
                (
                    p.method.clone(),
                    display_price(p.amount_yen),
                    p.status.clone(),
                    jst_text(p.created_at),
                )
            })
            .collect(),
        paid_text: display_price(bill.paid),
        remaining_text: display_price(bill.remaining),
        remaining_yen: bill.remaining,
        register_text,
        page_error: query.error,
    })
}

/// POST /admin/billing/{id}/start — staff starts billing for
/// a session that is still open (same freeze as the
/// customer's own request).
pub async fn start(
    State(pool): State<PgPool>,
    CurrentStaff(staff): CurrentStaff,
    Path(id): Path<i64>,
) -> Response {
    match billing_service::request_bill(&pool, id).await {
        Ok(()) => {
            super::audit(
                &pool,
                Some(staff.id),
                "billing.start",
                Some("table_session"),
                Some(id),
                None,
            )
            .await;
            back(&format!("/admin/billing/{id}"), None)
        }
        Err(crate::error::AppError::Conflict(message)) => {
            back(&format!("/admin/billing/{id}"), Some(message))
        }
        Err(e) => super::server_error("billing start failed", &e),
    }
}

/// The counter payment form.
#[derive(Deserialize)]
pub struct CounterPayForm {
    /// cash / card_external.
    pub method: String,
    /// Tendered amount for cash (yen).
    pub tendered_yen: Option<i64>,
}

/// POST /admin/billing/{id}/pay — records the counter
/// payment and closes the session.
pub async fn pay(
    State(pool): State<PgPool>,
    CurrentStaff(staff): CurrentStaff,
    Path(id): Path<i64>,
    Form(form): Form<CounterPayForm>,
) -> Response {
    match billing_service::record_counter_payment(&pool, id, &form.method, form.tendered_yen).await
    {
        Ok(payment) => {
            let detail = match payment.method.as_str() {
                "cash" => format!(
                    "cash {} tendered {} change {}",
                    payment.amount_yen,
                    payment.tendered_yen.unwrap_or_default(),
                    payment.change_yen.unwrap_or_default()
                ),
                _ => format!("card_external {}", payment.amount_yen),
            };
            super::audit(
                &pool,
                Some(staff.id),
                "billing.counter_payment",
                Some("table_session"),
                Some(id),
                Some(&detail),
            )
            .await;
            back(&format!("/admin/billing/{id}"), None)
        }
        Err(crate::error::AppError::Conflict(message)) => {
            back(&format!("/admin/billing/{id}"), Some(message))
        }
        Err(e) => super::server_error("counter payment failed", &e),
    }
}

/// POST /admin/billing/{id}/unlock — back to open.
pub async fn unlock(
    State(pool): State<PgPool>,
    CurrentStaff(staff): CurrentStaff,
    Path(id): Path<i64>,
) -> Response {
    match billing_service::unlock_bill(&pool, id).await {
        Ok(()) => {
            super::audit(
                &pool,
                Some(staff.id),
                "billing.unlock",
                Some("table_session"),
                Some(id),
                None,
            )
            .await;
            back(&format!("/admin/billing/{id}"), None)
        }
        Err(crate::error::AppError::Conflict(message)) => {
            back(&format!("/admin/billing/{id}"), Some(message))
        }
        Err(e) => super::server_error("billing unlock failed", &e),
    }
}
