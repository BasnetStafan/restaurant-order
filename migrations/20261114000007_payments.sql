-- Session 5: payments and the webhook event ledger.
--
-- A payment belongs to exactly one owner: a table session
-- (dine-in billing, possibly several payments per bill —
-- split payments) or one order (takeout prepay, one payment
-- covers the order). KOMOJU payments start pending and become
-- captured only through the verified paths (webhook or the
-- return re-check); counter payments are recorded captured
-- at once by staff.
CREATE TABLE payments (
    id BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    table_session_id BIGINT REFERENCES table_sessions(id),
    order_id BIGINT REFERENCES orders(id),
    method TEXT NOT NULL CHECK (method IN ('komoju', 'cash', 'card_external')),
    amount_yen BIGINT NOT NULL CHECK (amount_yen > 0),
    tendered_yen BIGINT,
    change_yen BIGINT,
    komoju_session_id TEXT,
    komoju_payment_id TEXT,
    status TEXT NOT NULL DEFAULT 'pending'
        CHECK (status IN ('pending', 'captured', 'failed', 'cancelled')),
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    CHECK ((table_session_id IS NOT NULL) <> (order_id IS NOT NULL))
);
CREATE INDEX idx_payments_session ON payments (table_session_id);
CREATE INDEX idx_payments_order ON payments (order_id);
CREATE INDEX idx_payments_komoju_session ON payments (komoju_session_id);

CREATE TRIGGER trg_payments_updated_at
    BEFORE UPDATE ON payments
    FOR EACH ROW EXECUTE FUNCTION set_updated_at();

-- One row per KOMOJU webhook event id: the dedupe ledger.
-- Redeliveries collide on the primary key and are acked
-- without re-applying.
CREATE TABLE webhook_events (
    event_id TEXT PRIMARY KEY,
    event_type TEXT NOT NULL,
    received_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
