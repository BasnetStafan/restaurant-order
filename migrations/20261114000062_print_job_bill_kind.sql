-- The pre-payment bill slip (お会計票): a "bill" print job,
-- queued at the counter station when a bill is requested
-- and rendered at serve time from the session's frozen bill.
ALTER TABLE print_jobs DROP CONSTRAINT print_jobs_kind_check;
ALTER TABLE print_jobs ADD CONSTRAINT print_jobs_kind_check
    CHECK (kind IN ('kitchen', 'receipt', 'reprint', 'refund', 'drawer', 'report', 'test', 'bill'));
