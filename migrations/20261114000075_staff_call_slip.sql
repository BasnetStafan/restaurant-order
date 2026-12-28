-- Staff calls on the counter printer (owner decision
-- 2026-12-28): a "staff_call" print job per new call and per
-- reason added to an open call. The job keeps what its paper
-- says (the reasons at that moment, the added one last, and
-- the time of the tap), so a late print or a reprint never
-- changes when the call does.
ALTER TABLE print_jobs DROP CONSTRAINT print_jobs_kind_check;
ALTER TABLE print_jobs ADD CONSTRAINT print_jobs_kind_check
    CHECK (kind IN ('kitchen', 'receipt', 'reprint', 'refund', 'drawer', 'report', 'test', 'bill', 'formal_receipt', 'table_qr', 'staff_call'));

ALTER TABLE print_jobs
    ADD COLUMN staff_call_id BIGINT REFERENCES staff_calls (id) ON DELETE SET NULL,
    ADD COLUMN call_reasons TEXT[],
    ADD COLUMN called_at TIMESTAMPTZ;

CREATE INDEX idx_print_jobs_staff_call ON print_jobs (staff_call_id)
    WHERE staff_call_id IS NOT NULL;
