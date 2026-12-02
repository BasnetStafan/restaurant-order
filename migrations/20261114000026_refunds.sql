-- AirREGI programme Phase 2 (design section 2.3): refunds
-- are an append-only ledger, per payment. A refund against
-- a cash payment is drawer money on its own business_date;
-- a card_external refund is record-only. KOMOJU payments
-- are refused in the service layer (no rows ever written).
CREATE TABLE refunds (
    id BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    payment_id BIGINT NOT NULL REFERENCES payments (id),
    order_id BIGINT REFERENCES orders (id),
    table_session_id BIGINT REFERENCES table_sessions (id),
    kind TEXT NOT NULL CHECK (kind IN ('void', 'return')),
    amount_yen BIGINT NOT NULL CHECK (amount_yen > 0),
    reason TEXT NOT NULL,
    business_date DATE NOT NULL,
    staff_id BIGINT NOT NULL REFERENCES staff (id),
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    CHECK ((order_id IS NOT NULL) <> (table_session_id IS NOT NULL))
);
CREATE INDEX idx_refunds_payment ON refunds (payment_id, id);
CREATE INDEX idx_refunds_business_date ON refunds (business_date, id);

CREATE TABLE refund_items (
    id BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    refund_id BIGINT NOT NULL REFERENCES refunds (id) ON DELETE CASCADE,
    order_item_id BIGINT NOT NULL REFERENCES order_items (id),
    quantity INTEGER NOT NULL CHECK (quantity > 0),
    amount_yen BIGINT NOT NULL
);
CREATE INDEX idx_refund_items_refund ON refund_items (refund_id, id);
CREATE INDEX idx_refund_items_order_item ON refund_items (order_item_id, id);

ALTER TABLE orders
    ADD COLUMN voided_at TIMESTAMPTZ,
    ADD COLUMN voided_by BIGINT REFERENCES staff (id),
    ADD COLUMN cancel_reason TEXT;
ALTER TABLE table_sessions
    ADD COLUMN voided_at TIMESTAMPTZ,
    ADD COLUMN voided_by BIGINT REFERENCES staff (id);

ALTER TABLE orders DROP CONSTRAINT orders_status_check;
ALTER TABLE orders ADD CONSTRAINT orders_status_check
    CHECK (status IN ('placed', 'cooking', 'served', 'ready',
                      'picked_up', 'cancelled', 'awaiting_payment', 'voided'));

-- Print kinds the programme queues: refund slips (Phase 2),
-- bare drawer kicks (Phase 4), closing reports (Phase 5).
ALTER TABLE print_jobs DROP CONSTRAINT print_jobs_kind_check;
ALTER TABLE print_jobs ADD CONSTRAINT print_jobs_kind_check
    CHECK (kind IN ('kitchen', 'receipt', 'reprint', 'refund', 'drawer', 'report'));
