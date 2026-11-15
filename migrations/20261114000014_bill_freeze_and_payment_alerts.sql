-- Stage 3 Batch 2: the bill freeze snapshot (M6) and the
-- staff-visible payment alerts (M7).
--
-- frozen_total_yen / frozen_tax_json are written by
-- request_bill in the same update that moves the session to
-- bill_requested, and cleared by unlock. compute_bill reads
-- the snapshot whenever it is present, so nothing that
-- happens after the freeze (a cancel attempt, a status
-- change, a menu edit) can move a bill the customer has
-- already been shown. Sessions frozen before this migration
-- carry NULL and keep the live computation.
ALTER TABLE table_sessions
    ADD COLUMN frozen_total_yen BIGINT,
    ADD COLUMN frozen_tax_json TEXT;

-- One row per capture that could not be applied (amount
-- mismatch, capture after cancellation, capture sighted on
-- a failed payment). Written in the same transaction that
-- refuses the capture, so the webhook only acks once the
-- alert exists. Staff work the open list from the orders
-- board: refund in the KOMOJU dashboard if the provider
-- took the money, then resolve the alert.
CREATE TABLE payment_alerts (
    id BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    payment_id BIGINT NOT NULL REFERENCES payments (id),
    reason TEXT NOT NULL,
    detail TEXT NOT NULL,
    status TEXT NOT NULL DEFAULT 'open',
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    resolved_at TIMESTAMPTZ,
    resolved_by BIGINT REFERENCES staff (id)
);

CREATE INDEX payment_alerts_open_idx
    ON payment_alerts (status, created_at);
