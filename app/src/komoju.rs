//! The KOMOJU client (adapted from the EC store's client):
//! the only module that talks to KOMOJU. Hosted sessions
//! only — the customer pays on KOMOJU's page; this app never
//! sees card data.
//!
//! Authentication is HTTP Basic with the secret key as the
//! username and an empty password. Amounts are tax-inclusive
//! totals, so session creation passes `tax: 0` and the total
//! is the amount itself; every sighting of a payment is
//! checked against the payment row's amount by the billing
//! service.
//!
//! Capture detection keys off the payment object inside the
//! session, never the session status string alone (KOMOJU
//! spells it two ways).

use serde_json::{Value, json};

use crate::config::CONFIG;

/// A KOMOJU payment sighting, reduced to what billing needs.
pub struct ProviderPayment {
    /// KOMOJU payment ID.
    pub id: String,
    /// Provider status (captured / authorized / ...).
    pub status: String,
    /// Total charged (amount + tax), whole yen.
    pub total_yen: i64,
    /// Our payment ID, echoed back (external_order_num).
    pub external_order_num: Option<String>,
    /// The session this payment belongs to.
    pub session_id: Option<String>,
}

/// A fetched session: status text plus its payment, if any.
pub struct SessionState {
    /// Provider session status text.
    pub status: String,
    /// The payment object, once one exists.
    pub payment: Option<ProviderPayment>,
    /// The hosted page URL, while the session carries one
    /// (S3-08: a repeated payment start sends the customer
    /// back to the SAME hosted session instead of minting
    /// a second live one).
    pub session_url: Option<String>,
}

/// A created hosted session.
pub struct CreatedSession {
    /// KOMOJU session ID.
    pub session_id: String,
    /// The hosted page URL to send the customer to.
    pub session_url: String,
}

/// The client, when KOMOJU is configured.
pub struct KomojuClient {
    client: reqwest::Client,
    base_url: String,
    secret_key: String,
}

/// Builds the client from config; None when KOMOJU is not
/// configured (the prepay choice stays hidden then).
pub fn client() -> Option<KomojuClient> {
    if !CONFIG.komoju_configured() {
        return None;
    }
    let http = reqwest::Client::builder()
        .connect_timeout(std::time::Duration::from_secs(5))
        .timeout(std::time::Duration::from_secs(20))
        .build()
        .ok()?;
    Some(KomojuClient {
        client: http,
        base_url: CONFIG.komoju_api_base_url(),
        secret_key: CONFIG.komoju_secret_key.clone()?,
    })
}

impl KomojuClient {
    /// One authenticated request; parses the JSON answer.
    /// Error bodies are surfaced as a short message only.
    async fn send(
        &self,
        method: reqwest::Method,
        path: &str,
        body: Option<Value>,
    ) -> Result<Value, String> {
        let mut request = self
            .client
            .request(method, format!("{}{path}", self.base_url))
            .basic_auth(&self.secret_key, Some(""));
        if let Some(body) = body {
            request = request.json(&body);
        }
        let response = request.send().await.map_err(|e| e.to_string())?;
        let status = response.status();
        let text = response.text().await.map_err(|e| e.to_string())?;
        if !status.is_success() {
            let message = serde_json::from_str::<Value>(&text)
                .ok()
                .and_then(|v| v.get("message").and_then(Value::as_str).map(str::to_string))
                .unwrap_or_else(|| text.chars().take(200).collect());
            return Err(format!("KOMOJU {status}: {message}"));
        }
        serde_json::from_str(&text).map_err(|e| format!("unparseable KOMOJU answer: {e}"))
    }

    /// Creates a hosted session for one payment. Capture is
    /// automatic; the payment method choice is left to
    /// KOMOJU's page (the account's enabled methods).
    pub async fn create_session(
        &self,
        amount_yen: i64,
        return_url: &str,
        cancel_url: &str,
        external_order_num: &str,
    ) -> Result<CreatedSession, String> {
        let body = json!({
            "amount": amount_yen,
            "tax": 0,
            "currency": "JPY",
            "return_url": return_url,
            "cancel_url": cancel_url,
            "default_locale": "ja",
            "payment_data": {
                "external_order_num": external_order_num,
                "capture": "auto",
            },
        });
        let answer = self
            .send(reqwest::Method::POST, "/api/v1/sessions", Some(body))
            .await?;
        let session_id = answer
            .get("id")
            .and_then(Value::as_str)
            .ok_or("session without id")?;
        let session_url = answer
            .get("session_url")
            .and_then(Value::as_str)
            .ok_or("session without session_url")?;
        Ok(CreatedSession {
            session_id: session_id.to_string(),
            session_url: session_url.to_string(),
        })
    }

    /// Fetches a session server-side (the return re-check and
    /// the webhook cross-check both read state this way,
    /// never from the redirect).
    pub async fn fetch_session(&self, session_id: &str) -> Result<SessionState, String> {
        let answer = self
            .send(
                reqwest::Method::GET,
                &format!("/api/v1/sessions/{session_id}"),
                None,
            )
            .await?;
        let payment = match answer.get("payment") {
            Some(payment) if !payment.is_null() => Some(parse_payment(payment)?),
            _ => None,
        };
        Ok(SessionState {
            status: answer
                .get("status")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string(),
            payment,
            session_url: answer
                .get("session_url")
                .and_then(Value::as_str)
                .map(str::to_string),
        })
    }
}

/// Translates one KOMOJU payment object.
pub fn parse_payment(value: &Value) -> Result<ProviderPayment, String> {
    let get_str = |key: &str| value.get(key).and_then(Value::as_str);
    Ok(ProviderPayment {
        id: get_str("id").ok_or("payment without id")?.to_string(),
        status: get_str("status").unwrap_or_default().to_string(),
        total_yen: value
            .get("total")
            .and_then(Value::as_i64)
            .unwrap_or_else(|| value.get("amount").and_then(Value::as_i64).unwrap_or(0)),
        external_order_num: get_str("external_order_num").map(str::to_string),
        session_id: get_str("session_id").map(str::to_string),
    })
}
