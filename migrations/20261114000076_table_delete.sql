-- Deleting an inactive table (WORKBOOK_TABLE_DELETE). The row is
-- kept, because past visits, orders and payments refer to it;
-- deleted_at takes it out of every list and every QR lookup.
ALTER TABLE dining_tables
    ADD COLUMN deleted_at TIMESTAMPTZ,
    ADD CONSTRAINT dining_tables_deleted_inactive_check
        CHECK (deleted_at IS NULL OR NOT is_active);

-- A deleted table's label is free for a new one.
ALTER TABLE dining_tables DROP CONSTRAINT dining_tables_branch_label_key;
CREATE UNIQUE INDEX dining_tables_branch_label_key
    ON dining_tables (branch_id, label) WHERE deleted_at IS NULL;
