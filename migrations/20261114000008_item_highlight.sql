-- Menu item highlight flag (bring-in pass, 2026-11-14):
-- the restaurant form of the EC store's card badges. Staff
-- flag a dish as a best-seller ('popular') or a house
-- recommendation ('recommended'); the customer cards carry
-- the badge. Empty means no badge.
ALTER TABLE menu_items
    ADD COLUMN highlight TEXT NOT NULL DEFAULT ''
    CHECK (highlight IN ('', 'popular', 'recommended'));
