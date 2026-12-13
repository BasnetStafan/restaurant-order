-- UX-G2 allergen and dietary tags (owner decision 2026-12-06, Q2;
-- UQ5-2, UQ5-6, UQ5-8 answered 2026-12-12).
--
-- menu_items.diet_tags: the fixed set only - the 8 allergens and
-- vegetarian / spicy. menu_items.allergens_checked: staff have
-- checked the item's allergens; until then guests see "ask staff"
-- and every allergen filter hides the item. Every existing item
-- starts unchecked.
--
-- order_items.allergen_tags: the allergens of the item AT
-- PLACEMENT (spec M3 snapshot), printed on the kitchen slip and
-- shown on the kitchen display, so a later edit or a reprint never
-- changes what the kitchen was told.
ALTER TABLE menu_items
    ADD COLUMN diet_tags TEXT[] NOT NULL DEFAULT '{}'
    CONSTRAINT menu_items_diet_tags_check
    CHECK (diet_tags <@ ARRAY['egg', 'milk', 'wheat', 'buckwheat', 'peanut', 'shrimp',
                              'crab', 'walnut', 'vegetarian', 'spicy']::TEXT[]),
    ADD COLUMN allergens_checked BOOLEAN NOT NULL DEFAULT FALSE;

ALTER TABLE order_items
    ADD COLUMN allergen_tags TEXT[] NOT NULL DEFAULT '{}'
    CONSTRAINT order_items_allergen_tags_check
    CHECK (allergen_tags <@ ARRAY['egg', 'milk', 'wheat', 'buckwheat', 'peanut', 'shrimp',
                                  'crab', 'walnut']::TEXT[]);
