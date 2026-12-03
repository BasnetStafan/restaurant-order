-- W7 (workbook: docs/workbooks/WORKBOOK_KITCHEN.md):
-- the kitchen operations foundation. order_status_events
-- is the append-only record of every order status
-- transition: one row per move, written in the same
-- transaction as the move itself, carrying the acting
-- staff member (NULL for customer placements and system
-- moves — the capture path and the stale-prepay sweeper).
-- Preparation durations (placed -> cooking -> ready /
-- served -> picked up) are computed from these rows; no
-- backfill, so pre-W7 orders simply have no history.
-- orders.priority is the staff-set urgency flag the live
-- boards (KDS, service view) sort by.

CREATE TABLE order_status_events (
    id BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    order_id BIGINT NOT NULL REFERENCES orders (id) ON DELETE CASCADE,
    branch_id BIGINT NOT NULL REFERENCES branches (id),
    from_status TEXT,
    to_status TEXT NOT NULL,
    staff_id BIGINT REFERENCES staff (id),
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX idx_order_status_events_order
    ON order_status_events (order_id, created_at, id);
CREATE INDEX idx_order_status_events_branch
    ON order_status_events (branch_id, created_at);

ALTER TABLE orders ADD COLUMN priority TEXT NOT NULL DEFAULT 'normal';

ALTER TABLE orders
    ADD CONSTRAINT orders_priority_check
    CHECK (priority IN ('normal', 'urgent'));
