-- UX-M3 test print (owner answer UQ-4 (a), 2026-12-07): a staff
-- member with `settings` can print a test slip to a station from
-- the Printers page. The slip is a print job of the new kind
-- `test`: one attempt, no retry schedule, never counted as a
-- printing problem. Only the kind check widens; no new table or
-- column.
ALTER TABLE print_jobs DROP CONSTRAINT print_jobs_kind_check;
ALTER TABLE print_jobs ADD CONSTRAINT print_jobs_kind_check
    CHECK (kind IN ('kitchen', 'receipt', 'reprint', 'refund', 'drawer', 'report', 'test'));
