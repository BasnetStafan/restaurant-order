-- Bill discounts are saved per order and per tax rate
-- (spec section 8.3, DV-1; workbook spec-alignment §6).
--
-- A table bill's discount is resolved per rate on the
-- receipt (D_r) and divided across the session's live
-- orders by largest remainder. The resulting shares are
-- stored here, so the Day report, the register closing and
-- the dashboard read the same split the receipt printed, to
-- the yen. Takeout orders write their own shares at
-- placement. A share row exists only when it is non-zero.
--
-- Rows for a session are replaced as a set whenever its
-- bill is frozen again (a discount change, a comp) and
-- deleted when the bill is unlocked.
CREATE TABLE order_discount_shares (
    order_id     BIGINT  NOT NULL REFERENCES orders (id),
    tax_rate     INTEGER NOT NULL CHECK (tax_rate IN (8, 10)),
    discount_yen BIGINT  NOT NULL CHECK (discount_yen > 0),
    PRIMARY KEY (order_id, tax_rate)
);

-- A closing stores the per-rate tax rows it certified, so a
-- reprint of a closed date shows exactly what was closed.
-- Closings recorded before this column existed keep NULL
-- and are rendered with the calculation they were closed
-- under (owner decision WQ-3: Z-closed days are never
-- recalculated).
ALTER TABLE register_closings ADD COLUMN tax_rows JSONB;
