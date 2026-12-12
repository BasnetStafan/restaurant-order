//! The CloudPRNT receiver: POST / GET / DELETE on
//! /cloudprnt, on the Printer surface (no staff session,
//! no CSRF — it authenticates by HTTP Basic, the
//! protocol's own mechanism; see docs/CLOUDPRNT.md).
//!
//! The handlers stay thin: the auth gate, the protocol
//! parsing, the status codes. The queue work lives in
//! services::cloudprnt_service.

use std::net::SocketAddr;

use axum::extract::{ConnectInfo, Query, State};
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::{IntoResponse, Response};
use serde::Deserialize;
use sqlx::PgPool;

use crate::config::PrinterChannel;
use crate::services::cloudprnt_service::{self, AuthGate, FetchOutcome, PollInfo, PollOutcome};

/// The gate every CloudPRNT request passes first:
/// answers 404 while no CloudPRNT credentials are
/// configured, 429 while the source is inside an RP-07
/// failure-throttle lock, 401 (with the Basic challenge
/// the printer retries against) when they are missing or
/// wrong, and None when the request may proceed.
/// The request's resolved printer context (W1): the
/// branch its MAC belongs to and that branch's effective
/// settings. A MAC no branch knows resolves to the
/// default branch's settings, whose station matcher then
/// refuses it — the pre-branch behaviour for an unknown
/// MAC.
struct ResolvedPrinters {
    /// The resolved branch.
    branch_id: i64,
    /// The resolved branch's effective settings.
    printers: crate::services::printer_settings::EffectivePrinters,
}

async fn gate(
    pool: &PgPool,
    headers: &HeaderMap,
    peer: SocketAddr,
    mac: Option<&str>,
) -> (Option<Response>, ResolvedPrinters) {
    // One settings snapshot per branch per request
    // serves both the auth gate and the station routing
    // below it. The branch is resolved by the request's
    // MAC across every branch's stations.
    let all = crate::services::printer_settings::load_all_effective(pool).await;
    let resolved = mac.and_then(|presented| {
        all.iter()
            .find(|(_, printers)| printers.station_for_mac(presented).is_some())
    });
    let (branch_id, printers) = match resolved {
        Some((branch_id, printers)) => (*branch_id, printers.clone()),
        None => {
            let (branch_id, printers) = all.first().cloned().unwrap_or((
                1,
                crate::services::printer_settings::EffectivePrinters::from_config(),
            ));
            (branch_id, printers)
        }
    };
    let resolved_printers = ResolvedPrinters {
        branch_id,
        printers,
    };
    let printers = &resolved_printers.printers;
    let authorization = headers
        .get(header::AUTHORIZATION)
        .and_then(|value| value.to_str().ok());
    // The RP-07 failure throttle wraps the credential
    // check: while credentials are configured, a source
    // (printer MAC + address) with too many recent
    // failures is refused BEFORE the check runs — for
    // page-stored credentials that check is a full Argon2
    // verification on the blocking pool shared with staff
    // logins. Only failures are recorded, and a success
    // clears the source's counters, so a correctly
    // configured printer is never held out by traffic.
    let source_ip =
        crate::staff_ip_guard::effective_ip(&peer, headers).map(|addr| addr.to_string());
    let mac_key = mac.unwrap_or("");
    let any_configured = all
        .iter()
        .any(|(_, printers)| printers.any_cloudprnt_auth_configured());
    if any_configured
        && let Some(ip) = &source_ip
        && crate::auth_throttle::cloudprnt_is_blocked(mac_key, ip)
    {
        tracing::warn!("cloudprnt authentication throttled for mac {mac_key} from {ip}");
        return (
            Some(StatusCode::TOO_MANY_REQUESTS.into_response()),
            resolved_printers,
        );
    }
    // S3-05: the gate checks the pair of the station this
    // request's MAC maps to (the same MAC hint the
    // throttle keys on), so a station with its own pair
    // no longer answers to the other station's — or the
    // shared — credential. W1: the MAC's own branch
    // supplies the pair; a MAC no branch knows is checked
    // against every branch's shared pair, and passes if
    // any branch accepts it (station routing below still
    // refuses the unknown MAC itself).
    let station = mac.and_then(|presented| printers.station_for_mac(presented));
    let gate_result = if resolved.is_some() {
        cloudprnt_service::auth_gate(printers, station, authorization).await
    } else {
        let mut result = if any_configured {
            AuthGate::Rejected
        } else {
            AuthGate::Unconfigured
        };
        for (_, candidate) in &all {
            if cloudprnt_service::auth_gate(candidate, None, authorization).await == AuthGate::Ok {
                result = AuthGate::Ok;
                break;
            }
        }
        result
    };
    let refusal = match gate_result {
        AuthGate::Ok => {
            if let Some(ip) = &source_ip {
                crate::auth_throttle::cloudprnt_record_success(mac_key, ip);
            }
            None
        }
        AuthGate::Unconfigured => Some(StatusCode::NOT_FOUND.into_response()),
        AuthGate::Rejected => {
            if let Some(ip) = &source_ip {
                crate::auth_throttle::cloudprnt_record_failure(mac_key, ip);
            }
            Some(
                (
                    StatusCode::UNAUTHORIZED,
                    [(header::WWW_AUTHENTICATE, "Basic realm=\"cloudprnt\"")],
                )
                    .into_response(),
            )
        }
    };
    (refusal, resolved_printers)
}

/// Resolves the station for a request's MAC address:
/// the query parameter is the protocol field; the
/// X-Star-Mac header is its documented equivalent
/// (Protocol Guide, Client HTTP Request Headers). A
/// station counts only while it is on the cloudprnt
/// channel; anything else is forbidden.
fn cloudprnt_station(
    printers: &crate::services::printer_settings::EffectivePrinters,
    headers: &HeaderMap,
    mac: Option<&str>,
) -> Option<&'static str> {
    let presented = mac.map(str::to_string).or_else(|| {
        headers
            .get("x-star-mac")
            .and_then(|value| value.to_str().ok())
            .map(str::to_string)
    })?;
    let station = printers.station_for_mac(&presented)?;
    if printers.station(station).channel == PrinterChannel::CloudPrnt {
        Some(station)
    } else {
        None
    }
}

/// The token for a fetch or confirmation: the query
/// parameter, or its X-Star-Token header equivalent.
fn request_token(headers: &HeaderMap, token: Option<String>) -> Option<String> {
    token.or_else(|| {
        headers
            .get("x-star-token")
            .and_then(|value| value.to_str().ok())
            .map(str::to_string)
    })
}

/// Handles one printer poll (POST): the JSON body names
/// the printer by MAC; the answer offers a job or not.
pub async fn poll(
    State(pool): State<PgPool>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    body: axum::body::Bytes,
) -> Response {
    // The poll body names the printer; peek at its MAC
    // only to key the auth throttle. The authoritative
    // parse still happens after the gate, below.
    let mac_hint = serde_json::from_slice::<serde_json::Value>(&body)
        .ok()
        .and_then(|value| {
            value
                .get("printerMAC")
                .and_then(|field| field.as_str())
                .map(str::to_string)
        });
    let (refusal, resolved) = gate(&pool, &headers, peer, mac_hint.as_deref()).await;
    if let Some(response) = refusal {
        return response;
    }
    let printers = &resolved.printers;
    let Ok(value) = serde_json::from_slice::<serde_json::Value>(&body) else {
        return StatusCode::BAD_REQUEST.into_response();
    };
    let Some(printer_mac) = value
        .get("printerMAC")
        .and_then(|field| field.as_str())
        .filter(|mac| !mac.is_empty())
    else {
        return StatusCode::BAD_REQUEST.into_response();
    };
    let info = PollInfo {
        printer_mac: printer_mac.to_string(),
        job_token: value
            .get("jobToken")
            .and_then(|field| field.as_str())
            .map(str::to_string),
        printing_in_progress: value
            .get("printingInProgress")
            .and_then(|field| field.as_bool())
            .unwrap_or(false),
        status_code: value
            .get("statusCode")
            .and_then(|field| field.as_str())
            .map(str::to_string),
    };
    match cloudprnt_service::handle_poll(&pool, resolved.branch_id, printers, &info).await {
        Ok(PollOutcome::Forbidden) => StatusCode::FORBIDDEN.into_response(),
        Ok(PollOutcome::Answer {
            job_ready,
            job_token,
        }) => {
            let mut body = serde_json::json!({ "jobReady": job_ready });
            if job_ready {
                body["mediaTypes"] = serde_json::json!([cloudprnt_service::MEDIA_TYPE_STARPRNT]);
                body["jobToken"] = serde_json::json!(job_token);
            }
            axum::Json(body).into_response()
        }
        Err(e) => {
            tracing::error!("cloudprnt poll failed: {e}");
            StatusCode::INTERNAL_SERVER_ERROR.into_response()
        }
    }
}

/// The fetch step's query parameters (Protocol Guide,
/// Print job requests). The `uid` is echoed by the
/// printer and carried for protocol completeness; the
/// server does not interpret it.
#[derive(Deserialize)]
#[allow(dead_code)]
pub struct JobQuery {
    /// Unique ID the printer echoes (server-assigned at
    /// deploy time); carried, not interpreted.
    pub uid: Option<String>,
    /// The media type the printer asks for.
    #[serde(rename = "type")]
    pub media_type: Option<String>,
    /// The printer's MAC address.
    pub mac: Option<String>,
    /// The offered job's token.
    pub token: Option<String>,
}

/// Handles one job fetch (GET): serves the claimed job's
/// bytes, idempotently, until the confirmation settles
/// the claim.
pub async fn job_fetch(
    State(pool): State<PgPool>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Query(query): Query<JobQuery>,
) -> Response {
    // The throttle key: the MAC as this request asserts
    // it — the query parameter, or its header equivalent
    // (the same sources station routing reads).
    let mac_hint = query.mac.clone().or_else(|| {
        headers
            .get("x-star-mac")
            .and_then(|value| value.to_str().ok())
            .map(str::to_string)
    });
    let (refusal, resolved) = gate(&pool, &headers, peer, mac_hint.as_deref()).await;
    if let Some(response) = refusal {
        return response;
    }
    let printers = &resolved.printers;
    let Some(station) = cloudprnt_station(printers, &headers, query.mac.as_deref()) else {
        return StatusCode::FORBIDDEN.into_response();
    };
    if let Some(requested) = query.media_type.as_deref()
        && requested != cloudprnt_service::MEDIA_TYPE_STARPRNT
    {
        return StatusCode::UNSUPPORTED_MEDIA_TYPE.into_response();
    }
    let Some(token) = request_token(&headers, query.token) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    match cloudprnt_service::handle_fetch(&pool, resolved.branch_id, printers, station, &token)
        .await
    {
        Ok(FetchOutcome::Bytes(bytes)) => (
            [(header::CONTENT_TYPE, cloudprnt_service::MEDIA_TYPE_STARPRNT)],
            bytes,
        )
            .into_response(),
        Ok(FetchOutcome::NotFound) => StatusCode::NOT_FOUND.into_response(),
        Err(e) => {
            tracing::error!("cloudprnt fetch failed: {e}");
            StatusCode::INTERNAL_SERVER_ERROR.into_response()
        }
    }
}

/// The confirmation step's query parameters (Protocol
/// Guide, Print job confirmation). `uid` and `retry`
/// are carried for protocol completeness; the server
/// does not interpret them.
#[derive(Deserialize)]
#[allow(dead_code)]
pub struct ConfirmQuery {
    /// Unique ID the printer echoes.
    pub uid: Option<String>,
    /// The printer's MAC address.
    pub mac: Option<String>,
    /// The print result's status code ("200 OK", ...).
    pub code: Option<String>,
    /// The job's token.
    pub token: Option<String>,
    /// Retransmission counter on repeated confirmations.
    pub retry: Option<u32>,
}

/// Handles one print confirmation (DELETE): settles the
/// claim — printed on a 2xx code, released back to the
/// queue otherwise — and always acks 200, so a retried
/// confirmation for an already-settled job reads as
/// success.
pub async fn job_confirm(
    State(pool): State<PgPool>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Query(query): Query<ConfirmQuery>,
) -> Response {
    let mac_hint = query.mac.clone().or_else(|| {
        headers
            .get("x-star-mac")
            .and_then(|value| value.to_str().ok())
            .map(str::to_string)
    });
    let (refusal, resolved) = gate(&pool, &headers, peer, mac_hint.as_deref()).await;
    if let Some(response) = refusal {
        return response;
    }
    let printers = &resolved.printers;
    let Some(station) = cloudprnt_station(printers, &headers, query.mac.as_deref()) else {
        return StatusCode::FORBIDDEN.into_response();
    };
    let Some(code) = query.code.as_deref() else {
        return StatusCode::BAD_REQUEST.into_response();
    };
    let token = request_token(&headers, query.token);
    match cloudprnt_service::handle_confirm(
        &pool,
        resolved.branch_id,
        station,
        token.as_deref(),
        code,
    )
    .await
    {
        Ok(()) => StatusCode::OK.into_response(),
        Err(e) => {
            tracing::error!("cloudprnt confirmation failed: {e}");
            StatusCode::INTERNAL_SERVER_ERROR.into_response()
        }
    }
}
