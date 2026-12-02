-- Full AirREGI register (Basnet 2026-12-02, from his photo of
-- the order-entry screen): two register-only line features.
--
-- 1. A per-line eat-in / takeout tax toggle (the photo's
--    per-line イートイン/テイクアウト switch): a reduced-rate
--    (8%) line switched to eat-in is taxed at the standard
--    10% -- the Japanese rule that the reduced rate applies
--    to takeout only. NULL keeps the historical behaviour
--    (the item's registered rate, used by every phone cart).
--    The kind is snapshotted onto the order line at
--    placement, next to the effective rate it produced.
--
-- 2. Custom (ad-hoc) items (the photo's カスタム商品): a
--    register line with no menu item behind it -- a name, a
--    tax-inclusive price and a tax rate keyed in at the
--    counter. cart_lines.item_id therefore becomes nullable;
--    the custom columns carry the line's display data, and
--    placement snapshots them onto the order line exactly
--    like a menu item's (order_items.item_id was already
--    nullable). Custom lines never merge and cannot be
--    reordered from history (the reorder path skips lines
--    with no master item, as it already does for deleted
--    items).
ALTER TABLE cart_lines ALTER COLUMN item_id DROP NOT NULL;
ALTER TABLE cart_lines
    ADD COLUMN tax_kind TEXT CHECK (tax_kind IN ('eat_in', 'takeout')),
    ADD COLUMN custom_name TEXT,
    ADD COLUMN custom_price_yen BIGINT CHECK (custom_price_yen >= 0),
    ADD COLUMN custom_tax_rate INTEGER CHECK (custom_tax_rate IN (8, 10));
ALTER TABLE order_items
    ADD COLUMN tax_kind TEXT CHECK (tax_kind IN ('eat_in', 'takeout'));
