//! Staff billing (Session 5): the sessions awaiting
//! payment, the counter fallback (cash with tendered/change,
//! external card), and the unlock back to open.

use axum::Form;
use axum::extract::{Path, Query, State};
use axum::response::{IntoResponse, Redirect, Response};
use serde::Deserialize;
use sqlx::PgPool;
use tower_sessions::Session;

use crate::controllers::render;
use crate::pricing::display_price;
use crate::repositories::{print_job_repository, table_repository, table_session_repository};
use crate::services::billing_service;
use crate::session::CurrentStaff;
use crate::views::staff::billing::{
    BillingDetailTemplate, BillingListTemplate, BillingRow, RefundLineView, RefundPaymentView,
};
use crate::views::staff::jst_text;

/// The list/detail query (an error carried over a redirect).
#[derive(Deserialize)]
pub struct BillingQuery {
    /// Page error text.
    pub error: Option<String>,
    /// Page notice text (a confirmation carried over a
    /// redirect, e.g. the change to hand back).
    pub notice: Option<String>,
    /// The list page (1-based; clamped by the pager).
    pub page: Option<i64>,
    /// "1" shows settled (closed) sessions too; they are
    /// hidden by default (HTMX build, audit section 3.7).
    pub settled: Option<String>,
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

/// Loads one session for a session-scoped handler and
/// refuses it when it belongs to another branch (W1):
/// cross-branch billing reads as absent.
#[allow(clippy::result_large_err)]
async fn guard_session(
    pool: &PgPool,
    http_session: &Session,
    staff: &crate::models::staff::StaffIdentity,
    id: i64,
) -> Result<crate::models::ordering::TableSession, Response> {
    let (branch_id, _b) = crate::session::branch_context(pool, http_session, staff).await;
    match table_session_repository::find_by_id(pool, id).await {
        Ok(Some(session)) if session.branch_id == branch_id => Ok(session),
        Ok(_) => Err(super::not_found()),
        Err(e) => Err(super::server_error("session load failed", &e)),
    }
}

/// GET /admin/billing — sessions with something to bill:
/// open ones with orders, bill_requested, and today's closed.
/// The surface's gate (W2): these screens require the
/// billing permission, read fresh from the account row
/// on every request — no grant: no page, no save. The
/// account screens' pattern (RP-02).
async fn gate(
    pool: &PgPool,
    session: &Session,
    staff: &crate::models::staff::StaffIdentity,
) -> Option<Response> {
    match crate::services::staff_auth::has_permission(
        pool,
        staff.id,
        crate::models::staff::PERMISSION_BILLING,
    )
    .await
    {
        Ok(true) => None,
        Ok(false) => Some(
            super::forbidden_in_shell(
                pool,
                session,
                staff,
                crate::models::staff::PERMISSION_BILLING,
                "billing",
                "Billing is not permitted",
                "Your staff account does not hold the billing permission, \
                 which these screens require. It can be granted by an account \
                 that holds the settings permission (Staff Accounts \u{2192} Edit \u{2192} Permissions).",
            )
            .await,
        ),
        Err(e) => Some(super::server_error("permission check failed", &e)),
    }
}

pub async fn list(
    State(pool): State<PgPool>,
    session: Session,
    CurrentStaff(staff): CurrentStaff,
    headers: axum::http::HeaderMap,
    Query(query): Query<BillingQuery>,
) -> Response {
    if let Some(response) = gate(&pool, &session, &staff).await {
        return response;
    }
    let hx = super::is_hx(&headers);
    match build_list(&pool, &session, &staff, &query).await {
        Ok(template) => {
            if hx {
                let crate::views::staff::billing::BillingListTemplate {
                    rows,
                    page_error,
                    pager,
                    show_settled,
                    settled_href,
                    ..
                } = template;
                super::fragment_response(super::fragment(
                    crate::views::staff::billing::BillingRowsTemplate {
                        rows,
                        page_error,
                        pager,
                        show_settled,
                        settled_href,
                    },
                ))
            } else {
                render(template)
            }
        }
        Err(response) => super::hx_full_redirect(response),
    }
}

/// The list page builder (the full page and the rows
/// fragment share it).
#[allow(clippy::result_large_err)]
async fn build_list(
    pool: &PgPool,
    session: &Session,
    staff: &crate::models::staff::StaffIdentity,
    query: &BillingQuery,
) -> Result<BillingListTemplate, Response> {
    let (branch_id, branches) = crate::session::branch_context(pool, session, staff).await;
    // One page of billable sessions (D5); the zero-bill
    // open sessions the list never showed are excluded in
    // the repository's WHERE now, so the pager counts what
    // it displays. Table labels load as one batch (D2).
    let show_settled = query.settled.as_deref() == Some("1");
    let per_page = crate::config::CONFIG.staff_per_page;
    let total = match table_session_repository::count_billable(pool, branch_id, show_settled).await
    {
        Ok(total) => total,
        Err(e) => return Err(super::server_error("billing count failed", &e)),
    };
    let (limit, offset) = crate::pagination::page_window(query.page.unwrap_or(1), total, per_page);
    let sessions = match table_session_repository::list_billable_paged(
        pool,
        branch_id,
        limit,
        offset,
        show_settled,
    )
    .await
    {
        Ok(sessions) => sessions,
        Err(e) => return Err(super::server_error("billing list load failed", &e)),
    };
    let table_ids: Vec<i64> = sessions.iter().map(|s| s.table_id).collect();
    let labels = match table_repository::labels_by_ids(pool, &table_ids).await {
        Ok(labels) => labels,
        Err(e) => return Err(super::server_error("billing labels load failed", &e)),
    };
    let pager = crate::pagination::pager(query.page.unwrap_or(1), total, per_page, |page| {
        if show_settled {
            format!("/admin/billing?page={page}&settled=1")
        } else {
            format!("/admin/billing?page={page}")
        }
    });
    let mut rows: Vec<BillingRow> = Vec::new();
    for session in sessions {
        let bill = match billing_service::compute_bill(pool, session.id).await {
            Ok(bill) => bill,
            Err(e) => return Err(super::server_error("bill load failed", &e)),
        };
        let table_label = labels.get(&session.table_id).cloned().unwrap_or_default();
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
            bill_requested: session.status == "bill_requested",
            elapsed_text: if session.status == "bill_requested" {
                let minutes = (chrono::Utc::now() - session.updated_at)
                    .num_minutes()
                    .max(0);
                Some(if minutes >= 60 {
                    format!("waiting {} h {:02}", minutes / 60, minutes % 60)
                } else {
                    format!("waiting {minutes} min")
                })
            } else {
                None
            },
        });
    }
    Ok(BillingListTemplate {
        asset_version: crate::asset_fingerprint().to_string(),
        text: crate::session::staff_text(session).await,
        can_counter_entry: staff.has_permission(crate::models::staff::PERMISSION_ORDER_UPDATE),
        can_settings: staff.has_permission(crate::models::staff::PERMISSION_SETTINGS),
        nav_access: crate::views::staff::NavAccess::from_identity(staff),
        staff_name: staff.display_name.clone(),
        nav: "billing",
        branch_id,
        branches,
        rows,
        page_error: query.error.clone(),
        pager,
        show_settled,
        settled_href: if show_settled {
            "/admin/billing".to_string()
        } else {
            "/admin/billing?settled=1".to_string()
        },
    })
}

/// GET /admin/billing/{id} — the detail with the counter
/// payment form.
pub async fn detail(
    State(pool): State<PgPool>,
    session: Session,
    CurrentStaff(staff): CurrentStaff,
    headers: axum::http::HeaderMap,
    Path(id): Path<i64>,
    Query(query): Query<BillingQuery>,
) -> Response {
    if let Some(response) = gate(&pool, &session, &staff).await {
        return response;
    }
    let hx = super::is_hx(&headers);
    match build_detail(&pool, &session, &staff, id, &query).await {
        Ok(template) => {
            if hx {
                super::fragment_response(super::fragment(
                    crate::views::staff::billing::BillingBodyTemplate::from_detail(&template),
                ))
            } else {
                render(template)
            }
        }
        Err(response) => super::hx_full_redirect(response),
    }
}

/// The detail page builder (the full page and the body
/// fragment share it).
#[allow(clippy::result_large_err)]
async fn build_detail(
    pool: &PgPool,
    session: &Session,
    staff: &crate::models::staff::StaffIdentity,
    id: i64,
    query: &BillingQuery,
) -> Result<BillingDetailTemplate, Response> {
    let (branch_id, branches) = crate::session::branch_context(pool, session, staff).await;
    let staff_text = crate::session::staff_text(session).await;
    let session = match guard_session(pool, session, staff, id).await {
        Ok(session) => session,
        Err(response) => return Err(response),
    };
    let table_label = table_repository::find_table(pool, session.table_id)
        .await
        .map(|t| t.map(|t| t.label).unwrap_or_default())
        .unwrap_or_default();
    let bill = match billing_service::compute_bill(pool, id).await {
        Ok(bill) => bill,
        Err(e) => return Err(super::server_error("bill load failed", &e)),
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
    // The refund panel (design section 2.3): per-payment
    // refundable remainders — KOMOJU rows render disabled
    // with the guard's reason — the returnable lines with
    // their not-yet-returned quantities, and the history.
    let session_refunds =
        match crate::repositories::refund_repository::list_for_session(pool, id).await {
            Ok(refunds) => refunds,
            Err(e) => return Err(super::server_error("refund load failed", &e)),
        };
    let mut returned_qty: std::collections::HashMap<i64, i64> = std::collections::HashMap::new();
    for refund in &session_refunds {
        match crate::repositories::refund_repository::list_items(pool, refund.id).await {
            Ok(items) => {
                for item in items {
                    *returned_qty.entry(item.order_item_id).or_default() +=
                        i64::from(item.quantity);
                }
            }
            Err(e) => return Err(super::server_error("refund items load failed", &e)),
        }
    }
    let mut refund_payments: Vec<RefundPaymentView> = Vec::new();
    for payment in &bill.payments {
        let remainder =
            match crate::services::refund_service::refundable_remainder(pool, payment.id).await {
                Ok(remainder) => remainder,
                Err(e) => return Err(super::server_error("refundable load failed", &e)),
            };
        let disabled_reason = if payment.method == "komoju" {
            Some(crate::services::refund_service::KOMOJU_REFUND_MESSAGE.to_string())
        } else if payment.status != "captured" {
            Some("Only captured payments can be refunded.".to_string())
        } else if remainder <= 0 {
            Some("Fully refunded.".to_string())
        } else {
            None
        };
        refund_payments.push(RefundPaymentView {
            id: payment.id,
            method: payment.method.clone(),
            amount_text: display_price(payment.amount_yen),
            remainder_text: display_price(remainder),
            refundable: disabled_reason.is_none(),
            disabled_reason,
        });
    }
    let mut refund_lines: Vec<RefundLineView> = Vec::new();
    for order in &bill.orders {
        for line in &order.items {
            let already = returned_qty.get(&line.item.id).copied().unwrap_or(0);
            let max_quantity = line.item.quantity - already as i32;
            if max_quantity > 0 {
                refund_lines.push(RefundLineView {
                    order_item_id: line.item.id,
                    text: format!(
                        "#{} {} ×{} — {}",
                        order.order.id,
                        line.item.name,
                        line.item.quantity,
                        display_price(line.item.line_total_yen)
                    ),
                    max_quantity,
                });
            }
        }
    }
    let can_discount = staff.has_permission(crate::models::staff::PERMISSION_ORDER_UPDATE)
        && matches!(session.status.as_str(), "open" | "bill_requested");
    let bill_discount_text = if bill.discount_total > 0 {
        Some(format!(
            "Bill discount: {} {} -> {}",
            bill.bill_discount_kind.clone().unwrap_or_default(),
            bill.bill_discount_value.unwrap_or_default(),
            display_price(bill.discount_total)
        ))
    } else {
        None
    };
    Ok(BillingDetailTemplate {
        asset_version: crate::asset_fingerprint().to_string(),
        text: staff_text,
        can_counter_entry: staff.has_permission(crate::models::staff::PERMISSION_ORDER_UPDATE),
        can_settings: staff.has_permission(crate::models::staff::PERMISSION_SETTINGS),
        nav_access: crate::views::staff::NavAccess::from_identity(staff),
        staff_name: staff.display_name.clone(),
        nav: "billing",
        branch_id,
        branches,
        session_id: id,
        table_label,
        state: session.status.clone(),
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
                // Cash payments carry the tendered amount
                // (and the change, when there is any) as a
                // sub-line, so the change stays visible on
                // the page after the moment has passed.
                let detail = p.tendered_yen.map(|tendered| {
                    let mut text = format!("Tendered {}", display_price(tendered));
                    if let Some(change) = p.change_yen.filter(|change| *change > 0) {
                        text += &format!(" · Change {}", display_price(change));
                    }
                    text
                });
                (
                    p.method.clone(),
                    display_price(p.amount_yen),
                    p.status.clone(),
                    jst_text(p.created_at),
                    detail,
                )
            })
            .collect(),
        paid_text: display_price(bill.paid),
        tendered_text: match bill
            .payments
            .iter()
            .filter(|p| p.status == "captured")
            .filter_map(|p| p.tendered_yen)
            .sum::<i64>()
        {
            0 => None,
            sum => Some(display_price(sum)),
        },
        change_text: match bill
            .payments
            .iter()
            .filter(|p| p.status == "captured")
            .filter_map(|p| p.change_yen)
            .sum::<i64>()
        {
            0 => None,
            sum => Some(display_price(sum)),
        },
        remaining_text: display_price(bill.remaining),
        remaining_yen: bill.remaining,
        collect_text: display_price(collect_yen(&bill)),
        collect_yen: collect_yen(&bill),
        pending_text: pending_note(&bill),
        register_text,
        page_error: query.error.clone(),
        page_notice: query.notice.clone(),
        receipt_job_id: match print_job_repository::find_latest_receipt_for_session(pool, id).await
        {
            Ok(job) => job.map(|job| job.id),
            Err(e) => return Err(super::server_error("receipt job load failed", &e)),
        },
        can_refund: staff.has_permission(crate::models::staff::PERMISSION_REGISTER_ADMIN),
        session_voided: session.voided_at.is_some(),
        refund_payments,
        refund_lines,
        refunds: session_refunds
            .iter()
            .map(|refund| {
                (
                    refund.kind.clone(),
                    display_price(refund.amount_yen),
                    refund.reason.clone(),
                    jst_text(refund.created_at),
                )
            })
            .collect(),
        can_discount,
        bill_discount_text,
        discount_kind: bill.bill_discount_kind.clone().unwrap_or_default(),
        discount_value: bill
            .bill_discount_value
            .map(|value| value.to_string())
            .unwrap_or_default(),
        discount_label: bill.bill_discount_label.clone().unwrap_or_default(),
    })
}

/// POST /admin/billing/{id}/reprint-receipt — re-queues the
/// closed session's receipt at the counter printer (RP-01):
/// the customer who asks for another copy after settlement
/// no longer needs the orders board's failed-jobs panel.
pub async fn reprint_receipt(
    State(pool): State<PgPool>,
    session: Session,
    CurrentStaff(staff): CurrentStaff,
    Path(id): Path<i64>,
) -> Response {
    if let Some(response) = gate(&pool, &session, &staff).await {
        return response;
    }
    let session = match guard_session(&pool, &session, &staff, id).await {
        Ok(session) => session,
        Err(response) => return response,
    };
    if session.status != "closed" {
        return back(
            &format!("/admin/billing/{id}"),
            Some("The receipt can be reprinted once the session is closed.".to_string()),
        );
    }
    let job = match print_job_repository::find_latest_receipt_for_session(&pool, id).await {
        Ok(Some(job)) => job,
        Ok(None) => {
            return back(
                &format!("/admin/billing/{id}"),
                Some("No receipt was printed for this session.".to_string()),
            );
        }
        Err(e) => return super::server_error("receipt job load failed", &e),
    };
    match crate::services::print_service::queue_reprint(&pool, job.id).await {
        Ok(new_id) => {
            super::audit(
                &pool,
                Some(staff.id),
                "print.reprint",
                Some("print_job"),
                Some(new_id),
                Some(&format!("reprint of job #{}", job.id)),
            )
            .await;
            Redirect::to(&format!(
                "/admin/billing/{id}?notice={}",
                urlencoding("Receipt reprint queued at the counter printer.")
            ))
            .into_response()
        }
        Err(e) => super::server_error("receipt reprint queue failed", &e),
    }
}

/// POST /admin/billing/{id}/start — staff starts billing for
/// a session that is still open (same freeze as the
/// customer's own request).
pub async fn start(
    State(pool): State<PgPool>,
    session: Session,
    CurrentStaff(staff): CurrentStaff,
    Path(id): Path<i64>,
) -> Response {
    if let Some(response) = gate(&pool, &session, &staff).await {
        return response;
    }
    if let Err(response) = guard_session(&pool, &session, &staff, id).await {
        return response;
    }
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

/// The HX answer for the detail page's in-place actions
/// (pay, discount): the rebuilt bill body plus an
/// out-of-band flash line. Falls back to the full-page
/// redirect conversion when the rebuild itself fails.
async fn bill_body_answer(
    pool: &PgPool,
    session: &Session,
    staff: &crate::models::staff::StaffIdentity,
    id: i64,
    flash: Option<String>,
    is_error: bool,
) -> Response {
    let query = BillingQuery {
        error: None,
        notice: None,
        page: None,
        settled: None,
    };
    match build_detail(pool, session, staff, id, &query).await {
        Ok(template) => {
            let mut html = super::fragment(
                crate::views::staff::billing::BillingBodyTemplate::from_detail(&template),
            );
            if let Some(message) = flash {
                html.push_str(&format!(
                    "<div id=\"hx-flash\" hx-swap-oob=\"true\"><p class=\"{}\">{}</p></div>",
                    if is_error {
                        "form-error"
                    } else {
                        "admin-flash"
                    },
                    super::escape_html_text(&message)
                ));
            }
            super::fragment_response(html)
        }
        Err(response) => super::hx_full_redirect(response),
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
    session: Session,
    CurrentStaff(staff): CurrentStaff,
    headers: axum::http::HeaderMap,
    Path(id): Path<i64>,
    Form(form): Form<CounterPayForm>,
) -> Response {
    let hx = super::is_hx(&headers);
    if let Some(response) = gate(&pool, &session, &staff).await {
        return response;
    }
    if let Err(response) = guard_session(&pool, &session, &staff, id).await {
        return response;
    }
    match billing_service::record_counter_payment(&pool, id, &form.method, form.tendered_yen).await
    {
        Ok(outcome) => {
            // A cash payment with change earns a notice on
            // the reloaded page: the change is the one
            // number staff must act on while they still
            // hold the money the customer handed them.
            let notice = match &outcome.payment {
                Some(payment) if payment.method == "cash" => payment
                    .change_yen
                    .filter(|change| *change > 0)
                    .map(|change| {
                        format!(
                            "Cash payment recorded. Change to return: {}",
                            display_price(change)
                        )
                    }),
                _ => None,
            };
            match outcome.payment {
                Some(payment) => {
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
                }
                None => {
                    // A zero-yen bill closed with no payment
                    // row (M8): the audit action names it.
                    super::audit(
                        &pool,
                        Some(staff.id),
                        "billing.zero_close",
                        Some("table_session"),
                        Some(id),
                        None,
                    )
                    .await;
                }
            }
            if hx {
                let flash = notice.or_else(|| Some("Payment recorded.".to_string()));
                return bill_body_answer(&pool, &session, &staff, id, flash, false).await;
            }
            match notice {
                Some(message) => Redirect::to(&format!(
                    "/admin/billing/{id}?notice={}",
                    urlencoding(&message)
                ))
                .into_response(),
                None => back(&format!("/admin/billing/{id}"), None),
            }
        }
        Err(crate::error::AppError::Conflict(message)) => {
            if hx {
                bill_body_answer(&pool, &session, &staff, id, Some(message), true).await
            } else {
                back(&format!("/admin/billing/{id}"), Some(message))
            }
        }
        Err(e) => super::server_error("counter payment failed", &e),
    }
}

/// POST /admin/billing/{id}/unlock — back to open.
pub async fn unlock(
    State(pool): State<PgPool>,
    session: Session,
    CurrentStaff(staff): CurrentStaff,
    Path(id): Path<i64>,
) -> Response {
    if let Err(response) = guard_session(&pool, &session, &staff, id).await {
        return response;
    }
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

/// What the counter would record right now (M3): the
/// remaining balance minus what live phone payments
/// already cover. Never negative.
fn collect_yen(bill: &billing_service::Bill) -> i64 {
    let pending: i64 = bill
        .payments
        .iter()
        .filter(|p| p.status == "pending")
        .map(|p| p.amount_yen)
        .sum();
    (bill.remaining - pending).max(0)
}

/// The in-flight phone payment note for the detail page,
/// when one exists.
fn pending_note(bill: &billing_service::Bill) -> Option<String> {
    let pending: i64 = bill
        .payments
        .iter()
        .filter(|p| p.status == "pending")
        .map(|p| p.amount_yen)
        .sum();
    if pending > 0 {
        Some(format!(
            "{} is being paid by phone — the counter records only the uncovered part.",
            display_price(pending)
        ))
    } else {
        None
    }
}

/// The bill discount form (design sections 3.2/3.5).
#[derive(Deserialize)]
pub struct DiscountForm {
    /// 'yen', 'percent', or empty to clear.
    pub kind: Option<String>,
    /// The entered value (yen or whole percent).
    pub value: Option<i64>,
    /// The receipt label.
    pub label: Option<String>,
}

/// The register_admin gate for the refund actions.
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

/// POST /admin/billing/{id}/discount — sets or clears the
/// session's bill discount (order_update gate). On a
/// bill_requested session with no payments, the billing
/// service re-freezes with the discount; after a payment
/// exists it refuses with the unlock-first explanation.
pub async fn discount(
    State(pool): State<PgPool>,
    session: Session,
    CurrentStaff(staff): CurrentStaff,
    headers: axum::http::HeaderMap,
    Path(id): Path<i64>,
    Form(form): Form<DiscountForm>,
) -> Response {
    let hx = super::is_hx(&headers);
    if let Err(response) = guard_session(&pool, &session, &staff, id).await {
        return response;
    }
    let permitted = crate::services::staff_auth::has_permission(
        &pool,
        staff.id,
        crate::models::staff::PERMISSION_ORDER_UPDATE,
    )
    .await;
    match permitted {
        Ok(true) => {}
        Ok(false) => {
            let message = "Discounts need the counter order entry permission.".to_string();
            if hx {
                return bill_body_answer(&pool, &session, &staff, id, Some(message), true).await;
            }
            return back(&format!("/admin/billing/{id}"), Some(message));
        }
        Err(e) => return super::server_error("permission check failed", &e),
    }
    let kind = form
        .kind
        .as_deref()
        .map(str::trim)
        .filter(|kind| !kind.is_empty());
    let input = kind.map(|kind| billing_service::BillDiscountInput {
        kind: kind.to_string(),
        value: form.value.unwrap_or(0),
        label: form
            .label
            .as_deref()
            .map(str::trim)
            .filter(|label| !label.is_empty())
            .map(str::to_string),
    });
    match billing_service::set_session_bill_discount(&pool, id, input.as_ref(), staff.id).await {
        Ok(resolved) => {
            super::audit(
                &pool,
                Some(staff.id),
                "billing.discount",
                Some("table_session"),
                Some(id),
                Some(&match &input {
                    Some(input) => format!("{} {} -> {} yen", input.kind, input.value, resolved),
                    None => "discount cleared".to_string(),
                }),
            )
            .await;
            if hx {
                bill_body_answer(
                    &pool,
                    &session,
                    &staff,
                    id,
                    Some("Discount saved.".to_string()),
                    false,
                )
                .await
            } else {
                back(&format!("/admin/billing/{id}"), None)
            }
        }
        Err(crate::error::AppError::Conflict(message)) => {
            if hx {
                bill_body_answer(&pool, &session, &staff, id, Some(message), true).await
            } else {
                back(&format!("/admin/billing/{id}"), Some(message))
            }
        }
        Err(e) => super::server_error("billing discount failed", &e),
    }
}

/// The whole-bill void form.
#[derive(Deserialize)]
pub struct VoidBillForm {
    /// Why the bill is voided (required).
    pub reason: String,
}

/// POST /admin/billing/{id}/void — voids the session's
/// bill (register_admin): full-remainder void refunds on
/// every refundable payment, the session stamped voided
/// and its orders moved to voided.
pub async fn void_bill(
    State(pool): State<PgPool>,
    session: Session,
    CurrentStaff(staff): CurrentStaff,
    Path(id): Path<i64>,
    Form(form): Form<VoidBillForm>,
) -> Response {
    if let Err(response) = guard_session(&pool, &session, &staff, id).await {
        return response;
    }
    if let Err(message) = refund_gate(&pool, staff.id).await {
        return back(&format!("/admin/billing/{id}"), Some(message));
    }
    match crate::services::refund_service::void_bill(
        &pool,
        staff.id,
        crate::services::refund_service::RefundOwner::Session(id),
        &form.reason,
    )
    .await
    {
        Ok(refund_ids) => {
            super::audit(
                &pool,
                Some(staff.id),
                "refund.void",
                Some("table_session"),
                Some(id),
                Some(&format!(
                    "{} ({} refund(s))",
                    form.reason.trim(),
                    refund_ids.len()
                )),
            )
            .await;
            back(&format!("/admin/billing/{id}"), None)
        }
        Err(crate::error::AppError::Conflict(message)) => {
            back(&format!("/admin/billing/{id}"), Some(message))
        }
        Err(crate::error::AppError::NotFound) => super::not_found(),
        Err(e) => super::server_error("billing void failed", &e),
    }
}

/// POST /admin/billing/{id}/refund — an item return
/// against one of the session's payments
/// (register_admin). The form carries payment_id,
/// reason, and qty_{order_item_id} fields.
pub async fn refund(
    State(pool): State<PgPool>,
    session: Session,
    CurrentStaff(staff): CurrentStaff,
    Path(id): Path<i64>,
    Form(form): Form<std::collections::HashMap<String, String>>,
) -> Response {
    if let Err(response) = guard_session(&pool, &session, &staff, id).await {
        return response;
    }
    if let Err(message) = refund_gate(&pool, staff.id).await {
        return back(&format!("/admin/billing/{id}"), Some(message));
    }
    let Some(payment_id) = form
        .get("payment_id")
        .and_then(|value| value.parse::<i64>().ok())
    else {
        return back(
            &format!("/admin/billing/{id}"),
            Some("Choose the payment the money goes back through.".to_string()),
        );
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
                Some("table_session"),
                Some(id),
                Some(&format!("refund #{refund_id}: {}", reason.trim())),
            )
            .await;
            back(&format!("/admin/billing/{id}"), None)
        }
        Err(crate::error::AppError::Conflict(message)) => {
            back(&format!("/admin/billing/{id}"), Some(message))
        }
        Err(crate::error::AppError::NotFound) => super::not_found(),
        Err(e) => super::server_error("billing refund failed", &e),
    }
}
