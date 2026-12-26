# Spec Delta

## Purpose
How the server decides a request's client address for the staff IP allowlist and the login, lookup and printer throttles, so a client cannot choose its own address.

## ADDED Requirements

### Requirement: The Cloudflare client header is trusted only by explicit setting
The system SHALL use the `CF-Connecting-IP` header as the client address only when the `trust_cf_connecting_ip` setting is on AND the connecting peer is listed in `trusted_proxy_ips`. A loopback peer MUST NOT be trusted merely for being loopback. Otherwise the existing forwarded-header rule (trusted hops) or the peer address applies.

#### Scenario: Forged header behind a same-host proxy
- **WHEN** the setting is off and a request arrives from 127.0.0.1 carrying `CF-Connecting-IP: <an allowed shop address>`
- **THEN** the staff IP guard and the throttles judge the request by its real resolved address, not the header

#### Scenario: Tunnel explicitly trusted
- **WHEN** the setting is on, 127.0.0.1 is in `trusted_proxy_ips`, and a request from 127.0.0.1 carries `CF-Connecting-IP: 203.0.113.7`
- **THEN** the client address is 203.0.113.7

#### Scenario: Each forged address does not get a fresh throttle bucket
- **WHEN** the setting is off and repeated failed logins arrive from 127.0.0.1, each with a different `CF-Connecting-IP`
- **THEN** they share one throttle bucket and the sixth attempt within 15 minutes is throttled
