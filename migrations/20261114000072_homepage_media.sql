-- Homepage pictures chosen in admin (WORKBOOK_MENU_HOMEPAGE):
-- the hero photo picked from the branch's uploaded item photos,
-- and the visit section's map image with an optional maps link.
-- Empty means unset: the homepage then falls back to the
-- automatic hero and renders the visit section without a map.
ALTER TABLE shop_profile
    ADD COLUMN landing_hero_image TEXT NOT NULL DEFAULT '',
    ADD COLUMN map_image_path TEXT NOT NULL DEFAULT '',
    ADD COLUMN map_link_url TEXT NOT NULL DEFAULT '';
