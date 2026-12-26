# Design: Phase 5 Square safety

## Context

Square Terminal support (`square_service.rs`, `refund_service.rs`, webhook in `controllers/square_webhook.rs`, reconcile worker every 30 s) was built behind configuration and is inert while `SQUARE_*` is unset; phase 1 made the production gate refuse it unless explicitly approved. The audit's B1 findings are fixed here so that approval becomes possible later. Nothing is enabled.

## Decisions

1. **Call outcomes.** `send_json` returns `CallError::Refused` (4xx) or `CallError::Unknown` (transport, timeout, 5xx, unreadable). Timeouts: 5 s connect, 10 s request.
2. **Checkout create.** Refused → payment failed (as before). Unknown → the row stays pending with no checkout id; the poll and the sweep re-send the create with the same key (`sq-pay-<payment id>`), which Square answers with the original checkout, and attach it. Cancel of a row with no checkout id first re-sends the create to learn the id; if Square cannot be reached the cancel is refused (the row is never ended blind).
3. **Refunds record-first, ledger append-only.** `refunds` and `refund_items` are append-only ledgers enforced by grants (the runtime role holds SELECT and INSERT only, reapplied at every boot), so the in-flight state cannot live on the ledger row. Tx 1 validates everything under the register and row locks and inserts a `square_refund_requests` row (status `SENDING`, key `sq-ref-<request id>`), its lines and an audit row; commit. Then Square is called with no lock held. Tx 2 (request locked): success → insert the ledger refund row, born with Square's refund id and status, plus its lines, mark the request ACCEPTED, queue the slip; Refused → mark REFUSED, audit `refund.square_failed` (nothing reaches the ledger); Unknown → leave `SENDING` (staff told it is being confirmed). A `SENDING` request holds its amount (payment remainder) and its units and yen (per-line guards) back from every other return, and Z refuses while one exists, so a later answer can never change a closed day. The sweep re-sends `SENDING` requests with their key and follows accepted refunds still `PENDING` with `GET /v2/refunds/{id}`; later statuses are stored on the request, never on the ledger row. Correction made during build: the first draft wrote the ledger row as `SENDING` and deleted it on refusal, which the ledger grants refuse (migration 0067 added a key column on `refunds`; 0068 drops it).
4. **Refund status.** `refund.updated` webhooks and the sweep update `provider_status`; FAILED or REJECTED raise a `refund_failed` alert (the row is kept: staff must settle with the guest).
5. **Void.** Refused while a Square payment is pending or captured with an unrefunded remainder (the audit's simplest safe option). Staff refund it through Returns first.
6. **Counter payment.** Collectable = total − captured − pending Square. A zero collectable with a pending checkout is a refusal, never a zero-close.
7. **Capture.** `apply_checkout_status` takes the branch register lock (FOR SHARE, via `open_business_day_in_tx`). A capture whose bill is no longer `bill_requested` raises `capture_on_closed_bill`; a capture on a closed day raises `capture_on_closed_day` (should not happen once Z refuses pending checkouts).
8. **Books.** `captured_sales(.., "square")` joins the summary; `register_closings.square_sales_yen` stores it; X/Z pages, the closing slip and the closed-date Day report add the Square row; Square is dated at capture (`updated_at`, like online payments). Receipt label "Card (Square)" / 「カード(Square)」.
9. **Alerts.** Partial unique index on open `(payment_id, reason)`; inserts are `ON CONFLICT DO NOTHING`. The bill page shows its open alerts; the dashboard attention list counts open payment alerts across the branch.

## Risks / Trade-offs

- [Deleting a refused refund row] → it never represented money (Square refused), and the audit row keeps the trace; refunds stay append-only for every refund that moved money.
- [Stub fidelity] → idempotency, hang and refund status are stub behaviour modelled on Square's documented semantics; a sandbox run is still required before approval (listed for the owner).
