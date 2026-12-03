-- W5 (menu completion, workbook docs/workbooks/WORKBOOK_MENU.md
-- section 1): subcategories. A category may name ONE parent
-- category; two levels maximum is enforced in the service
-- (the parent must be top-level, and a category that has
-- children cannot gain a parent), so the schema stays a
-- plain nullable self-reference. NULL = top level: every
-- existing category is unchanged.

ALTER TABLE menu_categories
    ADD COLUMN parent_id BIGINT REFERENCES menu_categories (id);

CREATE INDEX idx_menu_categories_parent
    ON menu_categories (parent_id) WHERE parent_id IS NOT NULL;
