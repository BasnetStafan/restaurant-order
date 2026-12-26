-- Square refund requests (phase 5, correction to 0067 part 3).
--
-- refunds and refund_items are append-only ledgers: the runtime
-- role may only read and insert them. So a Square refund is not
-- written to the ledger before Square answers. The request is
-- recorded first, here, with the lines it returns; its key
-- 'sq-ref-<id>' is sent to Square, and the ledger refund row
-- is inserted once, born with Square's refund id, when Square
-- accepts. While a request is SENDING its amount and lines are
-- held back from any other return, and the day cannot be
-- closed. Square's later status (COMPLETED, FAILED...) is kept
-- on the request; the ledger row is never rewritten.
DROP INDEX IF EXISTS uq_refunds_square_key;
ALTER TABLE refunds DROP COLUMN IF EXISTS square_idempotency_key;

CREATE TABLE square_refund_requests (
    id BIGSERIAL PRIMARY KEY,
    branch_id BIGINT NOT NULL REFERENCES branches (id),
    payment_id BIGINT NOT NULL REFERENCES payments (id),
    order_id BIGINT REFERENCES orders (id),
    table_session_id BIGINT REFERENCES table_sessions (id),
    amount_yen BIGINT NOT NULL CHECK (amount_yen > 0),
    reason TEXT NOT NULL,
    business_date DATE NOT NULL,
    staff_id BIGINT NOT NULL REFERENCES staff (id),
    status TEXT NOT NULL DEFAULT 'SENDING'
        CHECK (status IN ('SENDING', 'ACCEPTED', 'REFUSED')),
    square_refund_id TEXT UNIQUE,
    square_status TEXT,
    refund_id BIGINT UNIQUE REFERENCES refunds (id),
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    CHECK ((order_id IS NOT NULL) <> (table_session_id IS NOT NULL))
);
CREATE INDEX idx_square_refund_requests_open
    ON square_refund_requests (branch_id) WHERE status = 'SENDING';
CREATE INDEX idx_square_refund_requests_payment
    ON square_refund_requests (payment_id);

CREATE TABLE square_refund_request_items (
    request_id BIGINT NOT NULL REFERENCES square_refund_requests (id) ON DELETE CASCADE,
    order_item_id BIGINT NOT NULL REFERENCES order_items (id),
    quantity INT NOT NULL CHECK (quantity > 0),
    amount_yen BIGINT NOT NULL CHECK (amount_yen >= 0),
    PRIMARY KEY (request_id, order_item_id)
);
CREATE INDEX idx_square_refund_request_items_line
    ON square_refund_request_items (order_item_id);
