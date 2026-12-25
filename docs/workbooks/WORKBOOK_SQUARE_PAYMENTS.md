# Workbook — Square payment integration

Status: design (2026-12-14). Builder: Muse (owner's direction;
Claude Code is not building this one). Nothing committed until
the owner reviews.

## 1. Purpose and owner decisions

Owner decision 2026-12-14: payment integration uses Square.
Airレジ is out (no inbound orders/checkout API exists). The
register's card payments are record-only today (`card_external`);
this work makes them real via the Square Terminal API: the
server pushes the amount to a paired Square Terminal, the guest
pays on the device, and the bill settles from Square's verified
webhook — never from the browser.

Open owner questions (answer before the production build; the
sandbox spike proceeds on the recommended defaults):
- SQ-1 Device: Square Terminal (standalone) — recommended.
- SQ-2 Takeout counter payments on the same device —
  recommended yes, same flow, order-owned payment.
- SQ-3 v1 scope: cards + Apple Pay / Google Pay on the device;
  PayPay and transport e-money later — recommended.

## 2. Current state (verified 2026-12-14)

- `payments`: one row per payment; owner is a table session
  (dine-in, splits allowed) XOR an order (takeout). Methods:
  `komoju` (removed from the product, schema remains), `cash`,
  `card_external` (record-only). Status: pending / captured /
  failed / cancelled. Provider ids for KOMOJU live on the row.
- `webhook_events`: the webhook dedupe ledger (event id PK) —
  built for KOMOJU, reusable for Square as-is.
- `refunds`: local records linked to a payment; no provider
  state today.
- Billing settles a session when captured payments cover the
  frozen total; split parts are individual payment rows
  (DV-20). The cash drawer opens per cash part (DQ-4-1).
- Config: secrets arrive via env vars (CLOUDPRNT pair is the
  pattern). HTTP client: reqwest 0.12 (rustls). Background
  workers register in server/src/background.rs.

## 3. Design

### 3.1 Data (migration 60)
- `payments_method_check`: add `'square'`.
- `payments` gains `square_checkout_id TEXT` and
  `square_payment_id TEXT` (the KOMOJU columns are the
  precedent), plus an index on `square_checkout_id`.
- `refunds` gains `square_refund_id TEXT` and
  `provider_status TEXT` (NULL for non-Square refunds).

### 3.2 Configuration (env, all optional; absent = disabled)
- `SQUARE_ACCESS_TOKEN`, `SQUARE_LOCATION_ID`,
  `SQUARE_DEVICE_ID`, `SQUARE_WEBHOOK_SIGNATURE_KEY`,
  `SQUARE_ENVIRONMENT` (`sandbox` | `production`),
  `SQUARE_API_BASE` (test override only).
- When unconfigured, the bill page offers record-only card
  exactly as today. No half-enabled state: the Square option
  appears only when token + location + device are all set.

### 3.3 Flow
1. Staff pick "Card (Square)" on the bill (or a split part) →
   server creates a `payments` row (method `square`, status
   `pending`, amount = the frozen total or part amount, from
   the server only) and a Terminal checkout
   (`POST /v2/terminals/checkouts`, idempotency key =
   `sq-pay-{payment_id}`), storing `square_checkout_id`.
2. The bill page shows "Waiting for the terminal…" with a
   Cancel button; it polls our own status endpoint.
   While a Square payment is pending, the pay panel is
   replaced by the waiting panel: one collection at a
   time per bill, so cash can never race the terminal
   for the same yen (Stage 3 build decision, 2026-12-14).
3. Square sends `terminal.checkout.updated`; the webhook
   verifies the signature (HMAC-SHA256 over
   notification URL + raw body, constant-time compare),
   dedupes on `webhook_events`, then settles: checkout
   COMPLETED → payment `captured` with `square_payment_id`,
   in one transaction, using the existing captured-sum
   settlement. CANCELED / FAILED map to the payment states.
4. Reconcile fallback: a background worker (30 s) and the
   bill-page status endpoint both re-read pending Square
   checkouts from Square and apply the same settle path, so
   a lost webhook delays settlement by seconds, not forever.
5. Cancel: staff cancel calls Square's checkout cancel;
   the device clears; the payment row becomes `cancelled`.
6. Refunds: refunding a captured Square payment calls
   `POST /v2/refunds` (idempotency key `sq-ref-{refund_id}`);
   the local refund records `provider_status` and follows
   Square's status until COMPLETED; a REJECTED refund
   surfaces on the print-failure-style alert list, never
   silently.

### 3.4 Failure modes (designed behaviour)
- Device offline / unreachable: checkout create fails →
  no payment row is left pending; staff see the error and
  can fall back to record-only card or cash.
- Guest cancels on the device: payment `cancelled`, bill
  unchanged, staff re-offer payment.
- Webhook lost: reconcile path settles within ~30 s.
- Duplicate / replayed webhook: dedupe ledger + status
  transitions are idempotent; a second settle is a no-op.
- Wrong-amount or forged webhook: signature check first;
  amount is re-read from Square, never trusted from the
  payload; a mismatch settles nothing and alerts.
- App restart mid-checkout: pending rows survive; the
  reconcile worker picks them up on boot.
- Square refuses a refund: nothing is recorded (the
  refund transaction rolls back); the refusal itself is
  audited (refund.square_failed) on its own transaction.

### 3.4a Refund mechanics (as built, 2026-12-14)
Square is asked INSIDE the refund transaction, after all
validation and before the insert: the transaction holds
the payment row's lock, so no second refund on the same
payment can interleave, and the refund row is born with
Square's refund id and status attached. That shape was
chosen because refunds and refund_items are append-only
for the runtime role (app/src/db.rs re-applies grants at
every startup from APPEND_ONLY_TABLES): the code never
updates or deletes them, so an earlier "reservation row"
draft was dropped. The idempotency key names the
payment, amount and returned lines, so a retry after a
crash mid-call returns Square's original refund.
Migration 61 (GRANT UPDATE/DELETE on refunds) is inert
for the same reason — db.rs owns the grants — and stays
only as a record of the investigation.

### 3.5 Money and audit rules
- Amounts are BIGINT yen end-to-end; Square amounts are
  integer JPY (zero-decimal currency) — no float anywhere.
- A Square part never opens the cash drawer (DQ-4-1 covers
  cash parts only). Our receipt remains the official one;
  Square's receipt is the guest's card record.
- Every state change writes the existing audit trail with
  actor `square-webhook` / `square-reconcile` for provider
  driven transitions.

## 4. Test plan
- Unit: signature verification (valid, tampered body, wrong
  key), checkout payload shape, status mapping, JPY amounts.
- Suite `scripts/test_square.sh` against a local stub Square
  (the `SQUARE_API_BASE` override): full settle via webhook,
  settle via reconcile with the webhook withheld, cancel,
  duplicate webhook, forged signature settles nothing,
  wrong amount settles nothing, split part by Square + cash
  part (drawer rule), refund happy path + rejected refund,
  unconfigured = today's behaviour unchanged.
- Existing suites: billing, register, tamper stay green;
  tamper gains the forged-webhook probes.

## 5. Sandbox spike (after the build, owner's account step)
- Owner creates a free Square developer account + sandbox
  app and puts the sandbox token, location id and webhook
  signature key in `.env`. (Only step that needs the owner.)
- Pair the simulated terminal per Square's sandbox guide;
  prove one real sandbox checkout end-to-end against the
  live sandbox API, plus the refund and the lost-webhook
  drill. Report timings and any design changes the live API
  forces before the production build is proposed.

## 6. Gate
check.sh green; test_square green; billing / register /
tamper green; browser proof of the bill-page flow against
the stub (waiting → captured, waiting → cancelled) EN+JA at
tablet width. No commit, no push, no production account, no
hardware — present for owner review.
