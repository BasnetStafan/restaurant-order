-- AirREGI programme Phase 3 (design section 3.2): discounts
-- are stored as entered (kind + value) plus as resolved
-- (discount_yen). order_items.line_total_yen becomes the
-- NET line total (gross minus the item discount); every
-- existing sum then reads post-discount by construction.
-- cart_lines carries the same three columns so an item
-- discount set at the register survives until placement
-- snapshots it onto the order line (the design names the
-- cart line as the entry-time attachment point).
ALTER TABLE order_items
    ADD COLUMN discount_kind TEXT CHECK (discount_kind IN ('yen', 'percent')),
    ADD COLUMN discount_value BIGINT,
    ADD COLUMN discount_yen BIGINT NOT NULL DEFAULT 0;
ALTER TABLE cart_lines
    ADD COLUMN discount_kind TEXT CHECK (discount_kind IN ('yen', 'percent')),
    ADD COLUMN discount_value BIGINT,
    ADD COLUMN discount_yen BIGINT NOT NULL DEFAULT 0;
ALTER TABLE orders
    ADD COLUMN bill_discount_kind TEXT CHECK (bill_discount_kind IN ('yen', 'percent')),
    ADD COLUMN bill_discount_value BIGINT,
    ADD COLUMN bill_discount_yen BIGINT NOT NULL DEFAULT 0,
    ADD COLUMN bill_discount_label TEXT;
ALTER TABLE table_sessions
    ADD COLUMN bill_discount_kind TEXT CHECK (bill_discount_kind IN ('yen', 'percent')),
    ADD COLUMN bill_discount_value BIGINT,
    ADD COLUMN bill_discount_yen BIGINT NOT NULL DEFAULT 0,
    ADD COLUMN bill_discount_label TEXT;
