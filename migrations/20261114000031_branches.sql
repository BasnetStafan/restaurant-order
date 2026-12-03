-- Migration 31: branches (platform programme W1).
--
-- The branches table and branch_id on the master tables
-- (dining tables, menu categories and items, staff home
-- branch). Every existing row lands in the default
-- branch (id 1, "Main") the migration seeds first, so a
-- one-branch shop behaves exactly as before; see
-- docs/workbooks/WORKBOOK_BRANCHES.md.

CREATE TABLE branches (
    id BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    name TEXT NOT NULL,
    name_en TEXT NOT NULL DEFAULT '',
    address TEXT NOT NULL DEFAULT '',
    phone TEXT NOT NULL DEFAULT '',
    is_active BOOLEAN NOT NULL DEFAULT TRUE,
    display_order INTEGER NOT NULL DEFAULT 0,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_by BIGINT REFERENCES staff(id)
);

INSERT INTO branches (name, name_en, display_order)
VALUES ('Main', 'Main', 0);

ALTER TABLE dining_tables
    ADD COLUMN branch_id BIGINT NOT NULL DEFAULT 1 REFERENCES branches(id);
ALTER TABLE menu_categories
    ADD COLUMN branch_id BIGINT NOT NULL DEFAULT 1 REFERENCES branches(id);
ALTER TABLE menu_items
    ADD COLUMN branch_id BIGINT NOT NULL DEFAULT 1 REFERENCES branches(id);
ALTER TABLE staff
    ADD COLUMN home_branch_id BIGINT NOT NULL DEFAULT 1 REFERENCES branches(id);

CREATE INDEX idx_dining_tables_branch ON dining_tables (branch_id);
CREATE INDEX idx_menu_categories_branch ON menu_categories (branch_id);
CREATE INDEX idx_menu_items_branch ON menu_items (branch_id);
