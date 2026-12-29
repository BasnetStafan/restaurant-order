# Workbook — Spec alignment (DV-1 … DV-18)

| | |
|---|---|
| **Purpose** | Bring the build in line with `docs/RESTAURANT_ORDER_SPEC.md` rev 2.0 |
| **Scope** | Every open deviation in spec §15: DV-1…DV-14, DV-16…DV-19 (DV-15 withdrawn), plus the page-level gaps in `docs/pages/README.md` §7.1 |
| **Opened** | 2026-12-05 |
| **Baseline** | HEAD `6123489` plus the uncommitted U-1…U-18 admin fixes |
| **Status** | Phases 1 and 2 committed (a36f10c, 40810ea). Phases 3 and 4 (with Part B) built 2026-12-06, awaiting owner review (§12.1). Detailed design (詳細設計) written for Phases 2, 3 and 4 (§5.3, §6.3, §7.3), decisions DQ-3-1 and DQ-4-1 resolved 2026-12-06 (approved as recommended). Owner questions WQ-1…WQ-5 answered 2026-12-05 (all as recommended) |

---

## Contents

1. [How this workbook runs](#1-how-this-workbook-runs)
2. [Owner questions](#2-owner-questions)
3. [Pre-flight (every phase)](#3-pre-flight-every-phase)
4. [Phase 1 — DV-18 Remove online payment](#4-phase-1--dv-18-remove-online-payment)
5. [Phase 2 — DV-2 Tax class](#5-phase-2--dv-2-tax-class)
6. [Phase 3 — DV-1 Bill discounts in reports](#6-phase-3--dv-1-bill-discounts-in-reports)
7. [Phase 4 — DV-3 Comps, DV-19 Pay now, DV-20 Split](#7-phase-4--dv-3-comps)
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
| SA-18-07 | billing | Split payment at the counter: ¥1,300 bill, cash ¥500 then card ¥800 → session closes, one receipt, drawer kick queued (cash was paid). **Expected failure until DV-20 (Phase 4)**: the counter has no amount field |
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
| SA-2-09 | takeout | Takeout receipt with a reduced item shows ※ and the 8% group. **Receipt half moves to Phase 4**: a takeout order has no receipt until DV-19 builds the order receipt. Phase 2 checks the takeout cart's 8% group, and the ※ marker on an 8% line via TX-06 |
| SA-2-10 | menu | Item form saves the tax class; the `tax_class` value round-trips through CSV export and import; an import of the old `tax_rate` column maps 8 → reduced, 10 → standard |
| SA-2-11 | tamper | A posted `tax_rate` or out-of-range `tax_class` on any item or cart form is refused or ignored; the server always computes the rate |
| SA-2-12 | reconcile | RC day (§11) reconciles with mixed modes. **Moved to Phase 3**: the reconciliation suite does not exist yet, and its fixture day needs DV-1, DV-3 and DV-20 |

### 5.3 Detailed design (詳細設計)

Written 2026-12-06 from the current code, for owner review
before any Phase 2 code. Prices never move; only the tax
contained in a price changes.

**Current state (verified in code and data)**

| Where | Today |
|---|---|
| `menu_items.tax_rate` | 8 or 10, NOT NULL. Branch 1: 41 at 8, 2 at 10 |
| `cart_lines.tax_kind` | `eat_in` / `takeout` / NULL. Only the register's toggle writes it; every phone line is NULL |
| `cart_lines.custom_tax_rate` | 8 or 10, register custom lines only |
| Rate rule | `CartLineWithOptions::effective_tax_rate()`: 8 becomes 10 only when `tax_kind = 'eat_in'`. A NULL kind keeps the registered rate, so **every phone dine-in line of a reduced item is taxed at 8%** (56 historical dine-in lines are at 8%) |
| Register slip label | `counter_entry.rs` maps a NULL kind with rate 8 to "takeout", so an eat-in table line prints "Takeout" |
| `order_items.tax_rate` | The effective rate, already snapshotted. Reports, closing, receipts and refunds all read this column, so they need no change |
| `models/tax.rs` | `TaxClass`, `ClassRate`, `TaxBreakdown`, `TaxRate` exist but no table backs them and no code uses them. Left alone (not part of this change) |

**Migration `…045_tax_class.sql`** (additive; no column is dropped)

```sql
ALTER TABLE menu_items ADD COLUMN tax_class TEXT;
UPDATE menu_items SET tax_class = CASE tax_rate WHEN 8 THEN 'reduced' ELSE 'standard' END;
ALTER TABLE menu_items ALTER COLUMN tax_class SET NOT NULL,
  ADD CONSTRAINT menu_items_tax_class_check CHECK (tax_class IN ('standard','reduced'));
ALTER TABLE cart_lines ADD COLUMN custom_tax_class TEXT
  CHECK (custom_tax_class IN ('standard','reduced'));
UPDATE cart_lines SET custom_tax_class = CASE custom_tax_rate WHEN 8 THEN 'reduced' ELSE 'standard' END
 WHERE custom_tax_rate IS NOT NULL;
```

`menu_items.tax_rate` and `cart_lines.custom_tax_rate` stay
NOT NULL / nullable as today and are **written alongside**
the class (reduced → 8, standard → 10) until a later
reviewed migration drops them. Nothing reads them after
this phase.

**One rule, one place**

```rust
// models/tax.rs
pub fn effective_rate(class: &str, mode: &str) -> i32 {
    match (class, mode) {
        ("reduced", "takeout") => 8,
        _ => 10, // standard always; reduced eaten in
    }
}
```

The cart query resolves the mode in SQL, so no caller can
forget it:

| Column read by `cart_repository::list_lines` | Value |
|---|---|
| `tax_class` | `COALESCE(mi.tax_class, cl.custom_tax_class, 'standard')` |
| `mode` | `COALESCE(cl.tax_kind, CASE WHEN cl.table_session_id IS NOT NULL THEN 'eat_in' ELSE 'takeout' END)` |

A table session's cart (the phone **and** the register on
a table) defaults to eat-in. A phone takeout cart
(`cart_key`) and a register draft (`draft_id`) default to
takeout. The register toggle still overrides per line.
`effective_tax_rate()` becomes
`effective_rate(&tax_class, &mode)`, and its seven
callers are unchanged.

**Placement** (`ordering_service`, both paths): write
`order_items.tax_kind = mode` on every line, so it is never
NULL again, and `tax_rate = effective_rate(...)` as now.

**Screens and files that change**

| Place | Change |
|---|---|
| Item form (`item_form.html`) | The rate select becomes a class select: "Standard (10%)" / "Reduced-eligible (8% takeout, 10% eat-in)" (EN+JA catalogue keys) |
| Items list pill, quick-add row | Show the class ("Reduced" / "Standard"), not a rate |
| Register custom item | Same class select. The server validates against the two codes; anything else is refused |
| Register slip label | Shows `mode`, so the wrong "Takeout" goes away |
| Customer item pages | `tax_note(effective_rate(class, page mode))`: dine-in shows 10%, takeout shows 8% for the same curry |
| CSV (`menu_bulk.rs`, column 9) | Export writes `standard` / `reduced`. Import accepts `standard`, `reduced`, `8`, `10` |
| Receipts, reports, closing, refunds | No change (they read `order_items.tax_rate`) |

**Worked example** (WQ-1, ¥1,100 reduced curry,
floor rounding): eaten in, the tax is 1,100 × 10 / 110 =
¥100 and the net is ¥1,000; taken out, 1,100 × 8 / 108 =
81.48, so ¥81 and a net of ¥1,019. A dine-in bill with the
curry plus a ¥660 beer has one 10% group of ¥1,760 with
¥160 tax, and no ※ line (SA-2-08).

**Deploy and rollback**

1. Z-close the day, check there are no open sessions, then
   `pg_dump` (proven by restore).
2. Deploy. Check SA-2-01 in SQL before opening.
3. Rollback: the previous binary refuses to start on a
   database that has a migration it does not know (sqlx
   checks the applied list). So rollback means restoring
   the step-1 dump, which loses nothing if it happens
   before opening. After opening, the fix is a forward fix,
   never a restore.

**Risks**

| Risk | Control |
|---|---|
| Existing suites assert 8% on dine-in lines | Each changed assertion is listed in §12 with its old and new value. None may change a total, only a tax figure |
| A phone dine-in cart open at deploy | Its displayed tax moves to 10% and its price is unchanged. Nothing has been placed, so M3 holds |
| Net revenue per dine-in reduced item drops (¥1,019 → ¥1,000 on ¥1,100) | Accepted in WQ-1 |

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
| Order total | ~~`orders.total_yen` for a dine-in order becomes net of its share~~ — superseded by DQ-3-1 (§6.3): `orders.total_yen` is left as it is (a display figure; for takeout it is the amount due at pickup). Readers never derive net sales from it. `orders.bill_discount_yen` holds the order's total share |
| Unlock | Deletes the session's shares and resets `orders.bill_discount_yen`, in the same transaction |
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

### 6.3 Detailed design (詳細設計)

**Current state (verified)**

| Where | Today |
|---|---|
| Session discount | `table_sessions.bill_discount_kind/value/yen/label`. `frozen_total_yen` and `frozen_tax_json` hold the receipt's figures |
| Takeout discount | `orders.bill_discount_*`; `orders.total_yen` is already net |
| Dine-in orders | `orders.total_yen` is gross and `bill_discount_yen` is 0, so reports and the closing never see the session discount (DV-1) |
| Split per rate | `billing_service::distribute_bill_discount` (percent: floor per rate; yen: largest remainder, ties → higher rate) |
| Readers of `orders.total_yen` | `report_repository` (×2), `register_repository`, `dashboard_repository`, `order_repository::total_for_session_in_tx`, the billing list filter, and order-list display |

**DQ-3-1 — resolved 2026-12-06: approved as recommended.**
§6.1 says a dine-in order's `total_yen` becomes net of its
share. Tracing the readers shows this is risky:

- `total_for_session_in_tx` feeds the live bill total, and
  the bill subtracts the session discount on top of it, so
  it would be discounted twice.
- Rolling back to the previous binary would also discount
  twice.

**Recommended instead:** leave `orders.total_yen` as it is
and make readers compute the net per rate from the lines
and the shares:

`net_r = Σ order_items.line_total_yen (rate r) − Σ order_discount_shares.discount_yen (rate r)`

This works the same for dine-in and takeout. Takeout
shares are written at placement, so takeout readers also
move to the shares. `orders.total_yen` stays a display
figure.

**Table** (new migration)

```sql
CREATE TABLE order_discount_shares (
  order_id     BIGINT  NOT NULL REFERENCES orders(id),
  tax_rate     INTEGER NOT NULL CHECK (tax_rate IN (8, 10)),
  discount_yen BIGINT  NOT NULL CHECK (discount_yen > 0),
  PRIMARY KEY (order_id, tax_rate)
);
```

**Split algorithm** (pure function
`discount_shares::split`, unit-tested):

1. `distribute_bill_discount` gives `D_r` per rate, exactly
   as on the receipt. It is unchanged.
2. For each rate, split `D_r` across the session's live
   orders in proportion to `S_{o,r}` (each order's line
   total at that rate). Each order gets
   `floor(D_r × S_{o,r} / S_r)`. The leftover yen go one at
   a time to the largest remainders, ties going to the
   **lower order id**.
3. Σ over orders = `D_r` exactly. Σ over rates = the
   receipt's discount.

**Worked examples**

| Case | Input | Shares |
|---|---|---|
| SA-1-01 | 8% orders ¥690 + ¥500, 10% off | D₈ = floor(1,190 × 10 / 100) = 119. Shares 119 × 690 / 1,190 = **69**, 119 × 500 / 1,190 = **50** (sum 119). Base 1,071, tax floor(1,071 × 8 / 108) = **¥79**, which matches the receipt |
| SA-1-02 | ¥500 off. Order A: 8% ¥1,000 + 10% ¥600. Order B: 8% ¥400 | D₈ = 500 × 1,400 / 2,000 = 350, D₁₀ = 150. A₈ = 350 × 1,000 / 1,400 = **250**, B₈ = **100**, A₁₀ = **150** (sum 500) |
| SA-1-03 | ¥100 off, one rate, orders ¥333 / ¥333 / ¥334 | Floors 33 / 33 / 33 = 99, leftover 1. Remainders 300 / 300 / 400 (per 1,000): the ¥334 order gets it → **33 / 33 / 34** |

**Transaction order** (every writer, one transaction):

1. `SELECT … FROM table_sessions WHERE id = $1 FOR UPDATE`.
2. Load the live orders' lines (not cancelled or voided).
3. Compute `D_r` and the shares.
4. `DELETE FROM order_discount_shares WHERE order_id = ANY(session's orders)`.
5. `INSERT` the new shares (zero shares are not written).
6. `UPDATE orders SET bill_discount_yen = <order's share sum>`
   (an informational copy).
7. Write `frozen_total_yen` / `frozen_tax_json` as today.
8. Commit.

The writers are `request_bill`,
`set_session_bill_discount`, the staff bill start, the
Phase 4 comp and takeout placement. `unlock_bill` runs
steps 1, 4 and 6 (resetting to 0).

**Readers** (the same SQL shape everywhere): the Day /
range / category reports, the closing (its own re-split in
`register_service` is removed) and the dashboard.

- Net is `net_r` above.
- Tax is the **sum of the receipts' `T_r`**:
  - dine-in: from `frozen_tax_json` of the session's
    closing freeze;
  - takeout: computed once per order from `net_r` with the
    configured rounding, which is the receipt's own rule.

**History and rollback**

- Z-closed dates are not touched (WQ-3).
- For the other dates, a one-off script writes shares for
  closed sessions that have a discount. It prints a dry run
  first, and its output goes in §12.
- Rollback: the new table is ignored by the previous
  binary, which returns to the DV-1 figures. No row is
  corrupted. Because sqlx refuses unknown migrations, the
  actual rollback is again a dump restore before opening.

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

### 7.2 DV-20 Counter split payment

| Topic | Decision |
|---|---|
| Form | The counter payment panel (S-12) gains **Amount**, defaulting to the remaining balance. Cash shows the change against the amount, not the bill |
| Rule | 1 ≤ amount ≤ remaining. Cash: tendered ≥ amount. Each part is one captured `payments` row |
| Close | The session closes, with its receipt, in the transaction where captured payments reach the frozen total; a drawer kick is queued when any part was cash |
| Unlock | Refused once any payment exists (SA-18-09) |
| Permission | `billing`, as today |

| ID | Suite | Expected |
|---|---|---|
| SA-20-01 | billing | = SA-18-07: ¥1,300 bill, cash ¥500 (tendered ¥1,000, change ¥500), then card ¥800 → closed once, one receipt, drawer kick on the cash part (DQ-4-1) |
| SA-20-02 | billing | After a ¥500 part, the bill shows ¥800 remaining and stays `bill_requested`; no receipt yet |
| SA-20-03 | tamper | Amounts 0, −1, 801 (over the remaining), `abc` and an overflow → refused, nothing recorded |
| SA-20-04 | billing | Unlock after a ¥500 part → refused |
| SA-20-05 | reconcile | The RC day's split bill reconciles: cash part in the drawer formula, card part in card sales |

### 7.3 Detailed design (詳細設計): DV-19 and DV-20

**DV-19 Pay now: current state.** `counter_entry::place` →
`ordering_service::place_takeout_order_for_owner` already
runs one transaction: stock, order, lines, kitchen print
jobs and commit. The pickup payment
(`orders.rs`, "Mark picked up") inserts a captured row with
`payment_repository::insert_captured_counter_for_order` in
its own transaction. It queued no receipt and no drawer
kick when this was written; since 2026-12-29 (rule CF-D6,
`WORKBOOK_CAMPAIGN_FIXES.md`) it queues both, the drawer for
cash only.

**DV-19 change**

| Step (inside the existing placement transaction) | Detail |
|---|---|
| 1 | New parameter `tender: Option<CounterTender { method, tendered_yen }>`. `None` = Pay at pickup, unchanged |
| 2 | After the lines are inserted, the server's own `total` is the amount; the form never sends one (SA-19-07) |
| 3 | Cash: `tendered ≥ total`, otherwise roll back and keep the slip with a catalogue error. Card: tendered ignored, change 0 |
| 4 | `insert_captured_counter_for_order(tx, order_id, method, total, tendered, change)` |
| 5 | Print jobs in the same transaction: kitchen tickets (as today), `receipt` for the order, and `drawer` when cash |
| 6 | Commit. Any error before this (sold out, stock, short cash) leaves **no order and no payment** (SA-19-03) |

Follow-ons:

- **Receipt.** `render_receipt_job` today renders a
  session. A receipt job with `order_id` set and no session
  needs an order-level renderer, built from the same
  lines/tax rows as the takeout bill. This is new code.
- **Hand-over.** "Mark picked up" checks for a captured
  payment on the order. If one exists it moves to
  `picked_up` with no payment step, and the
  `needs_pickup_payment` flag becomes false (SA-19-04).
- **Permission.** `order_update`, the same as placing.

**DV-20 split payment: current state.**
`record_counter_payment` locks the session, computes
`uncovered = frozen total − captured`, records exactly
that, and closes the session. There is no amount field.

**DV-20 change**

| Step (one transaction, session row `FOR UPDATE`) | Detail |
|---|---|
| 1 | Form gains `amount_yen`, pre-filled with the remaining balance. An empty value means the remaining balance |
| 2 | Recompute `remaining = total − captured` under the lock. Refuse `amount < 1` or `amount > remaining` ("The balance changed: ¥X remains"), so concurrent cashiers cannot over-collect |
| 3 | Cash: `tendered ≥ amount`; change = tendered − amount |
| 4 | Insert one captured row for `amount` |
| 5 | If `captured + amount = total`: close the session and queue the receipt (today's code). Otherwise the session stays `bill_requested` and `CounterOutcome.session_closed = false` (the field already exists) |
| 6 | Queue a `drawer` job for every cash part (the drawer must open to take the cash) |

**DQ-4-1 — resolved 2026-12-06: approved as recommended.**
The drawer opens on **each** cash part, not only once at
close; a card part queues no drawer job. SA-20-01 is
worded with that rule.

**Unaffected.** Unlock is already refused once any payment
exists. A discount change after the first part is refused
by the existing "payment has been made" guard.

**Worked example (SA-20-01).**

1. Bill ¥1,300.
2. Cash part: amount ¥500, tendered ¥1,000. Change ¥500,
   drawer opens, remaining ¥800, still `bill_requested`.
3. Card part: amount ¥800. Remaining ¥0, so the session
   closes and one receipt is queued showing both payments.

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

### 8.3 Detailed design (詳細設計): DV-4 and DV-5

**Owner decisions (2026-12-07):** the Phase 5 migration sets account
id 1 (the install account, born Super Administrator, now stored as
Custom) back to `super_admin`; no other account's role changes.

**Migrations**

| No. | Change |
|---|---|
| 49 `staff_branches` | `staff_branches (staff_id → staff, branch_id → branches, PRIMARY KEY (staff_id, branch_id))`, empty. `UPDATE staff SET role = 'super_admin' WHERE id = 1 AND role IS NULL` |
| 50 `branch_public_code` | `branches.public_code TEXT`, backfilled `'b' \|\| id`, then `NOT NULL`, `UNIQUE`, `CHECK (public_code ~ '^[a-z0-9][a-z0-9-]{0,31}$')`. `dining_tables`: drop `dining_tables_label_key`, add `UNIQUE (branch_id, label)`. New `takeout_carts (cart_key TEXT PRIMARY KEY, branch_id → branches, created_at)` |

**DV-4: reach**

| Part | Design |
|---|---|
| Reach | One function, `branch_reach(staff, assigned)`. Owner and Super Administrator get `All`. Administrator gets `Listed(home + assigned)`. Everyone else, Custom included, gets `Listed(home)`. Assigned branches are read per request (like permissions), so an edit applies on the next page load |
| Working branch | `session::working_branch` uses the stored selection only when it is inside the reach; otherwise it uses home. The existing "inactive falls back to default" rule is unchanged. This replaces the Branch Manager special case, which becomes Listed(home) |
| Switcher | `branch_context` lists active branches inside the reach. It already hides itself with one entry |
| Switch | Active branch inside the reach → stored. Active branch outside the reach → 403 page and audit row `branch.switch_refused` (detail = branch id). Unknown, inactive or garbage id → ignored as today |
| Account form | "Additional branches" fieldset: one checkbox per active branch other than home (`extra_branch_<id>`), shown when the role select is Administrator (admin.js toggles it; without JS it always shows). The server stores assignments only for Administrator and clears them for any other role. Saved in the account transaction, replaced wholesale; the audit detail adds "branches updated" when the set changes |
| Text | Fieldset label and hint in the EN/JA catalogue |

**DV-5: takeout per branch**

| Part | Design |
|---|---|
| Code | Branch form field "Takeout code", lowercase letters, digits and `-`, 1–32. Blank on create → `b<id>`. Duplicate or bad format → field error. The edit page shows the link `/takeout/b/<code>` |
| Entry | `GET /takeout/b/{code}`: an active branch is stored as the phone session's takeout branch, then a redirect to `/takeout`. An unknown or inactive code gets a not-available page (404), and no session or cart change |
| Resolution | The takeout branch is the session's stored branch when active, else the default branch (a stale inactive one is cleared). So `/takeout` in a fresh session is the default branch; a phone that came in by a code stays on that branch until it opens another code |
| Cart | `takeout_carts` maps each phone cart key to its branch. When the session's takeout branch differs from its cart's branch, a new cart key is issued and the old cart's lines are deleted (another branch's items cannot be ordered). The ordering service reads a key's branch from the map (missing → default, as today) |
| Scope | Menu, item page, add, cart, checkout (placement and pickup number come from the cart's branch), status lookup, phone history and reorder (an order from another branch → back to the menu) |
| Menu | When the session came in by a code, the menu shows the branch name ("Ordering from …", EN/JA catalogue) |
| Not changed | The customer footer and shop name still come from the default branch's profile |
| Tables | `tables_admin` duplicate-label check becomes per branch |

**Added checks**

| ID | Suite | Expected |
|---|---|---|
| SA-4-07 | rbac | A refused switch writes audit row `branch.switch_refused` |
| SA-4-08 | rbac | Account id 1 has role `super_admin` after the migration |
| SA-5-07 | branches | Branch code: blank on create → `b<id>`; bad format and duplicate refused with a field error |
| SA-5-08 | branches | Switching takeout branch by code empties the old cart; the new cart only takes the new branch's items |
| SA-5-09 | branches | Reorder of a branch-2 order while on branch 1 does not add lines |

**Suite updates (test-only):** `test_branches.sh` BR-08 manager becomes
an Administrator with the annex assigned (Custom can no longer switch).
`make_register_admin` takes an optional home branch; `test_reconcile.sh`
uses it instead of switching its manager. `test_tamper.sh` TM-U13
expects the refused switch to answer 403 (the create still lands in the
annex).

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

### 9.1 Detailed design (詳細設計): DV-6

**Day start.** Each branch's current business date starts at its
cutoff (`shop_profile.business_day_start`, midnight when absent):
`(business date + cutoff) AT TIME ZONE 'Asia/Tokyo'`. The business
date is the one `business_date_sql` already computes, so the rollover
and the reports cannot disagree about which day a row belongs to.

**The rollover pass** is `services::day_rollover::run_pass`. It runs
in one transaction, over every branch, in this order:

1. **Empty sessions.** A session is closed (`status = 'closed'`,
   `closed_at = now()`) only when all of these hold:
   - it is live (`open` or `bill_requested`);
   - it was opened before its branch's day start;
   - it has no live order (cancelled and voided orders do not count);
   - it has no payment row;
   - it shows no activity since the day start: no cart line touched
     and no staff call made since then. A guest still at the table
     after the cutoff keeps the session.

   The closed session's unsent cart lines are deleted.
2. **Staff calls.** Every unresolved call made before its branch's day
   start is resolved with `resolved_at = now()`. `staff_calls` has no
   resolver column, so nothing records a person. Each call gets an
   audit row `call.expire` (staff NULL, target `staff_call`).
3. **Takeout carts.** A cart key is purged when its newest line was
   last touched before the day start of the cart's branch. That branch
   comes from `takeout_carts`, or is the default branch for an older
   key. The whole cart goes together, never half of it.
   `takeout_carts` rows with no lines that were created before the day
   start are deleted.
4. **Held drafts.** A draft is removed, with its lines (cascade), when
   neither the draft nor any of its lines was touched since its
   branch's day start. A held receipt is never money: payment happens
   only at placement.
5. One audit row `day.rollover` (staff NULL) with the counts, written
   only when anything changed.

Every step selects only rows that are still stale, so a second pass
finds nothing and writes nothing (SA-6-06).

**Schedule.** The server supervises a `day rollover` task: one pass at
boot, then every 5 minutes, in the slot the removed prepay sweeper
left. A failed pass is logged and retried at the next tick.

**The command.** `scripts/day_rollover.sh` runs one pass now and
prints the counts. With `--dry-run` it rolls the transaction back.
The suites use it instead of waiting for the timer. Before the task
first runs on the dev DB, a dry run records what it would do (§12).

**Z-close confirmation** (SA-6-01, SA-6-02):
- An **open bill** is a live session with at least one live order.
- The closing page lists the branch's open bills: table, opened at,
  total and balance (`compute_bill`). Below the list is a
  checkbox, "I have checked the open bills" (`open_bills_checked`),
  shown only while open bills exist.
- `record_close` refuses while open bills exist and the box is
  unticked. Nothing is stored, and the page shows the refusal with
  the list.
- With the box ticked, the close goes through as before, and
  `open_sessions` on the row records the live sessions.
- The X-check is never blocked. The box is not `required` in the HTML,
  because it shares a form with the check button; the server enforces
  it.
- New closing-page text (the intro sentence, the list, the box and
  the refusal) comes from the staff text catalogue, EN and JA.
- The page's other English strings predate this phase (DV-16) and are
  left as they are.

**Not changed:** sessions with orders are never closed automatically
(WQ-5). Money, the reports and the drawer are untouched.

**Suites:**
- SA-6-01 and SA-6-02 run in `test_branches.sh`, on the annex at its
  BR-08 Z-close (a fixture branch, so the close is repeatable), rather
  than on branch 1.
- RG-03 (register) ticks the box, since branch 1 always has open
  bills.
- SA-6-03, SA-6-04 and SA-6-07 run in `test_dine_in.sh`.
- SA-6-05 runs in `test_dashboard.sh`.
- SA-6-06 and SA-6-08 run in `test_takeout.sh`.

Rows are made stale by moving their timestamps back two days.

| ID | Suite | Expected |
|---|---|---|
| SA-6-07 | dine_in | An empty session opened yesterday but with a cart line touched today stays open |
| SA-6-08 | takeout | A takeout cart last touched yesterday is purged with its `takeout_carts` row; one touched today is kept |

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
| 1 — DV-18 | 2026-12-06 | Gate green except `cargo audit` (cookie, url advisories, pre-existing). Backup `restaurant_order-20261205-224404.sql`, proven | All SA-18 checks pass except SA-18-07 (expected, DV-20). Browser: 45 shots, 390/768/1440 × EN/JA, no horizontal scroll | billing 33 (1 expected fail), takeout 32, tamper 98, register 27, kitchen 22, dashboard 53, stock 29; unchanged: dine_in 57, rbac 136, i18n 11 | — (awaiting review) | Found DV-20 (no counter split) and DV-21 (QR holds a relative link). Retired QA probes moved to `~/backups/restaurant-order/retired-komoju-qa/` |
| 2 — DV-2 | 2026-12-06 | Phase 1 tree. Backup `restaurant_order-20261206-091321.sql`, proven | SA-2-01…08, 10, 11 pass; SA-2-09 cart half passes (receipt half → Phase 4); SA-2-12 → Phase 3. Browser: 48 shots, 390/768/1440 × EN/JA, no horizontal scroll | dine_in 61 (DI-26 fails: needs more than 20 tables, see note), takeout 35, register 25 (RG-03 skipped: date already closed today), menu 40, tamper 101, tax 7, billing 33 (SA-18-07 expected), counter_entry 25, printing 23, dashboard 53, kitchen 22, stock 29, reskin 45, rbac 136, i18n 11, branches 37, locking 14, options 19, printer_settings 11, cms 21 | — (awaiting review) | Expectations changed by DV-2, each hand-computed: RG-04, RG-05, RG-08, CE-10, P-30, TX-01…08. "As registered" renamed "Order default" (PD-10). DI-26 depends on data, not on this change |
| 3 — DV-1 | 2026-12-06 | Phase 2 commit 40810ea. Backup `restaurant_order-20261206-095217.sql`, proven by a scratch restore | All SA-1 checks pass except the second half of SA-1-09 (DV-22, pre-existing, owner decision). Z-closed dates 2026-12-02…05: closing pages byte-identical before and after, Day report figures identical (SA-1-10, WQ-3). History script: 0 takeout orders, 0 sessions to write; 4 sessions skipped as Z-closed (#4421, #4424, #5784, #6526) | see §12.1 | — (awaiting review; brief: do not commit) | Migration 46. `orders.total_yen` untouched (DQ-3-1): dine-in gross, takeout the amount due, as before |
| 4 — DV-3, DV-19, DV-20 | 2026-12-06 | Same tree as Phase 3 | All SA-3, SA-19 and SA-20 checks pass. SA-18-07 (= SA-20-01) now passes. Browser proof: §12.1 | see §12.1 | — (awaiting review) | DQ-4-1 as recommended: a drawer job per cash part, none for a card part |
| 5 — DV-4, DV-5 | 2026-12-07 | Commit 5d9ccf9. Backup `restaurant_order-20261207-135244.sql`, proven by a scratch restore | All SA-4 and SA-5 checks pass. Browser: 36 checks, 36 shots, 390/768/1440 × EN/JA, no horizontal scroll | see §12.3 | — (awaiting review) | Migrations 49, 50. Account 1 set to Super Admin (owner decision) |
| 6 — DV-6 | 2026-12-07 | Phase 5 commit 0c3a50d. Backup `restaurant_order-20261207-143700.sql`, proven | All SA-6 checks pass. Browser: 8 checks, 390/768/1440 × EN/JA, no horizontal scroll | see §12.4 | 52b3417 | No migration. First pass on the dev DB matched its dry run |
| 7 — Low priority | 2026-12-07 | Phase 6 commit 52b3417. Backup `restaurant_order-20261207-153058.sql`, proven | Every SA-7…SA-17 and SA-PD check passes. Browser: 63 checks, 57 shots, 390/768/1440 × EN/JA, no horizontal scroll | see §12.5 | — (awaiting review) | Migrations 51–53. DV-16 swept the D-8 list only; DV-17 keeps DB identifiers |

### 12.1 Phases 3 and 4, with Part B — results (2026-12-06)

**Migrations** (all applied to the dev DB after the proven
backup): 46 `order_discount_shares` + `register_closings.tax_rows`;
47 `dining_tables.seats` (nullable, 1–99); 48 `pickup_sequences`
(per branch and business date, seeded from the highest T-number
issued per day).

**Checks**

| ID | Suite | Result |
|---|---|---|
| SA-1-01, SA-1-02, SA-1-08 | reconcile | Pass (hand figures: shares 69/50; 250/100/150; takeout 47/53) |
| SA-1-03 | unit (`discount_shares`) | Pass (33/33/34); reconcile runs the unit tests |
| SA-1-04, SA-1-05 | billing | Pass |
| SA-1-06 | register | Pass (X-check net and tax rows = Day report) |
| SA-1-07 | dashboard | Pass on the suite branch and branch 1 |
| SA-1-09 | billing | Shares kept on void: pass. Net drop: **fails — DV-22** (drops 2 × the paid amount; pre-existing) |
| SA-1-10 | manual | Pass (byte-identical closing pages, 2026-12-02…05) |
| SA-3-01 | rbac | Pass (no Cancel control; 403; comp also 403) |
| SA-3-02…05 | billing | Pass (SA-3-05's report half: reconcile, table C) |
| SA-3-06 | stock | Pass (S-08 via the comp path; stock unchanged) |
| SA-3-07 | kitchen | Pass (cooking rejects; ready answers 403) |
| SA-19-01, 02, 03, 05 | register | Pass (plus SA-19-03b: short cash refuses the placement) |
| SA-19-04 | takeout | Pass |
| SA-19-06 | reconcile | Pass |
| SA-19-07 | tamper | Pass |
| SA-20-01, 02, 04 | billing | Pass (SA-20-02 run with a ¥300 part on ¥1,300) |
| SA-20-03 | tamper | Pass (0, −1, over the remaining, abc, overflow, 1.5) |
| SA-20-05 | reconcile | Pass |
| RC-01…RC-05 | reconcile | Pass before the void. After the void RC-01 fails by ¥690 (DV-22); RC-02 holds (tax counted once) |
| RC-06, RC-07 | reconcile | Pass. RC-07 found that Pay now could record a payment on a Z-closed date; it is now refused like a refund (new path only) |
| PB-01 (seats) | dine_in | Pass |
| PB-02 (pickup never reused) | takeout | Pass |
| RS-09B, RS-09C (quick-register blank rows) | reskin | Pass. Already built in 4cf5623; no new code |

The RC day runs on a fixture branch. The customer takeout menu
always serves the default branch, so the plan's phone order (event 4)
is taken at the register as Pay at pickup on the fixture branch.

**DV-22 (new, owner decision).** A void removes the voided orders
from sales *and* subtracts the void refund, so a same-day void
lowers net sales by twice the amount paid. The Day report and the
closing agree with each other (both do it), so the drawer is right
but net sales are understated. Per-rate tax is not affected: a void
writes no refund lines. This was already the case before this work
and is not changed here. *Later the same day: owner chose option A;
built, see §12.2.*

**Suite counts after** (each suite run on its own; Phase 2 counts in
brackets): billing 47/1 [33] (the 1 is DV-22); takeout 37/0 [35];
register 31/0 [25]; kitchen 23/0 [22]; tamper 105/0 [101]; rbac
138/0 [136]; dashboard 55/0 [53]; stock 29/0 [29]; dine_in 65/0 [61];
reconcile 21/1 (new; the 1 is DV-22); menu 40/0 [40]; reskin 45/0
[45]; i18n 11/0 [11]; branches 37/0 [37]; counter_entry 25/0 [25];
printing 23/0 [23]; locking 14/0 [14]; options 19/0 [19]; cms 21/0
[21]; tax 7/0 [7]; printer_settings 11/0 [11] (CloudPRNT simulator 38/0); staff 34/0.

**Test fixes made along the way (no product change):** kitchen
K-09/K-12 and other KDS checks now find cards by order ID. Pickup
numbers are per business date, so after many runs in one day a
fixture's T-number can match an older day's still-open showcase
order. `cleanup_fixtures.sql` now deletes `order_discount_shares`
rows with their orders.

### 12.2 DV-22 Voids in net sales — owner decision and expected results (2026-12-06)

**Decision (owner, 2026-12-06): option A, a void is a cancellation.**
The voided orders leave sales, as before. The void refund (kind
`void`) is no longer subtracted from net sales. Item returns (kind
`return`) are still subtracted. Void money stays recorded: the
payment, the refund row, the drawer's cash refunds and the voided
orders are all unchanged. The Day report and the register closing
show a separate **Voids** line (count and amount), for information
only.

Rules:
- Net sales = post-discount sales of live orders − returns of the date.
- Cash refunds (drawer term) still count every cash refund, void or return.
- Per-rate tax is unchanged (a void writes no refund lines).
- `register_closings.refunds_yen` freezes returns only from now on;
  no migration. Closings recorded before the change keep their certified
  figures. On those dates the Voids line is hidden, because their
  certified Refunds figure already includes the voids.
- The range report's Refunds column counts returns only.

| ID | Check | Expected |
|---|---|---|
| SA-22-01 | Same-day void of a paid bill, Day report | Net sales drop by exactly the paid amount (the orders leave sales); Refunds unchanged |
| SA-22-02 | Same day, Day report | Voids line shows 1 void and the paid amount; Refunds recorded does not count it |
| SA-22-03 | Same day, register closing | Net sales equal the Day report; Voids line present; Cash refunds include a cash void; expected drawer unchanged from before the change |
| SA-22-04 | Z-close after a void | Frozen refunds = returns only; net = gross − returns; the printed closing shows a 取消 line for reference |
| SA-22-05 | Return on a kept bill | Still subtracted from net and counted in Refunds |
| SA-22-06 | Closed dates 2026-12-02…05 | Closing pages and Day report headline figures unchanged |
| RC-01 after void | reconcile | Net 5021 after the T6 void (was the DV-22 failure) |
| SA-1-09 | billing | Net drop on a same-day void equals the paid amount (was the DV-22 failure; the suite's expected value is corrected to the paid amount) |

**Known limit (reported, not built):** a void made on a later business
day of a bill whose own day was already Z-closed. That day's certified
sales still include the bill, and the void now subtracts nothing on the
later day, so net sales for the period stay too high by the bill's
amount. Per-rate tax already behaved this way before the change.

**Outcome (2026-12-06, built, awaiting owner review; not committed).**
Backup `restaurant_order-20261206-185203.sql`, proven by a scratch
restore. No migration.

| ID | Result |
|---|---|
| SA-22-01/02 | Pass (reconcile): Refunds ¥400 (1 return), Voids ¥690 (1 void), net stays ¥5,021 |
| SA-22-03 | Pass (reconcile): closing net ¥5,021 = report; Voids (1) ¥690; cash refunds ¥1,090 |
| SA-22-04 | Pass (reconcile RC-06): frozen refunds ¥400, net ¥5,021, Voids still shown after Z; printed slip `取消(参考)` line covered by the unit test `closing_slip_void_line` |
| SA-22-05 | Pass (reconcile RC-01 before the void: the ¥400 return is subtracted) |
| SA-22-06 | Closed dates keep certified figures; their Voids line is hidden when their frozen refunds include voids |
| RC-01 after void | Pass |
| SA-1-09 | Pass (net drops by the paid ¥1,170) |

Suites after: billing 48/0, reconcile 24/0, register 31/0, dashboard
55/0, kitchen 23/0, tamper 105/0, stock 29/0, i18n 11/0, printing
23/0 (one earlier run failed P-30 twice: the fake printer reused a
capture file name; a clean rerun passed). check.sh: fmt, clippy, 124
+ 8 unit tests, doc pass; cargo audit shows only the two known
advisories. Browser: Day report and register closing at 768, 390 and
1440 in EN and JA, 18/18 checks, no horizontal scroll.

### 12.3 Phase 5 — DV-4 and DV-5 results (2026-12-07)

**Migrations** (applied after the proven backup
`restaurant_order-20261207-135244.sql`):
- 49 `staff_branches`: the extra branches given to an Administrator.
  Account 1 is set to Super Admin when it has no role.
- 50 `branches.public_code`: existing branches are backfilled with
  `b<id>`. Table labels are now unique per branch rather than across
  the shop. New table `takeout_carts` records which branch each
  takeout cart belongs to.

**Checks:** SA-4-01…08 pass in `test_rbac.sh`, and SA-5-01…09 pass in
`test_branches.sh`. SA-5-05, the inactive branch code, runs after that
suite's cleanup has deactivated its annex.

**Suite counts** (each run on its own):

| Suite | Result |
|---|---|
| rbac | 147 |
| branches | 48 |
| tamper | 105 |
| reconcile | 24 |
| staff | 34 |
| takeout | 37 |
| dine_in | 65 |
| billing | 48 |
| register | 35 |
| kitchen | 23 |
| stock | 29 |
| dashboard | 55 |
| menu | 40 |
| reskin | 45 |
| counter_entry | 25 |
| printing | 23 |
| locking | 14 |
| options | 19 |
| cms | 21 |
| tax | 7 |
| printer_settings | 11 (sim 38) |
| i18n | 11 |

All suites end with 0 failures. Two notes on those counts:
- printing failed P-04 once, a reprint capture flake in the fake-printer
  area. It passed 23/0 on a standalone rerun.
- register counts depend on the date, because some checks run only once
  per date.

The gate is green except `cargo audit`, which reports two advisories
that predate this phase.

**Suite changes caused by this phase:**
- RB-12, BR-09 and TM-U13: a Custom account switching branch now gets a
  403 and is offered no switcher.
- BR-08: the manager is now an Administrator with the annex assigned.
- RB-22: the check compares the account's role before and after, instead
  of expecting it to be Custom.
- Reconcile: the fixture manager is created with the annex as its home
  branch. `make_register_admin` takes an optional fourth argument for
  this.

**Faults found in the suites and fixed:**
- `test_tax.sh`, `test_locking.sh` and `test_printer_settings.sh` edit
  the install account through the real form. That edit saved the account
  as Custom, and the restore put back only its permissions, so after the
  suite the account was left Custom. Under DV-4 a Custom account loses
  its branch reach. All three suites now save and restore the role too.
  Account 1 was set back to `super_admin`.
- TO-08B counted a still-open order with the same pickup number from an
  earlier business date as a reissue. Pickup numbers restart each date,
  so the check now counts the same date only.
- PB-01 and RC-06 failed only because the install account had been left
  in Japanese by a browser proof. The account was set back to English
  and both checks pass.

**Browser proof** (`~/tools/vp-venv`), at 390, 768 and 1440, in EN and JA:
- The account form shows the Additional branches checklist for an
  Administrator, with the annex ticked. It hides the checklist for a
  Cashier.
- The branch form shows the takeout code and its link.
- An Administrator's switcher lists the 2 branches it can reach.
- A Cashier is offered no switcher. A crafted switch shows the refusal
  page.
- `/takeout/b/<code>` opens the annex menu, with the line "Ordering
  from:" and the annex's item.
- An unknown code shows the not-available page.

Fixtures were created through the real forms and then deactivated.
`cleanup_fixtures.sh` was run afterwards. Branch 1 still has 43 items,
9 categories and 18 tables, and the shop name is TIMuRu.

**Open for the owner:**
- On upgrade, every existing account without the Owner, Super Admin or
  Administrator role is limited to its home branch.
- 61 test annexes from earlier suite runs (named TM, K and ST Annex) are
  still active. `cleanup_fixtures.sh` does not deactivate branches. With
  so many active, the switcher and the Additional branches list become
  long.
- The account form's section and field labels (Account, Role, ...) are
  hard-coded English. This predates Phase 5 and is tracked under DV-16.
- Takeout validation messages outside the new keys stay as they were.
  The customer footer still comes from the default branch's profile.
- A phone stays on the branch of the code it last opened, until it opens
  another code.

### 12.4 Phase 6 — DV-6 results (2026-12-07)

No migration was needed. The backup `restaurant_order-20261207-143700.sql`
was taken and proven before the first real pass, because the rollover
deletes rows.

**First pass on the dev DB.** A dry run (`scripts/day_rollover.sh
--dry-run`) came first. The real pass at boot (14:37) then did exactly
what the dry run predicted:
- closed 4 empty sessions on branch 1 (Table-12 to Table-15, left open
  since 12-03 and 12-05);
- expired 2 staff calls;
- purged 19 takeout cart lines;
- removed 38 held drafts on branch 1, most of them suite leftovers.

A second pass straight afterwards changed nothing.

**Checks:**

| Check | Suite |
|---|---|
| SA-6-01, SA-6-02 | branches |
| SA-6-03, SA-6-04, SA-6-07 | dine_in |
| SA-6-05 | dashboard |
| SA-6-06, SA-6-08 | takeout |

All pass. RG-03 and RC-06 now tick the confirmation box.

**Suite counts** (each run on its own):

| Suite | Result |
|---|---|
| branches | 50 |
| dine_in | 68 |
| dashboard | 56 |
| takeout | 39 |
| register | 31 |
| reconcile | 24 |
| billing | 48 |
| kitchen | 23 |
| counter_entry | 25 |
| tamper | 105 |
| rbac | 147 |
| staff | 34 |
| stock | 29 |
| menu | 40 |
| reskin | 45 |
| printing | 23 |
| locking | 14 |
| options | 19 |
| cms | 21 |
| tax | 7 |
| printer_settings | 11 (sim 38) |
| i18n | 11 |

All suites end with 0 failures. The gate is green except `cargo audit`,
which reports the two advisories that predate this phase.

**Browser proof**, at 390, 768 and 1440, in EN and JA:
- The closing page lists the 34 open bills on branch 1, with the box.
- At 390 the table stacks, so its cells now carry `data-label`. Without
  them the two amounts had no labels; this was found and fixed during
  the proof.
- An unticked close shows the catalogue refusal, and nothing is
  stored.

**Notes:**
- The test SQL that makes a cart line old suspends the `cart_lines`
  updated-at trigger for one statement
  (`session_replication_role = replica`).
- The dashboard suite seeds an empty session opened 4 hours earlier. If
  that suite runs before 04:00 JST, the 5-minute task may close it.
- Branch 1 shows 34 open bills, almost all left by earlier suite runs.
  The owner may want them settled or voided before the closing page is
  shown to anyone.
- The rest of the closing page's text (labels, buttons, the history
  table) is still hard-coded English (DV-16).

**Owner decisions (2026-12-07):** the owner approved Phase 6, and all
four open points were settled as recommended:
1. The suite-left open bills are cleared. `cleanup_fixtures.sh` had
   already removed the 27 on test tables. The 7 bills on the showcase
   tables (Table-1 to Table-11) are kept as demo data.
2. Held receipts nobody touched since the day start are removed by the
   rollover, as designed.
3. The dashboard suite's night-time timing limit is accepted.
4. The closing page's remaining hard-coded English stays with DV-16.

### 12.5 Phase 7 — low-priority fixes, results (2026-12-07)

Backup `restaurant_order-20261207-153058.sql` was taken and proven
before migrations 51–53 applied:

- **51** — `table_sessions.bill_started_by` (DV-13);
- **52** — ICU collation `natural_sort` (DV-12);
- **53** — `print_jobs.reprint_of`, `dismissed_at`, `dismissed_by`,
  `dismiss_reason` (DV-9).

The new staff and job references use `ON DELETE SET NULL`, so the
fixture cleanup can still remove suite accounts.

**What was built:**

| Item | What changed |
|---|---|
| DV-7 | One staff status set from `StaffText::status_word` on the board, dashboard, KDS and filters: Placed / Cooking / Ready / Served / Picked up / Cancelled / Voided (注文済 / 調理中 / 受取可 / 提供済 / 受取済 / 取消 / 無効). Guests see a voided order as Cancelled / キャンセル |
| DV-8 | Board tab counts come from one count query over the whole filtered day |
| DV-9 | A reprint records `reprint_of`; once the copy prints, the original leaves the panel. Dismiss needs a reason (≤200 characters) and is audited as `print.dismiss`. Today's failures list first. The dashboard alert and the board chip count unresolved failures only |
| DV-10 | Hold refuses an empty receipt with the reason |
| DV-11 | Keypad: +¥1,000 / +¥5,000 / +¥10,000 add to the amount; Exact sets the amount due; Clear sets 0 |
| DV-12 | Table lists sort by `label COLLATE natural_sort` |
| DV-13 | Staff start stores who started the bill. The tile, list and detail say Bill started / 会計開始. Unlocking clears it, together with the guest's pay-at-register choice (found in self-review: a stale choice survived an unlock and would have shown on a re-requested bill) |
| DV-14 | Staff list pages by `staff_per_page`, keeping the search and the inactive toggle |
| DV-16 | Every D-8 string now comes from the catalogue: counter entry, the slip (mode, tax toggle, accessible names), the action bar, Billing, Sold out, board filters and badges, the seven literal confirms, the keypad's accessible name, payment-method words. Takeout's bottom button now says Place order, because the slip's Pay at pickup / Pay now choice decides payment |
| DV-17 | No outside product names in code comments, views, scripts or the main docs. Identifiers that mirror DB columns and stored values stay (`komoju_sales_yen`, method `'komoju'`). The guard message was renamed `ONLINE_REFUND_MESSAGE`, and the online-payment method's label is now "Online payment / オンライン決済" |
| PD-1 | The menu shows the frozen notice and no add buttons while the bill is requested |
| PD-5 | Home tells an account with no permission to ask a manager |
| PD-11 | Held receipts have Delete (with confirm, audited `counter_entry.draft_delete`) |
| PD-14 | The billing floor polls every 30 s (it skips while rearranging). A guest who chose the register reads Paying at register / レジ支払い |
| PD-16 | `data-confirm` on submit buttons is the one confirm pattern. Lint rule G5 refuses inline `confirm(` |
| PD-23 | The QR sheet prints the Japanese and English scan lines whatever the staff language. The sheet's other text is catalogued |
| PD-26 | A warning sits under the business-day changeover field |
| PD-27 | Slugs are 3–60 characters, matching the message |
| PD-31 | Item and category reports end with Bill discounts (−¥) and Net after bill discounts. The second row is hidden while a name filter is on. It equals the range report's Net for the same dates (returns are itemised; voids leave gross, DV-22) |
| PD-33 | The account form has a language select, stored in the save transaction, audited as "language updated" |

**Checks:**

| Check | Suite |
|---|---|
| SA-7 (DASH-03), SA-8-01, SA-9-01…03 | dashboard |
| SA-13-01, SA-PD-01, SA-PD-05 | billing |
| SA-10-01, SA-PD-04, SA-PD-06, SA-PD-10 | register |
| SA-12-01 | branches |
| SA-14-01, SA-PD-11 | staff |
| SA-16-01 (one check per swept screen) | i18n |
| SA-PD-02 | printer_settings |
| SA-PD-07 | dine_in |
| SA-PD-08, SA-PD-09 | cms |
| SA-11-01 | browser proof |

All pass.

Two older checks changed with intent:
- **DI-27B** now expects whole-day tab counts (DV-8).
- **DASH-04** expects "Online payment" for the historical method row (DV-17).

SA-PD-10 on the dev data: bill discounts ¥440, and Σ item net − bill
discounts = range Net ¥115,198.

**Suite counts** (each run on its own; the five suites touched by test
fixes were rerun after the fix):

| Suite | Result | Suite | Result |
|---|---|---|---|
| billing | 53 | menu | 40 |
| branches | 51 | options | 19 |
| cms | 23 | printer_settings | 12 |
| counter_entry | 25 | printing | 23 |
| dashboard | 60 | rbac | 147 |
| dine_in | 69 | reconcile | 24 |
| i18n | 21 | register | 35 |
| kitchen | 23 | reskin | 45 |
| locking | 14 | staff | 36 |
| stock | 29 | takeout | 39 |
| tamper | 105 | tax | 7 |

No failures. SA-18-07 no longer appears as a failure. Gate: lint 0,
fmt, clippy, tests 127 + 8, doc all green. `cargo audit` still reports
the two pre-existing advisories (D-15).

**Browser proof:** 63 checks, 390/768/1440 × EN/JA plus the guest menu:
- billing tiles and the bill detail, with the keypad sum 1,000 + 1,000
  + 5,000 = 7,000, then Exact = the amount due and Clear = 0;
- the board's statuses and the dismiss form;
- held-receipt delete;
- counter entry;
- the staff pager and the staff form's language field;
- the shop warning;
- the item report rows;
- the frozen menu.

No horizontal scroll in any of the 57 shots. The keypad's quick keys now
stay on one line at 390.

**Not done, for the owner:**
1. DV-16 covered the D-8 list only. English remains in JA mode on, among
   others:
   - the bill page's headings ("Remaining", "Counter payment", "Items",
     "Payments", "Refunds");
   - the refund section;
   - report and closing labels;
   - most account-form labels;
   - service-layer error messages.

   A full sweep is a bigger job and needs scheduling.
2. DV-17: migrations 20261114000024…030 still name the design
   reference, and older workbooks still name the former online-payment
   provider (history; migrations cannot change, because their checksums
   are recorded). The printer protocol and hardware names (CloudPRNT, StarPRNT,
   Epson) are kept as product requirements.
3. The `reqwest` dependency now has no user (online payment was
   removed). Dropping it is left for a decision.
