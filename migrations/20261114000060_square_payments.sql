-- Square payment integration (WORKBOOK_SQUARE_PAYMENTS 3.1):
-- a 'square' payment method, provider ids on the payment row
-- (the KOMOJU columns are the precedent), and provider state
-- on refunds. Square payments start pending and are captured
-- only through the verified paths (signed webhook or the
-- reconcile re-read), exactly like the KOMOJU flow did.
ALTER TABLE payments DROP CONSTRAINT payments_method_check;
ALTER TABLE payments ADD CONSTRAINT payments_method_check
    CHECK (method IN ('komoju', 'cash', 'card_external', 'square'));
ALTER TABLE payments ADD COLUMN square_checkout_id TEXT;
ALTER TABLE payments ADD COLUMN square_payment_id TEXT;
CREATE INDEX idx_payments_square_checkout
    ON payments (square_checkout_id);
ALTER TABLE refunds ADD COLUMN square_refund_id TEXT;
ALTER TABLE refunds ADD COLUMN provider_status TEXT;
