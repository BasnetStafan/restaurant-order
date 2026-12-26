//! Square webhook receiver: no session, no CSRF — the
//! HMAC signature is the authentication (compare the
//! CloudPRNT surface). A verified event is deduped on
//! `webhook_events` and applied through the same settle
//! path the reconcile sweep uses; anything unverifiable
//! is refused and settles nothing.

use axum::body::Bytes;
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use sqlx::PgPool;

use crate::services::square_service;

pub async fn webhook(State(pool): State<PgPool>, headers: HeaderMap, body: Bytes) -> Response {
    let config = &crate::config::CONFIG;
    let (Some(key), Some(url)) = (
        &config.square_webhook_signature_key,
        &config.square_webhook_url,
    ) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let signature = headers
        .get("x-square-hmacsha256-signature")
        .and_then(|value| value.to_str().ok());
    match signature {
        Some(sig) if square_service::verify_webhook_signature(key, url, &body, sig) => {
            // The signature is Square's; the payload below is
            // still only a hint — settlement re-reads the
            // checkout from Square before moving money state.
        }
        _ => return StatusCode::FORBIDDEN.into_response(),
    }
    let Ok(event) = serde_json::from_slice::<serde_json::Value>(&body) else {
        return StatusCode::BAD_REQUEST.into_response();
    };
    let event_id = event.get("event_id").and_then(|v| v.as_str());
    let event_type = event.get("type").and_then(|v| v.as_str());
    if let (Some(event_id), Some(event_type)) = (event_id, event_type) {
        match square_service::record_event(&pool, event_id, event_type).await {
            Ok(true) => {
                if event_type == "terminal.checkout.updated"
                    && let Some(checkout_id) = event
                        .pointer("/data/object/checkout/id")
                        .and_then(|v| v.as_str())
                    && let Err(e) =
                        square_service::apply_checkout_status(&pool, checkout_id, "webhook").await
                {
                    // The dedupe row stands and the
                    // reconcile sweep is the net: ack
                    // so Square does not storm retries.
                    tracing::error!("square webhook apply failed for {checkout_id}: {e:?}");
                }
                // Phase 5 (CR-9): a refund's status moved. The
                // payload is a hint; the status is re-read
                // from Square. A refund not yet attached (still
                // SENDING) is left to the sweep.
                if event_type == "refund.updated"
                    && let Some(square_refund_id) = event
                        .pointer("/data/object/refund/id")
                        .and_then(|v| v.as_str())
                    && let Ok(Some(request_id)) =
                        crate::repositories::refund_repository::find_square_request_by_refund_id(
                            &pool,
                            square_refund_id,
                        )
                        .await
                    && let Err(e) =
                        crate::services::refund_service::follow_square_refund(&pool, request_id)
                            .await
                {
                    tracing::error!("square refund follow-up failed for {square_refund_id}: {e:?}");
                }
            }
            Ok(false) => {} // redelivery: already applied
            Err(e) => {
                tracing::error!("square webhook dedupe failed: {e:?}");
                return StatusCode::INTERNAL_SERVER_ERROR.into_response();
            }
        }
    }
    StatusCode::OK.into_response()
}
