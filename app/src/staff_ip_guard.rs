//! Staff IP allowlist guard.
//!
//! The `/staff` surface answers only requests whose source IP
//! is on `staff_allowed_ips` in the config (exact addresses or
//! CIDR ranges). Everything else gets a plain 404, so a refused
//! source learns nothing about whether an staff exists. The
//! guard is the outermost layer on the staff router: a refused
//! request costs no session or database work.
//!
//! Which IP counts (the effective IP) depends on how the
//! request reached the app:
//!
//! - Through the Cloudflare tunnel, the TCP peer is cloudflared
//!   on loopback for every visitor, so the peer alone cannot
//!   tell visitors apart. Cloudflare's edge sets
//!   `CF-Connecting-IP` to the true visitor address and a
//!   visitor cannot forge or strip it in transit — but the
//!   header is only honoured when the deployment says so
//!   (`trust_cf_connecting_ip`, env TRUST_CF_CONNECTING_IP=1)
//!   AND the TCP peer is a proxy named in `trusted_proxy_ips`
//!   (the tunnel setup names 127.0.0.1). Loopback is not
//!   trusted on its own (release audit SEC-2): a same-host
//!   nginx or Caddy also connects from loopback and passes a
//!   client's header through. From any other peer the header
//!   is ignored (audit S1): on the in-shop
//!   LAN deployment, where clients reach the app directly,
//!   an arbitrary LAN client could otherwise send
//!   `CF-Connecting-IP: <an allowed address>` and bypass the
//!   allowlist entirely. The LAN assumption, stated plainly:
//!   direct clients are judged by their real peer address,
//!   and only the operator's own proxy hosts may speak for
//!   other addresses.
//! - Otherwise the shared [`crate::session::client_ip`] rule
//!   applies: with `TRUST_PROXY_HEADERS=1` (the AWS deployment,
//!   where the ALB is the sole ingress), the `X-Forwarded-For`
//!   entry the outermost of `trusted_proxy_hops` proxies
//!   appended, counted from the right (entries further left are
//!   client-written and never trusted), else the direct peer.
//!
//! An unparseable source is refused (fail closed). Entries are
//! parsed once at router assembly; an invalid config entry
//! stops the boot with a clear message rather than silently
//! widening or narrowing the list.

use std::net::{IpAddr, SocketAddr};
use std::sync::Arc;

use axum::extract::{ConnectInfo, Request, State};
use axum::http::{HeaderMap, StatusCode};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};

use crate::config::CONFIG;
use crate::session::client_ip;

/// One parsed allowlist entry: a network address and a prefix
/// length. An exact address is stored as a full-length prefix
/// (32 or 128), so matching is one masked comparison.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Entry {
    V4 { net: u32, prefix: u8 },
    V6 { net: u128, prefix: u8 },
}

impl Entry {
    /// Parses `addr` or `addr/prefix` (for example `203.0.113.7`
    /// or `203.0.113.0/24`). Anything else is an error naming
    /// the offending entry.
    fn parse(raw: &str) -> Result<Entry, String> {
        let raw = raw.trim();
        let (addr_raw, prefix_raw) = match raw.split_once('/') {
            Some((addr, prefix)) => (addr, Some(prefix)),
            None => (raw, None),
        };
        let addr: IpAddr = addr_raw
            .trim()
            .parse()
            .map_err(|_| format!("invalid staff_allowed_ips entry: {raw:?}"))?;
        let prefix = match prefix_raw {
            Some(p) => Some(
                p.trim()
                    .parse::<u8>()
                    .map_err(|_| format!("invalid staff_allowed_ips entry: {raw:?}"))?,
            ),
            None => None,
        };
        match addr {
            IpAddr::V4(a) => {
                let prefix = prefix.unwrap_or(32);
                if prefix > 32 {
                    return Err(format!("invalid staff_allowed_ips entry: {raw:?}"));
                }
                Ok(Entry::V4 {
                    net: u32::from(a),
                    prefix,
                })
            }
            IpAddr::V6(a) => {
                let prefix = prefix.unwrap_or(128);
                if prefix > 128 {
                    return Err(format!("invalid staff_allowed_ips entry: {raw:?}"));
                }
                Ok(Entry::V6 {
                    net: u128::from(a),
                    prefix,
                })
            }
        }
    }

    /// Whether `ip` falls inside this entry. Address families
    /// never cross-match.
    fn matches(&self, ip: &IpAddr) -> bool {
        match (self, ip) {
            (Entry::V4 { net, prefix }, IpAddr::V4(a)) => {
                masked_eq(u32::from(*a) as u128, *net as u128, *prefix, 32)
            }
            (Entry::V6 { net, prefix }, IpAddr::V6(a)) => {
                masked_eq(u128::from(*a), *net, *prefix, 128)
            }
            _ => false,
        }
    }
}

/// Compares the high `prefix` bits of two addresses held as
/// u128 (IPv4 values are zero-extended, with `bits` = 32).
fn masked_eq(ip: u128, net: u128, prefix: u8, bits: u8) -> bool {
    if prefix == 0 {
        return true;
    }
    let shift = bits - prefix;
    (ip >> shift) == (net >> shift)
}

/// The parsed allowlist, built once and shared by every staff
/// request.
#[derive(Debug, Clone)]
pub struct StaffAllowlist(Arc<Vec<Entry>>);

impl StaffAllowlist {
    /// Whether `ip` is on the list.
    fn allows(&self, ip: &IpAddr) -> bool {
        self.0.iter().any(|entry| entry.matches(ip))
    }
}

/// Builds the allowlist from the typed config. Panics on an
/// invalid entry: a typo must stop the boot, never silently
/// change who can reach the back office.
pub fn from_config() -> StaffAllowlist {
    let entries = CONFIG
        .staff_allowed_ips
        .iter()
        .map(|raw| Entry::parse(raw).unwrap_or_else(|e| panic!("config error: {e}")))
        .collect();
    StaffAllowlist(Arc::new(entries))
}

/// The parsed trusted-proxy list from config, built once.
/// An invalid entry panics at first use — the same
/// stop-the-line discipline as the allowlist parse.
static TRUSTED_PROXIES: std::sync::LazyLock<Vec<Entry>> = std::sync::LazyLock::new(|| {
    CONFIG
        .trusted_proxy_ips
        .iter()
        .map(|raw| Entry::parse(raw).unwrap_or_else(|e| panic!("config error: {e}")))
        .collect()
});

/// Whether the TCP peer may speak for other addresses via
/// `CF-Connecting-IP`: only a peer the config names, and
/// only when the deployment turned the header on.
fn peer_is_trusted_proxy(peer: &SocketAddr, trusted: &[Entry], header_on: bool) -> bool {
    let ip = peer.ip();
    header_on && trusted.iter().any(|entry| entry.matches(&ip))
}

/// Resolves the effective client IP under the rules in the
/// module docs. `None` when no usable address exists.
/// Shared with the login and status-lookup throttles
/// (audit S2): every IP-keyed decision derives from this
/// one function, so the tunnel cannot collapse all
/// visitors into a single peer bucket.
pub fn effective_ip(peer: &SocketAddr, headers: &HeaderMap) -> Option<IpAddr> {
    effective_ip_with(
        peer,
        headers,
        &TRUSTED_PROXIES,
        CONFIG.trust_cf_connecting_ip,
    )
}

/// `effective_ip` against an explicit trusted-proxy list
/// (the unit tests drive this seam).
fn effective_ip_with(
    peer: &SocketAddr,
    headers: &HeaderMap,
    trusted: &[Entry],
    header_on: bool,
) -> Option<IpAddr> {
    if peer_is_trusted_proxy(peer, trusted, header_on)
        && let Some(cf) = headers
            .get("cf-connecting-ip")
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.trim().parse::<IpAddr>().ok())
    {
        return Some(cf);
    }
    client_ip(peer, headers).parse().ok()
}

/// The throttle key of a request's source: its effective
/// address under the guard's proxy rules (a forwarded header
/// counts only where the config trusts it), grouped by
/// [`throttle_key`]. An unusable forwarded address falls back
/// to the peer, so no request goes uncounted.
pub fn throttle_source(peer: &SocketAddr, headers: &HeaderMap) -> String {
    throttle_key(effective_ip(peer, headers).unwrap_or_else(|| peer.ip()))
}

/// The key a throttle counts an address under. One
/// IPv6 connection is handed a whole /64, so its addresses
/// count together; otherwise a single visitor could take a
/// fresh address, and fresh attempts, for every guess. An
/// IPv4 address (mapped or plain) counts on its own.
pub fn throttle_key(ip: IpAddr) -> String {
    match ip.to_canonical() {
        IpAddr::V4(v4) => v4.to_string(),
        IpAddr::V6(v6) => {
            let network = u128::from(v6) >> 64 << 64;
            format!("{}/64", std::net::Ipv6Addr::from(network))
        }
    }
}

/// The staff router's outermost middleware: requests from a
/// source outside the allowlist are answered 404 and logged;
/// allowed requests pass through untouched.
pub async fn require_allowed_ip(
    State(allow): State<StaffAllowlist>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    req: Request,
    next: Next,
) -> Response {
    let path = req.uri().path().to_string();
    match effective_ip(&peer, req.headers()) {
        Some(ip) if allow.allows(&ip) => next.run(req).await,
        Some(ip) => {
            tracing::warn!("staff refused: source {ip} (peer {peer}) path {path}");
            (StatusCode::NOT_FOUND, "Not Found").into_response()
        }
        None => {
            tracing::warn!("staff refused: unresolvable source (peer {peer}) path {path}");
            (StatusCode::NOT_FOUND, "Not Found").into_response()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ip(s: &str) -> IpAddr {
        s.parse().unwrap()
    }

    fn peer(s: &str) -> SocketAddr {
        s.parse().unwrap()
    }

    fn headers_with_cf(value: &str) -> HeaderMap {
        let mut headers = HeaderMap::new();
        headers.insert("cf-connecting-ip", value.parse().unwrap());
        headers
    }

    /// SF-25c: a wildcard opens its own address family only.
    #[test]
    fn each_wildcard_opens_one_family() {
        let list = |entries: &[&str]| {
            StaffAllowlist(Arc::new(
                entries.iter().map(|e| Entry::parse(e).unwrap()).collect(),
            ))
        };
        let v4 = ip("198.51.100.7");
        let v6 = ip("2001:db8:1:2::7");
        let v4_only = list(&["0.0.0.0/0"]);
        assert!(v4_only.allows(&v4) && !v4_only.allows(&v6));
        let both = list(&["0.0.0.0/0", "::/0"]);
        assert!(both.allows(&v4) && both.allows(&v6));
    }

    /// SF-25e, SF-25f: by default no forwarded header is
    /// trusted, so the peer's network is the source whatever
    /// the headers claim.
    #[test]
    fn throttle_source_groups_the_peer_and_ignores_forged_headers() {
        let source = |peer_ip: &str, claimed: &str| {
            throttle_source(
                &SocketAddr::new(ip(peer_ip), 50000),
                &headers_with_cf(claimed),
            )
        };
        let own = source("2001:db8:1:2::7", "198.51.100.1");
        assert_eq!(own, "2001:db8:1:2::/64");
        assert_eq!(source("2001:db8:1:2::8", "198.51.100.2"), own);
        assert_eq!(source("192.0.2.10", "2001:db8:1:2::7"), "192.0.2.10");
    }

    /// SF-25d: one IPv6 /64 is one throttle key.
    #[test]
    fn throttle_key_groups_an_ipv6_network() {
        let key = |s: &str| throttle_key(ip(s));
        assert_eq!(key("2001:db8:1:2::7"), key("2001:db8:1:2:ffff::9"));
        assert_ne!(key("2001:db8:1:2::7"), key("2001:db8:1:3::7"));
        assert_eq!(key("198.51.100.7"), "198.51.100.7");
        assert_eq!(key("::ffff:198.51.100.7"), "198.51.100.7");
        assert_ne!(key("198.51.100.7"), key("198.51.100.8"));
    }

    #[test]
    fn cf_header_from_an_untrusted_peer_is_ignored() {
        // S1: a direct LAN client forging the header must be
        // judged by its real peer address, not the forgery.
        let headers = headers_with_cf("198.51.100.23");
        let got = effective_ip_with(&peer("203.0.113.9:51000"), &headers, &[], true);
        assert_eq!(got, Some(ip("203.0.113.9")));
    }

    #[test]
    fn cf_header_from_loopback_is_ignored_by_default() {
        // SEC-2 (WORKBOOK_SAFETY_FIXES SF-23): a same-host
        // proxy is a loopback peer too; with the setting off
        // and nothing named, the forgery is ignored.
        let headers = headers_with_cf("198.51.100.23");
        let got = effective_ip_with(&peer("127.0.0.1:51000"), &headers, &[], false);
        assert_eq!(got, Some(ip("127.0.0.1")));
        let loopback = vec![Entry::parse("127.0.0.1").unwrap()];
        let got = effective_ip_with(&peer("127.0.0.1:51000"), &headers, &loopback, false);
        assert_eq!(got, Some(ip("127.0.0.1")), "the setting is required too");
        let got = effective_ip_with(&peer("127.0.0.1:51000"), &headers, &[], true);
        assert_eq!(got, Some(ip("127.0.0.1")), "loopback must be named");
    }

    #[test]
    fn cf_header_through_the_named_tunnel_is_honoured() {
        // SF-24: the tunnel setup names 127.0.0.1 and turns
        // the header on.
        let headers = headers_with_cf("203.0.113.7");
        let loopback = vec![Entry::parse("127.0.0.1").unwrap()];
        let got = effective_ip_with(&peer("127.0.0.1:51000"), &headers, &loopback, true);
        assert_eq!(got, Some(ip("203.0.113.7")));
    }

    #[test]
    fn cf_header_from_a_named_proxy_is_honoured() {
        let headers = headers_with_cf("198.51.100.23");
        let trusted = vec![Entry::parse("203.0.113.0/24").unwrap()];
        let got = effective_ip_with(&peer("203.0.113.9:51000"), &headers, &trusted, true);
        assert_eq!(got, Some(ip("198.51.100.23")));
    }

    #[test]
    fn no_cf_header_falls_back_to_the_peer() {
        let headers = HeaderMap::new();
        let got = effective_ip_with(&peer("203.0.113.9:51000"), &headers, &[], true);
        assert_eq!(got, Some(ip("203.0.113.9")));
    }

    #[test]
    fn exact_v4_matches_only_itself() {
        let e = Entry::parse("203.0.113.7").unwrap();
        assert!(e.matches(&ip("203.0.113.7")));
        assert!(!e.matches(&ip("203.0.113.8")));
    }

    #[test]
    fn cidr_v4_matches_the_whole_range() {
        let e = Entry::parse("203.0.113.0/24").unwrap();
        assert!(e.matches(&ip("203.0.113.0")));
        assert!(e.matches(&ip("203.0.113.255")));
        assert!(!e.matches(&ip("203.0.114.1")));
    }

    #[test]
    fn prefix_edges() {
        assert!(
            Entry::parse("203.0.113.7/32")
                .unwrap()
                .matches(&ip("203.0.113.7"))
        );
        assert!(
            !Entry::parse("203.0.113.7/32")
                .unwrap()
                .matches(&ip("203.0.113.6"))
        );
        assert!(
            Entry::parse("0.0.0.0/0")
                .unwrap()
                .matches(&ip("198.51.100.9"))
        );
    }

    #[test]
    fn v6_exact_and_cidr() {
        assert!(Entry::parse("::1").unwrap().matches(&ip("::1")));
        assert!(!Entry::parse("::1").unwrap().matches(&ip("::2")));
        let e = Entry::parse("2001:db8::/32").unwrap();
        assert!(e.matches(&ip("2001:db8:ffff::1")));
        assert!(!e.matches(&ip("2001:db9::1")));
    }

    #[test]
    fn families_never_cross_match() {
        assert!(!Entry::parse("203.0.113.7").unwrap().matches(&ip("::1")));
        assert!(!Entry::parse("::1").unwrap().matches(&ip("127.0.0.1")));
    }

    #[test]
    fn invalid_entries_are_errors() {
        assert!(Entry::parse("not-an-ip").is_err());
        assert!(Entry::parse("203.0.113.7/33").is_err());
        assert!(Entry::parse("2001:db8::/129").is_err());
        assert!(Entry::parse("203.0.113.7/x").is_err());
        assert!(Entry::parse("").is_err());
    }
}
