# Proposal: Phase 5 Square safety

## Why

The release audit of 2026-12-25 (B1: CR-1..11, MONEY-1, 2, 6–10, ROB-1, 2, 4) found that Square Terminal payments are not safe to switch on. A bill can be collected twice (counter cash while a Terminal checkout is pending). Voiding a Square-paid bill never refunds the card. Two identical partial returns share one idempotency key, so Square pays once while the books record twice. A Square refund is sent before the database commit. Captures ignore the closing lock and Z-close. X/Z and the closed-day report leave Square out. HTTP calls have no timeouts. A create timeout or a crash leaves a payment stuck or loses a paid checkout. Alerts are written but never shown, and refund status is never followed. Square stays OFF for release (phase 1's production gate refuses `SQUARE_*` unless approved); this change makes it safe to approve later.

## What Changes

- **Counter payment respects pending checkouts**: a cash or card-external payment is limited to the balance minus pending Square checkouts.
- **Capture on a bill that is no longer waiting** raises an alert; a capture is taken under the branch's register lock.
- **Refunds become record-first**: the refund row is written and committed (provider status `sending`), Square is called outside every lock with a key derived from that row (`sq-ref-<refund id>`), and the answer is attached. A clear refusal removes the never-paid row; an unknown outcome (timeout) keeps it `sending` and the reconcile worker retries with the same key until Square answers.
- **Refund status is followed**: `refund.updated` webhooks and the sweep update `provider_status`; a failed or rejected refund raises an alert.
- **Void refuses while Square money is captured (not yet refunded) or pending**, with a message telling staff to refund or cancel it first.
- **Z-close refuses while a Square checkout is pending or a Square refund is `sending`.**
- **Square in the books**: Square appears in the daily summary, the register closing (new `square_sales_yen`), the closing slip and the closed-date Day report, dated by capture time; the receipt names it カード(Square) / Card (Square).
- **Create-checkout outcomes**: a refused create marks the row failed; an unknown outcome keeps it pending without a checkout id, and the sweep re-sends the same idempotent create to attach the checkout. Rows with no checkout id are swept, not stranded.
- **HTTP**: connect timeout 5 s, request timeout 10 s.
- **Alerts**: one open alert per payment and reason (no repeat every 30 s); open alerts show on the bill page and in the dashboard's attention list.
- **Stub and suite**: the stub learns idempotency keys, hang mode, refund reads and refund status updates; `test_square.sh` gains SQ-12… cases.

## Capabilities

### New Capabilities
- `square-payments`: safety rules for Square Terminal payments and refunds.

### Modified Capabilities
- None.

## Impact

- Migration: `register_closings.square_sales_yen`; unique `(payment_id, reason)` on open payment alerts; `refunds.square_idempotency_key`.
- `square_service.rs`, `refund_service.rs`, `billing_service.rs`, `register_service.rs`, `payment_repository.rs`, `refund_repository.rs`, reports controller, closing template and slip, bill page, dashboard alerts, catalogues.
- `scripts/square_stub.py`, `scripts/test_square.sh`; suites billing, register, reconcile, printing, tamper.
- Square remains off; no production configuration changes.
