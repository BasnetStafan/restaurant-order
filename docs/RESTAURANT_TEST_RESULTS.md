# Restaurant Order — Test Results

Persistent suite library (plan Stage 2, T1) in the EC
house shape: bash + curl against the running app on :3200,
one workbook per suite under `docs/WORKBOOK_*.md`, suites
under `scripts/test_*.sh` sharing `scripts/lib.sh`. KOMOJU
is stubbed at the HTTP boundary (`scripts/komoju_stub.py`)
and printing is captured by a fake TCP printer
(`scripts/fake_printer.py`); the real provider and real
hardware stay manual workbook rows, never suite claims.

How to run a full pass (order matters — the login throttle
is in-memory and shared from 127.0.0.1, so the staff suite
runs last, after a restart):

```
. scripts/lib.sh; restart_app
bash scripts/test_cms.sh
bash scripts/test_options.sh
bash scripts/test_printing.sh
bash scripts/test_dine_in.sh
bash scripts/test_takeout.sh    # restarts the app against the stub, restores after
bash scripts/test_billing.sh    # same; leaves the app on normal config
. scripts/lib.sh; restart_app   # clears the throttle counters
bash scripts/test_staff.sh      # deliberate failed logins live here only
```

Harness notes (all proven during the Stage 2 build):

- The provider base URL is a **config.toml field**, not an
  environment variable: the stub suites generate
  `/tmp/t1_config_stub.toml` (the project's config.toml +
  one override line) and restart the app with
  `CONFIG_PATH` pointing at it (`write_stub_config` in
  lib.sh). The project config.toml is never touched.
- `restart_app` deliberately does **not** use run.sh:
  run.sh starts with `docker compose up -d`, which
  recreates this project's `restaurant-db` container —
  and that container cannot bind 127.0.0.1:5432 while the
  agentic-commerce project's `agentic-db` owns the port
  (the app's live database is in agentic-db). A run.sh
  restart on 2026-11-15 left restaurant-db in Created
  state and the app down; restart_app performs run.sh's
  own final step instead (source .env, `cargo build`,
  run the server binary detached). See NEW-3 below.
- Table creation 303-redirects with an empty body; the
  raw QR token is linked from the tables list exactly
  once. `create_table` picks the listed token whose
  SHA-256 matches the new row's stored hash.
- The provider payment id is learned from the stub's
  session GET (the create-session response has none —
  true of real KOMOJU too), and a "full remaining" phone
  payment is started by OMITTING `amount_yen` (the form
  field is Option<i64>; an empty string fails extraction
  and starts nothing).

Suites encode the DESIGN (workbooks), not current
behaviour. Failures mapped to audit IDs in
`docs/RESTAURANT_AUDIT.md` are known-defect baselines:
expected until the Stage 3 batch named in the audit
lands, and a suite must never be weakened to hide one. A
failure with no audit ID is a NEW finding, recorded below
with evidence.

## Pre-flight backup (Stage 2, before any test data)

- Dump: `/home/basnet/backups/restaurant-order/restaurant_order-preT1-20261115-002037.dump`
  (custom format, 144,346 bytes), taken 2026-11-15 00:20 JST.
- Proof: restored into scratch DB `restaurant_order_scratch_t1`
  (restore exit 0, no errors); all 23 public tables' row
  counts matched the live DB exactly (staff 3, orders 63,
  payments 16, print_jobs 91, order_items 86,
  order_item_options 40, menu_items 10, menu_categories 3,
  dining_tables 23, table_sessions 31, notices 2,
  content_pages 1, shop_profile 1, option_groups 2,
  option_values 5, item_option_attachments 3, cart_lines 6,
  cart_line_options 1, staff_audit_logs 297, staff_calls 2,
  webhook_events 10, tower_sessions 0, _sqlx_migrations 12).
  The scratch DB was dropped after the runs.

## Run 1 — 2026-11-15 (clean restart before the pass)

| Suite | Passed | Failed | Failing checks |
|---|---|---|---|
| test_cms.sh | 18 | 0 | — |
| test_options.sh | 18 | 1 | O-10 [M13] |
| test_printing.sh | 17 | 2 | P-03 [NEW-1], P-06 name [NEW-2] |
| test_dine_in.sh | 29 | 4 | DI-10, DI-11 [M12]; DI-20 [M10]; DI-21 [U1] |
| test_takeout.sh | 21 | 1 | TO-04 [U3] |
| test_billing.sh | 19 | 6 | B-02 [M6]; B-10, B-20 [M3]; B-15 [M1]; B-16 [M2]; B-17 [M8] |
| test_staff.sh | 26 | 0 | — |
| **Total** | **148** | **14** | |

## Run 2 — 2026-11-15 (fresh pass, same procedure)

Identical to Run 1, check for check: same counts per
suite (18/0, 18/1, 17/2, 29/4, 21/1, 19/6, 26/0) and the
same 14 failing checks with the same audit mapping. No
flakes observed; the printing suite's timed waits
(retry/backoff windows) behaved the same in both runs.

## Known-defect baselines (expected failures)

| Check | Audit ID | Evidence (both runs) |
|---|---|---|
| DI-10 quantity update over the cap | M12 | Line quantity became 25 after an update to 25; the single-add cap is 20 |
| DI-11 merged adds over the cap | M12 | Two adds of 15 merged into a line of 30 |
| DI-20 reorder under a frozen bill | M10 | Reorder restored 3 cart lines while bill_requested |
| DI-21 EN-mode frozen refusal | U1 | The refusal rendered the Japanese frozen-bill message in EN mode |
| TO-04 prepay selection lost | U3 | After a validation error the re-rendered checkout has no `checked` on the komoju radio |
| O-10 negative line price | M13 | A −¥2,000 value on a ¥500 item produced a −¥1,500 cart line |
| B-02 billed-order cancel moves the bill | M6 | Staff cancel of a billed order succeeded while frozen |
| B-10 second full-balance start | M3 | Two live pending payments for the full balance coexisted |
| B-20 counter vs pending | M3 | Counter captured ¥1,300 while a ¥500 phone payment was pending |
| B-15 capture after staff cancel | M1 | Order stayed cancelled but the payment was captured (money taken for a dead order); no tickets queued |
| B-16 duplicate prepay starts | M2 | Two pending payments for one prepay order |
| B-17 zero-yen bill | M8 | A ¥0 bill (¥0 item) could not be closed: session stayed bill_requested, no payment row, counter ¥0 attempt refused |

Everything else in the audit's §9 "verified correct" set
holds under the suites: placement atomicity + snapshots,
pickup-number non-reuse, webhook discipline (bad
signature 400 + unrecorded, unknown payment acked,
replayed captures idempotent, mismatch fails loudly and
a fresh payment recovers), counter cash/card math,
receipt exactly-once, split payments summing to the bill,
throttle shape for both logins and status lookups.

## New findings

### NEW-1 — Takeout kitchen tickets do not carry the pickup number (P-03)

The spec's takeout flow states the order "prints in the
kitchen with a pickup number". The printed ticket (fake-
printer capture, both runs) carries the takeout marker
(テイクアウト), the order id (注文 #…) and the items, but
no pickup number anywhere — the number the guest is
called by at handoff is not on the paper the kitchen
works from. Evidence: capture `conn_*.txt` for the
suite's takeout order (run 1: order with pickup T-017;
run 2: T-035) — job printed, text contains no `T-0…`
string.

### NEW-2 — Receipts print the config fallback name, not the shop profile (P-06)

The receipt header prints レストラン (the config.toml
`shop_name` fallback) even though the database shop
profile — the name every customer page shows — is
"Sakura Diner". The billing receipt renderer appears to
read the config value, bypassing the Phase B profile.
Evidence: receipt capture in both runs (header
レストラン over a session settled while the profile row
read "Sakura Diner"); the same receipts DO carry the
tax breakdown (that half of P-06 passes).

### NEW-3 — run.sh cannot restart the app in the current dual-project container state (environment)

`docker compose up -d` in run.sh recreates the project's
`restaurant-db`, which cannot bind 127.0.0.1:5432 while
agentic-commerce's `agentic-db` owns it — the restart
dies at compose and the app stays down (observed
2026-11-15 ~01:05 JST; restaurant-db left in Created
state, its `restaurant_pgdata` volume untouched). The
app itself only needs a Postgres on 5432 (its live data
is in agentic-db), so the harness restarts the binary
directly. Whether run.sh's compose stack should be
retired, re-ported, or the app's database moved into
restaurant-db is Basnet's call; nothing was changed.

## Build history of this stage (transparency)

Two earlier pass attempts on 2026-11-15 were polluted by
HARNESS defects and are not counted as runs: table-token
scraping (fixed via hash matching), notice greps aimed
at the landing page instead of the menus, UTC-vs-JST
pickup-day counting, a reprint addressed by order+target
instead of by job id, and one attempt where restarts via
run.sh took the app down (NEW-3). Separately, the first
stub-config attempt exported `KOMOJU_API_BASE_URL`,
which the app does not read: pay_starts in those
attempts created **test-mode sessions at the real
komoju.com** (session creation only — no capture was
ever completed at the provider; the only applied
captures came from suite-signed webhooks into the dev
app, and the provider-side sessions were left unpaid to
expire). The mechanism was corrected to CONFIG_PATH
(see harness notes) and proven hermetic before the
counted runs: with the stub up, the pay redirect goes to
127.0.0.1:18098 and no external call is made. One
interim B-15 "pass" during those polluted attempts was
vacuous (no payment row existed); in both counted runs
B-15 fails genuinely, as tabled above.

## Design questions left OPEN (from the workbooks)

- Staff OPEN-1: the pure last-active guard branch is
  unreachable over HTTP (the actor is always active) —
  how should it be proven?
- Staff OPEN-2 (audit D12c): should failed/throttled
  logins write audit rows?
- Staff OPEN-3 (audit S5): single-role staff surface
  until roadmap R1–R4.
- Dine-in OPEN-1: exact English wording of customer
  errors is the implementer's; only the language is
  designed (asserted that way in DI-21).
- Dine-in OPEN-2: concurrent cart edits from two phones
  on one session — merge semantics unspecified.
- Takeout OPEN-1: pay-at-pickup counter payment has no
  payment record by design surface — should staff record
  pickup cash in the app?
- Takeout OPEN-2: the lookup throttle's exact numbers
  are unspecified (the suite asserts the shape only).
- Billing OPEN-1 (M8): the zero-yen close's exact staff
  affordance is unspecified; B-17 reports the outcome of
  the counter-payment attempt either way.
- Billing OPEN-2: whether an abandoned dine-in pending
  payment should expire (no sweeper lifetime specified).
- Options OPEN-1: runtime dedupe of registry group
  names (migration deduped once; no runtime rule).
- Options OPEN-2: in-place value editing (routes offer
  create + delete only).
- Options OPEN-3: deleting a value referenced by an open
  cart line — design-silent; observed behaviour is an FK
  refusal (the value survives; group deletion is blocked
  the same way). Suite asserts none of it.
- CMS MANUAL-1: the no-profile-row config fallback is
  not suite-tested (suites never delete the shared
  profile row).
- Printing OPEN-1: the full ~8.5-minute retry schedule
  is proven by progression + the seeded 7-attempt flip
  (P-08/P-10), not by holding the suite open end-to-end.
- Billing MANUAL rows: a human completing card entry on
  KOMOJU's real hosted page, real webhook delivery from
  KOMOJU, and the provider-side refund procedure for an
  orphan capture (audit M7's staff surface is a Stage 3
  decision) remain manual, never suite claims.

## Stage 3 — Batch 1: P0 money integrity (M1, M2) — 2026-11-15

Pre-batch backup (migration in this batch):
`restaurant_order-preBatch1-20261115-013815.dump`, restore-proven
into a scratch DB (all spot counts identical to live), scratch
dropped.

Changes (uncommitted):
- M1 — `apply_capture` (billing_service) now refuses a capture
  sighting whose payment is `failed` or whose order is
  `cancelled`: error log + `AppError::Conflict` (the webhook
  acks it as a deliberate refusal; the row stays `failed`,
  staff-visible). Staff order cancel now runs in ONE
  transaction: the order's status write
  (`order_repository::set_status_in_tx`) plus failing its
  pending payments (`payment_repository::
  fail_pending_for_order_in_tx`) — the same pairing the
  prepay sweeper performs.
- M2 — `start_komoju_payment` reuses an order's live pending
  payment (`payment_repository::find_pending_for_order`); a
  repeated start only refreshes the hosted session on the
  same row. A lost insert race against the new index falls
  back to the winner's row. Migration
  `20261114000013_one_pending_payment_per_order`: fails all
  but the newest pending per order (the M2 defect's own
  residue: payments 56/78/98 failed, 57/79/99 kept), then a
  partial unique index `uq_payments_one_pending_per_order`
  on (order_id) WHERE pending. Verified applied
  (_sqlx_migrations 13, success).
- NEW-4 (below) was found by this batch's browser proof and
  fixed inside the batch: without it the proof could not
  complete in a real browser at all.

Gate: `scripts/check.sh` ALL CHECKS PASSED (twice — before
and after the NEW-4 fix; 45 then 46 unit tests).

Suites: test_billing 19/6 → **21/4** (B-15 [M1] and B-16
[M2] flipped to PASS; remaining failures are Batch 2's
B-02 [M6], B-10/B-20 [M3], B-17 [M8]); test_takeout
unchanged at 21/1 (TO-04 is Batch 4). No regressions.

Browser proof (tools/qa/proof_batch1.mjs, Playwright,
app on the stub config): a takeout prepay order created
through the real customer UI; the pay button submitted
twice — the browser landed on the hosted page both times
(303 → stub session), and the order holds exactly ONE
pending payment (session refreshed on the same row).
A second prepay order was cancelled through the real
staff UI (confirm dialog accepted); its payment was
`failed` in the same state change, and a capture webhook
fired afterwards left it `failed`, the order `cancelled`,
and zero print jobs queued.

### NEW-4 — CSP `form-action 'self'` blocks every online payment in a real browser

Found by the Batch 1 browser proof (2026-11-15). Starting
a KOMOJU payment is a form POST to our own origin answered
303 to the provider's hosted page; Chrome enforces
`form-action` across that redirect and blocks the
navigation. Console evidence, verbatim: "Sending form data
to 'http://127.0.0.1:3200/takeout/pay/299' violates the
following Content Security Policy directive: \"form-action
'self'\". The request has been blocked." The server logged
the POSTs and created the sessions (303, ~10 ms) while the
browser stayed on the pay page across three independent
runs — curl and the suites cannot see this class of
failure, which is how it survived Session 5 and the QA
programme: online prepay (and dine-in phone payment, same
shape) was unreachable for every real customer in a real
browser. Fix: `security_headers` builds the CSP via
`content_security_policy()` (routes.rs); `form-action`
gains the provider origin derived from the configured
KOMOJU base URL (`origin_of`, unit-tested) — komoju.com
in production, the stub origin in dev. All other
directives unchanged.

## Stage 3 — Batch 2: bill integrity & capture races (M6, M4, M5, M3, M7, M8) — 2026-11-15

Pre-batch backup (migration in this batch):
`restaurant_order-preBatch2-20261115-020338.dump`,
restore-proven (staff 13 / orders 325 / payments 143 /
sessions 161 matched), scratch dropped.

Changes (uncommitted):
- M6 freeze (migration `20261114000014`): `table_sessions`
  gains `frozen_total_yen` + `frozen_tax_json`. request_bill
  computes the bill and writes the snapshot in the same
  update that flips open → bill_requested (a session with
  no live orders can no longer be frozen); unlock clears
  the snapshot so a re-request re-freezes. compute_bill
  reads the snapshot whenever present, so staff billing,
  the customer bill page, counter payments, capture closure
  and receipt rendering all see the frozen figures. Staff
  order-cancel refuses orders on a bill_requested session
  ("unlock the bill before cancelling it") and on a closed
  one — B-02's workbook semantics (the cancel is refused,
  the order stays placed) rather than cancel-and-keep-total.
- M4/M5 locking: apply_capture locks the session row
  FOR UPDATE and decides closure against the frozen total
  inside its transaction. record_counter_payment is
  rewritten around one transaction: session row locked,
  status re-checked, total/paid/reserved re-derived inside.
  The staff-cancel and sweeper transactions now fail
  payments BEFORE touching the order row — the capture
  path's lock order — so the three writers serialise
  instead of deadlocking.
- M3 pending-aware: a live pending reserves its amount.
  Session payment starts reuse a same-amount pending
  (session refreshed on the row) and refuse a start that
  would push reserved + new past the remaining balance.
  The counter records only the UNCOVERED part
  (total − captured − reserved) and closes the session
  only when nothing is reserved; while a phone payment is
  in flight the session stays bill_requested and the
  capture closes it when it lands.
- M8 zero-yen close: record_counter_payment with nothing
  uncovered and nothing reserved closes the session with
  NO payment row (receipt queued), audited
  `billing.zero_close`; the billing detail page shows an
  explicit "Close session (nothing to pay)" action when
  the remaining balance is ¥0.
- M7 orphan-capture alerts (same migration): new
  `payment_alerts` table. A capture that cannot be applied
  — amount mismatch, sighting on a failed payment, sighting
  on a cancelled order — writes an alert (deduplicated per
  payment + reason while open) in the same transaction
  that refuses it, so the webhook acks only once the alert
  exists. The orders board gains a "Payment problems"
  panel carrying the manual refund procedure (check the
  payment in the KOMOJU dashboard, refund there if taken,
  then resolve) with a per-alert resolve action audited
  `payment_alert.resolve`.
- Dine-in pending EXPIRY (the other half of M3) is NOT
  built: workbook OPEN-2 leaves the lifetime unspecified.
  Recorded as BLOCKED-ON-DECISION below.

Gate: `scripts/check.sh` ALL CHECKS PASSED. Migration 14
verified applied (success=t).

Suites: test_billing 21/4 → **25/0** (B-02 [M6], B-10 and
B-20 [M3], B-17 [M8] flipped; B-15/B-16 held). Full sweep,
no regressions: test_staff 26/0, test_cms 18/0,
test_options 18/1 (O-10, Batch 6), test_printing 17/2
(P-03/P-06, Batches 7–8), test_dine_in 29/4 (DI-10/11/20
Batch 6, DI-21 Batch 4), test_takeout 21/1 (TO-04,
Batch 4). **Running total: 154 pass / 8 fail (baseline
148/14).**

Browser proof (tools/qa/proof_batch2.mjs, stub config):
the Payment problems panel rendered with the alert the
proof manufactured (cancel → capture sighting) including
the refund guidance; resolving an alert from the panel
worked (the click resolved the older suite-era alert #2;
the proof's own #3 correctly remains open). The frozen
session's billing detail showed the frozen ¥800, and
cancelling one of its orders from the board was refused
with the "frozen bill" message in the browser. The ¥0
session's detail page showed the explicit close action;
clicking it closed the session ("Session closed.").
Zero page errors throughout.

BLOCKED-ON-DECISION (Batch 2): dine-in pending expiry
lifetime (workbook OPEN-2) — how long may a dine-in phone
payment stay pending before the sweeper fails it and frees
its reserved amount? The takeout prepay lifetime (30 min)
is the obvious candidate, but it is Basnet's call.

## Stage 3 — Batch 3: network guards (S1, S2) — 2026-11-15

No migration, no backup needed. Changes (uncommitted):
- S1 — `staff_ip_guard::effective_ip` now honours
  `CF-Connecting-IP` ONLY when the TCP peer is loopback
  (cloudflared on this host, the tunnel case) or matches
  the new `trusted_proxy_ips` config list (exact/CIDR,
  parsed once, invalid entry stops the line like the
  allowlist). From any other peer the header is ignored
  and the real peer address decides — on the in-shop LAN
  a client can no longer forge an allowed address. The
  module docs now state the LAN assumption plainly.
  Four new unit tests cover the seam (untrusted peer
  ignored / loopback honoured / named proxy honoured /
  no-header fallback).
- S2 — the staff login throttle (auth.rs) and the takeout
  status-lookup throttle (takeout.rs) now derive their IP
  from the same `effective_ip` function as the guard
  instead of the raw TCP peer, so through the tunnel each
  visitor carries their own bucket; the lookup stays keyed
  (phone, effective IP) and the login (email, effective
  IP). The throttle module logs no raw identifiers
  (verified by inspection).

Gate: `scripts/check.sh` ALL CHECKS PASSED.

Live probes (temporary config with allowlist
127.0.0.1 + 198.51.100.0/24, app restarted on it, then
restored): `CF-Connecting-IP: 203.0.113.99` from the
loopback peer → 404 (header honoured from a trusted peer,
effective IP judged); no header → 200; an allowlisted CF
address → 200. Throttle: 20 failed logins (fixture email)
from effective IP 198.51.100.1 → the 21st redirected
`error=throttled`, while a first attempt from
198.51.100.2 redirected `error=failed` — buckets are
per effective IP, not one shared loopback bucket.

Suites: test_takeout 21/1 (TO-04 only — Batch 4),
test_staff 26/0 after a throttle-clearing restart.
Running total unchanged: **154 pass / 8 fail**.

## Stage 3 — Batch 4: customer-surface truthfulness (U1, U2, U3, U4) — 2026-11-15

No migration, no backup needed. Changes (uncommitted):
- U1 — dine-in now runs its error/frozen messages through
  `localize_message(.., en)` like takeout: the item-page
  add refusal (render_item), the cart page's error and
  frozen banner (render_cart), which also covers the
  place-order refusal and the frozen quantity update.
- U2 — the table-error page localizes: TableErrorTemplate
  gains `en` + `UiText` (new `notice_title`), the title and
  heading come from the text pack, and `error_page` takes
  the session language and localizes the message; the
  three table messages (invalid QR, inactive table, no
  table session) gained English mappings. All call sites
  (entry, no-context, item unavailable, reorder, billing)
  pass the language through.
- Landing page (plan Batch 4 bullet): HomeTemplate gains
  `en` + `UiText`; the hard-coded Japanese title, guidance
  and takeout CTA are now text-pack fields
  (`landing_title` / `landing_guidance` /
  `landing_takeout_cta`).
- U3 — the takeout cart re-render preserves the chosen
  payment method: `render_cart` takes the method, the
  template checks the matching radio, and every checkout
  error path (name, phone, placement) echoes the submitted
  method (the invalid-method path itself falls back to
  pickup, there being no valid choice to preserve).
- U4 — the counter payment confirms before recording
  (house money rule): admin.js gains a
  `.counter-payment-form` handler that names the selected
  method and the amount from the form's data attribute.
  The amount is the honest one (Batch 2 interaction): the
  detail page now computes what the counter would record
  (remaining minus live phone pendings), labels the button
  with it, shows a note while a phone payment is in
  flight, and replaces the form with an explanation when
  everything left is already being paid by phone.

Gate: `scripts/check.sh` ALL CHECKS PASSED.

Suites: test_dine_in 29/4 → **30/3** (DI-21 [U1] flipped;
DI-10/11/20 remain, Batch 6), test_takeout 21/1 →
**22/0** (TO-04 [U3] flipped; suite fully green).
**Running total: 156 pass / 6 fail.**

Browser proof (tools/qa/proof_batch4.mjs): a customer
scanned a table, toggled to English by clicking the
toggle, and hit the invalid-QR page — "Notice" title and
the English body, no Japanese. After ordering and
requesting the bill, the item-page add refusal and the
cart frozen banner both rendered in English. On takeout,
choosing KOMOJU prepay and submitting with an empty name
re-rendered the cart with the prepay radio still checked
(pickup unchecked). On the billing detail, "Record
payment" raised the dialog "Record a cash payment of
￥800?" — dismissing recorded nothing, accepting closed
the session. Zero page errors.

Observation (not in the audit, not fixed): the MENU card
add form posts via htmx, and a refused add there
(frozen/sold-out race) renders no feedback at all —
add_answer's failure branch is silent. Candidate for a
future audit round.

## Stage 3 — Batch 5: floor & billing performance (D1, D3, D2, D5, D6) — 2026-11-15

No migration, no backup needed. Changes (uncommitted):
- Shared pager: `pagination::Pager` + `pager()` /
  `page_window()` wired to the (previously dead)
  `staff_per_page` config (20). The orders, billing and
  items lists all paginate identically, with filter-
  preserving prev/next hrefs.
- D1/D3 (floor): `list_today` is replaced by
  `count_today` + `list_today_paged` over one shared
  WHERE fragment (the status-NULL semantics — awaiting_
  payment hidden — preserved exactly); the table-filter
  options come from ONE DISTINCT query; the per-row
  failed-print-job lookups are replaced by one set query
  (`failed_ids_for_orders`).
- D2 (billing): `compute_bill` loads every live order's
  items and options for a session in two ANY(…) queries
  (`list_items_for_orders`); the billing list's table
  labels load as one batch (`labels_by_ids`).
- D5: `list_billable` is replaced by `count_billable` +
  `list_billable_paged`; the zero-bill open sessions the
  list never displayed are now excluded in the WHERE, so
  the pager counts exactly what it shows.
- D6: the items list is `count_items_filtered` +
  `list_items_paged` under the same category filter.

Gate: `scripts/check.sh` ALL CHECKS PASSED.

Measured on the current dev residue (~340 orders today,
~150 billable sessions), Postgres statement logging over
the request window, same method before/after:
- GET /admin/orders: **332 → 11 statements**, page
  375,879 → 41,923 bytes.
- GET /admin/billing: **1,493 → 105 statements**, page
  50,297 → 9,093 bytes. (105 ≈ one page of 20 sessions
  × ~5 queries + count/labels; the per-session bill is
  bounded by the page now.)
(log_statement was set back to 'none' afterwards.)

Suites: full sweep, no regressions — test_staff 26/0,
test_cms 18/0, test_options 18/1 (O-10), test_printing
17/2 (P-03/P-06), test_dine_in 30/3 (DI-10/11/20),
test_takeout 22/0, test_billing 25/0. **Running total
unchanged: 156 pass / 6 fail.**

Browser proof (tools/qa/proof_batch5.mjs +
probe_pager.mjs): the board's pager walks Page 1 → 2 →
back with `page=` hrefs; the two pages' order sets are
disjoint (19 vs 15 advance forms, zero overlap). The
items list paginates (7 pages of fixtures) the same way.
Phone-width (390px) spot check of the board: zero
horizontal overflow. Zero page errors.

## Stage 3 — Batch 6: service-layer invariants (M9, M10, M12, M13, M14) — 2026-11-15

Pre-batch backup `restaurant_order-preBatch6-20261115
-*.dump` restore-proven (payments 183 / orders 431
matched). Changes (uncommitted):
- M9: `order_repository::set_status` and
  `set_status_in_tx` are conditional on the expected
  current status and report whether the row moved. The
  advance and cancel handlers pass the status they read;
  a lost race is refused with "has already moved …
  reload the board" (the cancel's transaction rolls
  back uncommitted, payments included).
- M10: `ordering_service::add_to_cart` itself refuses
  table-session carts whose session is not `open` —
  menu add, item page and REORDER all funnel through
  it; placement still re-checks under its lock.
- M12: one cap — `cart_repository::MAX_LINE_QUANTITY
  = 20` — clamped in `set_quantity`, `LEAST(...)` in
  the merge (`add_quantity`); the item pages' quantity
  inputs now say max="20", matching.
- M13: the unit price is floored at ¥0 at its single
  computation point (`CartLineWithOptions::
  unit_price_yen`), which the cart, placement and the
  bill all read — a negative line price is unreachable
  anywhere. (The plan's "admin save validation" cannot
  be the enforcement point: option groups are shared
  across items of different prices, so no single delta
  is invalid in itself; the floor is the invariant.)
- M14 (cross-checks): `apply_capture` binds the
  sighting first — the provider must echo our payment
  id as `external_order_num`, and a reported session id
  must match the payment's session. A mismatch is
  refused with a `binding_mismatch` payment alert
  (committed before the refusal returns, M7 pattern);
  the payment row itself is not failed.

Gate: `scripts/check.sh` ALL CHECKS PASSED.

Suites: test_dine_in 30/3 → **33/0** (DI-10, DI-11,
DI-20 flipped), test_options 18/1 → **19/0** (O-10
flipped), all others held: test_billing 25/0,
test_takeout 22/0, test_cms 18/0, test_staff 26/0,
test_printing 17/2. **Running total: 160 pass / 2
fail** — only P-03 [NEW-1] and P-06 [NEW-2] remain.

### Blocked items in this batch

- **M11 (cart price snapshot rule) —
  BLOCKED-ON-DECISION.** The workbook holds this open
  ("Basnet confirms before it is built"); the plan's
  recommendation stands: snapshot the item price at
  add time, matching the option snapshot. Not built.
- **M14 (unique index on payments.komoju_payment_id)
  — BLOCKED on data, reported not deduped.** The
  pre-migration duplicate scan found recycled provider
  ids on 18 residue rows: `stubpay_8` ×6, `stubpay_2`
  ×6, an empty-string id ×4, `stubpay_11` ×2 (45
  payments carry a provider id in total). These are
  KOMOJU-stub artifacts — the stub recycles its payment
  ids across runs, where the real provider's are
  unique. A unique index cannot be built over them,
  and silently rewriting money rows to force it is
  exactly what the plan forbids. Basnet's call:
  approve nulling the stub/empty provider ids on the
  residue rows (then the index builds), or keep the
  index production-only. The cross-checks above are
  live either way.

## Stage 3 — Batch 7: admin UX consistency (U5–U14) + NEW-1 + NEW-2 — 2026-11-15

Changes (uncommitted):
- NEW-1: a takeout kitchen ticket's place line now
  carries the pickup number (`テイクアウト 受付番号
  T-…`) — the number the kitchen hands the bag over by.
- NEW-2: printed surfaces take the shop name from the
  CMS profile (`cms_repository::display_shop_name`),
  the config name remaining as fallback — kitchen
  tickets and receipts alike.
- U5: the searchable combobox wraps the three long
  selects (items category filter, item-edit category,
  orders table filter); short fixed lists stay plain.
- U6: `.admin-inline-form` on the twelve table-row
  forms that lacked it (orders alerts/reprints/calls/
  advance, tables regenerate/activate, items sold-out,
  notices/pages deletes, option value delete, detach).
- U7: every board POST form carries the active filters
  in hidden fields; advance/cancel/reprint/resolves
  redirect back to the SAME filtered board.
- U8: typed-input echoes — the option-value add form,
  the table rename row input, and both customer item
  pages (quantity, note, chosen options) re-render
  with the customer's typing intact after a refusal.
- U9: restaurant-native confirmations in admin.js —
  menu price change (names both prices), staff
  deactivation (when an active account's box is
  unticked), logout (form class wired, English copy).
- U10: the image-upload fetch handler disables its own
  submitter for the fetch duration and re-enables after.
- U11: empty states — both menus render the design
  system's empty-state panel when nothing is published;
  the bill page shows a no-orders state instead of a
  ¥0 "Request the bill" form.
- U12: error surfaces — one styled, localized customer
  error page (now with explicit status: info-page
  misses are real 404s; the three customer controllers'
  500s all render it in the visitor's language); a
  styled staff error page behind `not_found()` /
  `server_error()`; ONE fallback on the merged router
  branching by surface prefix. Two per-surface fallbacks
  are impossible — axum panics merging two fallback
  routers (proven at first boot of this batch; the app
  was restarted onto the merged fallback and the 404s
  re-verified). Known limit: a bare unknown customer
  URL renders the fallback in Japanese (the per-surface
  session layers do not wrap the outermost fallback);
  handler-level misses (info pages, bad QR tokens) are
  fully localized.
- U14: table deactivation confirms, naming the table
  and the effect (activation needs no confirm).
(U13 was already delivered in Batch 4.)

Gate: `scripts/check.sh` ALL CHECKS PASSED.

Suites: FULL SWEEP GREEN — test_staff 26/0, test_cms
18/0, test_options 19/0, test_printing 17/2 → **19/0**
(P-03, P-06 flipped), test_dine_in 33/0, test_takeout
22/0, test_billing 25/0. **Running total: 162 pass /
0 fail** — the Stage 2 baseline of 148/14 is fully
cleared.

Browser proof (tools/qa/proof_batch7.mjs): customer
and staff unknown URLs return styled pages with real
404 status; the combobox renders and opens on the
items filter; the orders board's hidden fields carry
kind=takeout and an advance lands back on
`/admin/orders?kind=takeout`; the price-change dialog
reads "Change the price from ¥500 to ¥510? Orders
already placed keep their price." and dismissing keeps
the edit unsaved; the table deactivation dialog names
the table; the logout dialog fires and dismissing
stays signed in. Zero page errors. The Stage 1 audit
walk re-run (tools/qa/audit_walk.mjs): 38 visits, all
200 except the two intentional 404 probes, whose only
flags are Chrome's standard console line for a 404
response itself (no page errors, no overflow).

Not live-proven: U10's disable timing (code-reviewed;
the window is a slow-upload race), U11's menu empty
state (reaching it needs an empty shop menu; the
branch is compiled and the bill's empty state shares
the pattern), the staff-deactivation confirm (the
price/table/logout dialogs prove the shared handler;
deactivation needs a second active account to test
against without touching Basnet's own login).

## Stage 3 — Batch 8: data layer finish (D7–D12) — 2026-11-15

Pre-batch backup restore-proven (orders 529 /
payments 223 matched). Migration
`20261114000015_data_layer_indexes` applied and
verified in `_sqlx_migrations`. Changes (uncommitted):
- D10: five indexes — orders (customer_phone,
  created_at), orders (pickup_number, customer_phone),
  print_jobs (status, next_attempt_at, id), print_jobs
  (order_id, id), table_sessions (status, closed_at).
  EXPLAIN before/after: the takeout status lookup went
  from a Seq Scan on orders (cost 28.16) to an Index
  Scan on orders_pickup_phone_idx (cost 8.19). The
  print due-scan's planner still prefers the older
  (status, id) index at today's scale (~40 pending
  rows; it stops at the first due job in id order) —
  the due index is in place and correct, and takes
  over when the not-yet-due backlog grows; recorded
  as measured, not as assumed.
- D7: the menu page's recent-orders rail is ONE query
  (`recent_item_ids`: the session's lines newest-first,
  deduped in rail order) — was one N+1 list_items per
  past order on the hottest customer page.
- D9: the dine-in history page batch-loads every
  round's lines via `list_items_for_orders` (the D2
  pattern) — was one list_items per order.
- D8: the options registry list and the item options
  page build attachment counts and value summaries
  from two batch queries (`attachment_counts`,
  `all_value_summaries`) — was 2 queries per group.
  Delta formatting stays in Rust (`delta_text`).
- D12: the three audit gaps are closed —
  `staff_call.resolve` records the acting staff member
  (was discarded), `menu_item_option.reorder` is
  audited like attach/detach, and every failed or
  throttled staff login writes a `staff.login_failed`
  row (email only, no actor). Proven in the data after
  the sweep: 9 login_failed rows from the staff
  suite's deliberate failures, 1 call resolve, 1
  reorder.
- D11 (pool sizing): LEFT AS IS by the plan's own
  instruction — the pool is measured at Session 6
  under real load, not raised blind. The N+1 bursts
  that motivated it are gone (Batches 5 and 8).

Gate: `scripts/check.sh` ALL CHECKS PASSED.

Suites: full sweep, no regressions — test_staff 26/0,
test_cms 18/0, test_options 19/0, test_printing 19/0,
test_dine_in 33/0, test_takeout 22/0, test_billing
25/0. **Running total held: 162 pass / 0 fail.**

Browser spot proof (tools/qa/proof_batch8.mjs): the
registry list renders rows with value summaries and
counts; a real order placed through the browser makes
the menu's recent-orders rail appear and the history
page render the round. Zero page errors.

---

## Stage 3, Batch 9 — P3 hygiene (M15–M17, S6, S7, U15–U19, D13–D15, DOC1, DOC2)

Implemented 2026-11-15. No database changes (no backup
needed); `.env` tightened to mode 600 on the host.

Small correctness items:

- M15: the per-item tax figure on both item pages is
  now labelled approximate (JA approx-marker / EN
  "approx."), since it is computed per item rather
  than per tax class like the bill. No math changed.
- M16: displayed-tax rounding is PINNED to the floor
  in code (TaxRounding::configured returns Floor),
  per Basnet's OQ-1 ruling — a config edit can no
  longer silently change what customers are shown.
  The tax_rounding config value is retained and
  still validated, documented as no longer read.
- S6: Argon2id parameters are pinned explicitly in
  code (19,456 KiB, 2 iterations, 1 lane — the exact
  values the library defaulted to), so a crate
  upgrade cannot silently change new-hash costs.
  Verification still reads parameters from each
  stored PHC string.
- U18: the toast close button's aria-label follows
  the language; the shared customer base layout's
  lang attribute follows the language too (the info
  pages rendered under lang="ja" in EN mode); the
  EN bill page wraps status/tax labels in ASCII
  parentheses instead of full-width ones.
- U19: the takeout status lookup echoes the typed
  pickup number and phone after a lookup; a failed
  staff login keeps the typed email (carried on the
  redirect); the takeout cart-line form class is
  unified to cart-line-form on both fronts.
- U16: the payment-incomplete sentence has ONE
  definition (CUSTOMER_PAYMENT_INCOMPLETE_MESSAGE)
  used by billing, takeout and the localizer; the
  Saved. flash in 7 staff templates is one shared
  include (staff/parts/saved_flash.html).
- D14(b): a combined staff edit (profile + password
  reset + deactivation) now writes ONE audit row
  whose detail names every effect, instead of hiding
  the rest behind the highest-priority action.
  D14(a)/(c) and D13 accepted as documented — no
  code. D15: the db.rs header names the right
  project.

Deletions — LISTED FOR BASNET'S SIGN-OFF (dead code
only; every item grep-verified as having zero call
sites / zero matching markup in this app):

- pricing.rs: SHIPPING_FLAT_YEN,
  FREE_SHIPPING_THRESHOLD_YEN, COD_FEE_YEN,
  effective_price_yen (EC money code, M17).
- error.rs: AppError::user_message (U17).
- models/tax.rs: the dead OrderTaxBreakdown type.
- app/src/like_pattern.rs and
  app/src/json_for_script.rs (S7 defence helpers for
  surfaces that were never built) + their lib.rs
  registrations.
- views/assets/js/admin.js: 2,276 -> 590 lines. The
  EC blocks removed: product image gallery, bulk bar
  (x2), linked tax price editor, variation editor,
  tag picker, content-page preview/format/meta
  helpers, snapshot confirmations + their wiring,
  top-page hero editor, account role toggle, menu
  editor, coupon form, shipping fields, mail editor,
  pin editors, select-all; 19 dead entries in the
  confirmations table + the archive/refund/shipped
  branches. Kept and re-verified live: the
  confirmations for logout/counter/price/staff, the
  multiple-click guard, unsaved-changes guard,
  sidebar, nav search, combobox, CSRF-header upload.
- views/assets/js/app.js: 1,564 -> 338 lines. Removed:
  agent settlement, address-book picker, member
  logout/payment/review/search-recents blocks, the
  variation picker, quick-add modal, coupon
  dropdown, account menu, search filters, buy bar,
  search suggestions, image-derivative fallback,
  product gallery + lightbox, the shopping-agent
  chat (functions + all its htmx listeners), resend
  countdown + recovery codes, hero slideshow. Kept:
  the no-image fallback, the quantity stepper (+ its
  htmx arrival init), the multiple-click guard, the
  toast machinery incl. the htmx-failure toast.
- views/assets/css/style.css: 2,776 -> 1,881 lines
  (151 rules) and design.css: 3,198 -> 1,077 lines
  (375 rules): rules whose classes appear NOWHERE in
  the templates, the Rust views, or the JS of the
  surface that loads the sheet (style.css is shared
  staff+customer and was measured against both).
  Brace balance verified after pruning.

Docs (DOC1/DOC2): RESTAURANT_FEATURE_MATRIX.md's
seven stale rows rewritten from the code (options
registry BUILT, searchable selectors live, tables
have no delete, staff registration BUILT, store
settings hybrid, CMS notices/pages BUILT) plus the
pagination row (Batch 5). FINAL_QA_SUMMARY.md's
header corrected (the body was committed as
eca5d7d; its tools/qa gitignore risk is done).
IMPLEMENTATION_ROADMAP.md: Phases A-E marked DONE
2026-11-14 and T1 marked DONE 2026-11-15.

Gate: scripts/check.sh ALL CHECKS PASSED (after a
cargo fmt pass over the batch's hand-edited files).

Suites: full sweep, no regressions — test_staff
26/0, test_cms 18/0, test_options 19/0,
test_printing 19/0, test_dine_in 33/0, test_takeout
22/0, test_billing 25/0. Final Stage 3 total:
162 pass / 0 fail (Stage 2 baseline was 148/14).
Note: one sweep attempt hung because the wrapper
piped suite output through tail and the detached
server inherits the pipe — a harness artifact of
the sweep script, not a suite or app defect; suites
were re-run standalone with file logs, all green.

Browser proof: the full audit re-walk
(tools/qa/audit_walk.mjs, 38 visits) after the
JS/CSS pruning flags exactly the same 2 visits as
before pruning — the two intentional 404 probes
(Chrome's own console line for the 404 response);
zero page errors, zero overflow anywhere. Spot
proof (tools/qa/proof_batch9.mjs): JA/EN approx
tax markers, JA/EN toast close labels, EN bill
ASCII parentheses, EN info page lang=en, login
email echo, status lookup echo, and the shared
Saved. flash all verified in a real browser (the
EN tax-line check flaked once inside the long
proof flow and passed twice in isolated probes
with the exact rendered string recorded).

Stage 3 is COMPLETE: all 9 batches done. Items
left for Basnet's decisions are unchanged from the
earlier batches and listed in the Batch 2/6 entries
(dine-in pending expiry lifetime; M11 cart price
snapshot rule; the M14 unique index on
komoju_payment_id, which needs the stub-residue
provider ids nulled first; NEW-3 compose overlap;
the Batch 4 menu-card silent-refusal observation)
plus this batch's deletions list above.

## StarPRNT renderer — 2026-11-20

Star mC-Print3 support (Basnet's decision, 2026-11-20):
the ticket layout was refactored onto a TicketBuilder
trait in escpos.rs (one layout source), ESC/POS output
unchanged, and a StarPRNT builder added in starprnt.rs.
Per-station format config: kitchen_printer_format /
counter_printer_format in config.toml ("escpos" default;
anything other than the exact "starprnt" resolves to
ESC/POS, pinned by a configuration-crate unit test).
Drawer kick (StarPRNT Command Specifications Rev.
2.13, §2.3.26 External Device Drive, cross-checked
against Star's Command Specifications §3-3-12):
ESC BEL 12 24 sets the pulse in 10 ms units (120 ms
on / 240 ms off, mirroring the ESC/POS pulse), BEL
fires external device 1 — bytes 1B 07 0C 18 07.

Unit tests: 63 passed / 0 failed, including 13 new —
3 ESC/POS byte-stability pins (kitchen ticket,
receipt, cancellation stamp), 9 StarPRNT exact-byte
tests (init, bold without parameter byte, align,
double, drawer kick, kitchen ticket, receipt,
cancellation stamp, no-ESC/POS-leak), 1 config
resolution test. Gate: scripts/check.sh ALL CHECKS
PASSED.

Suites (serial, against the fake printer on :9100):
test_printing 19/0 on the default config (baseline
unchanged), test_dine_in 33/0, test_billing 25/0.
Printing re-run with counter_printer_format =
"starprnt" (kitchen left escpos): 18 passed / 1
failed — the one failure is P-06's kick assertion,
which checks the receipt bytes for the ESC/POS pulse
(ESC p); a StarPRNT receipt correctly carries the
Star kick instead (workbook P-13 covers the swapped
design intent; the suite was not modified).

Live capture proof (workbook P-13/P-14), one-off
scripted run on the swapped config — a dine-in order
(kitchen item 600 + counter item 250) settled with
counter cash (tendered 1000) against a single
fake-printer process: 16/16 byte assertions passed.
The cash receipt (650 bytes) starts with the StarPRNT
init 1B 40 1B 24 01, contains the Star kick
1B 07 0C 18 07 and the ESC d cut 1B 64 03, contains
no 1D 56 / 1B 70 / 1D 21 anywhere, and its Shift_JIS
decode shows the shop name (Sakura Diner), 合計,
現金, お釣り and 内消費税. The counter ticket is
StarPRNT; the same order's kitchen ticket is ESC/POS
(per-station selection proven live). The suite's own
swapped-run captures corroborate: the card receipt
carries no kick of either family, as designed.
(Note: the suite's capture files are partially
overwritten when its listener restarts mid-run —
segments share conn_ numbering — which is why the
cash-receipt proof was taken with a dedicated
single-listener capture.)

Config restored afterwards (both formats escpos);
the app is left running healthy on :3200. Still
open: printing on a real MCP31LB unit — it needs the
physical printer on a reachable network. Environment
note: a sibling project's server restart took this
app down once mid-proof (22:45, graceful shutdown in
its log); it was relaunched and the proof re-run
clean.

## CloudPRNT delivery channel — 2026-11-20

The server half of Star CloudPRNT (HTTP method),
built on Basnet's 2026-11-20 decision (direct
VPS↔printer, the in-store bridge dropped). The
protocol contract was pinned BEFORE coding from the
Star CloudPRNT Protocol Guide 2.6.1 and is written
up in docs/CLOUDPRNT.md; the implementation is
app/src/controllers/cloudprnt.rs (POST/GET/DELETE on
/cloudprnt, Printer log surface) +
app/src/services/cloudprnt_service.rs, with
per-station channel/MAC config beside the printer
format fields and two migrations: 16 adds the claim
columns (cloudprnt_token, cloudprnt_claimed_at), 17
admits 'claimed' to the print_jobs status CHECK —
the constraint was the one real finding of the
build: the first sim run's claims all failed on
print_jobs_status_check until 17 landed. A
restore-proven pg_dump precedes the migrations
(~/backups/restaurant-order/restaurant_order-
20261120-230458.sql; scratch restore matched
print_jobs 1021 / orders 766 / staff 32).

Unit tests: 72 passed, 0 failed (63 baseline + 9
new: the decide_poll matrix, the 2xx status split,
Basic credential matching, channel resolution, MAC
normalisation). scripts/check.sh: ALL CHECKS PASSED
(fmt, clippy -D warnings, test, doc, audit) after a
cargo fmt pass over the new files.

Simulated printer (scripts/cloudprnt_sim.py, new):
29 passed, 0 failed, against the app configured
counter channel=cloudprnt + format=starprnt + a test
MAC with cloudprnt_claim_timeout_secs = 5, kitchen
left tcp/escpos behind the fake printer. Proven:
401 without/with wrong credentials, 403 for an
unconfigured MAC, jobReady false on an empty queue;
claim under the offered token; the fetched receipt
starts 1B 40 1B 24 01, carries the Star kick
1B 07 0C 18 07 and cut 1B 64 03, no 1D 56, Shift_JIS
shows the shop name (Sakura Diner, from the CMS
profile) and 合計; repeat GET idempotent; a 410
confirmation returns the job to pending with
attempts 1, re-offered after the backoff under a
fresh token; a 200 OK confirmation marks it printed;
an unconfirmed fetch returns to pending via the
stale-claim sweep; the kitchen ticket printed over
TCP as ESC/POS throughout. Two sim-side lessons are
recorded in the script: the tables list reveals a
new table's raw token exactly once (the create POST
must not be followed), and the sim retires
pre-existing pending counter jobs at setup because
the protocol claims the oldest due job first.

Regression in the default config, serially:
test_printing.sh 19 passed / 0 failed,
test_dine_in.sh 33/0, test_billing.sh 25/0 — all at
their known baselines. test_billing's restart took
the sibling servers down as its harness does; both
were relaunched from their own project dirs and
verified answering (agentic-commerce :3000 and
hiroba :3100 health 200). Config restored to the
defaults (channels tcp, formats escpos); the app is
left running healthy on :3200, and /cloudprnt
answers 404 while no CLOUDPRNT credentials are
configured. Still open: a real MCP31LB polling the
endpoint — it needs the physical printers, the
public HTTPS URL on the VPS, and the printer-side
setup (docs/HARDWARE.md).

## Counter order entry (staff register) — 2026-11-20/21

Basnet reversed the 2026-11-15 phone-only decision: staff
can now enter a verbally placed order at /admin/counter-entry,
for dine-in tables and takeout. Workbook:
docs/WORKBOOK_COUNTER_ENTRY.md (CE-01..CE-14); suite:
scripts/test_counter_entry.sh — **18 passed, 0 failed**.

Permission model, before and after: the restaurant system
had NO staff permission model — the staff table carried no
role or permission data and every active signed-in account
could reach every /admin route (login + is_active were the
only gates). This build adds the project's first permission,
following the EC store's account-permissions pattern:
`staff.permissions` (migration 20261114000018) holds granted
keys from the catalogue in app/src/models/staff.rs
(`order_update` / "Counter order entry"); the account form
grants and revokes through one `perm_<key>` checkbox per
permission (the EC form shape — serde_urlencoded cannot
collect repeated keys into a Vec, proven by a 422 during
the build and fixed the EC way); the staff list shows the
grants. Default deny: a new or untouched account holds {}.
The register's gate reads the grant fresh from the account
row on EVERY request (staff_repository::has_permission),
never from the session, so revocation answers 403 on the
very next request (CE-04 proves it mid-session). The
sidebar link follows the same freshness: StaffIdentity now
carries the grants, re-read with the identity on every
request by the existing extractor (the same mechanism that
makes deactivation immediate).

One pipeline: the register calls the phone flow's own
ordering_service (add_to_cart / place_dine_in_order /
place_takeout_order). A dine-in entry opens or joins the
table's session with open_table_session (QR semantics) and
works on the shared session cart — the customer's phone
sees staff-added lines and vice versa (CE-06). The bill
freeze is therefore the phone's own rule, not a mirrored
copy: a frozen session refuses staff adds and placements
with the service's own conflict, rephrased for staff
("Unlock the bill on the Billing screen…"), and entry
works again after the billing unlock (CE-07). Takeout
entries validate name + phone with the phone checkout's
rules (normalise_phone) and place unpaid at
payment_method "pickup" (CE-08/CE-09). Totals and tax are
the shared code's: the fixed basket 500@8% + 5100@10%
shows the hand-computed ￥37 / ￥463 class tax and a
￥5,600 total (CE-10); option deltas price identically
(CE-13). Sold-out and inactive items refuse exactly as on
the phone menu (CE-11). Orders are stamped
orders.entered_by_staff_id and labelled "Staff entry ·
<name>" on the orders board; phone orders carry neither
(CE-12). Kitchen tickets print through the same print
jobs (CE-05 captured the ticket at the fake printer).

Browser drive (CE-14, tools/qa/counter_entry_drive.mjs,
Playwright): login as a granted account, sidebar link
present, the table picker's searchable combobox sets the
paired select to the typed table, the item page's stepper
steps the quantity to 2, placement lands ("Order #851
placed") and the orders board shows the Staff entry label;
zero page errors. Screenshots:
tools/qa/shots/ce14-{combobox,item,placed,board}.png. One
sub-point is NOT browser-proven: the Place button's
disabled state while its request is in flight — two
sampling attempts were defeated by the environment (see
below) and a dedicated probe hung; the behaviour is
implemented by the same admin.js double-submit guard
every staff form uses, and the button ships disabled
whenever the cart is empty. Environment notes for the
night: the sandbox's headless Chromium needed its system
libraries staged locally (libnspr4/libnss3 and friends,
extracted under /tmp/chromelibs — not a project change),
and a parallel agentic-commerce session's suite restarts
repeatedly killed :3100/:3200 via the shared pkill
pattern; siblings were relaunched and verified after
each occurrence.

Regression (serial, default config): test_staff.sh 26/0,
test_dine_in.sh 33/0, test_takeout.sh 22/0,
test_billing.sh 25/0, test_printing.sh 19/0 — all at
baseline. scripts/check.sh: ALL CHECKS PASSED (unit
tests 72 across targets). Uncommitted for Basnet's
review, like the StarPRNT and CloudPRNT builds before it.

## Printer setup page (2026-11-21)

Admin printer setup (Basnet, 2026-11-20): printer MAC and the
other printer variables are updatable from /admin/printers
instead of only by editing config.toml. Workbook:
docs/WORKBOOK_PRINTER_SETTINGS.md (PS-01..PS-09); suite:
scripts/test_printer_settings.sh — **9 passed, 0 failed**.

Storage follows the shop_profile pattern: single-row
printer_settings table (migration 20261114000019, seeded
all-NULL = unset). A field saved on the page wins over the
config file per field; anything unset keeps the config
value, so a fresh install behaves exactly as before. The
TCP worker and the CloudPRNT handlers resolve the effective
settings at job/poll time via
services/printer_settings::load_effective (DB read failure
degrades to config-only with an error log — printing never
stops on a settings read). Per station: channel, host,
port (the DB layer adds the per-station port the config
file shares), MAC, format — reusing the configuration
crate's PrinterChannel/PrinterFormat/normalise_mac (made
pub, no parallel definitions). The CloudPRNT claim timeout
stays config-only (not in the brief's field list).

Permission finding: the brief said to gate the page behind
"the settings-level staff permission the permission model
already uses for shop settings" — inspection found NO such
permission existed (the catalogue built for counter entry
held only order_update; the shop profile pages are
login-gated only). Faithful implementation: a second
catalogue key `settings` ("Settings pages") now exists and
gates ONLY the new page (view + save, fresh per-request
check, 403 + no sidebar entry without it). Whether the
existing shop-settings pages should also move behind it is
Basnet's call — flagged, not changed.

Validation (all server-side, one transaction, no partial
saves): channel/format restricted to the known values;
port 1..=65535; host required for TCP; MAC required for
CloudPRNT; the same MAC on both stations rejected. MACs
are canonicalised strictly — separators and hex digits
only, stored as lowercase colon pairs. A unit test caught
a real bug here during the build: the first canonicaliser
stripped non-hex characters, so "zz:11:62:0d:82:98:44"
would have silently become a different valid MAC; it now
rejects any character that is not a hex digit or a known
separator. Five unit tests cover the validator.

Live-effect proofs (no app restart anywhere): with the
counter on CloudPRNT from the config file, the full
cloudprnt_sim.py held its 29/0 baseline; saving a new
counter MAC on the page made the next poll route by the
new MAC and the config MAC start returning 403 (PS-04);
saving the kitchen port 9101 moved the next kitchen job
from the fake printer on :9100 to one on :9101 (PS-05).
Credentials: with no env credentials configured, polls
answered 404 until a credential was saved on the page,
then the page-saved credential authenticated live (wrong
one 401); the credential string never appears in the page
HTML and a blank re-save keeps the stored one (PS-07).
Invalid saves (bad MAC, port 70000, duplicate MAC,
CloudPRNT without MAC, TCP without host) were each refused
with field errors and the stored row byte-identical
afterwards (PS-06). Backup before migration 19:
~/backups/restaurant-order/restaurant_order-20261121-003729.sql,
restore-proven (orders 895 / staff 42 both sides).

Regression (PS-09, default config, row wiped back to
all-NULL): check.sh ALL CHECKS PASSED (77 unit tests);
test_printing.sh 19/0, test_billing.sh 25/0,
test_dine_in.sh 33/0, test_staff.sh 26/0,
test_counter_entry.sh 18/0 — all at baseline. Suite-writing
note: the PS suite's first sim run failed one check because
the suite had not started the fake printer the sim
documents as its precondition — a suite bug, fixed in the
suite; the app's refused-connection backoff behaved as
designed throughout.

Process correction applied during this task (2026-11-21,
at the parent agent's urgent direction): the suite
harness's restart_app in scripts/lib.sh no longer uses the
broad pkill pattern that matched every project's
target/debug/server on sagar (it killed the EC :3000
server repeatedly during the night's verification); it now
kills only the PID listening on :3200. All manual restarts
in this task used the same port-scoped kill. End state:
default config, settings row all-NULL, dev admin
permissions empty, all three dev servers answering.
Everything uncommitted for Basnet's review.

## 2026-11-21 — Lost-update guards (form tickets) built

Basnet's direction 2026-11-20: the two-tab lost-update bug
fixed in agentic-commerce (b7200b9) must be fixed here too.
Full inventory and mechanism: docs/LOCKING_INVENTORY.md;
workbook docs/WORKBOOK_LOCKING.md (LK-01..LK-10).

- Ported EC's form_ticket_service (session-side one-time
  tickets: scope + the record's updated_at stamp; the form
  carries only the ticket) and CAS-wired every full-form
  edit surface: menu item, category, option group, shop
  profile, notice, content page, staff account (gate on
  the profile UPDATE, which always runs first), table
  rename, printer settings (CAS inside the upsert's
  ON CONFLICT ... WHERE). Stale/replayed saves are refused
  with one shared English explanation; never a 500, never
  a silent overwrite. No migration (session table + the
  existing updated_at triggers carry everything).
- Order concurrency is by construction, documented in the
  inventory: order advance is an expected-status CAS,
  placement re-checks the bill freeze under the session
  row lock, counter-entry adds are additive action posts,
  billing keeps its frozen snapshot semantics. No money
  path was changed; no overwrite hazard was found on one.
- Two findings during the build: (1) the per-session
  ticket cap must cover the whole tables list — at 64,
  rows past the last 64 minted had fresh tickets refused
  as stale; cap is now 1024 (EC: 10, one form per page).
  (2) A `Conflict` from a guarded service previously fell
  into the generic 500 arm of several controllers; each
  guarded POST now maps it to the stale landing explicitly.
- Proof: scripts/test_locking.sh 11 passed / 0 failed —
  two-tab, two-session, replay and toggle-invalidation
  refusals with the first save's values asserted in the
  DB, on the item, shop profile, staff account, printer
  settings, category and table surfaces, plus the order
  advance duplicate refusal. check.sh ALL CHECKS PASSED
  (80 unit tests). Regression at baseline: staff 26/0,
  counter entry 18/0, printer settings 9/0, CMS 18/0,
  options 19/0, printing 19/0, billing 25/0, dine-in 33/0,
  takeout 22/0. Suite helpers that post edits now harvest
  form tickets alongside CSRF (noted in the inventory).
  Uncommitted for Basnet's review.

## 2026-11-21 — Tax-calculation audit (floor-of-tax): no deviations found

Basnet's direction 2026-11-20: audit this system for the
EC floor-of-tax bug (EC fix accd9c8). The rule (his OQ-1
ruling, 2026-11-14): included tax per class =
floor(class_total × rate / (100 + rate)), once per class
on the class total, display only. Workbook:
docs/WORKBOOK_TAX.md (TX-01..TX-08); suite:
scripts/test_tax.sh — 7 passed / 0 failed, pinning the
reference figures (￥500 @8% → ￥37; ￥5,100 @10% → ￥463),
a mixed basket, a per-item-vs-per-class disagreement
basket (3 × ￥10 @8%: per-item sum ￥0, per-class ￥2 —
the bill shows ￥2), a ￥1 edge (tax ￥0, total stays ￥1),
ESC/POS and StarPRNT receipt bytes, and the frozen-bill
snapshot. check.sh ALL CHECKS PASSED; regression at
baseline (billing 25/0, printing 19/0, dine-in 33/0,
takeout 22/0, counter entry 18/0). NO code was changed:
there was nothing to fix.

Per-surface verdicts (evidence: every figure flows
through `tax_from_inclusive` in app/src/models/tax.rs,
whose display rounding is pinned to Floor in code —
`TaxRounding::configured()`, M16 — so the config's
tax_rounding value cannot move displayed figures):

- Customer cart (dine-in + takeout): COMPLIANT —
  tax_summary_rows aggregates line totals per class,
  one helper call per class.
- Customer item pages: COMPLIANT — the helper on the
  single item's price; a single-item figure (a class of
  one), never summed into a bill.
- Customer bill view: COMPLIANT — billing_service::
  compute_bill aggregates per class; frozen bills read
  the snapshot (below).
- Staff billing screen: COMPLIANT — the same
  compute_bill.
- Counter-entry register: COMPLIANT — tax_summary_rows.
- ESC/POS receipts: COMPLIANT — render_receipt_job
  renders compute_bill's per-class rows.
- StarPRNT receipts: COMPLIANT — the same ticket data
  through the StarPRNT builder.
- CloudPRNT-served jobs: COMPLIANT — the same render
  path as the TCP worker by construction (Task 1).
- Frozen bills: BY DESIGN — at freeze, compute_bill's
  rows are stored in table_sessions.frozen_tax_json
  (billing_service.rs:140) and the frozen views display
  the stored snapshot; the fix surface never recomputes
  a frozen bill. The live-recompute fallback (snapshot
  JSON missing/unparseable) uses the same helper, and
  zero stored sessions lack the JSON (checked 2026-11-21).
- Charges: NO TAX FIGURE FEEDS A CHARGE — order totals,
  KOMOJU amounts and register settlements are sums of
  tax-inclusive line totals everywhere; tax is never
  added on top. Nothing reported as a money-rule item.
- `inclusive_from_exclusive` (the admin price-entry
  converter in tax.rs) has no callers and feeds no
  surface; noted for completeness.

Uncommitted for Basnet's review, like the rest of the
chain.

## 2026-11-21 — Code-review fix pass (CR-01..CR-35)

All confirmed findings from docs/CODE_REVIEW_2026-11-21.md
fixed; the four suspicions investigated (CR-09, CR-19,
CR-23, CR-34 — all real, all fixed). Per-finding record:
the review document's fix-pass appendix. Backup before
migrations: ~/backups/restaurant-order/
restaurant_order-20261121-072007.sql (restore-proven).
Migrations added: 20261114000020 (printer_settings
set_updated_at trigger, CR-04) and 20261114000021
(print_jobs one-claim-per-target partial unique index,
CR-01). Tax code untouched; no money rules changed.

Full serial run after the pass (baselines in brackets):

- scripts/check.sh — ALL CHECKS PASSED (the 2 cargo
  audit warnings are the pre-existing allowed ones)
- test_locking.sh — 14 passed, 0 failed [11; +LK-11/12/13
  for CR-13, LK-06 now asserts the permissions column
  for CR-14]
- test_staff.sh — 26 passed, 0 failed [26]
- test_counter_entry.sh — 20 passed, 0 failed [18;
  +CE-15 frozen-session discard refusal, CR-23]
- test_printer_settings.sh — 9 passed, 0 failed [9;
  PS-07 now asserts the credential is stored as an
  Argon2id hash, CR-08]
- cloudprnt_sim.py (inside the above) — 38 passed,
  0 failed [29; +byte-identical re-fetch CR-06, busy
  polls CR-02/CR-09, concurrency CR-01, format flip
  CR-07]
- test_cms.sh — 18/0 [18]; test_options.sh — 19/0 [19]
- test_printing.sh — 19/0 [19] (one earlier run failed
  P-12 print order; passed on the serial re-run — the
  case's known retry-window timing sensitivity, the
  claim's FIFO-by-id order unchanged)
- test_billing.sh — 25/0 [25]; test_dine_in.sh — 33/0
  [33]; test_takeout.sh — 22/0 [22]; test_tax.sh — 7/0 [7]

Three findings from the pass itself:

- CR-01's first fix was incomplete: the claim CTE's
  NOT EXISTS cannot see a racing claim, and two
  simultaneous polls were offered the SAME job under
  two tokens (the second UPDATE overwrote the first
  claim's token). The new sim concurrency case caught
  it; the claim UPDATE now also carries its own
  `status = 'pending'` predicate, which PostgreSQL
  re-checks after the row lock wait. Sim 38/0 with the
  case in place.
- LK-09 failed mid-pass on ticket-cap starvation, not
  on the guard: the dev database holds ~600 test
  tables, and three list renders in flight mint ~1800
  tickets against the 1024 cap, evicting fresh ones.
  The cap is now the `form_ticket_limit` config field
  (CR-29); the dev config.toml sizes it 8192 with the
  reasoning recorded inline. A real shop's table count
  sits far below the code default.
- The printer-settings suite now resets the settings
  row in its setup (its PS-02 premise is the unset
  row; the locking suite's printers case leaves
  page-saved values behind, which silently overrode
  the sim's config-layer MAC/channel on the first
  fix-pass run — sim 12/38 until the reset landed).

CE-14 (Playwright): the register's Place button
mid-flight disabled state is STILL UNPROVEN. The rig
now launches (LD_LIBRARY_PATH to tools/qa/libs for
libnspr4/libnss3, node at ~/node-local/bin/node) and
reaches the register under a granted session, but the
drive hung with an idle browser and was stopped; the
button behaviour itself is the shared admin.js guard
every admin form uses. End state after the pass:
default config (tcp/escpos), settings row all-NULL,
dev admin permissions {}, no claimed jobs, :3200 /
:3000 / :3100 all answering, unconfigured CloudPRNT
poll 404. Uncommitted for Basnet's review.
