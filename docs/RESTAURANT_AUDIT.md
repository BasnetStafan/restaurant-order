# Restaurant order — full audit (Stage 1 of the final polish)

Written 2026-11-15 at HEAD `eca5d7d`, tree clean except
untracked `docs/video/`. READ-ONLY pass: no code changed, no
data changed, no commits. Method mirrors the agentic-commerce
audit: whole-codebase read (four parallel scoped passes —
money, security, UX/i18n, data/docs), the full docs set, and a
live browser walk of the running app (Playwright, 78 page
visits across phone 390px + desktop 1440px, every staff page
pattern and every customer page, console/overflow/status
captured). Severity: P0 = money/security/data integrity
broken; P1 = core flow broken or misleading, or a weakness
that will bite at real volume; P2 = real friction /
inconsistency; P3 = cosmetic / debt.

## Counts

| Severity | Count |
|---|---|
| P0 | 2 |
| P1 | 16 |
| P2 | 29 |
| P3 | 17 |
| Total | 64 |

Plus: a deploy-day list (11 items, NOT defects — §8), a
dev-data residue report (§7), and a docs-truth section (§6).

## Coverage statement

READ: all of `app/src` (routes, controllers, services,
models, repositories, views, security/money infrastructure),
all 12 migrations, `config.toml`, `docker-compose.yml`,
`run.sh`; docs: RESTAURANT_ORDER_SPEC, AGENTIC_COMMERCE_
REFERENCE_AUDIT, SYSTEM_ARCHITECTURE, RESTAURANT_FEATURE_
MATRIX (every restaurant-side claim re-verified against
routes/code), IMPLEMENTATION_ROADMAP, FINAL_QA_SUMMARY and
the seven QA reports' findings/remaining-risks. WALKED LIVE:
customer home, table entry, dine-in menu/item/cart/orders/
bill, EN mode (toggle verified working as a user clicks it),
takeout menu/item/cart/status, /info pages, 404 probe; staff
login + all 25 staff page patterns (dashboard, orders,
billing + detail, tables, categories, items + edit + options,
options registry + edit, content shop/notices/pages + edits,
staff + edit) at both widths. RESULT OF WALK: every page 200,
zero horizontal overflow, zero JS errors on real pages.
QUERIED (SELECT-only): DB state for residue + consistency
(0 total-vs-lines mismatches, 0 negative totals, 0 captured
on cancelled orders in current data — the P0/P1 races below
are code-proven, not yet data-manifested).

NOT covered: a human completing KOMOJU hosted card entry
(provider-side); real webhook DELIVERY from KOMOJU (no public
inbound on the dev box); real printer hardware (none exists);
the EC-side column of the feature matrix (EC repo out of
scope for this stage); load testing (pool/N+1 findings are
code-level round-trip counts, not measurements); the
contents of `docs/video/` (unchanged by this audit).

ENVIRONMENT NOTE (how the app was brought up for the walk):
after the PC reboot, `run.sh` could not start the app — its
`docker compose up` starts `restaurant-db`, whose volume is
FRESH/EMPTY (0 tables), while the real `restaurant_order`
data (23 tables, 63 orders) lives in the `agentic-db`
container. Started `agentic-db`, stopped `restaurant-db`,
launched `target/debug/server` directly; all pages 200.
This trap is finding E1 (§5).

---

## 1. P0 — money integrity

### M1. Capture is applied to a cancelled order: money taken, no tickets, no refund
`services/billing_service.rs:166-188,191-221` — `apply_capture`
short-circuits only `status=="captured"`; it marks any
`pending`/`failed` payment `captured`, then flips the order
only `if status=="awaiting_payment"` and silently does
nothing otherwise. Staff cancel (`controllers/staff/orders.rs:
313-320`) cancels an `awaiting_payment` order WITHOUT failing
its pending payments (unlike the sweeper), and the sweeper
(`billing_service.rs:405-420`) sets payments `failed`, which
`apply_capture` then resurrects. A capture landing after
either cancel: payment captured, order stays cancelled, no
print jobs, and there is NO refund path anywhere in `app/src`
(grep: zero refund code). VERIFIED first-hand in this audit.
→ In `apply_capture`, refuse/reverse captures whose payment
is `failed` or whose order is `cancelled`; fail pending
payments inside staff cancel.

### M2. Takeout prepay allows unlimited duplicate payments per order → double charge
`controllers/customer/takeout.rs:763-790` (`pay_start`) +
`services/billing_service.rs:446-490` (`start_komoju_payment`)
— every POST inserts a fresh `pending` payment for the full
`order.total_yen`; no reuse of an existing pending payment;
migration `20261114000007` indexes `payments.order_id`
non-uniquely. Two hosted sessions both paid → both captured;
the second finds the order not `awaiting_payment` and
produces nothing — duplicate money, no alert, no refund.
→ Reuse/block on an existing pending payment per order
(partial-unique index on pending `order_id`).

## 2. P1 — money races and bill integrity

### M3. Split payments: pending amounts are not reserved → overpayment
`controllers/customer/billing.rs:287-307` validates
`amount <= remaining`, but `compute_bill`
(`billing_service.rs:74-85`) counts only `captured` in
`paid`; live pending KOMOJU payments are ignored, and
dine-in pendings never expire (the sweeper at
`billing_service.rs:394` is takeout-only). Two tabs, or an
abandoned hosted page plus a retry, can each pay the full
remainder; the session closes on the first capture and the
excess is kept silently.
→ Count live pendings against `remaining` at payment start;
expire stale dine-in pendings.

### M4. Concurrent split captures can leave a fully-paid session never closing
`services/billing_service.rs:153-158,224-253` — each capture
locks only its own payment row; `captured_sum_in_tx` under
READ COMMITTED cannot see a concurrent capture's uncommitted
row. Two halves that sum to the total only together can both
evaluate `paid < bill_total`, so neither closes the session
nor queues the receipt; afterwards counter payment refuses
(`remaining <= 0`). Session stranded.
→ Lock the `table_sessions` row `FOR UPDATE` at the start of
`apply_capture`'s session branch to serialise per session.

### M5. Counter payment is a check-then-act race → double recording / double close
`services/billing_service.rs:264-314` — session status and
`compute_bill` are read outside the transaction; inside, the
payment is inserted and `UPDATE table_sessions SET
status='closed'` (:308) is unconditional (no
`bill_requested` guard, no row lock). Two concurrent staff
submissions — or staff + simultaneous KOMOJU capture — both
insert a full-remainder `captured` counter payment and both
queue a receipt job.
→ Begin the tx with `SELECT … FOR UPDATE` on the session;
re-check status/remaining inside it.

### M6. No frozen bill amount: totals move after "freeze" and after partial payment
`models/ordering.rs:11-31`, migrations `…00003/00010` —
`table_sessions` stores no frozen total; `compute_bill`
(`billing_service.rs:50-65`) is always recomputed live from
non-cancelled orders. The SPEC's design says requesting the
bill freezes the total. Staff order-cancel
(`controllers/staff/orders.rs:70-72,313-320`; allowed for
`placed`/`cooking`, no session-status or payment check)
after a partial capture can drop the total to/below `paid`:
remaining ≤ 0, nothing auto-closes, counter payment refuses,
and the unique live-session index
(`…00003: uq_table_sessions_live`) blocks the table's next
sitting. Table stranded mid-service.
→ Snapshot the total at `request_bill` (the documented
freeze semantics); re-evaluate closure whenever an order in
a `bill_requested` session is cancelled.

### M7. Amount-mismatch capture is terminally failed while KOMOJU holds the money
`services/billing_service.rs:170-187` fails the payment on
any `sighting.total_yen != amount_yen`;
`controllers/webhook.rs:98-102` then acks 200 so the event is
never retried; no refund/void code exists. Any provider-side
total discrepancy (fees, field semantics) = customer
charged, order unfulfilled, manual-only recovery with no
staff-facing surface for it.
→ Add a staff-visible orphan-capture alert + documented
refund procedure; do not terminally ack a mismatch without
one.

### M8. A zero-yen bill can never be settled or closed
`services/catalog_admin.rs:262-263` allows `price_yen = 0`.
For a ¥0 bill: customer pay rejects `amount <= 0`
(`customer/billing.rs:292`); counter payment rejects
`remaining <= 0` (`billing_service.rs:279-281`); the
capture-close requires `bill_total > 0`
(`billing_service.rs:238`); and `payments.amount_yen > 0`
CHECK (`…00007`) makes even a ¥0 takeout prepay fail at
insert. A `bill_requested` ¥0 session can only be unlocked,
never closed.
→ Allow an explicit zero-total close (session close with no
payment row).

## 3. P1 — security, UX, performance

### S1. Staff IP guard trusts `CF-Connecting-IP` from anyone
`app/src/staff_ip_guard.rs:149-156` — `effective_ip()`
returns the header value before ever looking at the peer;
no check that the peer is loopback/cloudflared. Incidental
mitigation today: `bind_host = "127.0.0.1"`. On the intended
in-shop LAN deployment, ANY LAN client can send
`CF-Connecting-IP: 127.0.0.1` and bypass the allowlist,
leaving only the staff password.
→ Honour the CF header only when the TCP peer is loopback
or a named trusted proxy. (Must land before/with the
deploy-day LAN bind — see §8.)

### S2. Throttles key on TCP peer only → tunnel-wide lockout DoS
`controllers/staff/auth.rs:85`, `controllers/customer/
takeout.rs:627` use `addr.ip()`, not the guard's
`effective_ip`. Through the Cloudflare tunnel every visitor's
peer is 127.0.0.1, so all staff attempts share one bucket:
20 failures/60 min (`auth_throttle.rs:26-30`) locks ALL staff
logins for 60 min — a trivial lockout of the whole shop.
→ Derive the throttle IP through the same effective-IP
function as the guard.

### U1. EN-mode dine-in errors render in Japanese
`localize_message` is used only by takeout
(`controllers/customer/takeout.rs:200,396`). Dine-in passes
raw Japanese through: add-to-cart error
(`controllers/customer/dine_in.rs:441`), frozen-cart message
(`dine_in.rs:491`; `messages.rs:45`), place-order error
(`dine_in.rs:557`). An English-mode guest hits Japanese at
exactly the moment something went wrong.
→ Run dine-in error/frozen messages through
`localize_message(.., en)` like takeout.

### U2. Table-error (refusal) page is Japanese-only, no toggle
Template hard-codes `ご案内` (`views/customer/pages/
table_error.html:2,5`) on the `lang="ja"` base with no
toggle; `TableErrorTemplate` has no `en`/`t` field
(`views/customer/dinein.rs:318`); `error_page()`
(`controllers/customer/mod.rs:92-97`) takes no language; the
messages are JA-only constants (`messages.rs:30-40`). An
EN-session customer who loses their table binding gets a
Japanese dead-end.
→ Add `en` + `UiText` to the template; localize the three
table messages.

### U3. Takeout checkout error silently resets payment method to pay-at-pickup
On any validation error, checkout re-renders the cart
(`controllers/customer/takeout.rs:499,510,527,553`) via
`render_cart`, whose signature carries name/phone/error but
no payment choice (`takeout.rs:388-396`); the template
hard-codes `checked` on the pickup radio
(`views/customer/pages/takeout_cart.html:60`). A customer
who chose KOMOJU prepay and mistyped their name is one
submit away from a pay-at-pickup order they didn't intend.
→ Thread `payment_method` through `render_cart`; mark the
submitted radio.

### U4. Staff counter payment records money with no confirmation
`views/staff/pages/billing_detail.html:67-79` — "Record
payment of {{remaining}}" (which also closes the session)
has no `onsubmit` confirm, and no billing selector exists
in the JS confirmation list (`views/assets/js/admin.js:
21-41`). Only mitigation: the amount in the button label.
This breaks the house rule that money-affecting submits
are confirmed.
→ Add a confirm naming method + amount before recording.

### D1. Staff floor list returns all of today's orders, unbounded within the day
`repositories/order_repository.rs:235-260` `list_today` —
`WHERE created_at >= date_trunc('day', …)` + optional
filters, `ORDER BY id DESC`, no LIMIT/OFFSET. A real
trading day is hundreds of orders with full item trees.
→ Paginate (roadmap R1 scope) before any high-volume day.

### D2. Billing list is the worst N+1 in the codebase
Per session: `compute_bill` + `find_table`; `compute_bill`
loops per order → `find_with_items` (order query +
`list_items`), and `list_items` loops per item → options
query. Cost ≈ sessions × (1 + orders × (2 + items))
round-trips (`controllers/staff/billing.rs:60-71`;
`services/billing_service.rs:51-67`;
`order_repository.rs:158-168,182-192`).
→ Batch-load items+options for all orders of a session in
two `ANY(…)` queries.

### D3. Floor page pays the unbounded query twice, plus per-order print-job queries
`list_today` runs once unfiltered (to build the
table-filter dropdown) and once filtered
(`controllers/staff/orders.rs:95,118-123`); then per order
row a `list_for_order` print-jobs query just to filter
`status='failed'` in memory (`orders.rs:130-139`;
`print_jobs.order_id` is also unindexed — D10).
→ Derive filter options from one result (or a DISTINCT
query); one failed-job-ID query for today's order IDs.

### D4. Pagination infrastructure is dead code; `staff_per_page` is never read
`app/src/pagination.rs:10-12` `total_pages` has zero call
sites; `config.toml` `staff_per_page = 20` has no reader in
any Rust code. Every admin list returns all rows while the
config implies paging exists.
→ Wire pagination into orders/items/billing (R1) — or
delete the module so nothing implies it. (Plan: wire it.)

## 4. P2 — correctness under concurrency and misuse

### M9. Staff advance/cancel are TOCTOU
`controllers/staff/orders.rs:267-279,308-320` check
`next_status`/`can_cancel` on a stale read;
`repositories/order_repository.rs:291-303` `set_status` is
`UPDATE orders SET status=$2 WHERE id=$1` with no
expected-status predicate. Concurrent advance+cancel: last
writer wins; audit shows both.
→ Make `set_status` conditional on the expected current
status; check `rows_affected`.

### M10. Freeze enforcement is controller-only and racy; reorder bypasses it entirely
`ordering_service::add_to_cart`
(`services/ordering_service.rs:61-110`) has no session-status
check; dine-in relies on `controllers/customer/dine_in.rs:
381` checking before the call (TOCTOU vs `request_bill`).
The reorder handler (`dine_in.rs:655+`) has NO frozen check
yet calls `reorder_lines → add_to_cart`
(`controllers/customer/mod.rs:276`) — lines can enter the
cart while `bill_requested` and be placed after a staff
unlock, changing what a partly-paid bill must cover.
→ Enforce `status='open'` inside the service for
table-session carts, including reorder. (Placement itself
already re-checks under lock — verified, §9.)

### M11. Cart price is a mixed snapshot: live item price, stale option delta
`repositories/cart_repository.rs:52-56` reads
`price_yen/tax_rate/printer_target` LIVE from `menu_items`,
while options (`:64-67`) come from the add-time snapshot in
`cart_line_options`. A price edit between add and placement
silently changes the charged price from what the cart
showed; an option-delta edit does the opposite. Placement
(`ordering_service.rs:220,300`) snapshots this hybrid into
the order.
→ Pick one rule: snapshot item price at add time too, or
re-price options as well.

### M12. Quantity caps disagree across layers; update/merge are uncapped
Single-add caps at 20 (`ordering_service.rs:29,69`), but
`cart_repository::set_quantity` (`:149-176`) accepts any
`quantity > 0` (handlers `dine_in.rs:533`,
`takeout.rs:454` add no validation), `add_quantity` merges
uncapped (`cart_repository.rs:127-143`), and the item pages
render `max="99"` (`views/customer/pages/item.html:39`,
`takeout_item.html:40`). Absurd quantities/totals are
placeable; UI promises 99, service refuses >20.
→ Enforce the same max in `set_quantity` and the merge
path; set the inputs' `max` to it.

### M13. Negative unit prices possible via option deltas
`services/options_admin.rs:187-199` accepts any `i64` delta,
unbounded below; `models/ordering.rs:82-89`
`unit_price_yen = item_price + Σ deltas` has no floor, and
`orders` has no `total_yen >= 0` CHECK. A delta bigger than
the item price yields negative lines/totals, breaking bill
and payment invariants downstream. Staff-only input.
→ Validate `item_price + delta >= 0` at option-admin and/or
placement time.

### M14. `apply_capture` does not bind the sighting to the payment row
`services/billing_service.rs:145-189` never checks
`sighting.external_order_num == payment.id`,
`sighting.session_id == payment.komoju_session_id`, or that
`sighting.id` hasn't been applied to a different payment
(no unique index on `komoju_payment_id`, migration
`…00007`). The webhook is HMAC-signed and the return path
fetches by the payment's own session, so exploitation needs
a provider-side anomaly — but a duplicated/mis-routed
sighting would be applied blind.
→ Cross-check external order num + session id in
`apply_capture`; add a unique index on `komoju_payment_id`.

### S3. State-changing GET: table binding via QR link
`routes.rs:78` `GET /t/{token}` → `dine_in.rs:47-53` opens
a table session and writes the session binding into the
caller's customer session; GET is CSRF-exempt by design
(`csrf.rs:155-157`) and the customer session ID is not
cycled on bind. Anyone who photographs a QR token can bind
a victim's browser to that table by getting them to open
the link; their orders/bill land on that table session.
→ Accept explicitly as capability-URL design (it is the
mainstream QR-ordering model), or make binding a confirming
POST + cycle the customer session ID on bind. Decision for
Basnet; recorded, not silently "fixed".

### S4. CSP allows inline script/style
`routes.rs:347-348` — `script-src 'self' 'unsafe-inline';
style-src 'self' 'unsafe-inline'`. Askama escaping is
currently solid (§9), so this is defence-in-depth: any
future injection becomes immediate script execution, and
templates rely on inline handlers (comment at `:333-336`).
→ Move inline handlers to external JS; drop
`'unsafe-inline'` for script-src before a real deploy.

### S5. Single staff role: any staff account can administer all staff accounts
`services/staff_admin.rs:105-120,138-184` — create, reset
passwords, deactivate; only guards are no self-deactivation
and last-active protection (`:154-166`). One compromised
staff login can reset the owner's password or deactivate
every other account. This matches the documented Phase E
single-role design — NOT a hidden defect; flagged because
it is the boundary of the gated roles work (R1–R4).
→ Gate `/admin/staff` behind a role/owner check before a
multi-staff shop deploy. Basnet's call (roadmap territory).

## 5. P2 — UX consistency (house rules from the EC conventions)

### U5. Long admin selects without the searchable combobox
Bare `<select>` over unbounded lists: category filter
(`views/staff/pages/items.html:11`), category on the item
edit form (`item_edit.html:14`), table-session filter
(`orders.html:70`). The only compliant picker is the
option-group attach (`item_options.html:46-51`). (Short
fixed lists — payment method, tax, printer, highlight,
kind/status — are exempt and fine.)
→ Wrap the three selects in the existing `data-combobox`
pattern.

### U6. Table-row forms missing `.admin-inline-form`
Reprint/resolve/advance (`orders.html:25,47,97,105`),
token-regenerate/activate (`tables.html:49,54`), sold-out
toggle (`items.html:38`), list deletes (`notices.html:26`,
`content_pages.html:25`, `option_edit.html:51`), option
detach (`item_options.html:30`) sit in `<td>` with no
inline-form class — the exact defect class fixed once
before (2026-11-14) on three other forms; these were
missed.
→ Add `class="admin-inline-form"` to each.

### U7. Orders board loses the operator's filters on every action
Advance/cancel/reprint redirect via `back()` to a bare
`/admin/orders` (`controllers/staff/orders.rs:238-244`),
resolve-call likewise (`:373`); the kind/status/table
filter values (`orders.html:58-75`) are not carried. On a
busy board the operator re-filters after every order.
→ Carry the filter query through the redirects, per the
house rule (list work returns to the list with conditions
preserved).

### U8. Validation re-renders that discard typed input
(a) Option-value add: re-render carries group name + errors
only (`controllers/staff/options.rs:313,339`); the add-value
inputs are hard-coded `value=""` (`option_edit.html:62,66,
69,74`). (b) Table rename: re-render passes `String::new()`
as the label (`tables.rs:144-152`) — the typed label
vanishes. (c) Customer item pages, both fronts: a refused
add re-renders a fresh item page (`dine_in.rs:441`,
`takeout.rs:372`) — quantity resets to 1, note blanks,
option reverts to first value.
→ Pass submitted values back into each re-render.

### U9. EC confirmations in admin.js are dead here → price/access saves unguarded
The price-change confirm keys on `#admin-product-form`
(`admin.js:87-94`) but the item form has no such id
(`item_edit.html:10`); the deactivation confirm keys on
`[data-role-form]` (`admin.js:95-108`) but the staff form
lacks it (`staff_edit.html:12`). Neither selector appears
in any staff template (grep-verified). Changing a menu
price or unchecking a staff account's Active saves with no
confirmation.
→ Add the attributes with restaurant wording, or
restaurant-native confirms. (Pairs with U15 pruning.)

### U10. Image-upload form escapes the multiple-click guard
The upload form's listener calls `preventDefault()` and
fetches (`admin.js:2206-2222`; form at
`item_edit.html:105`); the document-level guard skips
already-prevented submits (`admin.js:132-134`), so during a
slow (up to 20 MB) upload the button never disables and
repeat submits are possible.
→ Disable the submitter inside the fetch handler;
re-enable on completion.

### U11. No empty state for an empty menu or an empty bill
Menu templates loop `groups` with no `is_empty` branch
(`menu.html:38-69`, `takeout_menu.html:31-62`): a shop with
nothing published shows a search box over blank space. The
bill page has no no-orders state and still offers "Request
the bill" on a ¥0 total (`bill.html:9-33,44-48`).
→ Add `is_empty` branches with `UiText` strings.

### U12. Error pages are bare text — and the 404 is a completely empty body
No router fallback exists (grep: no `.fallback(` in
`routes.rs`); LIVE-PROBED in this audit: `GET
/no-such-page-audit` returned 404 with an EMPTY body — no
title, no `lang`, no text (Axum default). Info-page misses
return a bare status (`controllers/customer/info.rs:27,30`);
staff misses plain `Not Found` (`controllers/staff/mod.rs:
69-71`); template failures plain `Internal Server Error`
(`controllers/mod.rs:21`). Per-surface 500s disagree:
dine-in English-only (`dine_in.rs:642-648`), billing
Japanese-only (`controllers/customer/billing.rs:64-70`),
only takeout localized (`takeout.rs:59-64`).
→ One styled, localized error template per surface + a
router fallback. A dead QR link or a mistyped URL is a
customer's first impression of the shop today: a white void.

### U13. Landing page (`/`) is Japanese-only with no toggle
`views/customer/pages/home.html:2,6-8` hard-codes all copy;
the controller computes `en` and discards it except for
footer chrome (`controllers/home.rs:13-17`);
`HomeTemplate` has no `en`/`t` (`views/home.rs:10-15`).
→ Give the home template `UiText` fields (three strings)
or route EN sessions onward.

### U14. Table deactivation has no confirmation
`views/staff/pages/tables.html:54-62` — one click on
Deactivate kills that table's QR ordering, while
regenerate on the same row (`:49`) confirms and explains
the consequence.
→ Add a confirm naming the table and the effect.

### D5. Billing list returns all billable sessions unbounded
`repositories/table_session_repository.rs:73-85`
`list_billable` — every live session + every session closed
today, no LIMIT. Compounds D2.
→ Bound with the same pagination batch as D1/D2.

### D6. Staff items list returns the whole menu unbounded
`repositories/menu_repository.rs:125-141` `list_items`,
optionally per-category, no pagination.
→ Paginate with D1's batch.

### D7. Menu page (hottest customer page) rebuilds recent-orders with N+1 per load
Per past order → `list_items` (itself N+1) to build the
recent-orders rail, on EVERY menu load
(`controllers/customer/dine_in.rs:220-223`).
→ Single join query for distinct recent item IDs per
session.

### D8. Options registry list does 2N queries
Per group → `attachment_count` + `values_summary`
(`controllers/staff/options.rs:75-81,50-51`).
→ Aggregate counts + values in one grouped query.

### D9. Dine-in orders/history page N+1
Per order → `list_items`
(`controllers/customer/dine_in.rs:593-597`).
→ Same batch-load as D2.

### D10. Missing indexes under hot predicates (4)
(a) Takeout lookups scan all orders: `customer_phone` /
`pickup_number` unindexed (added by `…00006` with no
index) — hits the throttled status lookup, phone history,
and the pickup-sequence count on every takeout placement
(`order_repository.rs:97-107,266-272,82-87`).
(b) Print worker due-scan: index is `(status, id)` only;
`next_attempt_at` (added `…00004`, no index) is in the
predicate and the worker polls (`print_job_repository.rs:
71-79`). (c) `print_jobs.order_id` unindexed — compounds
D3. (d) `table_sessions` has only the partial live index;
`list_billable` filters `status`+`closed_at` over ALL
historical sessions.
→ One migration: `(customer_phone, created_at)`,
`(pickup_number, customer_phone)`, `(status,
next_attempt_at, id)` on print_jobs, `(order_id, id)` on
print_jobs, `(status, closed_at)` on table_sessions.

### D11. One 15-connection pool serves pages, sessions, print worker and sweeper
`app/src/db.rs:27-31` — `max_connections(15)`,
`acquire_timeout 2s`, no min/idle tuning; the same pool
serves both session stores, the print worker and the
prepay sweeper. The D2/D3 bursts can starve customer
requests at real volume.
→ Fix the P1 N+1s first, then size the pool from a
Session-6 load measurement; do not just raise blindly.

### D12. Audit-log gaps (3)
(a) Staff-call resolve is unaudited AND discards the actor
(`controllers/staff/orders.rs:367-376`, `CurrentStaff(_)`).
(b) Attachment reorder is unaudited while attach/detach
are (`controllers/staff/options.rs:531-545`). (c) Failed /
throttled logins write no audit row — only the in-memory
throttle counts them; no forensic trail of brute force
(`controllers/staff/auth.rs:87-107`; success audits at
`:99`). Everything else mutating IS audited — 295 rows
across 40+ actions verified live.
→ Audit `staff_call.resolve` + `menu_item_option.reorder`
with the acting staff ID; record `staff.login_failed`
(email only) or accept the gap explicitly in writing.

### DOC1. RESTAURANT_FEATURE_MATRIX.md misstates today's system (7 rows)
The matrix was the reference for later work; it is stale
in the dangerous direction (claims built things absent and
absent things built):
- Options/modifiers: STALE — describes per-item groups,
  "Phase D in flight"; the registry is BUILT (`…00012`,
  `/admin/options*`; DB: 2 groups/5 values/3 attachments).
- Searchable selectors: WRONG — "ABSENT (plain selects)";
  `data-combobox` exists for the attach picker
  (`item_options.html:46-51`, `admin.js:1729+`).
- Tables: WRONG (overstated) — "Tables CRUD"; there is NO
  delete (create/rename/token/activate-deactivate only).
- Admin users: STALE/WRONG — "Single bootstrap account…
  Phase E (in flight)"; staff registration is BUILT
  (`/admin/staff`, guards at `staff_admin.rs:154-165`; DB:
  3 accounts).
- Store settings: STALE + self-contradictory — "config.toml
  only" while the next row credits `shop_profile` as built;
  truth is the documented hybrid (`customer/mod.rs:119-149`).
- CMS notices: STALE/WRONG — "config one-liner as today";
  DB notices are live with full CRUD (`/admin/content/
  notices*`), config demoted to fallback
  (`customer/mod.rs:156-177`).
- CMS pages: STALE/WRONG — "ABSENT (in flight)"; plain-text
  pages are live at `/info/{slug}` with full CRUD (DB: 1
  published page).
All other restaurant-side rows CONFIRMED (catalogue, images,
variants absent, inventory out, carts, both checkouts,
delivery absent, KOMOJU-only payments, counter payments,
coupons absent, tax shape, kitchen flow, printing, phone-only
customers, favourites removed, reviews absent, audit trail,
email absent, AI absent, dashboard counts-only, pagination
absent).
→ Rewrite the seven rows from the code (Stage 3 hygiene
batch); treat the matrix as untrusted until then.

### E1. run.sh / compose shadow-database trap (dev + deploy process)
`docker-compose.yml` defines `restaurant-db` with volume
`restaurant-order_restaurant_pgdata`; that volume is FRESH
(0 tables — its init ran 2026-11-15 00:01 JST), while the
real `restaurant_order` lives in `agentic-db` (the EC
container). `run.sh` runs `docker compose up -d`, waits on
`restaurant-db` `pg_isready`, then the server fails with
`password authentication failed for user "restaurant"`
(compose `POSTGRES_PASSWORD` ≠ `.env` `DB_PASSWORD`) — the
app simply does not start by its own documented procedure
whenever `agentic-db` is not already holding :5432. It
worked all of 2026-11-14 only because `agentic-db` happened
to be up first. On the shop PC this same ambiguity decides
whether the restaurant opens with its real database or an
empty one.
→ Decide the ONE database home for this app (project
compose `restaurant-db` with the data migrated in, or
explicitly the shared container) and make `run.sh` fail
loudly if it connects to a database with no `_sqlx_migrations`
rows. Session-6 prerequisite.

## 6. P3 — cosmetic / debt

- **M15. Item-detail tax figure uses a different aggregation
  than the bill.** `dine_in.rs:318` / `takeout.rs:244` call
  `tax_from_inclusive` on a single item's price; cart/bill/
  receipt compute once per tax class (`customer/mod.rs:223`,
  `billing_service.rs:71`) — against `models/tax.rs:130-133`'s
  own "never per line" rule. Displayed per-item tax can
  differ by ¥1 from the bill's per-class figure. Display
  only; totals unaffected. → Label approximate or drop.
- **M16. Floor-of-tax is a config value, not a code
  invariant.** `config.toml` sets `tax_rounding = "floor"`
  today, but `models/tax.rs:144-158` honours `round`/`ceil`
  if an operator edits config — silently breaking Basnet's
  2026-11-14 OQ-1 floor ruling with no code change. → Pin
  the tax-display rounding to floor in code, or document the
  deviation as an accepted operator knob.
- **M17. Dead EC money code.** `app/src/pricing.rs:53-85`
  (`SHIPPING_FLAT_YEN`, `FREE_SHIPPING_THRESHOLD_YEN`,
  `COD_FEE_YEN`, `effective_price_yen`) has no callers
  outside `pricing.rs` (grep-verified) — EC leftovers in a
  restaurant app. → Delete.
- **S6. Argon2 parameters are implicit library defaults.**
  `services/password.rs:54,63` — `Argon2::default()`; params
  live only in the PHC string; a crate upgrade could silently
  change cost for new hashes. → Pin explicit `Params` with a
  comment.
- **S7. Defence helpers are dead code.** `like_pattern.rs`
  and `json_for_script.rs` (registered `lib.rs:24,26`) have
  ZERO call sites — no LIKE search and no JSON-in-script
  surface exists for them to protect. Correct code, but a
  reader assumes both surfaces exist and are covered.
  → Delete, or wire in when those surfaces are built.
- **S8. Password policy is length-only everywhere**
  (bootstrap + create/reset floor 12 chars;
  `staff_auth.rs:113`, `staff_admin.rs:17,94-99`). By design;
  noted for the deploy decision (§8).
- **S9. GET payment-return endpoints can apply a capture**
  (`customer/billing.rs:326-362`, `takeout.rs:814-849`).
  Mitigations are real (ownership checks + server-side
  re-check against KOMOJU), impact low. → No action; keep
  the ownership checks if this flow is touched.
- **S10. Posture footnotes.** Throttle state is in-memory /
  restart-cleared (documented, `auth_throttle.rs:4-11`);
  security headers are applied only by `page_stack`
  (`routes.rs:311-321`) — assets/health/webhook routers get
  no CSP-family headers. Low impact. → HSTS belongs at the
  TLS terminator (§8).
- **U15. Dead EC assets dominate the JS/CSS.** `admin.js`
  (2,226 lines) carries header jobs + confirmations for EC
  features with zero matching markup (grep: 0 hits in
  `views/**/*.html` for `admin-logout-form`, `review-delete`,
  `segment-delete`, `tag-delete`, `coupon`, `campaign`,
  `csv-import`, `mail-template`, `admin-bulk`,
  `data-variant-*`); `app.js` (1,564 lines) carries an EC
  variant picker (`:341-500`); customer CSS ships
  `style.css` + `design.css` (2,768 + 3,198 lines) incl. EC
  blocks (`.coupon-band`, `.product-detail .confirm-table`).
  Side effect: staff get NO logout confirmation because the
  layout's logout form (`staff/layouts/base.html:41`) lacks
  the `.admin-logout-form` class the JS expects. → Prune both
  JS files and both customer CSS files to restaurant-used
  selectors (pairs with U9).
- **U16. Duplicated literals.** `Saved.` flash in 7
  templates; `Internal Server Error` in 3 code places; the
  Japanese 500 sentence duplicated (`customer_text.rs:330`,
  `billing.rs:68`); `お支払いはまだ完了していません。` in 3
  places; identical confirm strings duplicated per
  list/edit pair. Templates cannot read `messages.rs`, so:
  → pass these strings through view structs from one
  constant each.
- **U17. Dead code: `AppError::user_message`**
  (`error.rs:61-68`, Japanese-only) has no callers anywhere
  in `app/src/`. → Delete or wire in localized.
- **U18. Small i18n leaks.** Toast close `aria-label="閉じる"`
  in both languages (`cart_toast.html:4`); info page renders
  under `lang="ja"` even for English content
  (`info.html:10`, `customer/layouts/base.html:2`); bill page
  wraps status labels in full-width （） in EN mode too
  (`bill.html:11,31,37`). → `UiText` fields + ASCII parens
  when `en`.
- **U19. Minor typed-input losses.** Takeout status lookup
  re-renders both inputs without `value=`
  (`takeout_status.html:23,26`) — re-checking means retyping;
  staff login failure blanks the email (`login.html:22`);
  cart-line form class diverges between fronts
  (`cart-line-form` vs `inline-form`). → Echo the pair, keep
  the login email, unify the class.
- **D13. Small-N repository N+1s** (cart line options, order
  item options, option-group values, write-side option
  inserts, reorder lines) — `cart_repository.rs:63-71`,
  `order_repository.rs:141-153,183-191`,
  `options_repository.rs:36-38`, `controllers/customer/
  mod.rs:246-252`. Acceptable at current sizes. → Batch with
  `ANY(…)` only if carts/orders grow.
- **D14. Audit-trail fine print.** (a) Audit list orders by
  `id DESC` while the only audit index is `(created_at
  DESC)` — harmless PK scan, index does not serve the
  query. (b) A multi-change staff edit collapses to ONE
  audit action by priority (profile change + password reset
  records only `staff.password_reset`; `staff_admin.rs:
  167-182` vs `accounts.rs:185-194`). (c) Audit write failure
  is warn-only by design (`staff/mod.rs:38-42`) — the trail
  can silently drop rows; and there is no audit UI beyond
  the dashboard's latest 10 (older rows are DB-only;
  paged view is roadmap R1). → Emit one row per effect or a
  combined detail string; keep the rest as accepted.
- **D15. db.rs EC residue.** Stale header ("Database setup
  for agentic-commerce", `db.rs:1`); the runtime-role
  password is interpolated into an `ALTER ROLE … PASSWORD`
  string at every boot (`:167-173`, escaped) — leaks only if
  sqlx statement logging / PG `log_statement` is enabled.
  → Fix the header on next touch; keep statement logging off
  in production config (Session 6 note).
- **DOC2. Stale current-state statements in the QA summary
  and roadmap.** FINAL_QA_SUMMARY header still says "HEAD
  remains `227424b`; 140 uncommitted paths" (HEAD is
  `eca5d7d`, committed 2026-11-14 21:35) and its remaining-
  risk #4 (gitignore `tools/qa/`) is DONE. IMPLEMENTATION_
  ROADMAP still lists Phase B "IN FLIGHT" and Phases C/D/E
  "QUEUED" — all four are built and live (see DOC1 evidence;
  Phase C's 4/3 card photos confirmed at
  `style.css:2471,2643`). Session 6 block and the gated
  future-phase list are still accurate. → Refresh both docs
  in the hygiene batch; until then, trust the code.

## 7. Dev-data residue — state report (nothing cleaned)

Every row in this DB is dev/test data; the app has never
been production-deployed; all 63 orders are dated 2026-11-14.

- Dining tables: 23 — active 7 (`T1, T2, T3, PhoneTest,
  PhoneTest2, PhoneTest3, OQ1Tax`); inactive 16 (`BT1, VP1,
  Demo Table` + 13 QA tables `QA-TA…QA-P5`, all inactive).
- Table sessions: 31 — open 13 (12 on QA tables + 1 on
  `Demo Table`), bill_requested 5 (T3, PhoneTest,
  PhoneTest3, QA-TF, OQ1Tax), closed 13. These live QA
  sessions are what the billing/floor screens render today.
  (This audit's walk opened no new session: PhoneTest3's
  live session already existed.)
- Orders: 63 (86 items) — dine-in 44 (placed 37, served 3,
  cancelled 3, cooking 1); takeout 19 (placed 11, picked_up
  3, cancelled 5); awaiting_payment 0. QA-battery patterns
  throughout (¥300/¥600 baskets, dummy 090…/080… phones,
  pickup T-001…T-019).
- Staff: 3 — `admin@example.com` (Manager) active;
  `test-staff@example.com` inactive; `qa-staff@example.com`
  inactive.
- Audit log: 295 rows, dominated by `staff.login` ×129,
  `table.create` ×21, `order.advance` ×16; includes 3 legacy
  action names no current code emits (pre-registry options).
- CMS: shop_profile = demo "Sakura Diner" (phone
  042-555-0134, Koganei address); notices 2 (duplicate title
  本日のおすすめ: id 5 published, id 6 unpublished); content
  pages 1 (`about`, published).
- Menu: categories 3 — フード, ドリンク active; **QA検証
  `is_active = true`** (contradicts FINAL_QA_SUMMARY's
  "inactive" residue note; its two QA items are inactive so
  nothing renders). Items 10 — 7 active (incl. duplicate
  餃子（6個）: id 130 inactive + id 131 active), 3 inactive
  (`QAサラダ`, `QA売り切れ` sold-out, 餃子 130). Options:
  2 groups (サイズ, 辛さ), 5 values, 3 attachments.
- Print jobs: 91 — printed 90, failed 1 (id 6, order 3,
  attempts 8, connection refused — exhausted QA-era residue;
  it is the row on the board's "Printing problems" panel),
  pending 0. NOTE: after this reboot the fake printer on
  :9100 is not running, so new dev print jobs will retry to
  failure until a listener is restarted — environment, not
  an app defect.
- Payments: 16 — captured 13 (cash 6/¥9,850, KOMOJU 6/¥5,500,
  card_external 1/¥5,800), failed KOMOJU 3/¥2,600, pending 0.
  webhook_events 10. staff_calls 2 (0 open). cart_lines 6
  leftover. tower_sessions 426 rows (expiry cleanup exists).

Disposition is Basnet's call (keep as demo fixtures vs wipe
before Session 6) — the Stage 3 plan deliberately does NOT
include a cleanup; it is listed here so the state is known.

## 8. Deploy-day list — must change before a real shop deploy (NOT defects)

From `config.toml` / `.env` as they stand 2026-11-15:

| Item | Current value | Must become |
|---|---|---|
| Staff allowlist | `staff_allowed_ips = ["0.0.0.0/0", "::/0"]` (public, temporary per in-file comment) | The commented restore line `["127.0.0.1", "::1", "133.32.133.99"]` or the shop's real LAN/operator addresses |
| Cookie Secure | `cookie_secure = false` (consumed `session_store.rs:252,280`) | `true` once served over TLS |
| Staff password | Dev account `admin@example.com`, exactly-12-char operator-chosen simple password (the floor) | Strong unique password — via `/admin/staff`, NOT `.env` (`.env` only seeds an EMPTY staff table, `staff_auth.rs:126-128`) |
| KOMOJU keys | `KOMOJU_SECRET_KEY` test-mode (32 chars); `KOMOJU_WEBHOOK_SECRET` present (15 chars); `KOMOJU_PUBLIC_KEY` unset (not required by `komoju_configured()`) | Live secret + live webhook secret; register the live webhook endpoint; public key if the live flow needs it |
| Public base URL | `public_base_url = "http://127.0.0.1:3200"` (payment return URLs are built from it) | The shop-reachable LAN/HTTPS URL |
| Bind host | `bind_host = "127.0.0.1"` | Deliberate LAN bind — only AFTER S1 is fixed; direct reachability is what makes the CF-header spoof exploitable |
| DB SSL | `db_ssl_mode = "disable"` | `"require"` if the DB is ever not the local container |
| Printer hosts | kitchen + counter both `127.0.0.1:9100` (fake printer) | Real LAN printer addresses (hardware purchase is Basnet's open call — docs/HARDWARE.md) |
| `.env` permissions | `-rw-rw-r--` (0644) — holds DB passwords, staff bootstrap password, KOMOJU secrets | `chmod 600` |
| HSTS | Absent (HTTP dev) | At the TLS terminator (per `routes.rs:338-340`); page-stack headers otherwise verified present (CSP, nosniff, DENY, referrer) |
| Session TTLs | staff 8h / customer 12h sliding, cleanup 20m — sane | Consider shortening staff TTL for a shared shop terminal |
| Proxy trust | `TRUST_PROXY_HEADERS` unset (verified in the running process env) | Set `=1` only behind a genuinely trusted proxy, and only after S1 |
| Database home | Data in `agentic-db`; project compose DB empty (E1) | ONE decided home + a restore-proven `pg_dump` routine for the shop PC (Session 6) |

## 9. Verified correct (condensed — the audit also proves what holds)

- Tax math is single-sourced through `models/tax.rs`
  `tax_from_inclusive` (floor per class, once per class);
  reference values 500@8%→37, 5100@10%→463 unit-tested;
  tax is display-only and never feeds a total. No
  floating-point money anywhere; all amounts i64/BIGINT.
- Webhook discipline: HMAC-SHA256 over the raw body verified
  BEFORE JSON parsing, constant-time; 404 when no secret
  configured; event ledger inserted before processing,
  redeliveries acked; transient errors return 500 for
  redelivery.
- Capture is never trusted from the browser redirect: both
  return pages re-fetch the KOMOJU session server-side and
  verify ownership against the caller's session/order first.
  Payment-level idempotency holds (row lock + AlreadyCaptured);
  receipt job queues inside the same tx as the close.
- Dine-in placement locks the session row `FOR UPDATE` and
  re-checks `status='open'` inside the tx; order + lines +
  print jobs + cart clear commit atomically. Order snapshots
  are complete (names, prices incl. option deltas, tax rate,
  printer target) — later menu edits never rewrite placed
  orders, and the bill computes from snapshots.
- Takeout `awaiting_payment` never leaks to the kitchen (no
  print jobs until capture; staff list excludes it; staff
  cannot advance it). Pickup numbers are assigned under an
  advisory lock counting ALL of today's takeout orders (no
  reuse after cancel). The sweeper's own guards are correct
  (per-order tx, status guard, pendings failed in-tx) — its
  exposure is M1, not its mechanics.
- Counter cash math: tendered ≥ remaining enforced,
  change = tendered − remaining, recorded amount is exactly
  the remaining balance.
- CSRF coverage is complete: all 54 POST registrations sit
  behind `csrf::protect` on their routers; the only other
  POST is the HMAC-authenticated webhook. Comparison is
  constant-time; tokens are 256-bit, rotate on principal /
  credential-fingerprint change; middleware fails closed;
  form bodies capped at 64 KiB with an honest 413.
- Session handling: login cycles the session ID BEFORE
  inserting the staff ID; logout deletes the record; staff
  cookie is HttpOnly + SameSite=Lax, host-only, path
  `/admin`. Staff deactivation takes effect on live sessions
  immediately (staff row re-read + `is_active` filter per
  request).
- Throttle logic is correct in isolation (pair 5/15 min →
  15-min lock; IP 20/60 min → 60-min lock; locks never
  extend; success clears pair only) — its defect is S2's
  keying, not the math. The takeout lookup throttle IS wired
  now (it had zero call sites when QA first looked), and
  same-day phone history is disclosed only after the
  pickup+phone pair matches.
- Password storage: Argon2id, fresh OsRng salt, fail-closed
  verify, blocking-pool hashing, dummy-hash timing
  equalisation; disabled accounts get the same generic
  message as a wrong password. Bootstrap edge cases all
  verified (non-empty table early-return; both-or-neither
  env pair; sub-12-char bootstrap fails the boot loudly).
- SQL injection surface: all repository values bound as
  `$n`; `format!` queries interpolate only compile-time
  const column lists; the DDL path validates identifiers and
  escapes literals. Stored-XSS: zero `|safe`, Askama escaping
  throughout, CMS bodies rendered as plain-text paragraphs,
  no `innerHTML`/`document.write` in JS assets.
- Table QR tokens: SHA-256 hashes only in the DB (VERIFIED
  first-hand in this audit: stored value = sha256 of the raw
  token), raw shown exactly once.
- Image upload: magic bytes + full decode check, canonical
  extension + UUID storage, 21 MB route limit.
- Request logging is privacy-built: path only, `/t/<token>`
  redacted, session as a 12-hex SHA-256 fingerprint; no
  tracing call logs a password, raw token, CSRF token,
  customer phone, or KOMOJU secret.
- Admin conventions that DO hold: single-record edits PRG
  to their own page with `?saved=1` + per-section flash and
  typed-input preservation on validation failure (items,
  categories, staff, options, notices, pages, shop);
  confirmations exist with consequence wording for option
  group/value deletes, notice/page deletes, detach, order
  cancel, token regeneration; the multiple-click guard is
  global on both surfaces (U10 is the one escape); zero
  ad-hoc `style=` attributes in templates; staff templates
  contain zero Japanese; every list has an `.admin-empty`
  state; sold-out rendering is complete on cards and detail
  pages; customer empty-cart / no-orders / search-miss states
  exist and are localized.
- Live walk: 78 page visits, all 200 (except the intentional
  404 probe), zero horizontal overflow at 390px and 1440px,
  zero JS console/page errors on real pages; EN toggle works
  as a user experiences it (the walk re-verified after an
  initial script-side false alarm); security headers present
  on page stacks.
- Live DB consistency (SELECT-only): 0 orders where
  `total_yen ≠ Σ line_total_yen`; 0 negative totals; 0
  captured payments on cancelled orders; 0 duplicate
  `komoju_payment_id`s; 0 overpaid table sessions; 0 stale
  `awaiting_payment` orders.

## 10. Could not verify

- KOMOJU's real payload shapes: whether `total` is always an
  integer (a string/missing `total` falls back through
  `komoju.rs:176-179` → mismatch-fail, M7), hosted-session
  expiry vs the sweeper's 30 minutes, and its event-type
  taxonomy (the webhook keys only off the payment object's
  `status`, `webhook.rs:49-67`) — a non-capture event type
  carrying a captured-status payment object cannot be ruled
  in or out from code alone.
- Whether the current Cloudflare tunnel overwrites/strips an
  inbound `CF-Connecting-IP` — decides how exploitable S1 is
  TODAY (unambiguously exploitable in a direct/LAN deploy).
- Live `Set-Cookie` attributes on the wire (the audit's
  tooling redacts cookie values): cookie posture rests on
  the construction code (`session_store.rs:245-285`), which
  is unambiguous.
- Actual Argon2 numeric parameters — never stated in the
  repo (S6).
- Whether production config/env would override
  `tax_rounding` away from `floor` (M16) — the repo value is
  `floor`.
- Load behaviour: D1–D3/D11 are round-trip counts from code,
  not measurements; no load test was run in this stage.
- The intent of test-named live data (PhoneTest*, OQ1Tax,
  "Sakura Diner"): residue by name, but keep-as-demo-fixtures
  vs wipe is Basnet's call (§7).
- Frontend submit-guard behaviour was exercised live for
  navigation only; the guard findings (U10) rest on JS
  source, and KOMOJU's hosted page may provide its own
  confirmation step (outside this codebase), so customer
  payment forms were not flagged for lacking a local confirm.
