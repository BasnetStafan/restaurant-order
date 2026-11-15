# Restaurant order — development plan (Stages 2–3 of the final polish)

Written 2026-11-15 from docs/RESTAURANT_AUDIT.md (finding
IDs M/S/U/D/E/DOC refer to it). Stage 1 was the audit. This
plan covers Stage 2 (the T1 persistent test-suite library)
and Stage 3 (the fix loop, P0→P3). Session 6 (in-store
deploy) consumes the audit's deploy-day list after Stage 3;
it is NOT part of Stage 3.

## Rules that bind every batch (Basnet's standing rules)

- Work directly on sagar; NO git commits without Basnet's
  review — each batch lands verified and uncommitted, is
  presented, and commits only on his approval.
- Gate for every batch: `. ~/.cargo/env` then
  `scripts/check.sh` must print ALL CHECKS PASSED, AND the
  batch's named T1 suites green, AND the batch's real-browser
  proof done (Playwright on the live app — suites and curl
  are blind to JS/CSP/dialog behaviour).
- Before any batch that touches the database (migrations in
  Batches 1, 2, 6, 8): a full `pg_dump` of `restaurant_order`
  to `~/backups/restaurant-order/` (outside the repo),
  restore-proven into a scratch DB before proceeding.
- Migrations are the sole source of truth; money columns
  stay BIGINT / i64 end to end; money rules change only
  where a batch says so, out loud. The frozen-bill batch
  implements the SPEC's already-decided freeze semantics —
  it is not a new money rule.
- No functionality is deleted without Basnet's explicit
  approval (the P3 pruning batch lists its deletions for
  sign-off first).
- Shared resources stay serial: one tree, one cargo, one app
  instance, one database. Parallelise only read-only prep.
- Login-throttle care: suites share 127.0.0.1 and the
  throttle is in-memory — never run login-failure-heavy
  suites back-to-back without an app restart between them,
  and never hand-probe failed logins around suite runs.
- Roadmap features stay gated — NOT in this plan: coupons
  (P1), ingredients/recipes/stock (D1), delivery (D2),
  branches (D3), roles/permissions (R1–R4 beyond the S5
  note), CSV import (R2), ratings/AI ordering (R3). Where a
  finding touches them (S5), the batch stops at the note.

## Stage 2 — T1 persistent test-suite library (prerequisite)

Per the roadmap (audit §16), hardening and fixes start from
a suite-covered baseline: the register_pay_at defect reached
production-shaped use precisely because no suite existed.
Convert the per-phase live proofs + QA battery scripts into
committed suites under `scripts/` in the EC house shape
(bash + curl against the running app, pass/fail markers,
idempotent fixtures with dated names, `ORDER BY id DESC
LIMIT 1` on every id lookup).

Per Basnet's testing rules: for each suite, a manual-scenario
workbook comes FIRST (one row per scenario, one expected
result per row, expected results derived from the DESIGN
docs — RESTAURANT_ORDER_SPEC, the reference audit's rulings,
and this audit's intended semantics — never from the
program's current behaviour; design-silent points are left
OPEN and asked, never guessed). Program suites then encode
only what a program can judge.

Suite list:
1. **test_staff.sh** — staff CRUD + guards: register, edit,
   activate/deactivate, self-deactivation refused,
   last-active protection, bootstrap-only-when-empty,
   login success/failure/throttle shapes, deactivated
   account refused, audit rows written per action.
2. **test_dine_in.sh** — round trip: token entry → session,
   menu, options attach pricing, add/update cart (incl. the
   20-cap), placement (snapshots, print jobs per target,
   cart cleared), kitchen advance placed→cooking→served,
   reorder, sold-out behaviour, freeze rules after
   bill request, EN/JA surface strings on key pages.
3. **test_takeout.sh** — round trip: menu, cart, checkout
   (name+phone validation keeps typed input AND the chosen
   payment method), pickup numbers (daily sequence, no reuse
   after cancel), pay-at-pickup flow, status lookup
   (pair-match disclosure, throttle), reorder.
4. **test_billing.sh** — billing incl. KOMOJU-STUBBED
   capture: bill request freezes the total, split payments
   (partial + remainder, pending-aware), counter cash
   (tendered/change) and external card, unlock, zero-yen
   close, capture-after-cancel refused (M1 regression),
   duplicate prepay start refused (M2 regression),
   amount-mismatch handling, receipt job exactly once,
   session closes exactly at coverage. The stub replaces
   the provider at the HTTP boundary (the pattern the QA
   battery used); real-KOMOJU behaviour stays a manual
   workbook item, never a suite claim.
5. **test_options.sh** — options registry: group/value
   CRUD, dedupe rule, attach/detach via combobox, display
   order, order-time snapshots unaffected by later registry
   edits, negative-delta floor (M13 regression).
6. **test_cms.sh** — CMS: shop profile (DB over config
   fallback), notices publish/unpublish on both menus,
   content pages CRUD + `/info/{slug}` rendering as plain
   text, unpublished content invisible to customers.
7. **test_printing.sh** — against the fake TCP printer on
   :9100 (the established stand-in): kitchen/counter/receipt
   job content markers, retry schedule, failed-after-8,
   reprint stamped 【再印刷】, cancel ticket, drawer kick
   only on cash receipt. Real hardware stays Session 6.

Stage 2 exit criteria: all seven suites green twice in a
row on a clean restart; the workbooks filed under `docs/`;
RESTAURANT_TEST_RESULTS.md opened (the EC pattern) and kept
current through Stage 3.

## Stage 3 — fix batches (in order)

### Batch 1 — P0 money integrity (M1, M2)
- `apply_capture`: captures against a `failed` payment or a
  `cancelled` order are refused and surfaced (error log +
  staff-visible failed-payment state), never silently
  applied; staff order-cancel fails the order's pending
  payments in the same transaction (mirroring the sweeper).
- Takeout prepay: starting a payment reuses an existing live
  `pending` payment for the order; migration adds a
  partial-unique index (one pending payment per order).
- Verify: pre-batch pg_dump (migration) + check.sh +
  test_billing + test_takeout green; browser proof of the
  takeout pay-twice path and a staff cancel of an
  awaiting_payment order with a pending payment.
- Note for Basnet: a true provider REFUND for an
  already-captured orphan is M7/Batch 2 — this batch stops
  the money being taken wrongly in the first place.

### Batch 2 — bill integrity & capture races (M6, M4, M5, M3, M7, M8)
- Migration: frozen total (+ per-class tax snapshot) on
  `table_sessions`, written at `request_bill`;
  `compute_bill` reads the snapshot for `bill_requested`
  sessions; order-cancel inside such a session re-evaluates
  closure (close if captured ≥ frozen total).
- `apply_capture` and `record_counter_payment` both lock
  the session row `FOR UPDATE` first and re-check
  status/remaining inside the transaction (kills M4 + M5).
- Payment start counts live pendings against remaining
  (M3); dine-in pendings older than the KOMOJU session
  lifetime are expired by the sweeper alongside takeout.
- M7: a capture that cannot be applied (mismatch / orphan)
  raises a staff-visible alert on the orders board (reuse
  the "Printing problems" panel pattern — a "Payment
  problems" list) + a documented manual refund procedure in
  the staff runbook notes; the webhook still acks only
  after the alert row exists.
- M8: zero-total sessions close explicitly from the billing
  detail (no payment row), audited as `billing.zero_close`.
- Verify: pg_dump + check.sh + test_billing (concurrency
  scenarios are workbook-first: two parallel captures, staff
  counter-pay racing a capture, cancel-after-partial) +
  browser proof of split-pay and counter-pay end to end.

### Batch 3 — guard & throttle keying (S1, S2)
- `staff_ip_guard::effective_ip` honours `CF-Connecting-IP`
  only when the TCP peer is loopback or a configured trusted
  proxy; the throttle call sites derive their IP from the
  same function.
- Verify: check.sh + test_staff throttle scenarios; live
  probes: spoofed CF header from a non-allowlisted peer is
  ignored (404 stands), tunnel login behaviour unchanged,
  per-IP buckets distinct behind the tunnel.

### Batch 4 — customer-surface truthfulness (U1, U2, U3, U4)
- Dine-in errors/frozen messages through `localize_message`;
  table-error page gets `en` + `UiText` and localized table
  messages; landing page gets `UiText` (or EN routing).
- Takeout checkout preserves the chosen payment method
  through every error re-render.
- Staff counter-payment submit gains a confirm naming
  method + amount (house money rule).
- Verify: check.sh + test_dine_in/test_takeout; browser
  proof in EN mode end-to-end (toggle as a user clicks it),
  incl. a forced checkout error with prepay selected.

### Batch 5 — floor & billing performance (D1, D3, D2, D5, D6)
- Orders list: paginate via the existing `pagination.rs` +
  `staff_per_page` (wire, don't delete); one `list_today`
  call per load (filter options from a DISTINCT query);
  failed-print-job IDs fetched as one set query.
- Billing: batch-load items+options per session
  (`ANY(…)`); billing list bounded by the same pager;
  items list paginated.
- Verify: check.sh + all suites; browser proof of the board
  on the current residue data (63 orders) with before/after
  query counts from the request log; page-weight spot check
  at phone width.

### Batch 6 — service-layer invariants (M9, M10, M11, M12, M13, M14)
- `set_status` becomes conditional on expected status
  (+ `rows_affected` checked).
- `add_to_cart` enforces `status='open'` for table-session
  carts inside the service; reorder goes through the same
  gate.
- One cart-pricing rule (recommendation: snapshot item
  price at add time, matching the option snapshot — the
  cart then always shows what placement will charge);
  Basnet confirms the rule before it is built, since it
  decides what a customer is charged after a price edit.
- Quantity max enforced in `set_quantity` + merge; both
  item-page inputs get `max="20"` (or the confirmed cap).
- Option-delta floor validated (`item_price + Σ deltas >= 0`
  at admin save; placement asserts).
- `apply_capture` cross-checks external order num + session
  id; migration adds unique index on `komoju_payment_id`
  (after a duplicate-scan in the pre-batch dump check).
- Verify: pg_dump + check.sh + test_dine_in/test_options/
  test_billing; browser proof of reorder during
  bill_requested (refused) and a mid-cart price edit.

### Batch 7 — admin UX consistency (U5–U14 except U4 in Batch 4)
- Combobox on the three long selects (items category
  filter, item-edit category, orders table filter).
- `.admin-inline-form` on all table-row forms (orders,
  tables, items, notices, pages, option edit/detach).
- Orders redirects carry the filter query (list work
  returns with conditions preserved).
- Typed-input echoes: option-value add, table rename,
  customer item re-renders (quantity/note/option kept).
- Restaurant-native confirmations wired: menu price change,
  staff deactivation, logout (fix the dead EC selectors —
  pairs with Batch 9 pruning); table deactivation confirm.
- Image-upload submit disables during its fetch.
- Empty states: empty menu (both fronts), empty bill.
- Error surfaces: router fallback + one styled, localized
  error template per surface (kills the blank 404).
- Verify: check.sh + suites; full browser re-walk (the
  Stage 1 walk script, 78 visits) with the EN pass and a
  404 probe; screenshot diff on the touched pages.

### Batch 8 — data layer finish (D7–D12, D10 indexes)
- One migration with the four index additions (takeout
  phone/pickup, print due-scan, print_jobs.order_id,
  table_sessions status/closed_at).
- Menu recent-orders join query; options-registry
  aggregates; dine-in orders page batch-load (D2 pattern).
- Audit gaps: `staff_call.resolve`,
  `menu_item_option.reorder`, `staff.login_failed` rows.
- Pool: leave `max_connections` until a Session-6 load
  measurement; record the decision in the results doc.
- Verify: pg_dump + check.sh + suites; `EXPLAIN` before/
  after on the takeout lookup + print due-scan; browser
  spot proof of menu/orders pages.

### Batch 9 — P3 hygiene (M15–M17, S6–S10 notes, U15–U19, D13–D15, DOC1, DOC2)
- Deletions (listed for Basnet's sign-off in the batch
  report, per the no-delete rule): dead `pricing.rs`
  shipping/COD constants, `AppError::user_message`,
  `pagination.rs` IF Batch 5 didn't wire it (it does — so
  instead `models/tax.rs` dead `OrderTaxBreakdown`), dead
  EC blocks in `admin.js`/`app.js`/`style.css`/`design.css`
  (prune to restaurant-used selectors; re-run the full
  browser walk after — JS pruning is the riskiest edit in
  this batch), `like_pattern.rs`/`json_for_script.rs`
  (delete or wire — recommendation: delete; they return if
  the surfaces are ever built).
- Constants/literals: `Saved.`, error strings, the
  duplicated JP sentences — one definition each, passed
  through view structs.
- Pins: Argon2 explicit params; tax-display rounding
  pinned to floor in code (M16) with the config knob
  documented as totals-only (or removed for display).
- Small i18n: toast aria-label, info page `lang`, EN
  parentheses; status-lookup input echoes; login email
  kept; cart-line form class unified.
- Per-item tax figure (M15): label as approximate on the
  detail pages (no math change).
- Docs refresh: rewrite the 7 stale feature-matrix rows
  (DOC1), refresh the roadmap + QA-summary headers (DOC2),
  fix the `db.rs` EC header.
- `.env` → chmod 600 (ops one-liner, no code).
- Verify: check.sh + all suites + FULL browser re-walk
  (78 visits + EN pass) because of the JS/CSS pruning;
  diff the walk's flagged count against Stage 1's (2: the
  intentional 404 probe ×2 viewports — after Batch 7 the
  404 is styled; the probe should still 404 but with a real
  page).

## After Stage 3 — Session 6 hand-off (not this programme)

- Deploy-day list (audit §8) applied on the shop PC: LAN
  bind (after Batch 3), allowlist restore, `cookie_secure`,
  strong staff password via /admin/staff, live KOMOJU keys +
  webhook registration, real `public_base_url`, printer LAN
  addresses, `.env` 600, HSTS at the TLS terminator.
- E1 resolved one way or the other: the app gets ONE
  database home and a restore-proven `pg_dump` routine.
- Real-printer proof (hardware purchase is Basnet's call —
  docs/HARDWARE.md), backup routine, staff runbook.
- Dev-data residue (§7 of the audit): Basnet decides keep
  (demo fixtures) vs wipe; the wipe, if chosen, happens
  here — never inside Stage 3.

## Reporting

RESTAURANT_TEST_RESULTS.md is updated per batch (suite
counts, browser-proof notes, before/after numbers), in the
EC programme's shape. Each batch ends with a short report:
what changed, gate output, suite results, browser evidence,
and anything left as Basnet's call. Nothing is committed
without his review.
