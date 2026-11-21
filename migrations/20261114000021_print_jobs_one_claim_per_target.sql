-- Migration 21: one outstanding print claim per station
-- (code review 2026-11-21, CR-01).
--
-- The claim statement also refuses to claim while a
-- claim for the station is outstanding; this partial
-- unique index is the database-level backstop, so two
-- claims for one station can never coexist whichever
-- code path writes them. A claim that loses the race
-- reads as "nothing to claim", never as a second claim.

CREATE UNIQUE INDEX print_jobs_one_claim_per_target
    ON print_jobs (target)
    WHERE status = 'claimed';
