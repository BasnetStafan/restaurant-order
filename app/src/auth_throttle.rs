//! In-memory login throttling, plus start throttling for the
//! mail-sending flows (sign-up, password reset). The
//! CloudPRNT printer gate keeps its own instance here too
//! (RP-07), with printer-shaped limits.
//!
//! Disposable by design: a restart clears these counters. Limits
//! that must survive a restart (sign-up code attempts and expiry)
//! are enforced in the database instead. Nothing here stores an
//! email beyond the in-memory map key.
//!
//! Deployment note: counters are per process, so on ECS the
//! effective limits multiply by the task count. Accepted for v1 —
//! the database-enforced code limits still hold.

use std::collections::HashMap;
use std::sync::{LazyLock, Mutex};
use std::time::{Duration, Instant};

use crate::rate_limit_knobs::SWEEP_THRESHOLD;

/// One (email, IP) pair locks after this many failures...
const PAIR_LIMIT: usize = 5;
/// ...inside this window...
const PAIR_WINDOW: Duration = Duration::from_secs(15 * 60);
/// ...for this long. Attempts during a lock do not extend it.
const PAIR_LOCK: Duration = Duration::from_secs(15 * 60);
/// One IP locks after this many failures across all accounts...
const IP_LIMIT: usize = 20;
/// ...inside this window...
const IP_WINDOW: Duration = Duration::from_secs(60 * 60);
/// ...for this long.
const IP_LOCK: Duration = Duration::from_secs(60 * 60);
/// One account (email or phone key) locks after this many
/// failures from ANY addresses (phase 6, SEC-9): rotating IPs
/// no longer buys unlimited guesses at one account...
const ACCOUNT_LIMIT: usize = 30;
/// ...inside this window...
const ACCOUNT_WINDOW: Duration = Duration::from_secs(60 * 60);
/// ...for this long: short, so someone failing on purpose
/// can hold a real user out for at most a quarter hour.
const ACCOUNT_LOCK: Duration = Duration::from_secs(15 * 60);

/// Failure timestamps plus an optional active lock, for one key.
#[derive(Default)]
struct Attempts {
    /// Recent failure times inside the counting window.
    failures: Vec<Instant>,
    /// When the current lock ends, if locked.
    locked_until: Option<Instant>,
    /// Attempts started and not yet finished (app review L10):
    /// they count against the limit, so N concurrent attempts
    /// can no longer all pass a check made before any failed.
    in_flight: usize,
}

impl Attempts {
    /// Whether this key is locked right now.
    fn is_locked(&self, now: Instant) -> bool {
        self.locked_until.is_some_and(|until| until > now)
    }

    /// Counts one failure and locks when the limit is reached.
    /// A failure during an active lock changes nothing, so the lock
    /// always ends when it was first scheduled to.
    fn record_failure(&mut self, now: Instant, window: Duration, limit: usize, lock: Duration) {
        if self.is_locked(now) {
            return;
        }
        self.failures.retain(|t| now.duration_since(*t) < window);
        self.failures.push(now);
        if self.failures.len() >= limit {
            self.locked_until = Some(now + lock);
            self.failures.clear();
        }
    }
}

/// All throttle state: one entry per (email, IP) pair, per
/// IP, and per account across addresses (phase 6).
#[derive(Default)]
struct Throttle {
    pairs: HashMap<(String, String), Attempts>,
    ips: HashMap<String, Attempts>,
    accounts: HashMap<String, Attempts>,
}

/// Whether an entry carries nothing worth keeping: not locked,
/// and every failure older than the counting window.
fn attempts_dead(attempts: &Attempts, now: Instant, window: Duration) -> bool {
    attempts.in_flight == 0
        && !attempts.is_locked(now)
        && attempts
            .failures
            .iter()
            .all(|t| now.duration_since(*t) >= window)
}

/// Drops the dead entries of one attempts map.
fn sweep_attempts<K: std::hash::Hash + Eq>(
    map: &mut HashMap<K, Attempts>,
    now: Instant,
    window: Duration,
) {
    map.retain(|_, attempts| !attempts_dead(attempts, now, window));
}

/// Drops the dead entries of one timestamp-list map.
fn sweep_timestamps<K: std::hash::Hash + Eq>(
    map: &mut HashMap<K, Vec<Instant>>,
    now: Instant,
    window: Duration,
) {
    map.retain(|_, times| {
        times.retain(|t| now.duration_since(*t) < window);
        !times.is_empty()
    });
}

/// The member login throttle state.
static THROTTLE: LazyLock<Mutex<Throttle>> = LazyLock::new(|| Mutex::new(Throttle::default()));

/// The staff login throttle state — separate from the member
/// side, so locking one side never locks the other.
static STAFF_THROTTLE: LazyLock<Mutex<Throttle>> =
    LazyLock::new(|| Mutex::new(Throttle::default()));

/// Locks one throttle state, recovering from a poisoned mutex:
/// throttling must never take login down with it.
fn lock_throttle(
    throttle: &'static LazyLock<Mutex<Throttle>>,
) -> std::sync::MutexGuard<'static, Throttle> {
    throttle
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// Normalizes an email for use as a counter key.
fn key_email(email: &str) -> String {
    email.trim().to_lowercase()
}

/// Whether a login attempt for this (email, IP) must be refused
/// before the credentials are even checked.
fn is_blocked_in(state: &Throttle, email: &str, ip: &str) -> bool {
    let now = Instant::now();
    let pair = (key_email(email), ip.to_string());
    state.pairs.get(&pair).is_some_and(|a| a.is_locked(now))
        || state.ips.get(ip).is_some_and(|a| a.is_locked(now))
        || state
            .accounts
            .get(&key_email(email))
            .is_some_and(|a| a.is_locked(now))
}

/// Records one failed login against the pair counter and the IP
/// counter, locking either when its limit is reached.
fn record_failure_in(state: &mut Throttle, email: &str, ip: &str) {
    let now = Instant::now();
    if state.pairs.len() >= SWEEP_THRESHOLD {
        sweep_attempts(&mut state.pairs, now, PAIR_WINDOW);
    }
    if state.ips.len() >= SWEEP_THRESHOLD {
        sweep_attempts(&mut state.ips, now, IP_WINDOW);
    }
    if state.accounts.len() >= SWEEP_THRESHOLD {
        sweep_attempts(&mut state.accounts, now, ACCOUNT_WINDOW);
    }
    state
        .accounts
        .entry(key_email(email))
        .or_default()
        .record_failure(now, ACCOUNT_WINDOW, ACCOUNT_LIMIT, ACCOUNT_LOCK);
    state
        .pairs
        .entry((key_email(email), ip.to_string()))
        .or_default()
        .record_failure(now, PAIR_WINDOW, PAIR_LIMIT, PAIR_LOCK);
    state
        .ips
        .entry(ip.to_string())
        .or_default()
        .record_failure(now, IP_WINDOW, IP_LIMIT, IP_LOCK);
}

/// Clears the (email, IP) pair counter after a successful login.
/// The IP counter is kept on purpose: one valid account must not
/// reset the evidence of a wider attack from the same address.
fn record_success_in(state: &mut Throttle, email: &str, ip: &str) {
    state.pairs.remove(&(key_email(email), ip.to_string()));
}

/// Whether a member login attempt must be refused up front.
pub fn is_blocked(email: &str, ip: &str) -> bool {
    is_blocked_in(&lock_throttle(&THROTTLE), email, ip)
}

/// Records one failed member login.
pub fn record_failure(email: &str, ip: &str) {
    record_failure_in(&mut lock_throttle(&THROTTLE), email, ip);
}

/// Clears the member pair counter after a successful login.
pub fn record_success(email: &str, ip: &str) {
    record_success_in(&mut lock_throttle(&THROTTLE), email, ip);
}

/// Whether one key may start another attempt: not locked,
/// and its recent failures plus the attempts still in flight
/// stay under the limit.
fn has_room(attempts: Option<&Attempts>, now: Instant, window: Duration, limit: usize) -> bool {
    attempts.is_none_or(|a| {
        !a.is_locked(now)
            && a.failures
                .iter()
                .filter(|t| now.duration_since(**t) < window)
                .count()
                + a.in_flight
                < limit
    })
}

/// One staff login attempt reserved under the throttle lock
/// before the (slow) Argon2 verification (app review L10).
/// Finish it with [`StaffAttempt::succeeded`] or
/// [`StaffAttempt::failed`]; dropped unfinished (a database
/// error), it only frees its slot.
pub struct StaffAttempt {
    email: String,
    ip: String,
    finished: bool,
}

impl StaffAttempt {
    /// Reserves an attempt; `None` when the pair or the IP is
    /// locked, or already has as many attempts pending as it
    /// has failures left.
    pub fn begin(email: &str, ip: &str) -> Option<Self> {
        let mut state = lock_throttle(&STAFF_THROTTLE);
        let now = Instant::now();
        let pair = (key_email(email), ip.to_string());
        if !has_room(state.pairs.get(&pair), now, PAIR_WINDOW, PAIR_LIMIT)
            || !has_room(state.ips.get(ip), now, IP_WINDOW, IP_LIMIT)
            || state
                .accounts
                .get(&key_email(email))
                .is_some_and(|a| a.is_locked(now))
        {
            return None;
        }
        state.pairs.entry(pair).or_default().in_flight += 1;
        state.ips.entry(ip.to_string()).or_default().in_flight += 1;
        Some(Self {
            email: email.to_string(),
            ip: ip.to_string(),
            finished: false,
        })
    }

    /// Frees this attempt's slot.
    fn release(&self, state: &mut Throttle) {
        if let Some(pair) = state
            .pairs
            .get_mut(&(key_email(&self.email), self.ip.clone()))
        {
            pair.in_flight = pair.in_flight.saturating_sub(1);
        }
        if let Some(ip) = state.ips.get_mut(&self.ip) {
            ip.in_flight = ip.in_flight.saturating_sub(1);
        }
    }

    /// The credentials were right: the pair counter clears.
    pub fn succeeded(mut self) {
        let mut state = lock_throttle(&STAFF_THROTTLE);
        self.release(&mut state);
        record_success_in(&mut state, &self.email, &self.ip);
        self.finished = true;
    }

    /// The credentials were wrong: one failure is recorded.
    pub fn failed(mut self) {
        let mut state = lock_throttle(&STAFF_THROTTLE);
        self.release(&mut state);
        record_failure_in(&mut state, &self.email, &self.ip);
        self.finished = true;
    }
}

impl Drop for StaffAttempt {
    fn drop(&mut self) {
        if !self.finished {
            let mut state = lock_throttle(&STAFF_THROTTLE);
            self.release(&mut state);
        }
    }
}

/// Whether an staff login attempt must be refused up front.
pub fn staff_is_blocked(email: &str, ip: &str) -> bool {
    is_blocked_in(&lock_throttle(&STAFF_THROTTLE), email, ip)
}

/// Records one failed staff login.
pub fn staff_record_failure(email: &str, ip: &str) {
    record_failure_in(&mut lock_throttle(&STAFF_THROTTLE), email, ip);
}

/// Clears the staff pair counter after a successful login.
pub fn staff_record_success(email: &str, ip: &str) {
    record_success_in(&mut lock_throttle(&STAFF_THROTTLE), email, ip);
}

/// The guest order-lookup throttle state — its own instance,
/// so lookup abuse never locks anyone's login, and a locked
/// login never blocks a lookup.
static LOOKUP_THROTTLE: LazyLock<Mutex<Throttle>> =
    LazyLock::new(|| Mutex::new(Throttle::default()));

/// Whether a guest order lookup must be refused up front:
/// the submitted pair is the whole credential, so failed
/// matches throttle exactly like failed logins.
pub fn lookup_is_blocked(email: &str, ip: &str) -> bool {
    is_blocked_in(&lock_throttle(&LOOKUP_THROTTLE), email, ip)
}

/// Records one failed guest order lookup.
pub fn lookup_record_failure(email: &str, ip: &str) {
    record_failure_in(&mut lock_throttle(&LOOKUP_THROTTLE), email, ip);
}

/// Clears the lookup pair counter after a successful match.
pub fn lookup_record_success(email: &str, ip: &str) {
    record_success_in(&mut lock_throttle(&LOOKUP_THROTTLE), email, ip);
}

/// The CloudPRNT gate throttle state — its own instance,
/// so printer-auth abuse never locks a login, and a locked
/// login never blocks a printer.
static CLOUDPRNT_THROTTLE: LazyLock<Mutex<Throttle>> =
    LazyLock::new(|| Mutex::new(Throttle::default()));

/// CloudPRNT failures per (MAC, IP) pair inside the window
/// before the pair is refused.
const CP_PAIR_LIMIT: usize = 10;
/// CloudPRNT failures per source IP inside the window
/// before the address is refused.
const CP_IP_LIMIT: usize = 30;
/// The CloudPRNT counting window for both limits.
const CP_WINDOW: Duration = Duration::from_secs(10 * 60);
/// How long a tripped CloudPRNT limit refuses attempts,
/// before credential verification runs at all. Short on
/// purpose (RP-07): both printers poll from the shop's one
/// address, so a lock must clear in minutes — and a success
/// clears the counters outright, so a printer with the
/// right credential is never held out by failure traffic.
const CP_LOCK: Duration = Duration::from_secs(5 * 60);

/// Normalizes a presented printer MAC into the throttle
/// key: the stored canonical form when the input parses
/// as a MAC (every separator spelling of one printer keys
/// alike), else the trimmed lowercase input.
fn cloudprnt_key_mac(mac: &str) -> String {
    crate::services::printer_settings::canonical_mac(mac)
        .unwrap_or_else(|| mac.trim().to_lowercase())
}

/// Whether a CloudPRNT request from this (MAC, IP) must be
/// refused before its credential is verified (RP-07): the
/// pair or the source address is inside a lock window.
pub fn cloudprnt_is_blocked(mac: &str, ip: &str) -> bool {
    is_blocked_in(
        &lock_throttle(&CLOUDPRNT_THROTTLE),
        &cloudprnt_key_mac(mac),
        ip,
    )
}

/// Records one failed CloudPRNT authentication against
/// the (MAC, IP) pair counter and the IP counter, locking
/// either when its limit is reached. Only failures are
/// ever recorded: a correctly configured printer's polls
/// all succeed, so its own traffic can never lock it out.
pub fn cloudprnt_record_failure(mac: &str, ip: &str) {
    cloudprnt_record_failure_in(&mut lock_throttle(&CLOUDPRNT_THROTTLE), mac, ip);
}

/// The failure recording behind `cloudprnt_record_failure`
/// (the unit tests drive this seam).
fn cloudprnt_record_failure_in(state: &mut Throttle, mac: &str, ip: &str) {
    let now = Instant::now();
    if state.pairs.len() >= SWEEP_THRESHOLD {
        sweep_attempts(&mut state.pairs, now, CP_WINDOW);
    }
    if state.ips.len() >= SWEEP_THRESHOLD {
        sweep_attempts(&mut state.ips, now, CP_WINDOW);
    }
    state
        .pairs
        .entry((key_email(&cloudprnt_key_mac(mac)), ip.to_string()))
        .or_default()
        .record_failure(now, CP_WINDOW, CP_PAIR_LIMIT, CP_LOCK);
    state.ips.entry(ip.to_string()).or_default().record_failure(
        now,
        CP_WINDOW,
        CP_IP_LIMIT,
        CP_LOCK,
    );
}

/// Clears the CloudPRNT counters for this source after a
/// successful authentication: the pair entry AND the IP
/// entry. Unlike the login throttle — where one valid
/// account must not erase the evidence of a wider attack —
/// the printers share the shop's address, and a printer
/// that proves the credential must never stay refused
/// over failures recorded from that address (RP-07).
pub fn cloudprnt_record_success(mac: &str, ip: &str) {
    cloudprnt_record_success_in(&mut lock_throttle(&CLOUDPRNT_THROTTLE), mac, ip);
}

/// The clearing behind `cloudprnt_record_success`.
fn cloudprnt_record_success_in(state: &mut Throttle, mac: &str, ip: &str) {
    state
        .pairs
        .remove(&(key_email(&cloudprnt_key_mac(mac)), ip.to_string()));
    state.ips.remove(ip);
}

/// Flow starts allowed per email inside the window.
const START_EMAIL_LIMIT: usize = 5;
/// Flow starts allowed per IP inside the window.
const START_IP_LIMIT: usize = 10;
/// The flow start window.
const START_WINDOW: Duration = Duration::from_secs(60 * 60);

/// Start times of recent mail-sending flow starts, per key.
/// One instance per flow, so one flow's traffic can never eat
/// another flow's budget.
#[derive(Default)]
struct StartLog {
    by_email: HashMap<String, Vec<Instant>>,
    by_ip: HashMap<String, Vec<Instant>>,
}

/// Sign-up start state, beside the login throttle.
static SIGNUP_STARTS: LazyLock<Mutex<StartLog>> = LazyLock::new(|| Mutex::new(StartLog::default()));

/// Password reset start state: same limits, own counters.
static RESET_STARTS: LazyLock<Mutex<StartLog>> = LazyLock::new(|| Mutex::new(StartLog::default()));

/// Locks one start log, recovering from a poisoned mutex.
fn lock_start_log(
    log: &'static LazyLock<Mutex<StartLog>>,
) -> std::sync::MutexGuard<'static, StartLog> {
    log.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// Whether one more start is allowed in one flow's log for this
/// email from this IP, recording the start when allowed.
fn start_allowed_in(state: &mut StartLog, email: &str, ip: &str) -> bool {
    let now = Instant::now();
    if state.by_email.len() >= SWEEP_THRESHOLD {
        sweep_timestamps(&mut state.by_email, now, START_WINDOW);
    }
    if state.by_ip.len() >= SWEEP_THRESHOLD {
        sweep_timestamps(&mut state.by_ip, now, START_WINDOW);
    }
    let email_key = key_email(email);
    {
        let entry = state.by_email.entry(email_key.clone()).or_default();
        entry.retain(|t| now.duration_since(*t) < START_WINDOW);
        if entry.len() >= START_EMAIL_LIMIT {
            return false;
        }
    }
    {
        let entry = state.by_ip.entry(ip.to_string()).or_default();
        entry.retain(|t| now.duration_since(*t) < START_WINDOW);
        if entry.len() >= START_IP_LIMIT {
            return false;
        }
    }
    state.by_email.entry(email_key).or_default().push(now);
    state.by_ip.entry(ip.to_string()).or_default().push(now);
    true
}

/// Whether one more sign-up may start for this email from this IP,
/// recording the start when allowed.
///
/// Starting a sign-up sends a real email; without this limit the
/// form could mail-bomb arbitrary addresses.
pub fn signup_start_allowed(email: &str, ip: &str) -> bool {
    start_allowed_in(&mut lock_start_log(&SIGNUP_STARTS), email, ip)
}

/// Whether one more password reset may start for this email from
/// this IP, recording the start when allowed.
///
/// A reset sends a real email too, so it carries the same limits
/// in its own counters. Every submitted address is counted,
/// member or not: the throttle must never reveal which addresses
/// have accounts.
pub fn reset_start_allowed(email: &str, ip: &str) -> bool {
    start_allowed_in(&mut lock_start_log(&RESET_STARTS), email, ip)
}

// --- Takeout placement limits (phase 6, SEC-7) ---

/// Takeout orders one phone may place inside the window.
const PLACE_PHONE_LIMIT: usize = 10;
/// Takeout orders one (non-loopback) client IP may place
/// inside the window.
const PLACE_IP_LIMIT: usize = 30;
/// The placement counting window.
const PLACE_WINDOW: Duration = Duration::from_secs(30 * 60);

/// Placement timestamps per phone and per IP.
#[derive(Default)]
struct Placements {
    phones: HashMap<String, Vec<Instant>>,
    ips: HashMap<String, Vec<Instant>>,
}

static PLACEMENTS: LazyLock<Mutex<Placements>> =
    LazyLock::new(|| Mutex::new(Placements::default()));

/// Whether an IP is a loopback address: a tunnel without the
/// trusted-proxy flag shows every guest as one, so the IP
/// limit would lock the whole shop out together.
fn is_loopback(ip: &str) -> bool {
    ip.parse::<std::net::IpAddr>()
        .is_ok_and(|addr| addr.is_loopback())
}

fn recent(times: Option<&Vec<Instant>>, now: Instant) -> usize {
    times.map_or(0, |times| {
        times
            .iter()
            .filter(|t| now.duration_since(**t) < PLACE_WINDOW)
            .count()
    })
}

fn placement_allowed_in(state: &Placements, phone: &str, ip: &str, now: Instant) -> bool {
    recent(state.phones.get(phone), now) < PLACE_PHONE_LIMIT
        && (is_loopback(ip) || recent(state.ips.get(ip), now) < PLACE_IP_LIMIT)
}

fn record_placement_in(state: &mut Placements, phone: &str, ip: &str, now: Instant) {
    if state.phones.len() >= SWEEP_THRESHOLD {
        sweep_timestamps(&mut state.phones, now, PLACE_WINDOW);
    }
    if state.ips.len() >= SWEEP_THRESHOLD {
        sweep_timestamps(&mut state.ips, now, PLACE_WINDOW);
    }
    let phone_times = state.phones.entry(phone.to_string()).or_default();
    phone_times.retain(|t| now.duration_since(*t) < PLACE_WINDOW);
    phone_times.push(now);
    if !is_loopback(ip) {
        let ip_times = state.ips.entry(ip.to_string()).or_default();
        ip_times.retain(|t| now.duration_since(*t) < PLACE_WINDOW);
        ip_times.push(now);
    }
}

fn lock_placements() -> std::sync::MutexGuard<'static, Placements> {
    PLACEMENTS
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// Whether this phone and client IP may place another
/// takeout order now (checked before the order transaction).
pub fn takeout_placement_allowed(phone: &str, ip: &str) -> bool {
    placement_allowed_in(&lock_placements(), phone, ip, Instant::now())
}

/// Counts one placed takeout order against the phone and IP.
pub fn takeout_record_placement(phone: &str, ip: &str) {
    record_placement_in(&mut lock_placements(), phone, ip, Instant::now());
}

#[cfg(test)]
mod tests {

    /// App review L10: attempts in flight count, so a burst
    /// of concurrent attempts cannot all pass the check.
    #[test]
    fn concurrent_staff_attempts_are_capped() {
        let ip = "203.0.113.250";
        let email = "l10-burst@example.com";
        let held: Vec<_> = (0..PAIR_LIMIT)
            .map(|_| StaffAttempt::begin(email, ip).expect("room for the limit"))
            .collect();
        assert!(StaffAttempt::begin(email, ip).is_none());
        // Dropping unfinished attempts frees their slots.
        drop(held);
        let attempt = StaffAttempt::begin(email, ip).expect("slots freed");
        attempt.succeeded();
        // Successes never spend the shared address's budget.
        for _ in 0..(IP_LIMIT + 1) {
            StaffAttempt::begin("l10-other@example.com", ip)
                .expect("successes do not accumulate")
                .succeeded();
        }
    }

    use super::*;

    /// GL-09 (phase 6, SEC-9): one account fails from many
    /// addresses; the ceiling locks it for every address,
    /// while another account on those addresses is untouched.
    #[test]
    fn account_ceiling_spans_addresses() {
        let mut state = Throttle::default();
        let email = "gl09@example.com";
        for n in 0..ACCOUNT_LIMIT {
            let ip = format!("198.51.100.{n}");
            assert!(!is_blocked_in(&state, email, &ip), "attempt {n} must pass");
            record_failure_in(&mut state, email, &ip);
        }
        assert!(is_blocked_in(&state, email, "203.0.113.77"));
        assert!(is_blocked_in(&state, " GL09@Example.com ", "203.0.113.78"));
        assert!(!is_blocked_in(
            &state,
            "someone-else@example.com",
            "198.51.100.1"
        ));
    }

    /// GL-07/GL-08 (phase 6, SEC-7): ten orders per phone,
    /// thirty per non-loopback IP; loopback skips the IP limit.
    #[test]
    fn takeout_placement_limits() {
        let mut state = Placements::default();
        let now = Instant::now();
        for _ in 0..PLACE_PHONE_LIMIT {
            assert!(placement_allowed_in(
                &state,
                "09000000001",
                "198.51.100.9",
                now
            ));
            record_placement_in(&mut state, "09000000001", "198.51.100.9", now);
        }
        assert!(!placement_allowed_in(
            &state,
            "09000000001",
            "198.51.100.10",
            now
        ));
        assert!(placement_allowed_in(
            &state,
            "09000000002",
            "198.51.100.9",
            now
        ));
        let mut ip_state = Placements::default();
        for n in 0..PLACE_IP_LIMIT {
            let phone = format!("0900000{n:04}");
            record_placement_in(&mut ip_state, &phone, "198.51.100.20", now);
            record_placement_in(&mut ip_state, &phone, "127.0.0.1", now);
        }
        assert!(!placement_allowed_in(
            &ip_state,
            "09099999999",
            "198.51.100.20",
            now
        ));
        assert!(placement_allowed_in(
            &ip_state,
            "09099999999",
            "127.0.0.1",
            now
        ));
        assert!(placement_allowed_in(&ip_state, "09099999999", "::1", now));
        let later = now + PLACE_WINDOW + Duration::from_secs(1);
        assert!(placement_allowed_in(
            &state,
            "09000000001",
            "198.51.100.9",
            later
        ));
    }

    const MAC: &str = "AA:BB:CC:DD:EE:FF";
    const IP: &str = "192.0.2.10";

    fn cp_blocked(state: &Throttle, mac: &str, ip: &str) -> bool {
        is_blocked_in(state, &cloudprnt_key_mac(mac), ip)
    }

    #[test]
    fn cloudprnt_pair_locks_at_the_limit() {
        let mut state = Throttle::default();
        for _ in 0..CP_PAIR_LIMIT - 1 {
            cloudprnt_record_failure_in(&mut state, MAC, IP);
        }
        assert!(!cp_blocked(&state, MAC, IP));
        cloudprnt_record_failure_in(&mut state, MAC, IP);
        assert!(cp_blocked(&state, MAC, IP));
        // The lock is the pair's: the same printer from
        // another address, and another printer from this
        // address, are not refused by it.
        assert!(!cp_blocked(&state, MAC, "192.0.2.11"));
        assert!(!cp_blocked(&state, "02:00:00:00:00:99", IP));
    }

    #[test]
    fn cloudprnt_mac_spellings_share_one_counter() {
        let mut state = Throttle::default();
        for _ in 0..CP_PAIR_LIMIT {
            cloudprnt_record_failure_in(&mut state, "aa-bb-cc-dd-ee-ff", IP);
        }
        assert!(cp_blocked(&state, "AA:BB:CC:DD:EE:FF", IP));
    }

    #[test]
    fn cloudprnt_success_clears_pair_and_ip_counters() {
        let mut state = Throttle::default();
        for _ in 0..CP_PAIR_LIMIT - 1 {
            cloudprnt_record_failure_in(&mut state, MAC, IP);
        }
        cloudprnt_record_success_in(&mut state, MAC, IP);
        for _ in 0..CP_PAIR_LIMIT - 1 {
            cloudprnt_record_failure_in(&mut state, MAC, IP);
        }
        assert!(!cp_blocked(&state, MAC, IP));
    }

    #[test]
    fn cloudprnt_ip_locks_at_its_own_limit() {
        let mut state = Throttle::default();
        // Failures spread across many MACs: no pair locks,
        // the address still does.
        for i in 0..CP_IP_LIMIT {
            cloudprnt_record_failure_in(&mut state, &format!("02:00:00:00:00:{i:02x}"), IP);
        }
        assert!(cp_blocked(&state, "02:00:00:00:00:7f", IP));
        assert!(!cp_blocked(&state, "02:00:00:00:00:7f", "192.0.2.11"));
    }

    #[test]
    fn cloudprnt_expired_lock_refuses_nothing() {
        let mut state = Throttle::default();
        for _ in 0..CP_PAIR_LIMIT {
            cloudprnt_record_failure_in(&mut state, MAC, IP);
        }
        assert!(cp_blocked(&state, MAC, IP));
        // Time passing is the only unlock: move both locks
        // into the past, as the 5-minute window would.
        let past = Some(Instant::now() - Duration::from_secs(1));
        state
            .pairs
            .get_mut(&(key_email(&cloudprnt_key_mac(MAC)), IP.to_string()))
            .unwrap()
            .locked_until = past;
        state.ips.get_mut(IP).unwrap().locked_until = past;
        assert!(!cp_blocked(&state, MAC, IP));
    }
}
