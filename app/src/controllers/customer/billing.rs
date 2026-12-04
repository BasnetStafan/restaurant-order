//! The customer bill page (Session 5): the itemised bill
//! with the per-rate tax breakdown, the bill request that
//! freezes ordering, phone payment via KOMOJU (split
//! payments allowed), and the return re-check.
//!
//! Unlike the ordering pages, this page keeps working after
//! the session closes — the customer who just paid should
//! see the completion, not a refusal.

use axum::Form;
use axum::extract::{Query, State};
use axum::response::{IntoResponse, Redirect, Response};
use serde::Deserialize;
use sqlx::PgPool;
use tower_sessions::Session;

use crate::controllers::customer::{
    binding_token_current, customer_chrome, error_response_chrome, is_en, set_flash_message,
    take_flash_message,
};
use crate::controllers::render;
use crate::customer_text::{status_label, texts};
use crate::error::AppError;
use crate::messages::{CUSTOMER_NO_TABLE_SESSION_MESSAGE, CUSTOMER_PAYMENT_INCOMPLETE_MESSAGE};
use crate::pricing::display_price;
use crate::repositories::cart_repository::{self, CartOwner};
use crate::repositories::{payment_repository, table_repository, table_session_repository};
use crate::services::billing_service::{self, CaptureOutcome};
use crate::session::SESSION_TABLE_SESSION_ID;
use crate::views::customer::billing::{
    BillLineView, BillOrderView, BillTemplate, CustomerBillBodyTemplate, PaymentView,
};

/// The bill context: like the ordering context, but a closed
/// session still resolves (the completion view).
struct BillContext {
    table_label: String,
    session_id: i64,
    status: String,
    /// The pay-at-the-register intent, once chosen.
    register_pay_at: Option<chrono::DateTime<chrono::Utc>>,
}

async fn bill_context(pool: &PgPool, session: &Session) -> Option<BillContext> {
    let ts_id = session
        .get::<i64>(SESSION_TABLE_SESSION_ID)
        .await
        .ok()
        .flatten()?;
    let table_session = table_session_repository::find_by_id(pool, ts_id)
        .await
        .ok()
        .flatten()?;
    let table = table_repository::find_table(pool, table_session.table_id)
        .await
        .ok()
        .flatten()?;
    // The token and active checks DO apply here (RP-06):
    // the binding is the phone's only credential, so a
    // regenerated token or a deactivated table ends even
    // the completion view. Only the closed-session refusal
    // is waived, per this page's contract above.
    if !table.is_active {
        return None;
    }
    if !binding_token_current(pool, session, table.id).await {
        return None;
    }
    Some(BillContext {
        table_label: table.label,
        session_id: table_session.id,
        status: table_session.status,
        register_pay_at: table_session.register_pay_at,
    })
}

/// A generic 500 page (customer-facing, Japanese).
fn server_error(context: &str, error: &AppError, en: bool) -> Response {
    tracing::error!("{context}: {error}");
    super::error_response(
        crate::messages::CUSTOMER_SERVER_ERROR_MESSAGE.to_string(),
        en,
        axum::http::StatusCode::INTERNAL_SERVER_ERROR,
    )
}

/// Redirects to the bill page carrying a one-shot flash
/// notice. The notice travels in the session, never in the
/// URL: a hand-typed ?message= would render arbitrary text
/// on the bill page as if it came from the shop.
async fn bill_redirect(session: &Session, message: &str) -> Response {
    set_flash_message(session, message.to_string()).await;
    Redirect::to("/bill").into_response()
}

/// GET /bill.
pub async fn bill_page(
    State(pool): State<PgPool>,
    session: Session,
    headers: axum::http::HeaderMap,
) -> Response {
    let hx = super::is_hx(&headers);
    let Some(ctx) = bill_context(&pool, &session).await else {
        if hx {
            // A refresh poll whose binding is gone: send
            // the browser to the full page, which renders
            // the proper refusal, instead of swapping a
            // whole page into the bill region.
            return super::hx_navigate("/bill");
        }
        return error_response_chrome(
            &pool,
            CUSTOMER_NO_TABLE_SESSION_MESSAGE.to_string(),
            is_en(&session).await,
            axum::http::StatusCode::OK,
        )
        .await;
    };
    if hx {
        // The periodic refresh (the verification build):
        // rebuild the bill body as a fragment. The
        // one-shot flash is NOT consumed here; a full
        // load still delivers it.
        return match build_bill(&pool, &session, &ctx, None).await {
            Ok(template) => super::fragment_response(super::fragment(
                CustomerBillBodyTemplate::from_page(&template),
            )),
            Err(response) => response,
        };
    }
    let message = take_flash_message(&session).await;
    render_bill(&pool, &session, &ctx, message).await
}

/// Renders the bill page for the session's current state.
#[allow(clippy::result_large_err)]
async fn build_bill(
    pool: &PgPool,
    session: &Session,
    ctx: &BillContext,
    message: Option<String>,
) -> Result<BillTemplate, Response> {
    let en = is_en(session).await;
    let bill = match billing_service::compute_bill(pool, ctx.session_id).await {
        Ok(bill) => bill,
        Err(e) => return Err(server_error("bill load failed", &e, en)),
    };
    let cart_count = cart_repository::list_lines(pool, &CartOwner::TableSession(ctx.session_id))
        .await
        .map(|lines| crate::services::ordering_service::cart_totals(&lines).0)
        .unwrap_or(0);
    let orders: Vec<BillOrderView> = bill
        .orders
        .iter()
        .map(|order| BillOrderView {
            id: order.order.id,
            status_label: status_label(&order.order.status, en).to_string(),
            lines: order
                .items
                .iter()
                .map(|line| BillLineView {
                    name: line.item.name.clone(),
                    options_text: line
                        .options
                        .iter()
                        .map(|o| format!("{}: {}", o.option_name, o.value_name))
                        .collect::<Vec<_>>()
                        .join(" / "),
                    quantity: line.item.quantity,
                    line_total_text: display_price(
                        line.item.line_total_yen + line.item.discount_yen,
                    ),
                    discount_text: if line.item.discount_yen > 0 {
                        Some(match line.item.discount_kind.as_deref() {
                            Some("percent") => {
                                if en {
                                    format!(
                                        "Discount ({}%) -{}",
                                        line.item.discount_value.unwrap_or_default(),
                                        display_price(line.item.discount_yen)
                                    )
                                } else {
                                    format!(
                                        "割引({}%) −{}",
                                        line.item.discount_value.unwrap_or_default(),
                                        display_price(line.item.discount_yen)
                                    )
                                }
                            }
                            _ => {
                                if en {
                                    format!("Discount -{}", display_price(line.item.discount_yen))
                                } else {
                                    format!("値引き −{}", display_price(line.item.discount_yen))
                                }
                            }
                        })
                    } else {
                        None
                    },
                })
                .collect(),
            total_text: display_price(order.order.total_yen),
        })
        .collect();
    let payments: Vec<PaymentView> = bill
        .payments
        .iter()
        .map(|payment| PaymentView {
            method_label: match payment.method.as_str() {
                "komoju" => {
                    if en {
                        "Online payment"
                    } else {
                        "オンライン決済"
                    }
                }
                "cash" => {
                    if en {
                        "Cash (counter)"
                    } else {
                        "現金（レジ）"
                    }
                }
                _ => {
                    if en {
                        "Card (counter)"
                    } else {
                        "カード（レジ）"
                    }
                }
            }
            .to_string(),
            amount_text: display_price(payment.amount_yen),
            status_label: match payment.status.as_str() {
                "captured" => {
                    if en {
                        "paid"
                    } else {
                        "支払済"
                    }
                }
                "pending" => {
                    if en {
                        "pending"
                    } else {
                        "処理中"
                    }
                }
                "failed" => {
                    if en {
                        "failed"
                    } else {
                        "失敗"
                    }
                }
                _ => {
                    if en {
                        "cancelled"
                    } else {
                        "取消"
                    }
                }
            }
            .to_string(),
        })
        .collect();
    Ok(BillTemplate {
        asset_version: crate::asset_fingerprint().to_string(),
        en,
        t: texts(en),
        table_label: ctx.table_label.clone(),
        cart_count: i64::from(cart_count),
        chrome: customer_chrome(pool, en).await,
        state: ctx.status.clone(),
        orders,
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
        subtotal_text: if bill.discount_total > 0 || bill.item_discount_total > 0 {
            Some(display_price(bill.gross_total))
        } else {
            None
        },
        bill_discount_text: if bill.discount_total > 0 {
            let label = bill
                .bill_discount_label
                .as_deref()
                .filter(|label| !label.is_empty())
                .map(|label| format!(" {label}"))
                .unwrap_or_default();
            Some(if en {
                format!(
                    "Bill discount{label} -{}",
                    display_price(bill.discount_total)
                )
            } else {
                format!(
                    "お会計値引き{label} −{}",
                    display_price(bill.discount_total)
                )
            })
        } else {
            None
        },
        payments,
        paid_text: display_price(bill.paid),
        remaining_text: display_price(bill.remaining),
        remaining_yen: bill.remaining,
        komoju_available: crate::config::CONFIG.komoju_configured(),
        message,
        register_intent: ctx.register_pay_at.is_some(),
    })
}

/// Renders the bill page for the session's current state.
async fn render_bill(
    pool: &PgPool,
    session: &Session,
    ctx: &BillContext,
    message: Option<String>,
) -> Response {
    match build_bill(pool, session, ctx, message).await {
        Ok(template) => render(template),
        Err(response) => response,
    }
}

/// The HX answer for the bill request and the
/// pay-at-register choice (the postback build): the
/// rebuilt bill body. A build failure falls back to the
/// plain redirect, which re-renders the whole page.
async fn bill_body_answer(
    pool: &PgPool,
    session: &Session,
    ctx: &BillContext,
    message: Option<String>,
) -> Response {
    match build_bill(pool, session, ctx, message).await {
        Ok(template) => super::fragment_response(super::fragment(
            CustomerBillBodyTemplate::from_page(&template),
        )),
        Err(_) => Redirect::to("/bill").into_response(),
    }
}

/// POST /bill/pay-at-register — the customer chooses to
/// settle the remaining balance at the register instead of
/// by phone. Records the intent once (time + the remaining
/// amount at that moment; repeats change nothing) and
/// returns to the bill page, which then leads with the
/// register state. No money moves here: staff record the
/// counter payment as usual, which closes the session.
pub async fn pay_at_register(
    State(pool): State<PgPool>,
    session: Session,
    headers: axum::http::HeaderMap,
) -> Response {
    let hx = super::is_hx(&headers);
    let Some(ctx) = bill_context(&pool, &session).await else {
        return error_response_chrome(
            &pool,
            CUSTOMER_NO_TABLE_SESSION_MESSAGE.to_string(),
            is_en(&session).await,
            axum::http::StatusCode::OK,
        )
        .await;
    };
    if ctx.status != "bill_requested" {
        return Redirect::to("/bill").into_response();
    }
    let bill = match billing_service::compute_bill(&pool, ctx.session_id).await {
        Ok(bill) => bill,
        Err(e) => return server_error("bill load failed", &e, is_en(&session).await),
    };
    if bill.remaining > 0
        && let Err(e) = table_session_repository::record_register_pay_intent(
            &pool,
            ctx.session_id,
            bill.remaining,
        )
        .await
    {
        return server_error("register intent record failed", &e, is_en(&session).await);
    }
    if hx {
        // Re-resolve the context: the intent stamp is now
        // on the session row, and the rebuilt body leads
        // with the register state.
        let Some(ctx) = bill_context(&pool, &session).await else {
            return Redirect::to("/bill").into_response();
        };
        return bill_body_answer(&pool, &session, &ctx, None).await;
    }
    Redirect::to("/bill").into_response()
}

/// POST /bill/request — the freeze.
pub async fn request_bill(
    State(pool): State<PgPool>,
    session: Session,
    headers: axum::http::HeaderMap,
) -> Response {
    let hx = super::is_hx(&headers);
    let Some(ctx) = bill_context(&pool, &session).await else {
        return error_response_chrome(
            &pool,
            CUSTOMER_NO_TABLE_SESSION_MESSAGE.to_string(),
            is_en(&session).await,
            axum::http::StatusCode::OK,
        )
        .await;
    };
    match billing_service::request_bill(&pool, ctx.session_id).await {
        Ok(()) => {
            if hx {
                // Re-resolve the context: the session is now
                // bill_requested, and the rebuilt body shows
                // the payment choices.
                let Some(ctx) = bill_context(&pool, &session).await else {
                    return Redirect::to("/bill").into_response();
                };
                bill_body_answer(&pool, &session, &ctx, None).await
            } else {
                Redirect::to("/bill").into_response()
            }
        }
        Err(AppError::Conflict(message)) => {
            if hx {
                bill_body_answer(&pool, &session, &ctx, Some(message)).await
            } else {
                bill_redirect(&session, &message).await
            }
        }
        Err(e) => server_error("bill request failed", &e, is_en(&session).await),
    }
}

/// The pay form: an amount (defaults to the full remainder;
/// a smaller amount is a split payment).
#[derive(Deserialize)]
pub struct PayForm {
    /// Amount to pay now, whole yen.
    #[serde(default, deserialize_with = "super::empty_as_none_i64")]
    pub amount_yen: Option<i64>,
}

/// POST /bill/pay — starts a KOMOJU hosted payment.
pub async fn pay(
    State(pool): State<PgPool>,
    session: Session,
    Form(form): Form<PayForm>,
) -> Response {
    let Some(ctx) = bill_context(&pool, &session).await else {
        return error_response_chrome(
            &pool,
            CUSTOMER_NO_TABLE_SESSION_MESSAGE.to_string(),
            is_en(&session).await,
            axum::http::StatusCode::OK,
        )
        .await;
    };
    if ctx.status != "bill_requested" {
        return Redirect::to("/bill").into_response();
    }
    let bill = match billing_service::compute_bill(&pool, ctx.session_id).await {
        Ok(bill) => bill,
        Err(e) => return server_error("bill load failed", &e, is_en(&session).await),
    };
    let amount = form.amount_yen.unwrap_or(bill.remaining);
    if amount <= 0 || amount > bill.remaining {
        let message = if crate::controllers::customer::is_en(&session).await {
            "Enter an amount between 1 and the remaining balance."
        } else {
            "金額は1円以上、残額以下で入力してください。"
        };
        return bill_redirect(&session, message).await;
    }
    match billing_service::start_komoju_payment(
        &pool,
        Some(ctx.session_id),
        None,
        amount,
        "/bill/return",
        "/bill",
    )
    .await
    {
        Ok(session_url) => Redirect::to(&session_url).into_response(),
        Err(AppError::Conflict(message)) => bill_redirect(&session, &message).await,
        Err(e) => server_error("payment start failed", &e, is_en(&session).await),
    }
}

/// The return query.
#[derive(Deserialize)]
pub struct ReturnQuery {
    /// Our payment ID.
    #[serde(default, deserialize_with = "super::empty_as_none_i64")]
    pub payment: Option<i64>,
}

/// GET /bill/return — KOMOJU sends the browser back here;
/// the redirect itself is never trusted: the session is
/// re-fetched server-side and the capture applied from that.
pub async fn pay_return(
    State(pool): State<PgPool>,
    session: Session,
    Query(query): Query<ReturnQuery>,
) -> Response {
    let Some(ctx) = bill_context(&pool, &session).await else {
        return error_response_chrome(
            &pool,
            CUSTOMER_NO_TABLE_SESSION_MESSAGE.to_string(),
            is_en(&session).await,
            axum::http::StatusCode::OK,
        )
        .await;
    };
    let Some(payment_id) = query.payment else {
        return Redirect::to("/bill").into_response();
    };
    // The payment must belong to this table's session.
    match payment_repository::find(&pool, payment_id).await {
        Ok(Some(payment)) if payment.table_session_id == Some(ctx.session_id) => {}
        Ok(_) => return Redirect::to("/bill").into_response(),
        Err(e) => return server_error("payment load failed", &e, is_en(&session).await),
    }
    let en = is_en(&session).await;
    match billing_service::recheck_payment(&pool, payment_id).await {
        Ok(CaptureOutcome::Captured) | Ok(CaptureOutcome::AlreadyCaptured) => {
            let message = if en {
                "Payment received."
            } else {
                "お支払いを確認しました。"
            };
            bill_redirect(&session, message).await
        }
        Ok(CaptureOutcome::NotCaptured) => {
            let message = if en {
                "The payment has not completed yet."
            } else {
                CUSTOMER_PAYMENT_INCOMPLETE_MESSAGE
            };
            bill_redirect(&session, message).await
        }
        Err(e) => server_error("payment re-check failed", &e, is_en(&session).await),
    }
}
