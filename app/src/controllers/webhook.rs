//! The KOMOJU webhook receiver: POST /webhooks/komoju, on
//! the Webhook surface (no session, no CSRF — it
//! authenticates by HMAC signature).
//!
//! The discipline (carried from the EC store):
//! - The hex HMAC-SHA256 signature over the RAW body is
//!   verified BEFORE the body is parsed.
//! - Without a configured webhook secret the route answers
//!   404: an unconfigured integration does not expose the
//!   endpoint at all.
//! - Signature failures and unparseable bodies are 400s.
//! - Events are recorded by their body id first; a
//!   redelivery is acked without re-applying.
//! - A transient failure is a 500 so KOMOJU redelivers; a
//!   processed or deliberately-ignored event is a fast 200.

use axum::body::Bytes;
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use sqlx::PgPool;

use crate::config::CONFIG;
use crate::error::AppError;
use crate::repositories::payment_repository;
use crate::services::billing_service;

/// Handles one delivery.
pub async fn komoju(State(pool): State<PgPool>, headers: HeaderMap, body: Bytes) -> Response {
    let Some(secret) = CONFIG.komoju_webhook_secret.as_deref() else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let signature = headers
        .get("X-Komoju-Signature")
        .and_then(|value| value.to_str().ok())
        .unwrap_or("");
    if !crate::hmac_util::verify_hmac_sha256_hex(secret.as_bytes(), &body, signature) {
        tracing::warn!("KOMOJU webhook rejected: signature mismatch");
        return StatusCode::BAD_REQUEST.into_response();
    }
    let Ok(value) = serde_json::from_slice::<serde_json::Value>(&body) else {
        tracing::warn!("KOMOJU webhook rejected: body is not JSON");
        return StatusCode::BAD_REQUEST.into_response();
    };
    let Some(event_id) = value.get("id").and_then(serde_json::Value::as_str) else {
        tracing::warn!("KOMOJU webhook rejected: event without id");
        return StatusCode::BAD_REQUEST.into_response();
    };
    let event_type = value
        .get("type")
        .and_then(serde_json::Value::as_str)
        .unwrap_or("");

    // The ledger write precedes processing (the dedupe
    // guarantee); a crash between here and the capture's
    // commit is covered by the sweeper's re-check pass
    // (S3-07, billing_service::recheck_stale_pendings),
    // which re-fetches stale pendings before failing them.
    match payment_repository::record_webhook_event(&pool, event_id, event_type).await {
        Ok(true) => {}
        Ok(false) => return StatusCode::OK.into_response(),
        Err(e) => {
            tracing::error!("KOMOJU webhook ledger failed: {e}");
            return StatusCode::INTERNAL_SERVER_ERROR.into_response();
        }
    }

    // Non-payment events (pings, session events) are recorded
    // and acked; payment events carry the payment object.
    let sighting = value
        .get("data")
        .and_then(|data| crate::komoju::parse_payment(data).ok());
    let Some(sighting) = sighting else {
        return StatusCode::OK.into_response();
    };
    // Our payment: the external order number is our payment
    // ID; the session id is the fallback key.
    let payment = match sighting
        .external_order_num
        .as_deref()
        .and_then(|num| num.parse::<i64>().ok())
    {
        Some(id) => payment_repository::find(&pool, id).await,
        None => match sighting.session_id.as_deref() {
            Some(session_id) => payment_repository::find_by_komoju_session(&pool, session_id).await,
            None => Ok(None),
        },
    };
    let payment = match payment {
        Ok(Some(payment)) => payment,
        Ok(None) => {
            tracing::warn!("KOMOJU webhook for an unknown payment; recorded and acked");
            return StatusCode::OK.into_response();
        }
        Err(e) => {
            tracing::error!("KOMOJU webhook payment lookup failed: {e}");
            let _ = payment_repository::forget_webhook_event(&pool, event_id).await;
            return StatusCode::INTERNAL_SERVER_ERROR.into_response();
        }
    };
    match billing_service::apply_capture(&pool, payment.id, &sighting).await {
        Ok(_) => StatusCode::OK.into_response(),
        Err(AppError::Conflict(message)) => {
            // Deliberate refusal (amount mismatch): the
            // payment is failed; redelivery changes nothing.
            tracing::error!("KOMOJU webhook capture refused: {message}");
            StatusCode::OK.into_response()
        }
        Err(e) => {
            // Transient: forget the ledger row so the
            // redelivery KOMOJU sends on the 500 can apply.
            tracing::error!("KOMOJU webhook handling failed: {e}");
            let _ = payment_repository::forget_webhook_event(&pool, event_id).await;
            StatusCode::INTERNAL_SERVER_ERROR.into_response()
        }
    }
}
