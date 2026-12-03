-- Billing floor: the order the floor shows its tables
-- in. Staff arrange it on the billing screen itself
-- (long-press a tile to rearrange); the arrangement is
-- the branch's floor, shared by every device, so it
-- lives on the table row. Existing tables take the
-- label order they already show in.

ALTER TABLE dining_tables ADD COLUMN floor_order INTEGER NOT NULL DEFAULT 0;

UPDATE dining_tables t
SET floor_order = sub.rn
FROM (
    SELECT id, ROW_NUMBER() OVER (PARTITION BY branch_id ORDER BY label, id) AS rn
    FROM dining_tables
) sub
WHERE t.id = sub.id;
