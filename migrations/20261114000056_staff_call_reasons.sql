-- UX-G3 call staff with a reason (owner decision 2026-12-06, Q3;
-- UQ5-5 answered 2026-12-12): the guest picks Water, Cutlery,
-- Question or Other. The codes are stored on the call; a second
-- reason while the call is open is appended to the same call.
-- Calls made before this migration keep an empty list and read
-- as a plain call. No free text is ever stored.
ALTER TABLE staff_calls
    ADD COLUMN reasons TEXT[] NOT NULL DEFAULT '{}'
    CONSTRAINT staff_calls_reasons_check
    CHECK (reasons <@ ARRAY['water', 'cutlery', 'question', 'other']::TEXT[]);
