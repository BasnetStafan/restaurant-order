//! CloudPRNT delivery: Star printers poll this service
//! over HTTPS and pull their jobs, instead of the worker
//! pushing bytes over TCP. The protocol contract is
//! pinned in docs/CLOUDPRNT.md (Star CloudPRNT Protocol
//! Guide 2.6.1); this module owns the server half.
//!
//! print_jobs stays the single queue: a poll claims the
//! oldest due job for the printer's station, the fetch
//! serves the same rendered bytes the TCP worker sends,
//! and the printer's confirmation settles the claim.

use base64::Engine;
use sqlx::PgPool;

use crate::config::{CONFIG, PrinterChannel, PrinterFormat};
use crate::error::AppError;
use crate::repositories::print_job_repository;
use crate::services::print_service;

/// The one media type this server serves: the StarPRNT
/// command streams the renderer produces. The mC-Print
/// series accepts it on every firmware version (Protocol
/// Guide, Content Media Types).
pub const MEDIA_TYPE_STARPRNT: &str = "application/vnd.star.starprnt";

/// What one printer poll reported, lifted out of the
/// protocol JSON by the controller.
#[derive(Debug, Default)]
pub struct PollInfo {
    /// The printer's Ethernet MAC address: its identity.
    pub printer_mac: String,
    /// The job token the printer is working on, when it
    /// is in the middle of a job.
    pub job_token: Option<String>,
    /// Whether the printer is mid-print right now.
    pub printing_in_progress: bool,
    /// The printer's status line from the poll body,
    /// still percent-encoded ("200%20OK"), when it sent
    /// one.
    pub status_code: Option<String>,
}

/// The decision one poll resolves to, before any queue
/// mutation. `decide_poll` is pure so the whole matrix is
/// unit-tested without a database.
#[derive(Debug, PartialEq, Eq)]
pub enum PollAction {
    /// Not a station this endpoint serves: unknown MAC,
    /// or the station is on the TCP channel.
    Forbidden,
    /// The station polls by CloudPRNT but is configured
    /// for ESC/POS bytes, which CloudPRNT cannot carry:
    /// serve nothing until the deploy is fixed.
    Misconfigured,
    /// The printer cannot take a job right now: it is
    /// mid-print, or its status line reports something
    /// other than the healthy 2xx family (cover open,
    /// offline, out of paper). Offer nothing new and
    /// change nothing: an outstanding claim is left to
    /// the claim timeout, the designed escape.
    Busy,
    /// A job is claimed and not yet confirmed: offer
    /// nothing, release nothing. Inside its claim window a
    /// claim is settled only by the printer's confirmation
    /// (a 2xx settles it printed, any other code releases
    /// it) or by the claim timeout. A poll never re-offers
    /// it and never releases it: a poll that lands between
    /// the fetch and the confirmation, or a firmware that
    /// does not echo the token, used to release a job the
    /// printer was already printing, and the job then
    /// printed again after the backoff (2026-12-12).
    HoldClaim,
    /// Claim the oldest due job and offer it.
    OfferNew,
    /// Nothing to offer.
    NoJob,
}

/// Resolves one poll to its action. The inputs are the
/// facts the async handler gathered: whether the MAC is
/// a configured station, that station's channel and
/// format, the outstanding claim's token, and whether a
/// due job waits behind the claim.
pub fn decide_poll(
    station_known: bool,
    channel: PrinterChannel,
    format: PrinterFormat,
    claim_token: Option<&str>,
    poll: &PollInfo,
    has_due_job: bool,
) -> PollAction {
    if !station_known || channel != PrinterChannel::CloudPrnt {
        return PollAction::Forbidden;
    }
    if format != PrinterFormat::StarPrnt {
        return PollAction::Misconfigured;
    }
    // A busy printer is offered nothing, and nothing is
    // released into it (CR-02, CR-09): mid-print, or a
    // status line outside the healthy 2xx family. This
    // deliberately precedes the claim logic — releasing
    // a claim because a busy printer's poll carries no
    // token would burn the job's attempts on paper that
    // never moves.
    let printer_busy = poll.printing_in_progress
        || poll
            .status_code
            .as_deref()
            .is_some_and(|code| !status_reports_ready(code));
    if printer_busy {
        return PollAction::Busy;
    }
    if claim_token.is_some() {
        return PollAction::HoldClaim;
    }
    if has_due_job {
        PollAction::OfferNew
    } else {
        PollAction::NoJob
    }
}

/// Whether a printer status code reports success: the
/// 2xx family (200 OK, 211 paper low) per the Protocol
/// Guide's Printer Status Codes.
pub fn code_reports_success(code: &str) -> bool {
    code_number(code).is_some_and(|number| (200..=299).contains(&number))
}

/// The numeric part of a printer status line: the first
/// whitespace-separated token, when it is exactly three
/// ASCII digits. A bare "2" or a "2abc" prefix is not a
/// code any printer sends; reading one as success would
/// settle unprinted jobs as printed (CR-18).
fn code_number(code: &str) -> Option<u16> {
    let token = code.split_whitespace().next()?;
    if token.len() == 3 && token.bytes().all(|b| b.is_ascii_digit()) {
        token.parse().ok()
    } else {
        None
    }
}

/// Whether a poll's status line reports a printer ready
/// to take work (CR-09). The line arrives
/// percent-encoded ("200%20OK"); only a leading 2xx
/// number counts as ready — anything else (cover open,
/// offline, a line this code cannot read) means do not
/// offer work.
fn status_reports_ready(code: &str) -> bool {
    code_reports_success(&percent_decode(code))
}

/// Decodes %XX escapes in a protocol string; a `%` that
/// does not start a hex pair is carried literally.
fn percent_decode(value: &str) -> String {
    fn hex_value(byte: u8) -> Option<u8> {
        match byte {
            b'0'..=b'9' => Some(byte - b'0'),
            b'a'..=b'f' => Some(byte - b'a' + 10),
            b'A'..=b'F' => Some(byte - b'A' + 10),
            _ => None,
        }
    }
    let bytes = value.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%'
            && i + 2 < bytes.len()
            && let (Some(hi), Some(lo)) = (hex_value(bytes[i + 1]), hex_value(bytes[i + 2]))
        {
            out.push(hi * 16 + lo);
            i += 3;
            continue;
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// The outcome of one poll, as the controller renders it.
pub enum PollOutcome {
    /// Not a CloudPRNT station we serve (403).
    Forbidden,
    /// The JSON answer: whether a job is ready, and its
    /// token when one is.
    Answer {
        /// Whether a job is being offered.
        job_ready: bool,
        /// The offered job's token, when one is offered.
        job_token: Option<String>,
    },
}

/// Handles one authenticated poll end to end. The
/// caller passes the request's one settings snapshot
/// (CR-16): the gate, the routing and the decision all
/// read the same effective values.
pub async fn handle_poll(
    pool: &PgPool,
    branch_id: i64,
    printers: &crate::services::printer_settings::EffectivePrinters,
    poll: &PollInfo,
) -> Result<PollOutcome, AppError> {
    let Some(station) = printers.station_for_mac(&poll.printer_mac) else {
        tracing::warn!("cloudprnt poll from an unconfigured MAC address");
        return Ok(PollOutcome::Forbidden);
    };
    let claim = print_job_repository::find_claim_for_target(pool, branch_id, station).await?;
    let has_due = claim.is_none()
        && print_job_repository::exists_due_for_target(pool, branch_id, station).await?;
    match decide_poll(
        true,
        printers.station(station).channel,
        printers.station(station).format,
        claim.as_ref().map(|(_, token, _)| token.as_str()),
        poll,
        has_due,
    ) {
        PollAction::Forbidden => {
            tracing::warn!(
                "cloudprnt poll for station {station}, which is not on the cloudprnt channel"
            );
            Ok(PollOutcome::Forbidden)
        }
        PollAction::Misconfigured => {
            tracing::error!(
                "cloudprnt station {station} is configured for ESC/POS; \
                 CloudPRNT serves StarPRNT only — serving nothing"
            );
            Ok(PollOutcome::Answer {
                job_ready: false,
                job_token: None,
            })
        }
        PollAction::Busy => Ok(PollOutcome::Answer {
            job_ready: false,
            job_token: None,
        }),
        PollAction::HoldClaim => {
            if let Some((job_id, _, _)) = &claim {
                tracing::debug!(
                    "cloudprnt poll on station {station} while job {job_id} awaits its \
                     confirmation (token reported: {})",
                    poll.job_token.is_some()
                );
            }
            Ok(PollOutcome::Answer {
                job_ready: false,
                job_token: None,
            })
        }
        PollAction::OfferNew => {
            let token = crate::session::generate_token();
            match print_job_repository::claim_next_due(
                pool,
                branch_id,
                &[station.to_string()],
                &token,
            )
            .await?
            {
                Some(job_id) => {
                    tracing::info!("cloudprnt job {job_id} claimed by station {station}");
                    Ok(PollOutcome::Answer {
                        job_ready: true,
                        job_token: Some(token),
                    })
                }
                // Lost the race with the station's other
                // poll: the job is claimed now, just not
                // by this request.
                None => Ok(PollOutcome::Answer {
                    job_ready: false,
                    job_token: None,
                }),
            }
        }
        PollAction::NoJob => Ok(PollOutcome::Answer {
            job_ready: false,
            job_token: None,
        }),
    }
}

/// The outcome of one job fetch.
pub enum FetchOutcome {
    /// No claimed job matches this station and token.
    NotFound,
    /// The job's rendered bytes.
    Bytes(Vec<u8>),
}

/// Serves the claimed job's bytes for one fetch. The
/// bytes come from the print worker's own render path,
/// so a job prints identically on either channel.
pub async fn handle_fetch(
    pool: &PgPool,
    branch_id: i64,
    printers: &crate::services::printer_settings::EffectivePrinters,
    station: &str,
    token: &str,
) -> Result<FetchOutcome, AppError> {
    let Some(job) = print_job_repository::find_claimed(pool, branch_id, station, token).await?
    else {
        return Ok(FetchOutcome::NotFound);
    };
    // The bytes must be the station's CURRENT format
    // (CR-07): the claim was made while the station
    // rendered StarPRNT, but if it has since been
    // flipped to ESC/POS, serving the render under the
    // StarPRNT media type would hand the printer a
    // command set it cannot use. Release the claim as a
    // failed attempt and serve nothing, like the poll's
    // misconfiguration path.
    if printers.station(station).format != PrinterFormat::StarPrnt {
        tracing::error!(
            "cloudprnt station {station} no longer renders StarPRNT; \
             releasing job {} unserved",
            job.id
        );
        release_job(
            pool,
            job.id,
            token,
            job.attempts,
            "station stopped rendering StarPRNT after the claim",
        )
        .await?;
        return Ok(FetchOutcome::NotFound);
    }
    match print_service::render_job_bytes(pool, printers, &job).await {
        Ok(bytes) => {
            // One serve per claim: a second fetch under the
            // same token is refused, so the claimed job can
            // never reach the paper twice. A printer whose
            // first fetch was lost reports a failure code
            // or goes quiet; either way the claim is
            // released (the timeout covers the quiet case)
            // and the job is offered again under a fresh
            // token after the backoff.
            if print_job_repository::mark_served(pool, job.id, token).await? {
                tracing::info!("cloudprnt job {} served to station {station}", job.id);
                Ok(FetchOutcome::Bytes(bytes))
            } else {
                tracing::warn!(
                    "cloudprnt job {} fetched again under the same claim; refused",
                    job.id
                );
                Ok(FetchOutcome::NotFound)
            }
        }
        Err(message) => {
            // A job that cannot render will never print;
            // record it as a failed attempt instead of
            // leaving the claim to loop.
            release_job(pool, job.id, token, job.attempts, &message).await?;
            Ok(FetchOutcome::NotFound)
        }
    }
}

/// Settles one confirmation (the protocol's DELETE).
/// `code` is the printer's status code text; the 2xx
/// family reports success. The job is found by its token
/// whether it is still claimed or was released meanwhile
/// (a release keeps the last served token), so a success
/// that arrives late still settles it printed and the job
/// is never offered again. A confirmation without a token
/// (firmware that does not echo it) settles the station's
/// served claim. An unknown token is acked silently: the
/// printer retries confirmations, and a retry for an
/// already-settled job must read as success.
pub async fn handle_confirm(
    pool: &PgPool,
    branch_id: i64,
    station: &str,
    token: Option<&str>,
    code: &str,
) -> Result<(), AppError> {
    let job_token = match token {
        Some(token) => Some(token.to_string()),
        None => print_job_repository::find_served_claim_token(pool, branch_id, station).await?,
    };
    let job = match &job_token {
        Some(job_token) => {
            print_job_repository::find_confirmable(pool, branch_id, station, job_token).await?
        }
        None => None,
    };
    tracing::info!(
        "cloudprnt confirmation on station {station}: code {}, token {}, job {}",
        code_number(code).map_or_else(|| "unreadable".to_string(), |n| n.to_string()),
        if token.is_some() { "present" } else { "absent" },
        job.as_ref().map_or_else(
            || "none".to_string(),
            |j| format!("{} ({})", j.id, j.status)
        ),
    );
    let (Some(job), Some(job_token)) = (job, job_token) else {
        tracing::warn!("cloudprnt confirmation for an unknown claim on station {station}");
        return Ok(());
    };
    if code_reports_success(code) {
        if print_job_repository::confirm_claim(pool, job.id, &job_token).await? {
            if job.status == "claimed" {
                tracing::info!("cloudprnt job {} printed on {station}", job.id);
            } else {
                tracing::warn!(
                    "cloudprnt job {} confirmed printed after its claim was released ({}); \
                     settled, not offered again",
                    job.id,
                    job.status
                );
            }
        } else {
            // The row moved on between the lookup and the
            // settle (a re-claim wrote a fresh token): the
            // log must not claim a print the row does not
            // show.
            tracing::info!(
                "cloudprnt job {} confirmed after its claim moved on; nothing settled",
                job.id
            );
        }
    } else if job.status == "claimed" {
        // The printer's raw code text is never written
        // into the job's error (CR-18): the parsed number
        // carries the information, and an unreadable code
        // is recorded as exactly that.
        let error = match code_number(code) {
            Some(number) => format!("printer reported {number}"),
            None => "printer reported an unreadable status code".to_string(),
        };
        release_job(pool, job.id, &job_token, job.attempts, &error).await?;
    } else {
        tracing::info!(
            "cloudprnt failure code for job {}, already released; nothing to do",
            job.id
        );
    }
    Ok(())
}

/// Releases every claim that has sat unconfirmed past
/// the configured timeout. Runs on the print worker's
/// loop, beside the TCP pass.
pub async fn release_stale_claims(pool: &PgPool) -> Result<(), AppError> {
    let stale =
        print_job_repository::list_stale_claims(pool, CONFIG.cloudprnt_claim_timeout_secs).await?;
    for (job_id, token, attempts) in stale {
        release_job(
            pool,
            job_id,
            &token,
            attempts,
            "cloudprnt claim expired unconfirmed",
        )
        .await?;
    }
    Ok(())
}

/// Returns one claimed job to the queue as a failed
/// attempt, with the print worker's backoff and attempt
/// ceiling — one failure bookkeeping for both channels.
/// The ceiling is applied inside the release UPDATE
/// from the row's own counter (CR-05); a claim that had
/// already moved on is logged as exactly that, never as
/// a release that happened.
async fn release_job(
    pool: &PgPool,
    job_id: i64,
    token: &str,
    attempts: i32,
    error: &str,
) -> Result<(), AppError> {
    let landed = print_job_repository::release_claim(
        pool,
        job_id,
        token,
        error,
        print_service::MAX_ATTEMPTS,
        print_service::backoff_seconds(attempts + 1),
    )
    .await?;
    match landed {
        Some((status, attempt)) => {
            tracing::warn!(
                "cloudprnt job {job_id} released unconfirmed (attempt {attempt}, now {status}): {error}"
            );
        }
        None => {
            tracing::info!(
                "cloudprnt job {job_id} claim had already moved on; release not recorded: {error}"
            );
        }
    }
    Ok(())
}

/// The gate every CloudPRNT request passes before
/// anything is served.
#[derive(Debug, PartialEq, Eq)]
pub enum AuthGate {
    /// No credentials configured: the endpoint refuses
    /// to exist (the controller answers 404), the online payment
    /// webhook's house pattern.
    Unconfigured,
    /// Credentials configured and matched.
    Ok,
    /// Credentials configured but absent or wrong: the
    /// controller answers 401, which is the printer's
    /// cue to retry with its configured user name and
    /// credential (Protocol Guide, Security).
    Rejected,
}

/// Checks an `Authorization` header against the
/// configured CloudPRNT credentials (HTTP Basic). The
/// pair checked is the pair of the station the request's
/// MAC maps to (S3-05): a station carrying its own pair
/// answers to it alone, so one printer's credential can
/// no longer authenticate the other station's polls; a
/// station without a pair of its own uses the shared
/// pair, exactly as before. The credential's layer
/// decides the comparison: a credential from the
/// environment is compared in constant time; a
/// credential saved on the setup page is stored as an
/// Argon2id hash (CR-08), and the presented credential
/// is verified against it.
pub async fn auth_gate(
    printers: &crate::services::printer_settings::EffectivePrinters,
    station: Option<&str>,
    authorization: Option<&str>,
) -> AuthGate {
    let (username, credential, hashed) = match station {
        Some(name) => printers.station_cloudprnt_auth(name),
        None => (
            printers.cloudprnt_username.as_deref(),
            printers.cloudprnt_credential.as_deref(),
            printers.credential_from_page,
        ),
    };
    let (Some(username), Some(credential)) = (username, credential) else {
        // The selected pair is incomplete: the endpoint
        // still exists when ANY complete pair is
        // configured (this station then simply has no
        // usable login to present); with none at all, the
        // endpoint refuses to exist.
        return if printers.any_cloudprnt_auth_configured() {
            AuthGate::Rejected
        } else {
            AuthGate::Unconfigured
        };
    };
    let matched = if hashed {
        credentials_match_hashed(username, credential, authorization).await
    } else {
        credentials_match(username, credential, authorization)
    };
    if matched {
        AuthGate::Ok
    } else {
        AuthGate::Rejected
    }
}

/// Splits an `Authorization` header into the Basic user
/// name and credential it carries, when it is a
/// well-formed Basic header at all.
fn parse_basic(authorization: Option<&str>) -> Option<(String, String)> {
    let header = authorization?;
    let encoded = header.strip_prefix("Basic ")?;
    let decoded = base64::engine::general_purpose::STANDARD
        .decode(encoded)
        .ok()?;
    let text = String::from_utf8(decoded).ok()?;
    let (user, credential) = text.split_once(':')?;
    Some((user.to_string(), credential.to_string()))
}

/// The pure credential check behind `auth_gate` for a
/// credential configured in plaintext (the environment
/// layer): parses the Basic header and compares both
/// halves in constant time — and always compares both,
/// so neither half leaks through timing.
pub fn credentials_match(
    expected_user: &str,
    expected_credential: &str,
    authorization: Option<&str>,
) -> bool {
    let Some((user, credential)) = parse_basic(authorization) else {
        return false;
    };
    let user_ok = crate::session::constant_time_eq(&user, expected_user);
    let credential_ok = crate::session::constant_time_eq(&credential, expected_credential);
    user_ok && credential_ok
}

/// The page layer's check: the stored value is an
/// Argon2id hash of the credential, so the presented
/// credential is verified against the hash. Both halves
/// are still always evaluated. A stored value that is
/// not a hash (a row saved before CR-08) never matches:
/// the credential must be saved again on the page,
/// which stores it hashed.
async fn credentials_match_hashed(
    expected_user: &str,
    stored_hash: &str,
    authorization: Option<&str>,
) -> bool {
    let Some((user, credential)) = parse_basic(authorization) else {
        return false;
    };
    let user_ok = crate::session::constant_time_eq(&user, expected_user);
    // App review M10: a printer presents the same header on
    // every poll, so a success is remembered for a few
    // minutes instead of re-running Argon2 on the blocking
    // pool staff logins share. The key binds the stored hash
    // and user, so a changed credential never matches an old
    // entry; only successes are cached.
    let key = verified_key(expected_user, stored_hash, authorization.unwrap_or(""));
    if user_ok && verified_recently(&key) {
        return true;
    }
    let credential_ok =
        crate::services::password::verify_password_async(credential, stored_hash.to_string()).await;
    if user_ok && credential_ok {
        remember_verified(key);
    }
    user_ok && credential_ok
}

/// How long a verified CloudPRNT header is trusted without
/// a fresh Argon2 check.
const VERIFIED_TTL: std::time::Duration = std::time::Duration::from_secs(300);

/// Verified header digests and when they were verified.
static VERIFIED: std::sync::LazyLock<
    std::sync::Mutex<std::collections::HashMap<[u8; 32], std::time::Instant>>,
> = std::sync::LazyLock::new(Default::default);

/// The cache key: SHA-256 over the expected user, the stored
/// hash and the presented header (the header itself is
/// never kept).
fn verified_key(user: &str, stored_hash: &str, header: &str) -> [u8; 32] {
    use sha2::{Digest, Sha256};
    let mut hasher = Sha256::new();
    for part in [user, stored_hash, header] {
        hasher.update(part.as_bytes());
        hasher.update([0u8]);
    }
    hasher.finalize().into()
}

/// Whether this key verified within the TTL.
fn verified_recently(key: &[u8; 32]) -> bool {
    VERIFIED
        .lock()
        .map(|map| map.get(key).is_some_and(|at| at.elapsed() < VERIFIED_TTL))
        .unwrap_or(false)
}

/// Records a successful verification, dropping expired
/// entries so the map stays the size of the printer fleet.
fn remember_verified(key: [u8; 32]) {
    if let Ok(mut map) = VERIFIED.lock() {
        map.retain(|_, at| at.elapsed() < VERIFIED_TTL);
        map.insert(key, std::time::Instant::now());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn poll(token: Option<&str>, printing: bool) -> PollInfo {
        PollInfo {
            printer_mac: "00:11:62:0d:82:98".to_string(),
            job_token: token.map(str::to_string),
            printing_in_progress: printing,
            status_code: None,
        }
    }

    fn poll_with_status(token: Option<&str>, status: &str) -> PollInfo {
        PollInfo {
            status_code: Some(status.to_string()),
            ..poll(token, false)
        }
    }

    fn printers_with_credentials(
        username: Option<&str>,
        credential: Option<&str>,
        credential_from_page: bool,
    ) -> crate::services::printer_settings::EffectivePrinters {
        let station = crate::services::printer_settings::StationEffective {
            channel: PrinterChannel::CloudPrnt,
            channel_from_page: false,
            host: "127.0.0.1".to_string(),
            host_from_page: false,
            port: 9100,
            port_from_page: false,
            mac: String::new(),
            mac_from_page: false,
            format: PrinterFormat::StarPrnt,
            format_from_page: false,
            paper_mm: 80,
            cloudprnt_username: None,
            cloudprnt_credential: None,
        };
        crate::services::printer_settings::EffectivePrinters {
            kitchen: station.clone(),
            counter: station,
            cloudprnt_username: username.map(str::to_string),
            username_from_page: false,
            cloudprnt_credential: credential.map(str::to_string),
            credential_from_page,
        }
    }

    #[test]
    fn no_job_poll_answers_not_ready() {
        assert_eq!(
            decide_poll(
                true,
                PrinterChannel::CloudPrnt,
                PrinterFormat::StarPrnt,
                None,
                &poll(None, false),
                false,
            ),
            PollAction::NoJob
        );
    }

    #[test]
    fn queued_job_poll_offers_a_new_claim() {
        assert_eq!(
            decide_poll(
                true,
                PrinterChannel::CloudPrnt,
                PrinterFormat::StarPrnt,
                None,
                &poll(None, false),
                true,
            ),
            PollAction::OfferNew
        );
    }

    #[test]
    fn unknown_mac_and_tcp_station_get_nothing() {
        assert_eq!(
            decide_poll(
                false,
                PrinterChannel::CloudPrnt,
                PrinterFormat::StarPrnt,
                None,
                &poll(None, false),
                true,
            ),
            PollAction::Forbidden
        );
        assert_eq!(
            decide_poll(
                true,
                PrinterChannel::Tcp,
                PrinterFormat::StarPrnt,
                None,
                &poll(None, false),
                true,
            ),
            PollAction::Forbidden
        );
    }

    #[test]
    fn escpos_cloudprnt_misconfiguration_serves_nothing() {
        assert_eq!(
            decide_poll(
                true,
                PrinterChannel::CloudPrnt,
                PrinterFormat::EscPos,
                None,
                &poll(None, false),
                true,
            ),
            PollAction::Misconfigured
        );
    }

    #[test]
    fn outstanding_claim_is_held_never_reoffered_or_released() {
        // Whatever the poll reports about the token — the
        // claim's own, none, or another — a claimed job is
        // neither offered again nor released by a poll:
        // only its confirmation or the claim timeout settle
        // it (2026-12-12: a released claim the printer was
        // already printing printed again).
        for reported in [Some("tok"), None, Some("other")] {
            assert_eq!(
                decide_poll(
                    true,
                    PrinterChannel::CloudPrnt,
                    PrinterFormat::StarPrnt,
                    Some("tok"),
                    &poll(reported, false),
                    true,
                ),
                PollAction::HoldClaim,
                "token reported: {reported:?}"
            );
        }
        // Mid-print, still nothing new is offered.
        assert_eq!(
            decide_poll(
                true,
                PrinterChannel::CloudPrnt,
                PrinterFormat::StarPrnt,
                Some("tok"),
                &poll(Some("tok"), true),
                false,
            ),
            PollAction::Busy
        );
    }

    #[test]
    fn status_codes_split_on_the_2xx_family() {
        assert!(code_reports_success("200 OK"));
        assert!(code_reports_success("211 Paper low"));
        assert!(!code_reports_success("410 Out of paper"));
        assert!(!code_reports_success("511 Media decoding error"));
        assert!(!code_reports_success(""));
        // A bare or prefixed "2" is not a code (CR-18).
        assert!(!code_reports_success("2"));
        assert!(!code_reports_success("2abc"));
        assert!(code_reports_success("200"));
    }

    #[test]
    fn basic_credentials_must_match_both_halves() {
        // "printer:s3cret" in Base64.
        let good = "Basic cHJpbnRlcjpzM2NyZXQ=";
        assert!(credentials_match("printer", "s3cret", Some(good)));
        // Wrong second half.
        assert!(!credentials_match("printer", "other", Some(good)));
        // Wrong user.
        assert!(!credentials_match("other", "s3cret", Some(good)));
        // Missing header, wrong scheme, garbage Base64.
        assert!(!credentials_match("printer", "s3cret", None));
        assert!(!credentials_match(
            "printer",
            "s3cret",
            Some("Bearer cHJpbnRlcjpzM2NyZXQ=")
        ));
        assert!(!credentials_match("printer", "s3cret", Some("Basic !!!")));
        // No colon in the decoded text.
        assert!(!credentials_match(
            "printer",
            "s3cret",
            Some("Basic cHJpbnRlcg==")
        ));
    }

    #[test]
    fn busy_printer_is_offered_nothing_and_releases_nothing() {
        // Mid-print with NO claim outstanding (CR-02):
        // the old matrix fell through to an offer and
        // claimed a job into a printer that could not
        // take it.
        assert_eq!(
            decide_poll(
                true,
                PrinterChannel::CloudPrnt,
                PrinterFormat::StarPrnt,
                None,
                &poll(None, true),
                true,
            ),
            PollAction::Busy
        );
        // Mid-print with a claim the poll does not carry:
        // Busy, not a release — the claim is left to
        // the claim timeout instead of being burned.
        assert_eq!(
            decide_poll(
                true,
                PrinterChannel::CloudPrnt,
                PrinterFormat::StarPrnt,
                Some("tok"),
                &poll(None, true),
                false,
            ),
            PollAction::Busy
        );
        // A non-2xx status line is busy too (CR-09),
        // claim or no claim.
        assert_eq!(
            decide_poll(
                true,
                PrinterChannel::CloudPrnt,
                PrinterFormat::StarPrnt,
                Some("tok"),
                &poll_with_status(None, "503%20Service%20Unavailable"),
                false,
            ),
            PollAction::Busy
        );
        assert_eq!(
            decide_poll(
                true,
                PrinterChannel::CloudPrnt,
                PrinterFormat::StarPrnt,
                None,
                &poll_with_status(None, "410%20Out%20of%20paper"),
                true,
            ),
            PollAction::Busy
        );
        // A healthy status line changes nothing.
        assert_eq!(
            decide_poll(
                true,
                PrinterChannel::CloudPrnt,
                PrinterFormat::StarPrnt,
                None,
                &poll_with_status(None, "200%20OK"),
                true,
            ),
            PollAction::OfferNew
        );
    }

    #[tokio::test]
    async fn auth_gate_refuses_to_exist_without_credentials() {
        // CR-17: the unconfigured gate (workbook P-24) is
        // decided here — with no complete credential pair
        // on either layer the endpoint does not exist.
        let printers = printers_with_credentials(None, None, false);
        assert!(matches!(
            auth_gate(&printers, None, None).await,
            AuthGate::Unconfigured
        ));
        assert!(matches!(
            auth_gate(&printers, None, Some("Basic cHJpbnRlcjpzM2NyZXQ=")).await,
            AuthGate::Unconfigured
        ));
        // Half-configured is unconfigured.
        let half = printers_with_credentials(Some("printer"), None, false);
        assert!(matches!(
            auth_gate(&half, None, None).await,
            AuthGate::Unconfigured
        ));
    }

    #[tokio::test]
    async fn auth_gate_checks_both_halves() {
        let printers = printers_with_credentials(Some("printer"), Some("s3cret"), false);
        assert!(matches!(
            auth_gate(&printers, None, Some("Basic cHJpbnRlcjpzM2NyZXQ=")).await,
            AuthGate::Ok
        ));
        assert!(matches!(
            auth_gate(&printers, None, None).await,
            AuthGate::Rejected
        ));
        // "printer:wrong" in Base64.
        assert!(matches!(
            auth_gate(&printers, None, Some("Basic cHJpbnRlcjp3cm9uZw==")).await,
            AuthGate::Rejected
        ));
    }

    #[tokio::test]
    async fn auth_gate_verifies_page_credentials_against_the_stored_hash() {
        // CR-08: a page-saved credential is stored as an
        // Argon2id hash; the gate verifies against it.
        let hash = crate::services::password::hash_password("s3cret").expect("hashing works");
        let printers = printers_with_credentials(Some("printer"), Some(&hash), true);
        assert!(matches!(
            auth_gate(&printers, None, Some("Basic cHJpbnRlcjpzM2NyZXQ=")).await,
            AuthGate::Ok
        ));
        assert!(matches!(
            auth_gate(&printers, None, Some("Basic cHJpbnRlcjp3cm9uZw==")).await,
            AuthGate::Rejected
        ));
        // A plaintext value in the page layer never
        // matches: it is not a hash, so verification
        // fails closed until the credential is saved
        // again (which stores it hashed).
        let legacy = printers_with_credentials(Some("printer"), Some("s3cret"), true);
        assert!(matches!(
            auth_gate(&legacy, None, Some("Basic cHJpbnRlcjpzM2NyZXQ=")).await,
            AuthGate::Rejected
        ));
    }

    #[tokio::test]
    async fn auth_gate_checks_the_stations_own_pair() {
        // S3-05: with a complete kitchen pair set, the
        // kitchen's polls answer to it alone — the shared
        // credential no longer authenticates the kitchen —
        // while the counter, with no pair of its own,
        // still uses the shared one.
        let hash =
            crate::services::password::hash_password("kitchen-secret").expect("hashing works");
        let mut printers = printers_with_credentials(Some("printer"), Some("s3cret"), false);
        printers.kitchen.cloudprnt_username = Some("kitchen".to_string());
        printers.kitchen.cloudprnt_credential = Some(hash);
        // "kitchen:kitchen-secret" in Base64.
        let kitchen_header = "Basic a2l0Y2hlbjpraXRjaGVuLXNlY3JldA==";
        assert!(matches!(
            auth_gate(&printers, Some("kitchen"), Some(kitchen_header)).await,
            AuthGate::Ok
        ));
        assert!(matches!(
            auth_gate(
                &printers,
                Some("kitchen"),
                Some("Basic cHJpbnRlcjpzM2NyZXQ=")
            )
            .await,
            AuthGate::Rejected
        ));
        assert!(matches!(
            auth_gate(
                &printers,
                Some("counter"),
                Some("Basic cHJpbnRlcjpzM2NyZXQ=")
            )
            .await,
            AuthGate::Ok
        ));
        assert!(matches!(
            auth_gate(&printers, Some("counter"), Some(kitchen_header)).await,
            AuthGate::Rejected
        ));
    }
}
