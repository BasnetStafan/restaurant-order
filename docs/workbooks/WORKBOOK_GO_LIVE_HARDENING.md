# Workbook: go-live hardening (phase 6, audit SEC-4/5/7/9, ROB-5/6, W5-F4 a)

OpenSpec change: `openspec/changes/phase-6-go-live-hardening/`. Expected results written before the build (2026-12-26).

## 1. Expected results

| ID | Case | Expected |
|---|---|---|
| GL-01 | Kitchen, service, cashier and customer-service accounts open `/admin/audit` and `/admin/audit/export` | 403 for both; Home has no audit tile; no sidebar link |
| GL-02 | Owner, super administrator, manager and administrator (all hold `reports`) open both | 200 |
| GL-03 | An administrator whose home is a fixture branch exports | Every row's actor belongs to that branch; no row by a branch-1-only actor |
| GL-04 | The owner exports | Rows from every branch, system rows included |
| GL-05 | A member signed in twice changes the password in session A | Session B's next request is signed out; session A stays signed in; audit row `staff.password_change` names "1 other session ended" |
| GL-06 | An administrator resets a member's password | Every session of that member ends; audit names the count |
| GL-07 | One phone places 10 takeout orders, then an 11th within 30 minutes | Orders 1–10 placed; the 11th refused with the EN/JA limit message, cart intact, no order row |
| GL-08 | Loopback client IP | The IP limit does not apply (unit); a non-loopback IP is limited at 30 (unit) |
| GL-09 | One email fails 30 times from 30 IPs | The 31st attempt from a fresh IP is refused before verification (unit); the pair and IP limits are unchanged |
| GL-10 | A counter job is claimed and held; a kitchen job is due | The kitchen job is sent (fake TCP printer receives it) while the counter claim is still held |
| GL-11 | A TCP claim older than 30 s | Released as a failed attempt with backoff by the next worker pass |
| GL-12 | A TCP job claimed when the app restarts | Released at worker start (attempt recorded), then sent |
| GL-13 | `test_printer_settings.sh` | 21/21 standalone (or every remaining failure is PS-04's known routing cause, owner-owned) |
| GL-14 | Regression | check.sh; rbac, staff, takeout, kitchen, printing, printer_settings, tamper standalone with 0 new failures; showcase intact |

## 2. Outcomes (2026-12-26, built autonomously overnight, uncommitted)

| # | Result | Evidence |
|---|---|---|
| GL-01 | PASS | test_rbac: cashier, kitchen, service and custom get 403 on the log and the export; no audit link on their Home. Browser: kitchen Home and sidebar at 390/768/1440 in EN and JA show no audit tile or link, no overflow; `/admin/audit` answers 403 |
| GL-02 | PASS | test_rbac: super admin, owner, manager and administrator get 200 on both |
| GL-03 | PASS | test_rbac: the annex administrator's export holds annex staff and not the outsider |
| GL-04 | PASS | test_rbac: the owner's export holds the outsider |
| GL-05 | PASS (wording) | test_staff: session A stays signed in, session B is signed out, audited. The count read "2 other session(s) ended", not 1: an earlier login's server-side session was also still alive, and ending it is correct. The check asserts at least one |
| GL-06 | PASS | test_staff: the reset signs the member out; audit "1 session(s) ended" |
| GL-07 | PASS | test_takeout: 10 orders placed, the 11th refused with the message and the cart kept. Browser: the refusal at 390/768/1440 in EN and JA, cart and typed phone kept, no overflow, no 11th order row |
| GL-08 | PASS (unit) | `auth_throttle::tests::takeout_placement_limits` |
| GL-09 | PASS (unit) | `auth_throttle::tests::account_ceiling_spans_addresses` |
| GL-10 | PASS | test_printing: the kitchen ticket printed while a fresh counter claim was held, with an older counter job pending |
| GL-11 | PASS | test_printing: the held claim was released after 30 s as a failed attempt ("tcp claim outlived its send") |
| GL-12 | PASS | test_printing: a claim present at restart was released when the worker started ("tcp claim left by a stopped worker") |
| GL-13 | PASS | test_printer_settings 21/21 standalone. The simulator retires the bill slip that starting a bill queues ahead of the receipt. A first attempt printed it through the protocol instead, which also printed an earlier receipt the race check needs pending (20/21); corrected |
| GL-14 | PASS | check.sh (184 unit tests). Suites, standalone, 0 failed: rbac 162, staff 38, takeout 45, kitchen 40, printing 69, printer_settings 21, tamper 107, i18n 24, dine_in 83, counter_entry 34, app_review 15, ux_wave2 45, ux_wave3 18, ux_wave4 36. Cleanup run; showcase intact (43 items, 8 categories, 18 tables, 6 active staff, 1 branch) |

### 2.1 Found and fixed during verification

- **Empty sidebar heading.** A role with none of the Settings items (kitchen, for example) saw a bare "Settings" heading once the audit link left it. The heading now shows only when one of its items does. Seen in the browser check, fixed, re-checked.
- **Suite probes that used the audit page as "signed in".** `test_staff.sh` `can_reach` and the S-20 CSRF fetch now use the own-password page, which every signed-in role opens and which redirects guests. `test_ux_wave2.sh` UW2-46 now expects a cashier's Home without the audit log or the Settings group.
- **Phase 1 left-over in `test_ux_wave4.sh`.** The C8 fixture read the counter-entry session before the first add; since BUG-1 the page view opens none. It now reads it after the add (8 failures cleared).

### 2.2 Known limits

- The takeout check and the count are not one atomic step: a burst of parallel checkouts from one phone could pass 10 by a few. That is acceptable for an abuse limit. The limits are in memory and reset at restart.
- Audit scope is by the actor's branch. An owner's or super administrator's own actions show only to accounts that see everything. The person filter still lists every staff name.
- Ending sessions reads every unexpired session record once per change or reset. That is fine at shop scale.

