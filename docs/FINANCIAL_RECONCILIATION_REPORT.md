# Financial Reconciliation Report — Restaurant Order

- **Date:** 2026-11-14 (JST). Environment and safety baseline as in the
  security report (dev app, port 3200, **KOMOJU test mode only** — no real
  money moved at any point).
- **Raw tally (batteries b3 + b3b + b3c + post-fix regression):** 25 recorded
  checks, 20 pass / 5 fail raw; every fail was either a harness figure error
  (corrected and re-run to a pass) or the open question OQ-1 below, which is a
  convention question, not a mismatch — and OQ-1 has since been resolved by Basnet's ruling (floor-of-tax, 2026-11-14; see its section). **No order, line, cart, bill or payment
  figure ever disagreed with another surface.**

## End-to-end reconciliation — exact

**Mixed-tax basket (the core proof):** 2× (醤油ラーメン ¥900 @10% + 大盛り +¥100
+ 激辛 +¥50 = ¥1,050) + 1× QAサラダ ¥500 @8% + 3× コーラ ¥300 @10% =
**¥3,500**, and the same ¥3,500 appeared at every step: menu prices → cart
total → order snapshot lines (sum of `line_total_yen`) → order total → bill
total. Re-run after all QA fixes (fresh table, salad with its required
option): **¥3,500 exact again** (`results_retest3b.json`).

**Split payments:** a ¥3,500 bill paid as KOMOJU ¥1,500 (captured) + cash
¥2,000 closed the session at exactly zero remaining. Counter cash with
over-tender (¥5,000 against ¥1,500 remaining) recorded amount ¥1,500 and
change ¥3,500 — the payment row stores the applied amount, not the tender.

**Bill-pay bounds:** amounts of 0, −100 and over-remaining are all refused;
no payment rows are created by refused attempts.

**Frozen bill:** after a bill request, adding items and placing new orders
are both refused — the frozen total cannot move under a payment in progress.

**Pay-at-register (レジで支払う):** refused before a bill request; after the
request it stamps the amount + timestamp once (second tap idempotent);
staff sees "Paying at register"; a counter cash payment then closes the
session normally.

## Payment integrity (KOMOJU webhooks, test mode)

| Case | Result |
|---|---|
| Forged signature | 400, payment untouched |
| Unsigned delivery | 400 |
| Valid signed `payment.captured` | applied exactly once |
| Identical replay | acked 200, no double-apply (event-ID ledger) |
| Replayed event ID with altered amount | ignored |
| Signed delivery for unknown payment ID | acked 200, no state change |
| Signed non-JSON body | 400 |
| **Amount-mismatch capture** (¥999 vs the ¥2,000 payment) | payment marked **failed**; captured sum unchanged |
| Prepay order before capture | `awaiting_payment`, **hidden from the kitchen queue** |
| Prepay return without capture | order stays `awaiting_payment` |
| Capture after prepay | order released to `placed` + print job created |

The webhook verifies HMAC-SHA256 over the raw body before parsing; the
browser return flow is never trusted — the session is re-fetched server-side
and the capture applied from that.

## OPEN QUESTION OQ-1 — 内消費税 (included-tax) display convention — RESOLVED 2026-11-14

The bill's per-class "tax included" figure uses net-floor division
(`tax = base − floor(base×100/(100+rate))`), inherited from the EC app and
applied consistently (page = receipt = DB). It differs by ¥1–2 from the
floor-of-tax convention (`floor(base×rate/(100+rate))`):

| Basket | Shown today | Floor-of-tax |
|---|---|---|
| ¥500 @8% | ¥38 | ¥37 |
| ¥5,100 @10% (accumulated bill) | ¥464 | ¥463 |

**Totals are unaffected** — this is only the informational "of which tax"
line. Per the programme rule (no silent money-rule changes), the formula was
**not** changed during the programme. Options put to Basnet:
- **A. Keep net-floor** (current; consistent with the EC store and with the
  receipt printer output).
- **B. Switch to floor-of-tax** (the more common Japanese receipt
  convention) — a one-function change in `models/tax.rs` plus receipt
  parity check.

**Ruling (Basnet, 2026-11-14 21:19): option B — floor-of-tax.**
Implemented the same evening in the one shared helper,
`tax_from_inclusive` in `app/src/models/tax.rs`, which now computes
`floor(base × rate / (100 + rate))` directly. That helper is the only
included-tax computation in the codebase — it feeds the cart per-class
summary, the item pages, the customer bill page, staff billing and
the printed receipt — so no second site needed aligning. Order
totals, charged amounts, payment amounts and snapshots are computed
independently of the figure and did not move.

**Retest (same basket, same table session, before → after):**

| Basket | Net-floor (before) | Floor-of-tax (after) |
|---|---|---|
| ¥500 @8% (cart, bill and item page) | ¥38 | ¥37 |
| ¥5,100 @10% (cart and bill) | ¥464 | ¥463 |
| Grand total of the basket | ¥5,600 | ¥5,600 (unchanged) |

Unit tests in `models/tax.rs` pin both reference values, the mixed
basket, zero/edge amounts, and the total's independence from the
displayed figure; the full gate passes (ALL CHECKS PASSED).

## NOT IMPLEMENTED
Coupons/promotions (roadmap P1), provider refunds (roadmap), ingredient-cost
accounting (roadmap D1) — nothing to reconcile; reported, not passed.
