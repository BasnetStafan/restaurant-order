-- Reskin build (Basnet 2026-12-03: Airレジ back-office
-- admin + product/category registration): the registration
-- fields the Airレジ-style screens carry.
--
-- menu_categories gains the short name (略称, shown on the
-- register and the home menu in place of the full name
-- when set), an optional category code, a stored tile
-- colour (the fixed 12-colour palette index; NULL keeps
-- the historical rotation colour), and the system flag
-- marking each branch's seeded "Uncategorised" category.
-- Deleting a category reassigns its items to that
-- category (never deletes them) and lifts its
-- subcategories to top level; the system category itself
-- cannot be deleted.
--
-- menu_items gains the product code, barcode and cost
-- price (原価) of the Airレジ product detail screen. All
-- three are optional registration data: codes and barcodes
-- feed the staff items search, the cost price is
-- staff-only master data (no money path reads it).

ALTER TABLE menu_categories ADD COLUMN short_name TEXT;
ALTER TABLE menu_categories ADD COLUMN code TEXT;
ALTER TABLE menu_categories ADD COLUMN color_index INTEGER;
ALTER TABLE menu_categories
    ADD COLUMN is_system BOOLEAN NOT NULL DEFAULT false;

ALTER TABLE menu_categories
    ADD CONSTRAINT menu_categories_color_index_check
    CHECK (color_index IS NULL OR (color_index >= 0 AND color_index < 12));

ALTER TABLE menu_items ADD COLUMN code TEXT;
ALTER TABLE menu_items ADD COLUMN barcode TEXT;
ALTER TABLE menu_items ADD COLUMN cost_price_yen BIGINT;

ALTER TABLE menu_items
    ADD CONSTRAINT menu_items_cost_price_check
    CHECK (cost_price_yen IS NULL OR cost_price_yen >= 0);

-- One system "Uncategorised" category per existing
-- branch, at the end of the menu order. Branches created
-- later are seeded by the branch service.
INSERT INTO menu_categories (branch_id, name, name_en, display_order, is_active, is_system)
SELECT b.id, '未設定', 'Uncategorised', 999999, true, true
FROM branches b
WHERE NOT EXISTS (
    SELECT 1 FROM menu_categories c
    WHERE c.branch_id = b.id AND c.is_system
);
