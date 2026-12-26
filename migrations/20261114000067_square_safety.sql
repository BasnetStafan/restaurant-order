-- Square safety (phase 5, audit B1).
--
-- 1. The register closing carries Square sales as their own
--    figure, so a closed day's Day report keeps them.
ALTER TABLE register_closings
    ADD COLUMN square_sales_yen BIGINT NOT NULL DEFAULT 0;

-- 2. One open alert per payment and reason: the reconcile
--    sweep re-sights the same problem every 30 seconds.
--    Existing repeats are marked 'duplicate' (kept, not
--    deleted) before the index is built.
UPDATE payment_alerts a SET status = 'duplicate'
 WHERE a.status = 'open'
   AND EXISTS (SELECT 1 FROM payment_alerts b
                WHERE b.payment_id = a.payment_id AND b.reason = a.reason
                  AND b.status = 'open' AND b.id < a.id);
CREATE UNIQUE INDEX uq_payment_alerts_open
    ON payment_alerts (payment_id, reason) WHERE status = 'open';

-- 3. Square refunds are written before Square is asked: the
--    row's provider_status is 'SENDING' until Square answers,
--    and the idempotency key is derived from the row.
ALTER TABLE refunds ADD COLUMN square_idempotency_key TEXT;
CREATE UNIQUE INDEX uq_refunds_square_key
    ON refunds (square_idempotency_key) WHERE square_idempotency_key IS NOT NULL;
CREATE UNIQUE INDEX uq_refunds_square_refund_id
    ON refunds (square_refund_id) WHERE square_refund_id IS NOT NULL;
