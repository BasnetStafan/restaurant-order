-- Items register a consumption-tax class, not a bare rate
-- (spec section 5.4, DV-2).
--
-- 'standard' is taxed at 10% wherever it is consumed;
-- 'reduced' (food and non-alcoholic drink) is 8% when taken
-- out and 10% when eaten in. The rate an order line is taxed
-- at is resolved when the order is placed and snapshotted on
-- order_items.tax_rate, as before.
--
-- Backfill (owner decision WQ-2): an item stored at 8% is
-- 'reduced', an item stored at 10% is 'standard'.
--
-- menu_items.tax_rate and cart_lines.custom_tax_rate stay
-- (written alongside the class: reduced -> 8, standard -> 10)
-- and are dropped by a later, separately reviewed migration.
ALTER TABLE menu_items ADD COLUMN tax_class TEXT;
UPDATE menu_items
   SET tax_class = CASE tax_rate WHEN 8 THEN 'reduced' ELSE 'standard' END;
ALTER TABLE menu_items
    ALTER COLUMN tax_class SET NOT NULL,
    ADD CONSTRAINT menu_items_tax_class_check
        CHECK (tax_class IN ('standard', 'reduced'));

ALTER TABLE cart_lines ADD COLUMN custom_tax_class TEXT
    CONSTRAINT cart_lines_custom_tax_class_check
        CHECK (custom_tax_class IN ('standard', 'reduced'));
UPDATE cart_lines
   SET custom_tax_class = CASE custom_tax_rate WHEN 8 THEN 'reduced' ELSE 'standard' END
 WHERE custom_tax_rate IS NOT NULL;
