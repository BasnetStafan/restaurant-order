-- Session 3: the print worker's retry schedule. A job is due
-- when it is pending and its next_attempt_at has passed;
-- failures push the instant forward (backoff), and after the
-- attempt ceiling the job flips to failed for the staff
-- screens.
ALTER TABLE print_jobs
    ADD COLUMN next_attempt_at TIMESTAMPTZ NOT NULL DEFAULT now();
