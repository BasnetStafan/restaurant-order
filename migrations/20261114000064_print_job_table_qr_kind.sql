-- A table's QR on paper: a "table_qr" print job. The row
-- carries no link, token or label: the ordering link is
-- held in process memory for a short window and rendered
-- at serve time, so table links stay hash-only in the
-- database.
ALTER TABLE print_jobs DROP CONSTRAINT print_jobs_kind_check;
ALTER TABLE print_jobs ADD CONSTRAINT print_jobs_kind_check
    CHECK (kind IN ('kitchen', 'receipt', 'reprint', 'refund', 'drawer', 'report', 'test', 'bill', 'formal_receipt', 'table_qr'));
