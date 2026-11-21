-- CloudPRNT delivery, continued: the status check from
-- the original print_jobs schema names the three worker
-- states. A job offered to a polling printer sits in a
-- fourth state, 'claimed', between pending and printed
-- (migration 16) — admit it, keeping the same list
-- shape so an unknown status still fails loudly.
ALTER TABLE print_jobs
    DROP CONSTRAINT print_jobs_status_check,
    ADD CONSTRAINT print_jobs_status_check
        CHECK (status IN ('pending', 'claimed', 'printed', 'failed'));
