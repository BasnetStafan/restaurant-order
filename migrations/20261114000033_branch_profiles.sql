-- Migration 33: branches (platform programme W1) —
-- the shop profile and the printer settings become
-- per-branch rows.
--
-- Both were pinned singletons (id = 1). The pin comes
-- off, each row gains its branch (the existing row is
-- branch 1's), and a unique index keeps exactly one
-- row per branch; saving a branch's row for the first
-- time inserts it (the repositories upsert on
-- branch_id).

ALTER TABLE shop_profile DROP CONSTRAINT shop_profile_id_check;
ALTER TABLE shop_profile
    ADD COLUMN branch_id BIGINT NOT NULL DEFAULT 1 REFERENCES branches(id);
CREATE UNIQUE INDEX uq_shop_profile_branch ON shop_profile (branch_id);

ALTER TABLE printer_settings
    ADD COLUMN branch_id BIGINT NOT NULL DEFAULT 1 REFERENCES branches(id);
CREATE UNIQUE INDEX uq_printer_settings_branch ON printer_settings (branch_id);
