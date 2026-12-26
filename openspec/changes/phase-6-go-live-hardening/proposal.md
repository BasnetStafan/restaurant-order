# Proposal: Phase 6 go-live hardening

## Why

The release audit of 2026-12-25 (§8 phase 6) lists the security mediums and printing robustness items to fix before go-live:

- **SEC-4**: any signed-in account can read the audit log and export it as CSV across every branch. This was reproduced: a kitchen account exported 5,000 rows.
- **SEC-5**: a password change or reset leaves the account's other sessions signed in.
- **SEC-7**: takeout checkout has no rate limit.
- **SEC-9**: login is throttled per email and IP and per IP, but has no per-account ceiling, so rotating IPs can keep guessing one account.
- **ROB-5**: an unconfirmed claim blocks a station until the 10-minute claim timeout, including TCP claims left by a worker that stopped mid-send.
- **ROB-6**: the TCP print worker serialises per branch and takes the oldest job across both stations, so a held counter job stalls the kitchen (W5-F4 b).
- **W5-F4 a**: the CloudPRNT simulator in `test_printer_settings.sh` still assumes the receipt is the first counter job, so that suite fails 7 of 21.

## What Changes

- **Audit log (SEC-4, decision D5)**: `/admin/audit` and its CSV export require the `reports` permission. Owners and super administrators see every entry. Every other account sees the entries made by staff of its working branch: that branch is their home branch or one of their assigned branches. The Home tile and the sidebar link show only with `reports`. Suite RB-09 changes to match.
- **Sessions end on a password change (SEC-5)**: a password change ends every other session of that account, and the session that made the change stays signed in. An administrator's reset of someone's password ends all of that account's sessions. Both are audited with the count.
- **Takeout placement limits (SEC-7)**: one phone number may place at most 10 takeout orders in 30 minutes. One client IP may place at most 30 in 30 minutes. Loopback addresses are exempt from the IP limit, because a tunnel without the trusted-proxy flag shows every guest as 127.0.0.1. A refused checkout keeps the cart and shows a bilingual message.
- **Per-account login ceiling (SEC-9)**: 30 failures for one account within an hour, from any IP, lock that account's login for 15 minutes. This applies to staff and member logins and the guest order lookup. The Argon2id cost is already pinned at the audit's recommendation (19 MiB, t=2, p=1) and does not change.
- **Print worker (ROB-5/6)**: the TCP worker runs one send at a time per station rather than per branch. A TCP claim older than 30 seconds is released as a failed attempt, since a TCP send is bounded at 15 seconds. Every TCP claim left when the worker starts is released. CloudPRNT keeps its configured claim timeout.
- **CloudPRNT simulator (W5-F4 a)**: the simulator recognises the bill slip and serves the job the test expects. Test tooling only.

Out of scope:
- MONEY-5 (business-date alignment) and KR-1 (table-link fix): they get their own changes.
- The legal items (REL-16..18) and the real-printer proof (P-44).
- The partial-settings-row MAC inheritance (W5-F4 PS-04 cause): print routing is the owner's call.

Gates:
- **Money rules**: none touched.
- **Database**: no migration.
- **UI**: the audit tile and link are hidden for accounts without `reports`, and there is one new guest message. Browser checks run at 390/768/1440 in EN and JA.
- **Removed functionality**: none. Access to the audit log is narrowed per D5, as the spec says; the suite's broader RB-09 expectation changes.

## Capabilities

### New Capabilities
- `go-live-hardening`: audit-log access, session ending, takeout and login limits, print-worker fairness.

### Modified Capabilities
- None.

## Impact

`controllers/staff/audit.rs`, `audit_repository.rs`, `controllers/staff/dashboard.rs` (Home tile), `views/staff/layouts/base.html`, `controllers/staff/account.rs`, `controllers/staff/accounts.rs`, a session helper, `auth_throttle.rs`, `controllers/customer/takeout.rs`, `customer_text.rs`, `services/print_service.rs`, `print_job_repository.rs`, `scripts/cloudprnt_sim.py`, `scripts/test_rbac.sh`, new suite cases, `docs/workbooks/WORKBOOK_GO_LIVE_HARDENING.md`.
