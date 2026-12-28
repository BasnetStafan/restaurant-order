# Workbook: phase 1 safety fixes (release audit 2026-12-25)

| | |
|---|---|
| **Purpose** | Fix the phase 1 items of `docs/RELEASE_AUDIT_2026-12-25.md` §8. Plan: OpenSpec change `openspec/changes/phase-1-safety-fixes/` |
| **Opened** | 2026-12-25 |
| **Baseline** | HEAD `a337380` (checkpoint, local only) |
| **Approval** | The owner approved the plan and asked for it to be applied (2026-12-25). Decisions are in §1 |
| **Money** | Three money rules change, all settled by the owner in §1: **SF-D1** (return amount), **SF-D2** (void scope), and return-then-void reporting (a correctness fix of an existing rule, counted once) |
| **Data** | One additive migration: `20261114000065_branch_printer_settings_backfill.sql` (INSERT-only, idempotent). A proven `pg_dump` before the first rebuild |
| **Status** | In progress |

## 1. Owner decisions (2026-12-25)

| ID | Item | Decision |
|---|---|---|
| SF-D1 | B4 / MONEY-4 | An item return refunds the line's **discounted share**: the line's amount after the bill discount, allocated as in §8.3 (largest remainder per tax class). Cumulative refunds per line are capped at that amount |
| SF-D2 | B3 / MONEY-3 | A void on an open or bill-requested bill is **refused**. Open bills are corrected with item cancel or comp |
| SF-D3 | B9 / FN-6 | Reprinting customer paper (receipt, formal receipt, bill slip, refund slip) needs **`billing`**. Closing reports need `register_admin`. Drawer jobs are not reprinted. Kitchen tickets keep board access. No reprint ever fires the drawer kick |

## 2. Expected results

| Case | Spec / finding | Expected |
|---|---|---|
| SF-01 | Unlock / SEC-1 | A kitchen, service or cashier account posts unlock on a frozen bill → 403. The bill stays `bill_requested` with its frozen total and bill discount |
| SF-02 | Unlock | A `register_admin` holder unlocks with reason "wrong table" → bill open. The audit row `billing.unlock` carries the reason |
| SF-03 | Unlock | A `register_admin` holder with an empty reason → refused with the catalogue message (EN/JA). The bill stays frozen |
| SF-04 | Void / MONEY-3 | Void on an open session (with or without a part payment) → refused with the cancel/comp message. No refund row |
| SF-05 | Void | Void on a bill-requested session → refused the same way |
| SF-06 | Void | After a void of a closed session: a guest order into that session is refused, and a counter payment or Square start on it is refused |
| SF-07 | Void | The bill page shows the void form only for a closed, unvoided session |
| SF-08 | Return / MONEY-4 | 2 × ¥1,000 (10%) with a 50% bill discount, paid ¥1,000. Return 1 → refund ¥500. The slip shows ¥500, tax included ¥45 (10%) |
| SF-09 | Return | Return the second unit → refund ¥500 (total ¥1,000). A third return of the line → refused |
| SF-10 | Void slip / MONEY-12 | A ¥480 line and a ¥9,570 line (10%), ¥500 bill discount (frozen ¥9,550), paid by card. Returning the ¥480 line refunds its discounted ¥456 (SF-D1). The void then refunds ¥9,094 and its slip lists only the ¥9,570 line at ¥9,094: 10% base ¥9,094, tax included ¥826. A split void prints one "this payment's share" line per slip, its rate rows summing to that slip's total (unit test) |
| SF-11 | Reports / FN-3 | Return then void on one bill: the Day report, X and Z show net sales ¥0 and tax ¥0 for that bill (never negative); the return is counted once |
| SF-12 | Receipts / FN-4 | Formal receipt on a voided bill → refused, no `formal_receipts` row, no job. Receipt reprint on a voided bill → refused. Both buttons are hidden on the voided bill page |
| SF-13 | Formal cap | Formal receipt on a bill with a partial refund → amount = captured − refunded |
| SF-14 | Takeout / FN-8 | The orders board card of a paid takeout order shows Void and Refund (reason required, confirm sheet) to `register_admin` holders. Refund of a ¥2,190 cash order → refund row ¥2,190 and a refund slip job |
| SF-15 | Takeout | The same card shows no Void/Refund to a kitchen or service account |
| SF-16 | Reprint / FN-6 | Reprint of a cash receipt: the copy contains no `ESC p`, and it carries 【再印刷】 |
| SF-17 | Reprint | Kitchen account → reprint of a receipt job → 403, no job. Kitchen account → reprint of a kitchen ticket → a copy prints with its English "** REPRINT **" mark (kitchen tickets are English, owner decision 2026-12-12) |
| SF-18 | Reprint | Reprint of a drawer job → refused (message), no job |
| SF-19 | Reprint / FN-5 | Formal receipt reprint → the copy shows 【再印刷】 and （再発行）, and `formal_receipt_id` is the same record |
| SF-20 | Reprint / FN-7 | Refund slip reprint → prints the refund slip (with 【再印刷】), not "job has no order". Closing report reprint → prints the report |
| SF-21 | Branch printers / FN-1 | A new branch created through the form has a `printer_settings` row. Saving its printers through the form succeeds. A guest order there queues a kitchen job |
| SF-22 | Branch printers | Migration 0065: every existing branch has a `printer_settings` row. A rerun inserts nothing |
| SF-23 | CF header / REL-1 | Flag off: a request from 127.0.0.1 with `CF-Connecting-IP` is judged by its resolved address (unit test + tamper probe) |
| SF-24 | CF header | Flag on with 127.0.0.1 in `trusted_proxy_ips`: the header address is used (unit test) |
| SF-25 | Production gate / SEC-18 | Production refuses `0.0.0.0/1` + `128.0.0.0/1` (naming both), accepts `203.0.113.0/24` (unit tests) |
| SF-25b | Production gate / IPv6 (2026-12-28) | Production accepts the full wildcards `0.0.0.0/0` and `::/0`, together or alone; still refuses `::/1`, `8000::/1`, `2001:db8::/16` and `0.0.0.0/7` (unit tests) |
| SF-25c | Staff guard / IPv6 | `0.0.0.0/0` alone refuses an IPv6 visitor; with `::/0` listed the visitor is let in (unit test). One wildcard without the other logs a startup warning naming the missing one |
| SF-25d | Login throttle / IPv6 | Addresses in one IPv6 /64 share one login throttle key; another /64 and every IPv4 address keep their own (unit test) |
| SF-25e | Other IP throttles / IPv6 (2026-12-28) | Takeout placement, takeout status lookup, the takeout order-again check and the CloudPRNT gate count one IPv6 /64 as one source, as the staff login does; another /64 and every IPv4 address keep their own count |
| SF-25f | Proxy trust unchanged | The four use the same effective address as the staff guard: `CF-Connecting-IP` counts only from a peer in `trusted_proxy_ips` with the flag on, `X-Forwarded-For` only with `TRUST_PROXY_HEADERS`. From any other peer a forged header changes nothing. An unusable address falls back to the peer, never to no throttle |
| SF-26 | Production gate | Production with Square configured and `square_payments_approved` off → refused. `SQUARE_API_BASE` set in production → refused. Dev with the stub → starts (unit tests + dev boot) |
| SF-27 | Floor date / ROB-3 | Branch with a 04:00 business-day start: an open order placed before midnight appears in the KDS columns, service view and board after midnight (current business date), and not also in the leftovers strip |
| SF-28 | Floor date | Branch with a 00:00 start: the screens show the same orders as before |
| SF-29 | Floor date | Takeout status lookup finds a 23:30 order at 01:00 for a 04:00-start branch |
| SF-30 | Counter entry / BUG-1 | A GET of counter entry with a free table → no new `table_sessions` row. A GET in takeout mode → no new `register_drafts` row |
| SF-31 | Counter entry | The first add-line POST for that table opens a session containing the line. The first takeout add creates the draft |
| SF-32 | Guest add / GBUG-1 | Offline "Add to cart" in the item modal → exactly one POST, the modal stays open, no browser error page, the connection bar shows |
| SF-33 | Guest add / GBUG-4 | Add of an item sold out after load → the modal stays open with the sold-out message (EN/JA), cart count unchanged |
| SF-34 | Guest add / GBUG-3 | An EN guest cart and bill show "Naan change: Cheese naan" (English option and value names). JA shows the Japanese names |
| SF-35 | Reduced motion / GUX-1 | With `prefers-reduced-motion: reduce` at 390 and 768: bottom-nav tabs, cart bar and staff-call sheet are fully inside the viewport. Normal mode unchanged |
| SF-36 | Suite / FN-18 | Printing suite FR-05 passes |
| SF-37 | Regression | `scripts/check.sh` passes; every touched suite reports 0 failed |

## 3. Baseline

| Item | Value |
|---|---|
| Backup | `~/backups/restaurant-order/restaurant_order-20261225-190248.sql`, PROVEN by scratch restore (row counts match) |
| Suites (2026-12-25 audit run) | dine_in 83, takeout 42, billing 57, kitchen 37, printing 61 (FR-05 test defect), register 40, counter_entry 31, dashboard 61, rbac 148, tamper 105, branches 51, i18n 24, reskin 45, stock 29, menu 40, options 19, cms 23, staff 36, locking 14, tax 7, reconcile 24, printer_settings 21, ux_wave2 45, ux_wave3 18, ux_wave4 36, ux_wave5 44, app_review 15, square 17 |

## 4. Outcomes (2026-12-25)

Backup before migration 0065: `~/backups/restaurant-order/restaurant_order-20261225-221525-pre-0065.sql`, PROVEN by scratch restore (orders 374, menu_items 43, staff 1258, printer_settings 17, branches 349 matched). After 0065, 349 branches have 349 `printer_settings` rows.

| Case | Result | Evidence |
|---|---|---|
| SF-01..SF-03 | PASS | rbac SF-01; billing SF-02/03 |
| SF-04..SF-07 | PASS | billing SF-04..07 |
| SF-08..SF-10 | PASS | billing SF-08..10; unit tests `return_on_a_discounted_line`, `order_share_splits_across_lines`, `split_void_apportions_over_rates` |
| SF-11 | PASS | billing SF-11 (Day, X, Z net ¥0, tax ¥0) |
| SF-12, SF-13 | PASS | billing. SF-13 first failed: the kept-amount query (captured − refunded) returned NUMERIC and the issue errored. Fixed with a `::BIGINT` cast in `queue_formal_receipt` |
| SF-14, SF-15 | PASS | register SF-14/15; browser 2.7 at 390/768/1440 EN+JA |
| SF-16 | PASS | printing SF-16 (the original receipt kicks, the copy has no `ESC p` and carries 【再印刷】) |
| SF-17, SF-18 | PASS | rbac SF-17/18 |
| SF-19, SF-20 | PASS | printing SF-19/20 |
| SF-21, SF-22 | PASS | branches SF-21/22 |
| SF-23..SF-26 | PASS | tamper SF-23; `staff_ip_guard` tests; config tests `production_gate_refuses_broad_ranges`, `production_gate_square_rules` |
| SF-27..SF-29 | PASS | kitchen SF-27..29 (cutoff moved to the next whole hour, then restored) |
| SF-30, SF-31 | PASS | counter_entry SF-30/31; browser free-table state |
| SF-32 | PASS | browser: offline add makes one POST, the modal stays open, the connection bar shows (EN/JA, 390/768) |
| SF-33 | PASS | takeout SF-33; browser: refused toast plus inline message, modal open, cart unchanged |
| SF-34 | PASS | options SF-34 (EN cart and bill show English option, value and item names; JA keeps Japanese) |
| SF-35 | PASS | browser: reduce and no-preference at 390/768, dine-in and takeout |
| SF-36 | PASS | printing 66/0, FR-05 included |
| SF-37 | PASS | `scripts/check.sh` (175 app + 10 configuration tests). Touched suites, run standalone: billing 68, register 39, reconcile 24, printing 66, rbac 153, tamper 107, branches 54, kitchen 38, takeout 44, counter_entry 34, options 21, reskin 45, dine_in 83, stock 29, dashboard 61, all 0 failed |

Notes:

- Reconcile figures follow the B4 ruling: the return refunds ¥300 (8%, tax ¥22) instead of the undiscounted price. 8% sales 3,624 / tax 266, net 5,121, cash refunds 990, counted and expected 23,800. Z row "5421/300/4090/2021/990/23800/0".
- Counter entry GETs no longer create sessions or drafts. Suites that read ids after a GET now use `ensure_takeout_draft` (`scripts/lib.sh`) or read the ids after the first add. A GET on a legacy register key still only reads it.
- Fixture printer rows are upserts (dashboard, printing, tamper): every branch now has a row from birth. The printing suite empties its annex row instead of deleting it.
- SF-01 and SF-17 now check that the kitchen account is signed in first. A guest's 403 had made them pass without testing anything. SF-01 signs in with the RB-23 password.
- printer_settings: 14 passed, 7 failed, the same cases as the audit run (13/8; known W5-F4). Not part of this change, but two causes were found: (a) `cloudprnt_sim.py` assumes the receipt is the first counter job, but the freeze now queues a bill slip first, so the poll hands it that slip; (b) the print worker claims the oldest due job across both TCP stations, so a held counter claim stalls the kitchen queue until the claim times out. Raised for owner review.

### IPv6 follow-up (2026-12-28) — outcome

| Case | Result | Evidence |
|---|---|---|
| SF-25b | Pass | Unit tests in `configuration`, and a production start: the build before this change refuses `["0.0.0.0/0", "::/0"]`, this one accepts it and still refuses `::/1` |
| SF-25d | Pass | Unit test in `staff_ip_guard`, and live with `CF-Connecting-IP`: eight wrong logins, each from a new address in one /64, were never throttled before; now the sixth is. Another /64 and an IPv4 address are unaffected |
| SF-25e | Pass | Live on a private instance, each request from a new address in one /64. CloudPRNT: 12 wrong logins were all answered 401 before; now the 11th and 12th get 429. Takeout lookup: 7 misses were never throttled; now they are. Takeout orders: 33 of 33 accepted before, now 30. Another /64 is unaffected. The order-again check uses the same key and was not driven on its own |
| SF-25f | Pass | Unit test: with the default settings a forged header does not change the source. The live run used the sanctioned setup (flag on, peer in `trusted_proxy_ips`) |
| SF-25c | Pass | Unit test, and live on a spare port with `CF-Connecting-IP`: `0.0.0.0/0` alone answers IPv4 200 and IPv6 404 with the startup warning; both wildcards answer 200 for both |
