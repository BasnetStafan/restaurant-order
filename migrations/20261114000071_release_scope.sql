-- First-release scope (owner, 2026-12-26; WORKBOOK_RELEASE_SCOPE.md).
--
-- Takeout ships switched off: a per-branch switch on the shop
-- profile, off for every existing and new branch (branch 1 included).
-- No takeout code or data is removed; switching it on restores the
-- pages. REL-16 / REL-17 reopen when a branch switches it on.
ALTER TABLE shop_profile
    ADD COLUMN takeout_enabled BOOLEAN NOT NULL DEFAULT false;

-- The qualified-invoice issuer name (the registered name), printed on
-- the formal receipt and the refund slip when set; empty prints nothing.
ALTER TABLE shop_profile
    ADD COLUMN invoice_issuer_name TEXT NOT NULL DEFAULT '';
