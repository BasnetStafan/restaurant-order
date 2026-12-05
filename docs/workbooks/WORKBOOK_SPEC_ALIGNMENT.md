# Workbook — Spec alignment (DV-1 … DV-18)

| | |
|---|---|
| **Purpose** | Bring the build in line with `docs/RESTAURANT_ORDER_SPEC.md` rev 2.0 |
| **Scope** | Every open deviation in spec §15: DV-1…DV-14, DV-16…DV-19 (DV-15 withdrawn), plus the page-level gaps in `docs/pages/README.md` §7.1 |
| **Opened** | 2026-12-05 |
| **Baseline** | HEAD `6123489` plus the uncommitted U-1…U-18 admin fixes |
| **Status** | Expected results written; **not started**. Owner questions WQ-1…WQ-5 answered 2026-12-05 (all as recommended) |

---

## Contents

1. [How this workbook runs](#1-how-this-workbook-runs)
2. [Owner questions](#2-owner-questions)
3. [Pre-flight (every phase)](#3-pre-flight-every-phase)
4. [Phase 1 — DV-18 Remove online payment](#4-phase-1--dv-18-remove-online-payment)
5. [Phase 2 — DV-2 Tax class](#5-phase-2--dv-2-tax-class)
6. [Phase 3 — DV-1 Bill discounts in reports](#6-phase-3--dv-1-bill-discounts-in-reports)
7. [Phase 4 — DV-3 Comps, DV-19 Pay now](#7-phase-4--dv-3-comps)
8. [Phase 5 — DV-4, DV-5 Branch access and takeout](#8-phase-5--dv-4-dv-5-branch-access-and-takeout)
9. [Phase 6 — DV-6 Day end](#9-phase-6--dv-6-day-end)
10. [Phase 7 — Low-priority fixes](#10-phase-7--low-priority-fixes)
11. [Reconciliation suite (M5)](#11-reconciliation-suite-m5)
12. [Outcome record](#12-outcome-record)

---

## 1. How this workbook runs

| Rule | Detail |
|---|---|
| One phase = one reviewed change | Each phase is built, verified, presented, and committed only after the owner approves it. Phases are not batched. |
| Order | The phases run in the order below. Phase 1 makes payments simpler and shrinks the code that Phases 2–4 touch. Phases 2 and 3 are the money core. |
| Money phases | Phases 2, 3 and 4 must also pass the reconciliation suite (§11) before review. |
| Tests | Every expected result below has an ID (`SA-<DV>-<n>`). It goes into the named suite, or into the new `scripts/test_reconcile.sh`. |
| Suite counts | When a phase changes a suite's check count, the new count is recorded in §12 and in CLAUDE.md. |
| Showcase data | After every phase: run `scripts/cleanup_fixtures.sh`, then verify branch 1 has 43 items, 9 categories, 18 tables and the shop name TIMuRu. |

**Build order**

| Phase | DVs | Risk | Migration |
|---|---|---|---|
| 1 | DV-18 | Medium: deletes features | No |
| 2 | DV-2 | **High: tax** | Yes |
| 3 | DV-1 | **High: reports** | Yes |
| 4 | DV-3, DV-19 | Medium: money permission and a new payment path | No |
| 5 | DV-4, DV-5 (+ per-branch table labels) | Medium: access | Yes |
| 6 | DV-6 | Low–medium | No |
| 7 | DV-7…DV-14, DV-16, DV-17 | Low | No |

---

## 2. Owner questions

**All five answered by the owner on 2026-12-05: every
recommendation accepted.** The Recommendation column is
now the decision.

| ID | Blocks | Question | Recommendation |
|---|---|---|---|
| **WQ-1** 💴 | Phase 2 | When dine-in food moves from 8% to 10%, does the **tax-inclusive price stay the same** (the tax inside it rises), or does dine-in get **its own higher price**? | **Same price.** The menu prices don't change; on a ¥1,100 curry eaten in, the tax inside goes from ¥81 to ¥100 and net revenue drops by ¥19. A single price for eat-in and takeout is common and keeps the menu simple. A separate eat-in price is a larger change (a second price on every item). |
| **WQ-2** | Phase 2 | How do the existing items map to tax classes? | Mechanical: items stored at 8% become **reduced-eligible** and items at 10% become **standard**. On branch 1 that gives 41 reduced-eligible items and 2 standard (ククリラム, ネパールビール), which is correct. |
| **WQ-3** 💴 | Phase 3 | Should the 16 Z-closed dates (and the 4 closed bills with a discount) be corrected? | **No.** Closed dates stay frozen; that is what a Z-close is. The new rule applies to bills frozen after deploy. Days that are still open are recalculated when the code is deployed. |
| **WQ-4** | Phase 5 | What does a branch's takeout link look like? | `/takeout/b/{code}`, where `{code}` is a short public code set on the branch form (for example `main`, `shibuya`). `/takeout` alone keeps opening the default branch, so the printed links that exist today keep working. |
| **WQ-5** | Phase 6 | At day end, what happens to open sessions that have orders but no payment? | **Never closed automatically** (money). The Z-close lists them and needs a confirmation tick. Sessions with **no orders** that are older than the business date close automatically. |

---

## 3. Pre-flight (every phase)

| Step | Check |
|---|---|
| P-1 | `pg_dump` of `restaurant_order` to `~/backups/restaurant-order/<date>-<phase>.dump`, proven by a scratch restore (table counts match). Required by CLAUDE.md for any phase with a migration; done for every phase anyway. |
| P-2 | `scripts/check.sh` passes on the starting tree. |
| P-3 | The phase's affected suites pass **before** the change (baseline recorded in §12). |
| P-4 | No open table sessions and no `awaiting_payment` orders on the dev data, or they are listed in §12 with how they were handled. (Today: 12 open sessions, 0 `awaiting_payment`.) |

---

## 4. Phase 1 — DV-18 Remove online payment

### 4.1 Remove

| Layer | Items |
|---|---|
| Routes | `POST /bill/pay`, `GET /bill/return`, `GET/POST /takeout/pay/{id}`, `GET /takeout/pay/{id}/return`, `POST /webhooks/komoju`, `POST /admin/orders/payment-alerts/{id}/resolve` |
| Modules | `app/src/komoju.rs`, `app/src/controllers/webhook.rs`, `app/src/repositories/payment_alert_repository.rs` |
| Functions | KOMOJU session create, re-check, capture application and amount checks in `billing_service`, the pending-payment reuse logic, and `run_sweeper` with its supervision in `server/src/main.rs` |
| Takeout | The prepay choice on checkout, the `awaiting_payment` placement path, and prepay labels ("Prepaid") on the service view and board |
| Dine-in | The "Pay by phone" button and split-by-phone UI on the customer bill page |
| Staff UI | The payment-alerts panel on the board. The KOMOJU line in the closing appears only when the date has KOMOJU sales (historical) |
| Config | `komoju_secret_key`, `komoju_public_key`, `komoju_webhook_secret`, `komoju_api_base_url`, `komoju_configured()` and their env reads. The owner removes the `KOMOJU_*` lines from `.env` |
| Text | KOMOJU-only strings in `customer_text.rs` and `staff_text.rs` |
| Scripts / tools | `scripts/komoju_stub.py`, `scripts/komoju_webhook.py`, KOMOJU helpers in `scripts/lib.sh`, and `tools/qa` probes that only exercise payment by phone (`probe_pay*`, `btn_test_payphase*`, `btn_test_pay03fix`) |
| Tests | KOMOJU cases in `test_billing` (≈28 lines), `test_takeout` (≈18), `test_tamper` (≈18), `test_register` (≈7), `test_kitchen` (≈5), `test_dashboard` (≈4) |

### 4.2 Keep

| Item | Why |
|---|---|
| `hmac_util.rs` | `hex_encode` is used by sessions and table tokens; only the verify function goes if nothing else uses it |
| Tables `payments`, `payment_alerts`, `webhook_events`; status `awaiting_payment`; `register_closings.komoju_sales_yen` | Historical records stay readable. No migration drops anything (spec §10) |
| Rendering of `method = komoju` payments and `awaiting_payment` orders | History must still display |
| "Pay at register" intent on the customer bill page | Still the dine-in payment path |

### 4.3 Expected results

| ID | Suite | Expected |
|---|---|---|
| SA-18-01 | billing | The customer bill page shows "Pay at register" and **no** pay-by-phone control, even with `KOMOJU_*` set in the environment |
| SA-18-02 | billing | `POST /bill/pay` and `GET /bill/return` → 404 |
| SA-18-03 | takeout | Checkout shows no payment choice; the order is placed `placed`, prints at once, payment method `pickup` |
| SA-18-04 | takeout | `GET /takeout/pay/1` and `/takeout/pay/1/return` → 404; a crafted `payment_method=komoju` post places a normal pay-at-pickup order (or 400), never `awaiting_payment` |
| SA-18-05 | tamper | `POST /webhooks/komoju` with any body → 404; no `webhook_events` row written |
| SA-18-06 | takeout | Pay-at-pickup hand-over still records the cash or card payment on the move to picked up (service view and board) |
| SA-18-07 | billing | Split payment at the counter: ¥1,300 bill, cash ¥500 then card ¥800 → session closes, one receipt, drawer kick queued (cash was paid) |
| SA-18-08 | billing | A payment above the remaining balance is refused |
| SA-18-09 | billing | Unlock is refused once any payment exists, and allowed before |
| SA-18-10 | dashboard | The board has no payment-alerts panel; the dashboard has no alert count |
| SA-18-11 | register | Closing for a date without KOMOJU sales shows no KOMOJU line; a seeded historical date with KOMOJU sales still shows it |
| SA-18-12 | (manual) | The existing failed KOMOJU payment row still renders on its bill history page |
| SA-18-13 | (gate) | `grep -ri komoju app/src views configuration server` matches only historical display code and comments explaining history |
| SA-18-14 | (gate) | The server starts with no prepay sweeper task in its log |

---

## 5. Phase 2 — DV-2 Tax class

### 5.1 Design

| Topic | Decision |
|---|---|
| Item field | `menu_items.tax_class TEXT NOT NULL CHECK (tax_class IN ('standard','reduced'))`, backfilled from `tax_rate` (WQ-2). `tax_rate` stays in the table, unused, and is dropped in a later reviewed migration |
| Custom lines | `cart_lines.custom_tax_class` replaces the use of `custom_tax_rate` the same way |
| Effective rate | One function: `effective_rate(class, mode)` → standard = 10; reduced = 10 when eat-in, 8 when takeout |
| Mode | Dine-in phone: always `eat_in`. Takeout phone: always `takeout`. Register: a table's lines default to `eat_in`, a takeout draft's lines default to `takeout`; the per-line toggle overrides |
| Snapshot | `order_items.tax_rate` and `order_items.tax_kind` are both always written at placement (no more NULL kind) |
| Price | WQ-1 decided: the tax-inclusive price is unchanged; only the tax inside it changes |
| Already-placed lines | Unchanged (M3). Deploy after a Z-close with no open sessions, so no bill mixes old and new rates |
| Admin form | The item form shows "Tax class: Standard 10% / Reduced-eligible (8% takeout, 10% eat-in)" in place of the rate select. CSV import and export use `tax_class`; the old `tax_rate` column is still accepted on import (8 → reduced, 10 → standard) |
| Display | The customer item page and cart show the price only (unchanged). Receipts mark 8% lines with ※ as today |

### 5.2 Expected results

| ID | Suite | Expected |
|---|---|---|
| SA-2-01 | (migration) | After migration: branch 1 has 41 `reduced` and 2 `standard` items; no NULLs |
| SA-2-02 | dine_in | Phone dine-in order of a ¥1,100 reduced item → line `tax_rate=10`, `tax_kind=eat_in`; bill tax ¥100 |
| SA-2-03 | takeout | Phone takeout order of the same item → `tax_rate=8`, `tax_kind=takeout`; tax ¥81 |
| SA-2-04 | dine_in | A standard item (beer) is 10% in both modes |
| SA-2-05 | register | Register line for a table: defaults to eat-in at 10%; toggled to takeout → 8%; the slip label matches the rate (no "Takeout" on an eat-in line) |
| SA-2-06 | register | Register takeout draft: defaults to takeout at 8%; toggled to eat-in → 10% |
| SA-2-07 | register | Custom item with class reduced: 10% on a table, 8% in a takeout draft |
| SA-2-08 | billing | Mixed bill (dine-in reduced ¥1,100 + standard ¥660): one 10% group ¥1,760, tax ¥160; the receipt has no ※ line |
| SA-2-09 | takeout | Takeout receipt with a reduced item shows ※ and the 8% group |
| SA-2-10 | menu | Item form saves the tax class; the `tax_class` value round-trips through CSV export and import; an import of the old `tax_rate` column maps 8 → reduced, 10 → standard |
| SA-2-11 | tamper | A posted `tax_rate` or out-of-range `tax_class` on any item or cart form is refused or ignored; the server always computes the rate |
| SA-2-12 | reconcile | RC day (§11) reconciles with mixed modes |

---

## 6. Phase 3 — DV-1 Bill discounts in reports

### 6.1 Design

The receipt divides a table bill's discount across tax
rates (spec §8.3). Reports and the closing must use the
**same** split, down to the yen. So the split per order
and per rate is **saved**, not recalculated:

| Topic | Decision |
|---|---|
| New table | `order_discount_shares (order_id, tax_rate, discount_yen)`, one row per order and rate that has a non-zero share. Append-only per freeze; replaced as a set only on a re-freeze or unlock |
| Written when | The bill freezes (request or staff start), a discount is set or changed (re-freeze), and for takeout orders at placement or discount time |
| Split | For each rate r: take the receipt's `D_r` and divide it across the session's live orders in proportion to their `S_r`, by largest remainder (ties → lower order id). So Σ over orders = `D_r` exactly |
| Order total | `orders.total_yen` for a dine-in order becomes net of its share, as it already is for takeout. `orders.bill_discount_yen` holds the order's total share |
| Unlock | Deletes the session's shares and restores the order totals, in the same transaction |
| Readers | The Day / range / category reports, the closing and the dashboard read the shares. The closing's re-split per rate (`register_service` apportion) is removed: the saved shares replace it |
| Tax per rate in reports | Σ of the receipts' `T_r` for the date, as M5 requires: stored per bill when it closes (the frozen per-rate figures) and summed. The report label says "Tax (sum of receipts)" |
| History | Per WQ-3: Z-closed dates unchanged. Open dates recalculated by a one-off script at deploy, with the output recorded in §12 |

### 6.2 Expected results

| ID | Suite | Expected |
|---|---|---|
| SA-1-01 | reconcile | The known case: ¥1,190 bill, 10% off → paid ¥1,071. Day report sales ¥1,071, discounts ¥119, tax = receipt tax (¥79) |
| SA-1-02 | reconcile | Yen discount ¥500 on a bill with two orders and two rates → share rows sum to ¥500 per rate exactly as on the receipt |
| SA-1-03 | reconcile | Awkward remainder: ¥100 off across 3 orders of ¥333 / ¥333 / ¥334 → shares 33 / 33 / 34 (largest remainder, ties → lower id); sum 100 |
| SA-1-04 | billing | Discount changed before payment → shares replaced; Day report follows the new value |
| SA-1-05 | billing | Unlock → shares deleted, order totals back to gross; re-request with no discount → no shares |
| SA-1-06 | register | Closing figures (gross, net, tax per rate) equal the Day report for the same date |
| SA-1-07 | dashboard | Today's sales on the dashboard equal the Day report |
| SA-1-08 | reconcile | Takeout order with a bill discount: shares written at placement; reconciles |
| SA-1-09 | billing | A void after a discounted bill: report net drops by the paid amount; shares remain for the voided orders but are excluded with them |
| SA-1-10 | (manual) | A Z-closed date's closing report prints exactly as before deploy |

---

## 7. Phase 4 — DV-3 Comps

| Topic | Decision |
|---|---|
| Board / KDS cancel | Allowed only from `placed` and `cooking`. `served` and `ready` no longer show Cancel |
| Comp | A new billing action, "Remove from bill", on an order that is served or ready. Requires `register_admin` and a reason. The order → `cancelled` (status event, audit `order.comp`). No stock restore (spec §6.3). Refused when the bill has any payment |
| Frozen bill | A comp on a frozen bill re-freezes the total, like a discount change. Discount shares are recalculated (Phase 3) |
| Takeout | A ready, unpaid takeout order can be comped from its bill or the service view by `register_admin` |

| ID | Suite | Expected |
|---|---|---|
| SA-3-01 | rbac | User with `orders` only: cancel on a `served` order → 403; no Cancel control rendered |
| SA-3-02 | billing | User with `register_admin`: comp a served order with a reason → order cancelled, bill total drops, audit row `order.comp` |
| SA-3-03 | billing | Comp without a reason → refused |
| SA-3-04 | billing | Comp when a payment exists → refused ("use a refund") |
| SA-3-05 | billing | Comp on a frozen bill → re-frozen total; receipt and report agree (reconcile) |
| SA-3-06 | stock | The existing S-08 case moves to the comp path: comp a served order → stock unchanged |
| SA-3-07 | kitchen | KDS Reject still works for placed and cooking |

---

### 7.1 DV-19 Counter takeout: Pay now

| Topic | Decision |
|---|---|
| Choice | On a takeout slip, after name and phone, two buttons: **Pay at pickup** (today's path) and **Pay now** |
| Pay now | Opens the tender panel (Cash: tendered with change; quick keys add (DV-11). Card: record only). **Record payment & place** runs ONE transaction: placement (O1) + the `payments` row (captured) for the full total. Then the kitchen tickets, the receipt job and, for cash, the drawer kick |
| After | The order shows "Paid" on the board and the service view; hand-over is a plain Picked up with no payment step |
| Partial | Not allowed: Pay now covers the full total (a split is possible only on dine-in bills) |
| Failure | If the placement fails (sold out, stock), no payment is recorded; the slip stays with the error |
| Permission | `order_update` (as counter entry) |

| ID | Suite | Expected |
|---|---|---|
| SA-19-01 | register | Pay now with cash ¥3,000 on ¥2,500 → one order (placed), one captured cash payment ¥2,500, change ¥500 shown, receipt and drawer jobs queued |
| SA-19-02 | register | Pay now with card → one captured `card_external` payment; no drawer kick |
| SA-19-03 | register | Pay now when an item sold out in between → no order and no payment row |
| SA-19-04 | takeout | A Pay-now order on the service view has no payment fields; Picked up records no second payment |
| SA-19-05 | register | Pay at pickup still places the order unpaid (today's behaviour) |
| SA-19-06 | reconcile | A Pay-now order and a Pay-at-pickup order on the RC day reconcile (cash in the drawer formula) |
| SA-19-07 | tamper | Posting Pay now with an amount different from the total → refused; the amount is always the server's total |

## 8. Phase 5 — DV-4, DV-5 Branch access and takeout

### 8.1 DV-4 Branch access by role

| Topic | Decision |
|---|---|
| New table | `staff_branches (staff_id, branch_id)`: the extra branches an account may use |
| Reach | Owner and Super Administrator: every active branch. Administrator: home plus `staff_branches`. Branch Manager, Cashier, Kitchen, Service, Custom: home only |
| Resolution | `session::working_branch` uses the reach; a stored selection outside the reach is ignored |
| Switch | The switcher lists only reachable branches and hides itself when there is one. A switch outside the reach → 403 and an audit row |
| Account form | "Additional branches" checklist (shown for Administrator); saved in the account transaction |
| Migration | Empty `staff_branches`. Existing non-owner accounts lose access to other branches at deploy; this is listed in the review |

| ID | Suite | Expected |
|---|---|---|
| SA-4-01 | rbac | Cashier with home branch A: switch to B → 403; working branch stays A |
| SA-4-02 | rbac | Administrator with home A and assigned B: can switch to B, not to C |
| SA-4-03 | rbac | Owner: can switch to any active branch |
| SA-4-04 | branches | Cashier's switcher does not render with 2+ branches |
| SA-4-05 | rbac | A stale session selection of a no-longer-reachable branch resolves to home |
| SA-4-06 | rbac | Assignments are audited and replaced wholesale on edit |

### 8.2 DV-5 Takeout per branch

| Topic | Decision |
|---|---|
| Branch code | `branches.public_code`: unique, lowercase, editable on the branch form (WQ-4) |
| Entry | `/takeout/b/{code}` stores the takeout branch in the phone session. `/takeout` without a code keeps using the default branch |
| Scope | Menu, cart, placement, pickup numbers and status lookup use the takeout branch |
| Inactive | An inactive branch's code → a "not available" page; no ordering |

| ID | Suite | Expected |
|---|---|---|
| SA-5-01 | branches | `/takeout/b/b2` shows branch 2's menu only |
| SA-5-02 | branches | An order placed there has `branch_id = 2` and pickup number `T-001` from branch 2's own sequence |
| SA-5-03 | branches | `/takeout` still shows the default branch (existing links keep working) |
| SA-5-04 | branches | Status lookup with a branch-2 pickup number while on branch 1 → not found |
| SA-5-05 | branches | Inactive branch code → not-available page, no cart |
| SA-5-06 | branches | "Table 1" can be created in branch 2 while branch 1 has "Table 1"; a duplicate inside one branch is still refused. Needs a migration: drop the global `dining_tables.label` unique constraint, add `UNIQUE (branch_id, label)` |

---

## 9. Phase 6 — DV-6 Day end

| Topic | Decision |
|---|---|
| Rollover task | The supervised slot freed by the prepay sweeper becomes a **day rollover** task (every 5 min, per branch, idempotent) |
| Staff calls | Calls created before the current business date's start are auto-resolved (resolver NULL, audit `call.expire`) |
| Empty sessions | Open sessions with **no orders** that were opened before the current business date are closed |
| Sessions with orders | Never closed automatically (WQ-5). The closing screen lists them with balances; Z-close needs the confirmation tick "I have checked the open bills" while any exist |
| Carts | Takeout and register-draft cart lines older than the business date are purged; empty held drafts are removed |

| ID | Suite | Expected |
|---|---|---|
| SA-6-01 | register | Z-close with an open session that has orders, without the tick → refused, listing that session and its balance |
| SA-6-02 | register | The same Z-close with the tick → succeeds; `open_sessions` recorded on the close row |
| SA-6-03 | dine_in | An empty session opened yesterday is closed after rollover; a new scan opens a fresh one |
| SA-6-04 | dine_in | A session with unpaid orders from yesterday stays open and is still billable |
| SA-6-05 | dashboard | Yesterday's staff call no longer shows after rollover; audit row `call.expire` |
| SA-6-06 | (gate) | Running the rollover twice changes nothing the second time |

---

## 10. Phase 7 — Low-priority fixes

| DV | Change | ID | Expected |
|---|---|---|---|
| DV-7 | Two fixed status sets through the catalogues (spec §6.2) | SA-7-01 | Board, dashboard and KDS say Placed / Cooking / Ready / Served / Picked up (EN) and 注文済 / 調理中 / 受取可 / 提供済 / 受取済 (JA). Customer pages use the customer set, and a voided order shows Cancelled / キャンセル. The `DASH-03` assertion is updated from "Pending" to "Placed" |
| DV-8 | Tab counts from count queries | SA-8-01 | With 25 orders and a page size of 20, tab counts show 25, not 20 |
| DV-9 | Failed-job resolution | SA-9-01 | A failed job disappears from the panel after a successful reprint |
| | | SA-9-02 | "Dismiss" with a reason removes it and writes an audit row; without a reason → refused |
| | | SA-9-03 | Today's failures are listed first |
| DV-10 | Hold refuses empty | SA-10-01 | Hold on an empty draft → refused, no draft row |
| DV-11 | Quick-cash keys add | SA-11-01 | ¥1,000 tapped twice then ¥5,000 → tendered ¥7,000; "Exact" sets due; "Clear" → 0 |
| DV-12 | Natural sort | SA-12-01 | Table-2 sorts before Table-10 wherever tables are listed by label (floor order still wins on billing) |
| DV-13 | "Bill started" label | SA-13-01 | Staff start → tile and detail say "Bill started" (EN) / 会計開始 (JA); a guest request still says "Bill requested" |
| DV-14 | Staff list pagination | SA-14-01 | 60 accounts at a page size of 20 → 3 pages, filters preserved |
| DV-16 | i18n sweep | SA-16-01 | In JA mode, none of the strings listed in the usage hunt's D-8 render in English; `test_i18n` gains one check per screen swept |
| DV-17 | Source hygiene | SA-17-01 | No outside product names in `app/`, `views/`, `scripts/`, `tools/` or `docs/`, except in migrations (cannot change) |

**Page-level gaps (from `docs/pages/README.md` §7.1)** — built in Phase 7:

| PD | Change | ID | Expected |
|---|---|---|---|
| PD-1 | Frozen state on the menu | SA-PD-01 | With the bill frozen, C-05 shows the frozen banner and no add buttons |
| PD-5 | Home empty state | SA-PD-02 | An account with no keys sees "No areas have been granted to your account. Ask a manager." |
| PD-8 | Takeout button label | SA-19-05 | Replaced by DV-19 (Phase 4): Pay at pickup / Pay now |
| PD-11 | Delete on held receipts | SA-PD-04 | Delete on S-10 removes the draft after a confirm; audited |
| PD-14 | Paying-at-register tile | SA-PD-05 | After a guest taps Pay at the register, the tile shows "Paying at register" / レジ支払い within 30 s |
| PD-16 | Z confirm pattern | SA-PD-06 | The Z-close confirm uses the shared confirm pattern; `lint_templates.py` finds no inline confirm |
| PD-23 | Bilingual QR guidance | SA-PD-07 | The QR sheet prints the Japanese and English scan lines |
| PD-24 | Per-branch table labels | SA-5-06 | (Phase 5) |
| PD-26 | Business-day warning | SA-PD-08 | The shop profile shows the warning beside the changeover field |
| PD-27 | One slug rule | SA-PD-09 | `ab` is refused; `abc` is accepted; a 61-character slug is refused; the message matches the rule |
| PD-31 | Bill-discount total row | SA-PD-10 | The item and category reports show a bill-discount row, and Σ item net − bill discounts = Net sales on S-34 |
| PD-33 | Language on the staff form | SA-PD-11 | Setting JA on another account's form makes their next sign-in Japanese |

---

## 11. Reconciliation suite (M5)

A new suite, `scripts/test_reconcile.sh`. It builds one
fixture business date on a fixture branch and checks that
three views agree to the yen.

**Fixture day "RC"**

| # | Event |
|---|---|
| 1 | Dine-in table A: reduced items + a beer; bill requested; 10% bill discount; paid part cash, part card |
| 2 | Dine-in table B: two rounds; ¥500 yen discount; paid cash; then a partial item return |
| 3 | Dine-in table C: one served order comped, the rest paid by card |
| 4 | Takeout (phone): reduced items, paid cash at pickup |
| 5 | Takeout (register): eat-in toggled line + custom item, paid card |
| 6 | Takeout order voided after payment |
| 7 | Cash in ¥1,000, cash out ¥300, float ¥20,000 |

**Checks**

| ID | Expected |
|---|---|
| RC-01 | Σ receipt totals − refunds = Day report net sales = closing net sales |
| RC-02 | For each rate: Σ receipt `B_r` and `T_r` = report base and tax = closing base and tax |
| RC-03 | Discounts on the Day report = Σ receipt discounts |
| RC-04 | Payments by method (cash, card) match the closing |
| RC-05 | Expected drawer = 20,000 + cash sales + 1,000 − 300 − cash refunds |
| RC-06 | The closing's frozen figures after the Z-close equal RC-01…RC-05 |
| RC-07 | No money write is accepted on the date after the Z-close |

Phases 2, 3 and 4 each run this suite before review.

---

## 12. Outcome record

Filled in as each phase completes.

| Phase | Date | Baseline suites | Result | Suite counts after | Commit | Notes |
|---|---|---|---|---|---|---|
| Owner questions WQ-1…WQ-5 | 2026-12-05 | — | All recommendations accepted | — | — | Same price for eat-in and takeout (WQ-1) |
| 1 — DV-18 | | | | | | |
| 2 — DV-2 | | | | | | |
| 3 — DV-1 | | | | | | |
| 4 — DV-3, DV-19 | | | | | | |
| 5 — DV-4, DV-5 | | | | | | |
| 6 — DV-6 | | | | | | |
| 7 — Low priority | | | | | | |
