-- CloudPRNT delivery: a job offered to a polling printer
-- is claimed under a random token until the printer
-- confirms. The claim columns stay NULL for jobs that
-- were never claimed (every TCP job, and queued jobs).
ALTER TABLE print_jobs
    ADD COLUMN cloudprnt_token TEXT,
    ADD COLUMN cloudprnt_claimed_at TIMESTAMPTZ;
