-- KR-1, the visit ends at payment (spec 15.4,
-- WORKBOOK_TABLE_ACCESS section 3). Each phone that joins a
-- table's visit gets a row: its right to change that visit.
-- Refused attempts are kept append-only for the staff notices.
-- Table tokens and dining_tables are unchanged (A2).

CREATE TABLE table_session_phones (
    id BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    table_session_id BIGINT NOT NULL REFERENCES table_sessions (id) ON DELETE CASCADE,
    phone_no INT NOT NULL CHECK (phone_no > 0),
    joined_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    removed_at TIMESTAMPTZ,
    removed_by BIGINT REFERENCES staff (id),
    -- 'removed': staff removed this phone (it sees the
    -- visit-ended page for this visit); 'reset': staff reset
    -- every phone (each may scan again and rejoin).
    removal TEXT CHECK (removal IN ('removed', 'reset')),
    CHECK ((removed_at IS NULL) = (removal IS NULL)),
    UNIQUE (table_session_id, phone_no)
);

CREATE TABLE table_access_events (
    id BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    branch_id BIGINT NOT NULL REFERENCES branches (id),
    table_id BIGINT NOT NULL REFERENCES dining_tables (id) ON DELETE CASCADE,
    table_session_id BIGINT REFERENCES table_sessions (id) ON DELETE SET NULL,
    kind TEXT NOT NULL CHECK (kind IN ('join_refused', 'add_refused', 'order_refused', 'action_refused')),
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX table_access_events_branch_created ON table_access_events (branch_id, created_at);

-- The phone that placed a dine-in round; NULL for counter
-- entry, takeout and every order placed before this change.
ALTER TABLE orders ADD COLUMN phone_id BIGINT REFERENCES table_session_phones (id);

-- Grants: the runtime role takes them at boot (db.rs). The phones are
-- kept, never deleted by the app (SELECT, INSERT, UPDATE); the access
-- events join the append-only ledgers (SELECT, INSERT).
