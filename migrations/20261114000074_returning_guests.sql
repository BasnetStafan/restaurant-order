-- KR-1, returning guests (spec 15.4 TA-4, 2026-12-28). A phone
-- whose visit to the table was billed today may start a new visit
-- there. The new phone row names the ended visit it comes from, so
-- the rest of the same party can join it, and a visit nobody but
-- returning phones ever touched can make way for the next party.
-- NULL for every other phone. No customer identity is stored.

ALTER TABLE table_session_phones
    ADD COLUMN returned_from BIGINT REFERENCES table_sessions (id) ON DELETE SET NULL;
