-- Homepage copy is shop data (phase 4, B8): each branch's
-- shop profile carries its own homepage words, in Japanese
-- and English, and the item whose photo illustrates the
-- story. Empty strings mean "not set": the homepage hides
-- the block or shows the product's neutral default.
ALTER TABLE shop_profile
    ADD COLUMN landing_tagline TEXT NOT NULL DEFAULT '',
    ADD COLUMN landing_tagline_en TEXT NOT NULL DEFAULT '',
    ADD COLUMN landing_hero_title TEXT NOT NULL DEFAULT '',
    ADD COLUMN landing_hero_title_en TEXT NOT NULL DEFAULT '',
    ADD COLUMN landing_story_title TEXT NOT NULL DEFAULT '',
    ADD COLUMN landing_story_title_en TEXT NOT NULL DEFAULT '',
    ADD COLUMN landing_story_body TEXT NOT NULL DEFAULT '',
    ADD COLUMN landing_story_body_en TEXT NOT NULL DEFAULT '',
    ADD COLUMN landing_marquee TEXT NOT NULL DEFAULT '',
    ADD COLUMN landing_marquee_en TEXT NOT NULL DEFAULT '',
    ADD COLUMN landing_story_item_id BIGINT NULL
        REFERENCES menu_items(id) ON DELETE SET NULL;
