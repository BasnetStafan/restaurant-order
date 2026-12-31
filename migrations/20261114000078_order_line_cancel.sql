-- Cancelling one dish of an order (WORKBOOK_LINE_CANCEL): the dish
-- moves into an order of its own, which is cancelled. This names
-- the order it came from.
ALTER TABLE orders ADD COLUMN split_from BIGINT REFERENCES orders(id);
CREATE INDEX idx_orders_split_from ON orders (split_from) WHERE split_from IS NOT NULL;
