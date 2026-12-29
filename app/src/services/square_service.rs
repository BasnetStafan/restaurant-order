//! Square Terminal payments (WORKBOOK_SQUARE_PAYMENTS).
//!
//! A Square payment is a `payments` row (method `square`)
//! that starts `pending` and is captured only through a
//! verified path: Square's signed webhook, or a reconcile
//! re-read of the checkout from Square's own API. The
//! browser never settles a payment. Amounts are whole yen
//! end to end; Square amounts are integer JPY, so no float
//! ever appears.

use base64::Engine as _;
use sqlx::PgPool;

use crate::error::AppError;
use crate::hmac_util;
use crate::repositories::{audit_repository, payment_repository, table_session_repository};

/// A Square Terminal checkout, reduced to the fields this
/// flow depends on.
#[derive(Debug, Clone, PartialEq)]
pub struct CheckoutView {
    /// Square's checkout id.
    pub id: String,
    /// PENDING / IN_PROGRESS / CANCEL_REQUESTED / CANCELED /
    /// COMPLETED / FAILED, as Square reports it.
    pub status: String,
    /// The checkout amount, whole yen, when Square sends it.
    pub amount_yen: Option<i64>,
    /// Square's payment id for a completed checkout.
    pub payment_id: Option<String>,
}

/// Maps a Square checkout status onto the payment status it
/// implies; `None` while the guest is still deciding.
pub fn payment_status_for(checkout_status: &str) -> Option<&'static str> {
    match checkout_status {
        "COMPLETED" => Some("captured"),
        "CANCELED" => Some("cancelled"),
        "FAILED" => Some("failed"),
        _ => None,
    }
}

/// How a Square call failed (phase 5, CR-7/CR-10): Square
/// answered with a refusal (nothing was done), or the
/// outcome is unknown (timeout, transport error, a 5xx, an
/// unreadable answer) and Square may have acted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CallError {
    /// Square answered 4xx: the request was not carried out.
    Refused,
    /// No usable answer: Square may or may not have acted.
    Unknown,
}

impl From<CallError> for AppError {
    fn from(error: CallError) -> Self {
        AppError::Conflict(match error {
            CallError::Refused => "square refused".to_string(),
            CallError::Unknown => "square unreachable".to_string(),
        })
    }
}

/// Connect timeout for every Square call.
const CONNECT_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(5);
/// Whole-request timeout for every Square call.
const REQUEST_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(10);

/// How a Square HTTP status reads (phase 5): a definite
/// refusal (4xx: Square did not act), an unknown outcome
/// (5xx, plus 408 and 429, where Square may still act or a
/// retry with the same key is the safe move), or success.
fn classify_status(status: u16) -> Result<(), CallError> {
    match status {
        200..=299 => Ok(()),
        408 | 429 => Err(CallError::Unknown),
        400..=499 => Err(CallError::Refused),
        _ => Err(CallError::Unknown),
    }
}

/// The Square API client: bearer-token JSON over reqwest,
/// base URL from configuration (sandbox, production, or the
/// test override).
pub struct SquareClient {
    base_url: String,
    token: String,
    http: reqwest::Client,
}

impl SquareClient {
    /// Builds a client when Square is configured; `None`
    /// leaves the app in its record-only behaviour.
    pub fn from_config() -> Option<SquareClient> {
        let config = &crate::config::CONFIG;
        if !config.square_configured() {
            return None;
        }
        Some(SquareClient {
            base_url: config.square_base_url().trim_end_matches('/').to_string(),
            token: config.square_access_token.clone()?,
            http: reqwest::Client::builder()
                .connect_timeout(CONNECT_TIMEOUT)
                .timeout(REQUEST_TIMEOUT)
                .build()
                .ok()?,
        })
    }

    async fn send_json(
        &self,
        request: reqwest::RequestBuilder,
    ) -> Result<serde_json::Value, CallError> {
        let response = request.bearer_auth(&self.token).send().await.map_err(|e| {
            tracing::error!("Square API request failed: {e}");
            CallError::Unknown
        })?;
        let status = response.status();
        match classify_status(status.as_u16()) {
            Ok(()) => {}
            Err(CallError::Refused) => {
                let body = response.text().await.unwrap_or_default();
                tracing::error!("Square API refused ({status}): {body}");
                return Err(CallError::Refused);
            }
            Err(CallError::Unknown) => {
                tracing::error!("Square API answered {status}");
                return Err(CallError::Unknown);
            }
        }
        response.json().await.map_err(|e| {
            tracing::error!("Square API response was not JSON: {e}");
            CallError::Unknown
        })
    }

    /// Creates a Terminal checkout that pushes `amount_yen`
    /// to the configured device. The idempotency key makes a
    /// retry create the same checkout, never a second charge.
    pub async fn create_terminal_checkout(
        &self,
        payment_id: i64,
        amount_yen: i64,
    ) -> Result<CheckoutView, CallError> {
        let config = &crate::config::CONFIG;
        let device_id = config.square_device_id.as_deref().unwrap_or_default();
        let payload = serde_json::json!({
            "idempotency_key": format!("sq-pay-{payment_id}"),
            "checkout": {
                "amount_money": { "amount": amount_yen, "currency": "JPY" },
                "reference_id": format!("payment-{payment_id}"),
                "device_options": { "device_id": device_id },
            },
        });
        let body = self
            .send_json(
                self.http
                    .post(format!("{}/v2/terminals/checkouts", self.base_url))
                    .json(&payload),
            )
            .await?;
        checkout_view(&body).map_err(|_| CallError::Unknown)
    }

    /// Re-reads one checkout from Square: the verified path
    /// every settlement goes through.
    pub async fn get_terminal_checkout(&self, checkout_id: &str) -> Result<CheckoutView, AppError> {
        let body = self
            .send_json(self.http.get(format!(
                "{}/v2/terminals/checkouts/{checkout_id}",
                self.base_url
            )))
            .await?;
        checkout_view(&body)
    }

    /// Cancels a checkout on the device.
    pub async fn cancel_terminal_checkout(
        &self,
        checkout_id: &str,
    ) -> Result<CheckoutView, AppError> {
        let body = self
            .send_json(self.http.post(format!(
                "{}/v2/terminals/checkouts/{checkout_id}/cancel",
                self.base_url
            )))
            .await?;
        checkout_view(&body)
    }

    /// Refunds a captured Square payment (whole or part).
    /// Returns Square's refund id and its initial status.
    pub async fn create_refund(
        &self,
        idempotency_key: &str,
        square_payment_id: &str,
        amount_yen: i64,
    ) -> Result<(String, String), CallError> {
        let payload = serde_json::json!({
            "idempotency_key": idempotency_key,
            "payment_id": square_payment_id,
            "amount_money": { "amount": amount_yen, "currency": "JPY" },
        });
        let body = self
            .send_json(
                self.http
                    .post(format!("{}/v2/refunds", self.base_url))
                    .json(&payload),
            )
            .await?;
        let refund = body.get("refund").ok_or(CallError::Unknown)?;
        let id = refund
            .get("id")
            .and_then(|v| v.as_str())
            .unwrap_or_default()
            .to_string();
        let status = refund
            .get("status")
            .and_then(|v| v.as_str())
            .unwrap_or_default()
            .to_string();
        if id.is_empty() {
            return Err(CallError::Unknown);
        }
        Ok((id, status))
    }

    /// Re-reads one refund's status from Square (phase 5,
    /// CR-9): the refund follow-up.
    pub async fn get_refund_status(&self, refund_id: &str) -> Result<String, CallError> {
        let body = self
            .send_json(
                self.http
                    .get(format!("{}/v2/refunds/{refund_id}", self.base_url)),
            )
            .await?;
        body.pointer("/refund/status")
            .and_then(|v| v.as_str())
            .map(str::to_string)
            .ok_or(CallError::Unknown)
    }
}

/// Extracts the checkout view from a Square API envelope.
fn checkout_view(body: &serde_json::Value) -> Result<CheckoutView, AppError> {
    let checkout = body
        .get("checkout")
        .ok_or_else(|| AppError::Conflict("square checkout missing".to_string()))?;
    Ok(CheckoutView {
        id: checkout
            .get("id")
            .and_then(|v| v.as_str())
            .unwrap_or_default()
            .to_string(),
        status: checkout
            .get("status")
            .and_then(|v| v.as_str())
            .unwrap_or_default()
            .to_string(),
        amount_yen: checkout
            .get("amount_money")
            .and_then(|m| m.get("amount"))
            .and_then(|a| a.as_i64()),
        payment_id: checkout
            .get("payment_ids")
            .and_then(|v| v.as_array())
            .and_then(|ids| ids.first())
            .and_then(|v| v.as_str())
            .map(str::to_string),
    })
}

/// Verifies a Square webhook signature: HMAC-SHA-256 keyed
/// with the subscription's signature key over
/// `notification_url + raw body`, base64 — Square's scheme.
/// The comparison is constant-time; a malformed signature
/// is simply false.
pub fn verify_webhook_signature(
    signature_key: &str,
    notification_url: &str,
    body: &[u8],
    signature_b64: &str,
) -> bool {
    let expected = hmac_util::hmac_sha256(
        signature_key.as_bytes(),
        &[notification_url.as_bytes(), body],
    );
    let Ok(provided) = base64::engine::general_purpose::STANDARD.decode(signature_b64) else {
        return false;
    };
    if provided.len() != expected.len() {
        return false;
    }
    let mut diff = 0_u8;
    for (a, b) in expected.iter().zip(provided.iter()) {
        diff |= a ^ b;
    }
    diff == 0
}

/// Records a webhook event in the dedupe ledger. `true`
/// when this delivery is new; a redelivery returns `false`
/// and must change nothing.
pub async fn record_event(
    pool: &PgPool,
    event_id: &str,
    event_type: &str,
) -> Result<bool, AppError> {
    let rows = sqlx::query(
        "INSERT INTO webhook_events (event_id, event_type) VALUES ($1, $2) \
         ON CONFLICT (event_id) DO NOTHING",
    )
    .bind(event_id)
    .bind(event_type)
    .execute(pool)
    .await?
    .rows_affected();
    Ok(rows == 1)
}

/// How starting a Square payment ended.
pub enum SquareStart {
    /// The checkout is on the device; the payment is pending.
    Started {
        /// The pending payment row.
        payment_id: i64,
        /// Square's checkout id.
        checkout_id: String,
    },
    /// The amount was outside the balance still due.
    Refused {
        /// The balance due at the moment of the refusal.
        remaining: i64,
    },
    /// The bill is not the one the cashier's screen showed;
    /// nothing was started.
    BillMoved(crate::services::billing_service::PayRefusal),
    /// The terminal could not be given the checkout; the
    /// payment row was marked failed, nothing is pending.
    TerminalUnreachable,
    /// Square did not answer in time, or its answer could not
    /// be saved: the checkout may be on the terminal. The row
    /// stays pending with no checkout id;
    /// the poll and the sweep re-send the same idempotent
    /// create and attach the checkout (phase 5, CR-7).
    Unconfirmed {
        /// The pending payment row.
        payment_id: i64,
    },
}

/// Starts a Square payment against a bill-requested session:
/// the same guards as a counter payment (session state,
/// open business day, amount within the balance), then a
/// pending row and a Terminal checkout. Settlement happens
/// later, through `apply_checkout_status` only.
pub async fn start_session_payment(
    pool: &PgPool,
    staff_id: i64,
    table_session_id: i64,
    amount_yen: Option<i64>,
    seen: &crate::services::billing_service::SeenBill,
) -> Result<SquareStart, AppError> {
    let Some(client) = SquareClient::from_config() else {
        return Ok(SquareStart::TerminalUnreachable);
    };
    let session = table_session_repository::find_by_id(pool, table_session_id)
        .await?
        .ok_or(AppError::NotFound)?;
    match session.status.as_str() {
        "bill_requested" => {}
        "closed" => {
            return Err(AppError::Conflict(
                crate::staff_text::current()
                    .msg_session_is_already_closed
                    .to_string(),
            ));
        }
        _ => {
            return Err(AppError::Conflict(
                crate::staff_text::current()
                    .msg_session_is_not_awaiting_payment
                    .to_string(),
            ));
        }
    }

    let mut tx = pool.begin().await?;
    let locked = table_session_repository::find_by_id_in_tx(&mut tx, table_session_id)
        .await?
        .ok_or(AppError::NotFound)?;
    if locked.status != "bill_requested" || locked.voided_at.is_some() {
        return Err(AppError::Conflict(
            crate::staff_text::current()
                .msg_session_is_not_awaiting_payment
                .to_string(),
        ));
    }
    if crate::services::register_service::open_business_day_in_tx(&mut tx, locked.branch_id)
        .await?
        .is_none()
    {
        return Err(AppError::Conflict(
            crate::staff_text::current()
                .msg_day_closed_no_payment
                .to_string(),
        ));
    }
    let total = match locked.frozen_total_yen {
        Some(frozen) => frozen,
        None => {
            crate::repositories::order_repository::total_for_session_in_tx(
                &mut tx,
                table_session_id,
            )
            .await?
        }
    };
    let paid = payment_repository::captured_sum_in_tx(&mut tx, table_session_id).await?;
    // Pending Square checkouts are money already being
    // collected on the device: a second start must not
    // promise the same yen again (two cashiers, one bill).
    let in_flight = payment_repository::pending_square_sum_in_tx(&mut tx, table_session_id).await?;
    let uncovered = (total - paid - in_flight).max(0);
    if uncovered == 0 {
        return Ok(SquareStart::Refused { remaining: 0 });
    }
    if let Err(refusal) = seen.check(
        locked.bill_discount_kind.as_deref(),
        locked.bill_discount_value,
        uncovered,
    ) {
        return Ok(SquareStart::BillMoved(refusal));
    }
    let amount = amount_yen.unwrap_or(uncovered);
    if amount < 1 || amount > uncovered {
        return Ok(SquareStart::Refused {
            remaining: uncovered,
        });
    }
    let payment_id =
        payment_repository::insert_pending_square(&mut tx, table_session_id, amount).await?;
    audit_repository::record(
        &mut *tx,
        Some(staff_id),
        "billing.square_started",
        Some("table_session"),
        Some(table_session_id),
        Some(&format!("square {amount} payment {payment_id}")),
    )
    .await?;
    tx.commit().await?;

    match client.create_terminal_checkout(payment_id, amount).await {
        Ok(view) => match save_checkout_id(pool, payment_id, &view.id).await {
            Ok(()) => Ok(SquareStart::Started {
                payment_id,
                checkout_id: view.id,
            }),
            Err(e) => {
                // The checkout is on the terminal and the guest
                // can still pay it, so the payment is not over
                // (SQS-21): the row stays pending, and the poll
                // and the sweep attach the same checkout.
                tracing::error!(
                    "Square checkout {} not saved for payment {payment_id}: {e:?}",
                    view.id
                );
                Ok(SquareStart::Unconfirmed { payment_id })
            }
        },
        Err(CallError::Unknown) => {
            tracing::warn!("Square checkout create unconfirmed for payment {payment_id}");
            Ok(SquareStart::Unconfirmed { payment_id })
        }
        Err(e) => {
            tracing::error!("Square checkout create failed for payment {payment_id}: {e:?}");
            let mut tx = pool.begin().await?;
            payment_repository::apply_square_outcome_in_tx(&mut tx, payment_id, "failed", None)
                .await?;
            audit_repository::record(
                &mut *tx,
                Some(staff_id),
                "billing.square_failed",
                Some("table_session"),
                Some(table_session_id),
                Some(&format!("square {amount} payment {payment_id}")),
            )
            .await?;
            tx.commit().await?;
            Ok(SquareStart::TerminalUnreachable)
        }
    }
}

/// Stores Square's checkout id on its pending payment.
async fn save_checkout_id(
    pool: &PgPool,
    payment_id: i64,
    checkout_id: &str,
) -> Result<(), AppError> {
    let mut tx = pool.begin().await?;
    payment_repository::attach_square_checkout(&mut tx, payment_id, checkout_id).await?;
    tx.commit().await?;
    Ok(())
}

/// Re-sends the idempotent checkout create for a pending
/// row that has no checkout id yet (its create timed out)
/// and attaches the answer (phase 5, CR-7/CR-8). Square
/// returns the original checkout for the same key, so this
/// never makes a second one. Returns the checkout id when
/// one is now attached.
pub async fn attach_missing_checkout(
    pool: &PgPool,
    payment_id: i64,
) -> Result<Option<String>, AppError> {
    let Some(client) = SquareClient::from_config() else {
        return Ok(None);
    };
    let Some(payment) = payment_repository::find(pool, payment_id).await? else {
        return Ok(None);
    };
    if payment.status != crate::models::ordering::PaymentStatus::Pending {
        return Ok(None);
    }
    if let Some(id) = payment.square_checkout_id {
        return Ok(Some(id));
    }
    match client
        .create_terminal_checkout(payment_id, payment.amount_yen)
        .await
    {
        Ok(view) => {
            save_checkout_id(pool, payment_id, &view.id).await?;
            Ok(Some(view.id))
        }
        Err(CallError::Refused) => {
            // Square says no such checkout can be made: the
            // payment ends, nothing was collected.
            let mut tx = pool.begin().await?;
            payment_repository::apply_square_outcome_in_tx(&mut tx, payment_id, "failed", None)
                .await?;
            tx.commit().await?;
            Ok(None)
        }
        Err(CallError::Unknown) => Ok(None),
    }
}

/// Brings one pending Square payment up to date: attaches a
/// missing checkout, then applies the checkout's state. The
/// waiting panel's poll and the sweep both use it.
pub async fn sync_pending_payment(
    pool: &PgPool,
    payment_id: i64,
    source: &str,
) -> Result<(), AppError> {
    if let Some(checkout_id) = attach_missing_checkout(pool, payment_id).await? {
        apply_checkout_status(pool, &checkout_id, source).await?;
    }
    Ok(())
}

/// Applies a checkout's current state to its payment: the
/// one settle path, used by the webhook and the reconcile
/// worker alike. The state is always re-read from Square —
/// a webhook payload is a hint, never the evidence. Safe
/// to call repeatedly: settled payments do not move again,
/// and a capture sighted on a payment that already ended
/// raises a payment alert instead of settling.
pub async fn apply_checkout_status(
    pool: &PgPool,
    checkout_id: &str,
    source: &str,
) -> Result<(), AppError> {
    let Some(client) = SquareClient::from_config() else {
        return Ok(());
    };
    let Some(payment) = payment_repository::find_by_square_checkout(pool, checkout_id).await?
    else {
        return Ok(());
    };
    let view = client.get_terminal_checkout(checkout_id).await?;
    let Some(new_status) = payment_status_for(&view.status) else {
        return Ok(()); // still pending on the device
    };

    let mut tx = pool.begin().await?;
    // Phase 5 (MONEY-7): a settlement is a business-day money
    // write, so it takes the branch register lock like every
    // other one; the Z-close cannot interleave. Square has
    // already moved the money, so a closed day does not stop
    // the record: it raises an alert for the manager.
    let day_open =
        crate::services::register_service::open_business_day_in_tx(&mut tx, payment.branch_id)
            .await?
            .is_some();
    let locked = payment_repository::find_in_tx(&mut tx, payment.id)
        .await?
        .ok_or(AppError::NotFound)?;
    if locked.status != crate::models::ordering::PaymentStatus::Pending {
        // Already settled or ended. A completed checkout
        // against an ended payment is money sighted where
        // none was expected: alert, never settle twice.
        if new_status == "captured"
            && locked.status != crate::models::ordering::PaymentStatus::Captured
        {
            payment_repository::insert_alert(
                &mut tx,
                payment.id,
                if locked.status == crate::models::ordering::PaymentStatus::Cancelled {
                    "capture_after_cancel"
                } else {
                    "capture_on_failed_payment"
                },
                &format!(
                    "square checkout {checkout_id} completed via {source} \
                     after the payment ended as {}",
                    locked.status.as_str()
                ),
            )
            .await?;
        }
        tx.commit().await?;
        return Ok(());
    }

    if new_status == "captured" {
        // The amount is re-read from Square and must equal
        // the row's amount; a mismatch settles nothing.
        if view.amount_yen != Some(locked.amount_yen) {
            payment_repository::insert_alert(
                &mut tx,
                payment.id,
                "amount_mismatch",
                &format!(
                    "square checkout {checkout_id} amount {:?} != payment {}",
                    view.amount_yen, locked.amount_yen
                ),
            )
            .await?;
            tx.commit().await?;
            return Ok(());
        }
    }

    payment_repository::apply_square_outcome_in_tx(
        &mut tx,
        payment.id,
        new_status,
        view.payment_id.as_deref(),
    )
    .await?;

    if new_status == "captured" && !day_open {
        payment_repository::insert_alert(
            &mut tx,
            payment.id,
            "capture_on_closed_day",
            &format!("square checkout {checkout_id} completed via {source} after the day closed"),
        )
        .await?;
    }
    if new_status == "captured"
        && let Some(session_id) = locked.table_session_id
    {
        let session = table_session_repository::find_by_id_in_tx(&mut tx, session_id)
            .await?
            .ok_or(AppError::NotFound)?;
        if session.status != "bill_requested" {
            // MONEY-1: the bill was settled or voided some
            // other way while the guest was still tapping.
            payment_repository::insert_alert(
                &mut tx,
                payment.id,
                "capture_on_closed_bill",
                &format!(
                    "square checkout {checkout_id} completed via {source} while the bill was {}",
                    session.status
                ),
            )
            .await?;
        }
        if session.status == "bill_requested" {
            let total = match session.frozen_total_yen {
                Some(frozen) => frozen,
                None => {
                    crate::repositories::order_repository::total_for_session_in_tx(
                        &mut tx, session_id,
                    )
                    .await?
                }
            };
            let paid = payment_repository::captured_sum_in_tx(&mut tx, session_id).await?;
            if paid >= total {
                table_session_repository::set_status_in_tx(&mut tx, session_id, "closed").await?;
                crate::services::print_service::queue_in_tx(
                    &mut tx,
                    session.branch_id,
                    None,
                    Some(session_id),
                    "counter",
                    "receipt",
                )
                .await?;
            }
        }
    }

    audit_repository::record(
        &mut *tx,
        None,
        "billing.square_payment",
        Some("payment"),
        Some(payment.id),
        Some(&format!(
            "square {} {} via {source}",
            locked.amount_yen, new_status
        )),
    )
    .await?;
    tx.commit().await?;
    Ok(())
}

/// Cancels a pending Square payment at the device, then
/// syncs the row through the settle path.
pub async fn cancel_session_payment(pool: &PgPool, payment_id: i64) -> Result<(), AppError> {
    let Some(client) = SquareClient::from_config() else {
        return Ok(());
    };
    let payment = payment_repository::find(pool, payment_id)
        .await?
        .ok_or(AppError::NotFound)?;
    if payment.status != crate::models::ordering::PaymentStatus::Pending {
        return Ok(());
    }
    // A row whose create timed out may still have a live
    // checkout on the device: learn its id first (the same
    // idempotent create), and refuse rather than end the
    // row blind when Square cannot be reached.
    let checkout_id = match payment.square_checkout_id.clone() {
        Some(id) => id,
        None => match attach_missing_checkout(pool, payment_id).await? {
            Some(id) => id,
            None => {
                let still_pending = payment_repository::find(pool, payment_id)
                    .await?
                    .is_some_and(|p| p.status == crate::models::ordering::PaymentStatus::Pending);
                if still_pending {
                    return Err(AppError::Conflict(
                        crate::staff_text::current().square_unreachable.to_string(),
                    ));
                }
                return Ok(());
            }
        },
    };
    let _ = client.cancel_terminal_checkout(&checkout_id).await;
    apply_checkout_status(pool, &checkout_id, "cancel").await
}

/// The reconcile sweep: re-apply every still-pending Square
/// checkout. A lost webhook therefore delays a settlement
/// by one sweep, not forever.
pub async fn reconcile_pending(pool: &PgPool) -> Result<usize, AppError> {
    if SquareClient::from_config().is_none() {
        return Ok(0);
    }
    // Every pending row, those still without a checkout id
    // included (CR-8): the sweep attaches them.
    let pending = payment_repository::list_pending_square(pool, 200).await?;
    let mut applied = 0;
    for payment in pending {
        if sync_pending_payment(pool, payment.id, "reconcile")
            .await
            .is_ok()
        {
            applied += 1;
        }
    }
    applied += crate::services::refund_service::sweep_square_refunds(pool).await?;
    Ok(applied)
}

/// The reconcile worker: every 30 seconds, re-apply every
/// still-pending Square checkout, so a lost webhook delays
/// a settlement by seconds, not forever. Registered in
/// server main like the other background workers.
pub async fn run_reconcile_worker(pool: PgPool, mut shutdown: tokio::sync::watch::Receiver<bool>) {
    loop {
        match reconcile_pending(&pool).await {
            Ok(count) if count > 0 => {
                tracing::info!("square reconcile: {count} pending checkouts re-checked");
            }
            Ok(_) => {}
            Err(e) => tracing::error!("square reconcile failed: {e:?}"),
        }
        tokio::select! {
            () = tokio::time::sleep(std::time::Duration::from_secs(30)) => {}
            _ = shutdown.changed() => return,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn square_calls_are_bounded() {
        // SQS-17: no Square call can hold a request longer
        // than the timeouts.
        assert_eq!(CONNECT_TIMEOUT, std::time::Duration::from_secs(5));
        assert_eq!(REQUEST_TIMEOUT, std::time::Duration::from_secs(10));
    }

    #[test]
    fn square_statuses_classify() {
        assert_eq!(classify_status(200), Ok(()));
        assert_eq!(classify_status(201), Ok(()));
        assert_eq!(classify_status(400), Err(CallError::Refused));
        assert_eq!(classify_status(401), Err(CallError::Refused));
        assert_eq!(classify_status(404), Err(CallError::Refused));
        assert_eq!(classify_status(408), Err(CallError::Unknown));
        assert_eq!(classify_status(429), Err(CallError::Unknown));
        assert_eq!(classify_status(500), Err(CallError::Unknown));
        assert_eq!(classify_status(503), Err(CallError::Unknown));
    }

    #[test]
    fn status_mapping() {
        assert_eq!(payment_status_for("COMPLETED"), Some("captured"));
        assert_eq!(payment_status_for("CANCELED"), Some("cancelled"));
        assert_eq!(payment_status_for("FAILED"), Some("failed"));
        assert_eq!(payment_status_for("PENDING"), None);
        assert_eq!(payment_status_for("IN_PROGRESS"), None);
        assert_eq!(payment_status_for("CANCEL_REQUESTED"), None);
    }

    #[test]
    fn checkout_view_reads_the_envelope() {
        let body = serde_json::json!({
            "checkout": {
                "id": "chk_123",
                "status": "COMPLETED",
                "amount_money": { "amount": 900, "currency": "JPY" },
                "payment_ids": ["pay_456"],
            }
        });
        let view = checkout_view(&body).unwrap();
        assert_eq!(view.id, "chk_123");
        assert_eq!(view.status, "COMPLETED");
        assert_eq!(view.amount_yen, Some(900));
        assert_eq!(view.payment_id.as_deref(), Some("pay_456"));
    }

    #[test]
    fn signature_round_trip_and_tampering() {
        use base64::Engine as _;
        let key = "sq-signature-key";
        let url = "https://example.trycloudflare.com/square/webhook";
        let body = br#"{"event_id":"e1","type":"terminal.checkout.updated"}"#;
        let mac = hmac_util::hmac_sha256(key.as_bytes(), &[url.as_bytes(), body]);
        let signature = base64::engine::general_purpose::STANDARD.encode(mac);
        assert!(verify_webhook_signature(key, url, body, &signature));
        // A tampered body fails.
        let mut tampered = body.to_vec();
        tampered[2] ^= 1;
        assert!(!verify_webhook_signature(key, url, &tampered, &signature));
        // A wrong key fails.
        assert!(!verify_webhook_signature("other", url, body, &signature));
        // A malformed signature fails, never panics.
        assert!(!verify_webhook_signature(
            key,
            url,
            body,
            "!!!not-base64!!!"
        ));
    }
}
