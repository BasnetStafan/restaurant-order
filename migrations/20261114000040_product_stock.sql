-- W6 (workbook: docs/workbooks/WORKBOOK_STOCK.md):
-- product-level stock. menu_items gains a nullable count
-- (NULL = untracked: the item never blocks and never
-- decrements, exactly the pre-W6 behaviour for every
-- existing row) and a nullable low-stock threshold for
-- the staff list highlight and the dashboard alert.
-- stock_movements is the append-only ledger every stock
-- change writes: sales ride the placement transaction,
-- restores ride the cancel/void/sweep transaction, and
-- manual adjustments carry the staff reason.

ALTER TABLE menu_items ADD COLUMN stock_quantity BIGINT;
ALTER TABLE menu_items ADD COLUMN low_stock_threshold BIGINT;

ALTER TABLE menu_items
    ADD CONSTRAINT menu_items_stock_quantity_check
    CHECK (stock_quantity IS NULL OR stock_quantity >= 0);
ALTER TABLE menu_items
    ADD CONSTRAINT menu_items_low_stock_threshold_check
    CHECK (low_stock_threshold IS NULL OR low_stock_threshold >= 0);

CREATE TABLE stock_movements (
    id BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    item_id BIGINT NOT NULL REFERENCES menu_items (id),
    branch_id BIGINT NOT NULL REFERENCES branches (id),
    delta BIGINT NOT NULL,
    kind TEXT NOT NULL,
    note TEXT,
    order_id BIGINT REFERENCES orders (id),
    staff_id BIGINT REFERENCES staff (id),
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT stock_movements_kind_check
        CHECK (kind IN ('sale', 'adjust', 'waste', 'restore'))
);

CREATE INDEX idx_stock_movements_item
    ON stock_movements (item_id, created_at DESC);
CREATE INDEX idx_stock_movements_branch
    ON stock_movements (branch_id, created_at DESC);
