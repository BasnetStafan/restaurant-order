-- DV-9: a failed print job is resolved by a successful reprint
-- (the copy points back at it) or dismissed by staff with a
-- reason. Resolved jobs leave the Printing problems panel.
ALTER TABLE print_jobs
    ADD COLUMN reprint_of BIGINT REFERENCES print_jobs (id) ON DELETE SET NULL,
    ADD COLUMN dismissed_at TIMESTAMPTZ,
    ADD COLUMN dismissed_by BIGINT REFERENCES staff (id) ON DELETE SET NULL,
    ADD COLUMN dismiss_reason TEXT;
CREATE INDEX idx_print_jobs_reprint_of ON print_jobs (reprint_of) WHERE reprint_of IS NOT NULL;
