//! Billing (Session 5): the table bill, split payments,
//! counter payments, KOMOJU capture application, receipt
//! rendering, and the prepay sweeper.
//!
//! Money rules enforced here:
//! - A capture is applied only from a verified sighting (the
//!   webhook's signed payment object or the server-side
//!   session fetch on the return page), never from the
//!   redirect itself.
//! - The sighted total must equal the payment row's amount;
//!   a mismatch fails the payment loudly instead of closing
//!   anything.
//! - Applying a capture is idempotent: webhooks redeliver
//!   and customers refresh return pages.
//! - A table session closes exactly when captured payments
//!   cover the bill; the receipt job is queued in the same
//!   transaction.

use std::collections::BTreeMap;

use sqlx::PgPool;

use crate::error::AppError;
use crate::komoju::ProviderPayment;
use crate::models::ordering::{OrderWithItems, Payment, PrintJob};
use crate::models::tax::{TaxRounding, tax_from_inclusive};
use crate::repositories::{
    order_repository, payment_repository, print_job_repository, table_repository,
    table_session_repository,
};

/// A computed bill for one table session.
pub struct Bill {
    /// The session's non-cancelled orders, with items.
    pub orders: Vec<OrderWithItems>,
    /// (rate, subtotal, tax included) per tax class, the tax
    /// rounded once per class per bill.
    pub tax_rows: Vec<(i32, i64, i64)>,
    /// Grand total in yen.
    pub total: i64,
    /// All payments recorded against the session.
    pub payments: Vec<Payment>,
    /// Captured total in yen.
    pub paid: i64,
    /// What is still owed.
    pub remaining: i64,
}

/// Computes the bill for a table session.
pub async fn compute_bill(pool: &PgPool, table_session_id: i64) -> Result<Bill, AppError> {
    let orders_meta = order_repository::list_for_table_session(pool, table_session_id).await?;
    let mut orders: Vec<OrderWithItems> = Vec::new();
    let mut by_rate: BTreeMap<i32, i64> = BTreeMap::new();
    let mut total: i64 = 0;
    for meta in orders_meta {
        if meta.status == "cancelled" {
            continue;
        }
        let with_items = order_repository::find_with_items(pool, meta.id)
            .await?
            .ok_or(AppError::NotFound)?;
        for line in &with_items.items {
            *by_rate.entry(line.item.tax_rate).or_default() += line.item.line_total_yen;
        }
        total += with_items.order.total_yen;
        orders.push(with_items);
    }
    let rounding = TaxRounding::configured();
    let tax_rows: Vec<(i32, i64, i64)> = by_rate
        .into_iter()
        .map(|(rate, subtotal)| (rate, subtotal, tax_from_inclusive(subtotal, rate, rounding)))
        .collect();
    let payments = payment_repository::list_for_session(pool, table_session_id).await?;
    let paid: i64 = payments
        .iter()
        .filter(|p| p.status == "captured")
        .map(|p| p.amount_yen)
        .sum();
    Ok(Bill {
        orders,
        tax_rows,
        total,
        payments,
        paid,
        remaining: total - paid,
    })
}

/// The customer's bill request: open → bill_requested (the
/// freeze: ordering already refuses from this state).
pub async fn request_bill(pool: &PgPool, table_session_id: i64) -> Result<(), AppError> {
    let affected = sqlx::query(
        "UPDATE table_sessions SET status = 'bill_requested'
          WHERE id = $1 AND status = 'open'",
    )
    .bind(table_session_id)
    .execute(pool)
    .await?
    .rows_affected();
    if affected == 0 {
        return Err(AppError::Conflict(
            "このお会計はすでに進行中か、終了しています。".to_string(),
        ));
    }
    Ok(())
}

/// Staff unlock: bill_requested → open (ordering resumes).
pub async fn unlock_bill(pool: &PgPool, table_session_id: i64) -> Result<(), AppError> {
    let affected = sqlx::query(
        "UPDATE table_sessions SET status = 'open'
          WHERE id = $1 AND status = 'bill_requested'",
    )
    .bind(table_session_id)
    .execute(pool)
    .await?
    .rows_affected();
    if affected == 0 {
        return Err(AppError::Conflict(
            "Session is not in bill_requested state.".to_string(),
        ));
    }
    Ok(())
}

/// What applying a capture did.
#[derive(Debug, PartialEq)]
pub enum CaptureOutcome {
    /// The payment is captured now (and its owner advanced).
    Captured,
    /// It was already captured — an idempotent no-op.
    AlreadyCaptured,
    /// The sighting is not a capture (still pending/failed at
    /// the provider); nothing changed.
    NotCaptured,
}

/// Applies one verified capture sighting to a payment.
///
/// The sighting must be a captured payment whose total
/// equals the payment row's amount. On the owner's side:
/// a takeout order flips awaiting_payment → placed and its
/// tickets queue; a table session closes (with its receipt
/// job) when the captured sum covers the bill.
pub async fn apply_capture(
    pool: &PgPool,
    payment_id: i64,
    sighting: &ProviderPayment,
) -> Result<CaptureOutcome, AppError> {
    if sighting.status != "captured" {
        return Ok(CaptureOutcome::NotCaptured);
    }
    let mut tx = pool.begin().await?;
    let payment: Option<Payment> = sqlx::query_as::<_, Payment>(
        "SELECT id, table_session_id, order_id, method, amount_yen, tendered_yen,
                change_yen, komoju_session_id, komoju_payment_id, status,
                created_at, updated_at
           FROM payments WHERE id = $1 FOR UPDATE",
    )
    .bind(payment_id)
    .fetch_optional(&mut *tx)
    .await?;
    let Some(payment) = payment else {
        return Err(AppError::NotFound);
    };
    if payment.status == "captured" {
        tx.commit().await?;
        return Ok(CaptureOutcome::AlreadyCaptured);
    }
    if sighting.total_yen != payment.amount_yen {
        // Amount integrity: never close anything on a
        // mismatched sighting. The payment fails loudly so
        // staff see it; the log carries both figures.
        tracing::error!(
            payment_id,
            expected = payment.amount_yen,
            sighted = sighting.total_yen,
            "KOMOJU capture amount mismatch; failing the payment"
        );
        payment_repository::set_status_in_tx(&mut tx, payment_id, "failed", Some(&sighting.id))
            .await?;
        tx.commit().await?;
        return Err(AppError::Conflict(format!(
            "payment amount mismatch: expected {}, sighted {}",
            payment.amount_yen, sighting.total_yen
        )));
    }
    payment_repository::set_status_in_tx(&mut tx, payment_id, "captured", Some(&sighting.id))
        .await?;

    if let Some(order_id) = payment.order_id {
        // Takeout prepay: flip the order to placed and queue
        // its tickets in this transaction (they print only
        // now, never before capture).
        let status: Option<String> =
            sqlx::query_scalar("SELECT status FROM orders WHERE id = $1 FOR UPDATE")
                .bind(order_id)
                .fetch_optional(&mut *tx)
                .await?;
        if status.as_deref() == Some("awaiting_payment") {
            sqlx::query("UPDATE orders SET status = 'placed' WHERE id = $1")
                .bind(order_id)
                .execute(&mut *tx)
                .await?;
            let targets: Vec<String> = sqlx::query_scalar(
                "SELECT DISTINCT printer_target FROM order_items WHERE order_id = $1",
            )
            .bind(order_id)
            .fetch_all(&mut *tx)
            .await?;
            for target in targets {
                print_job_repository::insert_in_tx(
                    &mut tx,
                    Some(order_id),
                    None,
                    &target,
                    "kitchen",
                )
                .await?;
            }
        }
    }

    if let Some(session_id) = payment.table_session_id {
        let bill_total: i64 = sqlx::query_scalar(
            "SELECT COALESCE(SUM(total_yen)::BIGINT, 0) FROM orders
              WHERE table_session_id = $1 AND status <> 'cancelled'",
        )
        .bind(session_id)
        .fetch_one(&mut *tx)
        .await?;
        let paid = payment_repository::captured_sum_in_tx(&mut tx, session_id).await?;
        let session_status: Option<String> =
            sqlx::query_scalar("SELECT status FROM table_sessions WHERE id = $1")
                .bind(session_id)
                .fetch_optional(&mut *tx)
                .await?;
        if bill_total > 0 && paid >= bill_total && session_status.as_deref() != Some("closed") {
            sqlx::query(
                "UPDATE table_sessions SET status = 'closed', closed_at = now() WHERE id = $1",
            )
            .bind(session_id)
            .execute(&mut *tx)
            .await?;
            print_job_repository::insert_in_tx(
                &mut tx,
                None,
                Some(session_id),
                "counter",
                "receipt",
            )
            .await?;
        }
    }

    tx.commit().await?;
    Ok(CaptureOutcome::Captured)
}

/// Records a counter payment (cash or external card) against
/// a bill_requested session and closes it: the recorded
/// amount is always the remaining balance, so a counter
/// payment by construction completes the bill.
pub async fn record_counter_payment(
    pool: &PgPool,
    table_session_id: i64,
    method: &str,
    tendered_yen: Option<i64>,
) -> Result<Payment, AppError> {
    let session = table_session_repository::find_by_id(pool, table_session_id)
        .await?
        .ok_or(AppError::NotFound)?;
    if session.status != "bill_requested" {
        return Err(AppError::Conflict(
            "Session is not awaiting payment.".to_string(),
        ));
    }
    let bill = compute_bill(pool, table_session_id).await?;
    if bill.remaining <= 0 {
        return Err(AppError::Conflict("Nothing remains to pay.".to_string()));
    }
    let (tendered, change) = match method {
        "cash" => {
            let tendered = tendered_yen
                .ok_or_else(|| AppError::Conflict("Cash needs the tendered amount.".to_string()))?;
            if tendered < bill.remaining {
                return Err(AppError::Conflict(format!(
                    "Tendered {tendered} is short of the {} due.",
                    bill.remaining
                )));
            }
            (Some(tendered), Some(tendered - bill.remaining))
        }
        "card_external" => (None, Some(0)),
        _ => return Err(AppError::Conflict("Unknown counter method.".to_string())),
    };

    let mut tx = pool.begin().await?;
    let payment_id = payment_repository::insert_captured_counter(
        &mut tx,
        table_session_id,
        method,
        bill.remaining,
        tendered,
        change,
    )
    .await?;
    sqlx::query("UPDATE table_sessions SET status = 'closed', closed_at = now() WHERE id = $1")
        .bind(table_session_id)
        .execute(&mut *tx)
        .await?;
    print_job_repository::insert_in_tx(&mut tx, None, Some(table_session_id), "counter", "receipt")
        .await?;
    tx.commit().await?;

    payment_repository::find(pool, payment_id)
        .await?
        .ok_or(AppError::NotFound)
}

/// Renders a receipt job (Session 3's dispatch arm): the
/// session's itemised bill, tax breakdown, captured payment
/// lines and change; the drawer kicks when cash was among
/// the payments.
pub async fn render_receipt_job(pool: &PgPool, job: &PrintJob) -> Result<Vec<u8>, AppError> {
    let session_id = job
        .table_session_id
        .ok_or_else(|| AppError::Conflict("receipt job without a table session".to_string()))?;
    let bill = compute_bill(pool, session_id).await?;
    let session = table_session_repository::find_by_id(pool, session_id)
        .await?
        .ok_or(AppError::NotFound)?;
    let table = table_repository::find_by_id(pool, session.table_id).await?;
    let place = match table {
        Some(table) => format!("テーブル {}", table.label),
        None => "店内".to_string(),
    };
    let mut lines: Vec<crate::escpos::ReceiptLine> = Vec::new();
    for order in &bill.orders {
        for line in &order.items {
            lines.push(crate::escpos::ReceiptLine {
                name: line.item.name.clone(),
                quantity: line.item.quantity,
                line_total_yen: line.item.line_total_yen,
                options: line
                    .options
                    .iter()
                    .map(|o| (o.option_name.clone(), o.value_name.clone()))
                    .collect(),
            });
        }
    }
    let payment_rows: Vec<(String, i64)> = bill
        .payments
        .iter()
        .filter(|p| p.status == "captured")
        .map(|p| {
            let label = match p.method.as_str() {
                "komoju" => "オンライン決済",
                "cash" => "現金",
                "card_external" => "カード",
                _ => "お支払い",
            };
            (label.to_string(), p.amount_yen)
        })
        .collect();
    let change: i64 = bill
        .payments
        .iter()
        .filter(|p| p.status == "captured")
        .filter_map(|p| p.change_yen)
        .sum();
    let kick = bill
        .payments
        .iter()
        .any(|p| p.status == "captured" && p.method == "cash");
    let time = crate::views::jst_text(chrono::Utc::now());
    Ok(crate::escpos::render_receipt(
        &crate::config::CONFIG.shop_name,
        &place,
        &time,
        &lines,
        &bill.tax_rows,
        bill.total,
        &payment_rows,
        change,
        kick,
    ))
}

/// Cancels takeout prepay orders abandoned for over 30
/// minutes (their pending payments fail with them). KOMOJU
/// expires the hosted session itself; this closes our side.
pub async fn cancel_stale_prepay(pool: &PgPool) -> Result<u64, AppError> {
    let stale: Vec<i64> = sqlx::query_scalar(
        "SELECT id FROM orders
          WHERE kind = 'takeout' AND status = 'awaiting_payment'
            AND created_at < now() - interval '30 minutes'",
    )
    .fetch_all(pool)
    .await?;
    let mut cancelled = 0u64;
    for order_id in stale {
        let mut tx = pool.begin().await?;
        let affected = sqlx::query(
            "UPDATE orders SET status = 'cancelled'
              WHERE id = $1 AND status = 'awaiting_payment'",
        )
        .bind(order_id)
        .execute(&mut *tx)
        .await?
        .rows_affected();
        if affected == 1 {
            sqlx::query(
                "UPDATE payments SET status = 'failed'
                  WHERE order_id = $1 AND status = 'pending'",
            )
            .bind(order_id)
            .execute(&mut *tx)
            .await?;
            cancelled += 1;
        }
        tx.commit().await?;
    }
    Ok(cancelled)
}

/// The sweeper loop: every five minutes, abandoned prepay
/// orders are cancelled. Runs until the process ends.
pub async fn run_sweeper(pool: PgPool) {
    loop {
        match cancel_stale_prepay(&pool).await {
            Ok(0) => {}
            Ok(n) => tracing::info!("prepay sweeper cancelled {n} abandoned order(s)"),
            Err(e) => tracing::error!("prepay sweeper pass failed: {e}"),
        }
        tokio::time::sleep(std::time::Duration::from_secs(300)).await;
    }
}

/// Starts one KOMOJU hosted payment: records the pending
/// payment, creates the session with the payment ID as the
/// external order number, and returns the hosted page URL to
/// redirect the customer to. Return/cancel URLs are built on
/// the configured public base URL.
pub async fn start_komoju_payment(
    pool: &PgPool,
    table_session_id: Option<i64>,
    order_id: Option<i64>,
    amount_yen: i64,
    return_path: &str,
    cancel_path: &str,
) -> Result<String, AppError> {
    let client = crate::komoju::client().ok_or_else(|| {
        AppError::Conflict("オンライン決済は現在ご利用いただけません。".to_string())
    })?;
    let mut conn = pool.acquire().await?;
    let payment_id = payment_repository::insert_pending_komoju(
        &mut conn,
        table_session_id,
        order_id,
        amount_yen,
    )
    .await?;
    drop(conn);
    let base = crate::config::CONFIG.public_base_url.trim_end_matches('/');
    let return_url = format!("{base}{return_path}?payment={payment_id}");
    let cancel_url = format!("{base}{cancel_path}");
    match client
        .create_session(
            amount_yen,
            &return_url,
            &cancel_url,
            &payment_id.to_string(),
        )
        .await
    {
        Ok(created) => {
            payment_repository::set_komoju_session(pool, payment_id, &created.session_id).await?;
            Ok(created.session_url)
        }
        Err(message) => {
            tracing::error!("KOMOJU session creation failed for payment {payment_id}: {message}");
            let _ = payment_repository::set_status(pool, payment_id, "failed").await;
            Err(AppError::Conflict(
                "決済の開始に失敗しました。もう一度お試しください。".to_string(),
            ))
        }
    }
}

/// The return-page re-check for one payment: fetches its
/// KOMOJU session server-side and applies the sighting.
/// Returns the outcome; a payment with no session yet, or a
/// provider hiccup, maps to NotCaptured (the webhook remains
/// the backstop, and the customer can retry).
pub async fn recheck_payment(pool: &PgPool, payment_id: i64) -> Result<CaptureOutcome, AppError> {
    let Some(payment) = payment_repository::find(pool, payment_id).await? else {
        return Err(AppError::NotFound);
    };
    if payment.status == "captured" {
        return Ok(CaptureOutcome::AlreadyCaptured);
    }
    let (Some(client), Some(session_id)) = (crate::komoju::client(), &payment.komoju_session_id)
    else {
        return Ok(CaptureOutcome::NotCaptured);
    };
    match client.fetch_session(session_id).await {
        Ok(state) => match state.payment {
            Some(sighting) => apply_capture(pool, payment_id, &sighting).await,
            None => Ok(CaptureOutcome::NotCaptured),
        },
        Err(message) => {
            tracing::warn!("KOMOJU session re-check failed for payment {payment_id}: {message}");
            Ok(CaptureOutcome::NotCaptured)
        }
    }
}
