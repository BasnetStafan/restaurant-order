-- The showcase shop's homepage copy (branch 1), kept as
-- shop data since phase 4 (B8). Idempotent: it fills the
-- copy only while branch 1's hero title is still empty, so
-- an owner's own edits are never overwritten. Run by
-- scripts/cleanup_fixtures.sh after its proven backup.
UPDATE shop_profile SET
    landing_tagline = 'ネパール家庭料理',
    landing_tagline_en = 'Nepali home cooking',
    landing_hero_title = 'ヒマラヤの食卓を、そのまま東京へ。',
    landing_hero_title_en = 'The Himalayan table, brought to Tokyo.',
    landing_story_title = '私たちの物語',
    landing_story_title_en = 'Our story',
    landing_story_body = 'カトマンズの台所では、食事は家族が集う時間です。Timmurはその台所を東京に移してきました。モモは毎日店内で手包みし、スパイスは香りを残して挽き、ダルは朝いちばんに炊き上げます。ダルバート、セクワ、ジョールモモ——ネパールの毎日のごちそうを、家庭の味のままお出しします。',
    landing_story_body_en = 'In a Kathmandu kitchen, a meal is how a family gathers. Timmur brings that kitchen to Tokyo: momo folded by hand every day, spices ground to keep their aroma, dal simmered fresh each morning. Dal bhat, sekuwa, jhol momo - the everyday feast of Nepal, served the home-style way.',
    landing_marquee = 'STEAM MOMO • DAL BHAT • SEKUWA • THUKPA • TANDOORI • CHOWMEIN • JHOL MOMO • LASSI • ',
    landing_marquee_en = 'STEAM MOMO • DAL BHAT • SEKUWA • THUKPA • TANDOORI • CHOWMEIN • JHOL MOMO • LASSI • ',
    landing_story_item_id = (SELECT id FROM menu_items
        WHERE branch_id = 1 AND name_en = 'Dinner Thali Set' AND is_active
        AND image_path IS NOT NULL AND image_path <> '' ORDER BY id LIMIT 1)
WHERE branch_id = 1 AND landing_hero_title = '';
