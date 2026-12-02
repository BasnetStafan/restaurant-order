-- AirREGI programme Phase 1 (design section 1.2): takeout
-- register carts become first-class draft receipts that can
-- be held and recalled by any staff member holding
-- order_update. Dine-in keeps working on table sessions.
CREATE TABLE register_drafts (
    id BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    staff_id BIGINT NOT NULL REFERENCES staff (id),
    mode TEXT NOT NULL CHECK (mode IN ('takeout')),
    label TEXT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX idx_register_drafts_staff ON register_drafts (staff_id, id);

ALTER TABLE cart_lines
    ADD COLUMN draft_id BIGINT REFERENCES register_drafts (id) ON DELETE CASCADE;

-- The owner rule widens from exactly-one-of-two to
-- exactly-one-of-three (session, key, draft).
ALTER TABLE cart_lines DROP CONSTRAINT cart_lines_check;
ALTER TABLE cart_lines ADD CONSTRAINT cart_lines_check CHECK (
    (CASE WHEN table_session_id IS NOT NULL THEN 1 ELSE 0 END)
    + (CASE WHEN cart_key IS NOT NULL THEN 1 ELSE 0 END)
    + (CASE WHEN draft_id IS NOT NULL THEN 1 ELSE 0 END) = 1
);
CREATE INDEX idx_cart_lines_draft ON cart_lines (draft_id, id);
