-- Staff calls (bring-in pass, 2026-11-14): the table-side
-- "call a staff member" button of mainstream QR ordering.
-- One open call per table session; the floor screen lists
-- open calls until a staff member resolves one. No customer
-- identity is stored - the call belongs to the table
-- session, like the cart and the bill.
CREATE TABLE staff_calls (
    id BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    table_session_id BIGINT NOT NULL REFERENCES table_sessions (id) ON DELETE CASCADE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    resolved_at TIMESTAMPTZ
);

CREATE INDEX idx_staff_calls_open ON staff_calls (created_at)
    WHERE resolved_at IS NULL;
