-- DV-13: who moved the session to the bill. NULL means the
-- guest asked for the bill from the table; a staff id means
-- staff started billing. Cleared when the bill is unlocked.
ALTER TABLE table_sessions
    ADD COLUMN bill_started_by BIGINT REFERENCES staff (id) ON DELETE SET NULL;
