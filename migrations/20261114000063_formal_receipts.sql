-- The formal receipt (正式な領収書): a counter-station print
-- carrying the recipient name (宛名) and description
-- (但し書き) a business guest asks for. The issuance is a
-- record first (who it was made out to, for what, how
-- much, by whom); the print job renders from that record
-- at serve time, like every other paper. A session's
-- second and later records print as reissues (再発行).
CREATE TABLE formal_receipts (
    id BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    branch_id BIGINT NOT NULL,
    table_session_id BIGINT NOT NULL,
    recipient_name TEXT NOT NULL DEFAULT '',
    description TEXT NOT NULL,
    amount_yen BIGINT NOT NULL,
    issued_by BIGINT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX formal_receipts_session_idx
    ON formal_receipts (table_session_id, id);

ALTER TABLE print_jobs
    ADD COLUMN formal_receipt_id BIGINT REFERENCES formal_receipts (id);

ALTER TABLE print_jobs DROP CONSTRAINT print_jobs_kind_check;
ALTER TABLE print_jobs ADD CONSTRAINT print_jobs_kind_check
    CHECK (kind IN ('kitchen', 'receipt', 'reprint', 'refund', 'drawer', 'report', 'test', 'bill', 'formal_receipt'));
