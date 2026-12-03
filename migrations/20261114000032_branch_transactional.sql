-- Migration 32: branches (platform programme W1) —
-- branch_id on the transactional tables.
--
-- The column is stamped from the owning row at insert
-- time (a session from its table, an order from its
-- session or draft, a payment from its session or order,
-- a refund from its payment), so a row can never
-- disagree with its owner. Every existing row belongs
-- to branch 1. Closings become unique per branch and
-- business date, and the one-claim-per-station print
-- index becomes per branch and station.

ALTER TABLE table_sessions
    ADD COLUMN branch_id BIGINT NOT NULL DEFAULT 1 REFERENCES branches(id);
ALTER TABLE orders
    ADD COLUMN branch_id BIGINT NOT NULL DEFAULT 1 REFERENCES branches(id);
ALTER TABLE register_drafts
    ADD COLUMN branch_id BIGINT NOT NULL DEFAULT 1 REFERENCES branches(id);
ALTER TABLE payments
    ADD COLUMN branch_id BIGINT NOT NULL DEFAULT 1 REFERENCES branches(id);
ALTER TABLE refunds
    ADD COLUMN branch_id BIGINT NOT NULL DEFAULT 1 REFERENCES branches(id);
ALTER TABLE cash_movements
    ADD COLUMN branch_id BIGINT NOT NULL DEFAULT 1 REFERENCES branches(id);
ALTER TABLE register_closings
    ADD COLUMN branch_id BIGINT NOT NULL DEFAULT 1 REFERENCES branches(id);
ALTER TABLE print_jobs
    ADD COLUMN branch_id BIGINT NOT NULL DEFAULT 1 REFERENCES branches(id);

CREATE INDEX idx_orders_branch ON orders (branch_id, created_at);
CREATE INDEX idx_payments_branch ON payments (branch_id);
CREATE INDEX idx_table_sessions_branch ON table_sessions (branch_id);

DROP INDEX uq_register_closings_close;
CREATE UNIQUE INDEX uq_register_closings_close
    ON register_closings (branch_id, business_date)
    WHERE kind = 'close';

DROP INDEX print_jobs_one_claim_per_target;
CREATE UNIQUE INDEX print_jobs_one_claim_per_target
    ON print_jobs (branch_id, target)
    WHERE status = 'claimed';
