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
            http: reqwest::Client::new(),
        })
    }

    async fn send_json(
        &self,
        request: reqwest::RequestBuilder,
    ) -> Result<serde_json::Value, AppError> {
        let response = request.bearer_auth(&self.token).send().await.map_err(|e| {
            tracing::error!("Square API request failed: {e}");
            AppError::Conflict("square request failed".to_string())
        })?;
        let status = response.status();
        let body: serde_json::Value = response.json().await.map_err(|e| {
            tracing::error!("Square API response was not JSON: {e}");
            AppError::Conflict("square response unreadable".to_string())
        })?;
        if !status.is_success() {
            tracing::error!("Square API answered {status}: {body}");
            return Err(AppError::Conflict(format!("square answered {status}")));
        }
        Ok(body)
    }

    /// Creates a Terminal checkout that pushes `amount_yen`
    /// to the configured device. The idempotency key makes a
    /// retry create the same checkout, never a second charge.
    pub async fn create_terminal_checkout(
        &self,
        payment_id: i64,
        amount_yen: i64,
    ) -> Result<CheckoutView, AppError> {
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
        checkout_view(&body)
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
    ) -> Result<(String, String), AppError> {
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
        let refund = body
            .get("refund")
            .ok_or_else(|| AppError::Conflict("square refund missing".to_string()))?;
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
        Ok((id, status))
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
    /// The terminal could not be given the checkout; the
    /// payment row was marked failed, nothing is pending.
    TerminalUnreachable,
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
                .msg_that_business_day_is_already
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
        Ok(view) => {
            let mut tx = pool.begin().await?;
            let attached =
                payment_repository::attach_square_checkout(&mut tx, payment_id, &view.id).await;
            tx.commit().await?;
            match attached {
                Ok(()) => Ok(SquareStart::Started {
                    payment_id,
                    checkout_id: view.id,
                }),
                Err(e) => {
                    // The checkout exists at Square but we
                    // cannot point at it: end the row so it
                    // never blocks the bill as in-flight.
                    tracing::error!(
                        "Square checkout attach failed for payment {payment_id}: {e:?}"
                    );
                    let mut tx = pool.begin().await?;
                    payment_repository::apply_square_outcome_in_tx(
                        &mut tx, payment_id, "failed", None,
                    )
                    .await?;
                    tx.commit().await?;
                    Ok(SquareStart::TerminalUnreachable)
                }
            }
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

    if new_status == "captured"
        && let Some(session_id) = locked.table_session_id
    {
        let session = table_session_repository::find_by_id_in_tx(&mut tx, session_id)
            .await?
            .ok_or(AppError::NotFound)?;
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
    let Some(checkout_id) = payment.square_checkout_id.clone() else {
        return Ok(());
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
    let pending = payment_repository::list_pending_square(pool, 50).await?;
    let mut applied = 0;
    for payment in pending {
        if let Some(checkout_id) = &payment.square_checkout_id
            && apply_checkout_status(pool, checkout_id, "reconcile")
                .await
                .is_ok()
        {
            applied += 1;
        }
    }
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
