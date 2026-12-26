-- Food and drink sections on the homepage (WORKBOOK_MENU_HOMEPAGE,
-- D9): the admin picks which categories get a section, each with
-- a story in Japanese and English and a display order. One
-- section per category per branch; the section goes with its
-- category. The homepage shows a section only while its category
-- has visible dishes.
CREATE TABLE homepage_sections (
    id BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    branch_id BIGINT NOT NULL REFERENCES branches (id) ON DELETE CASCADE,
    category_id BIGINT NOT NULL REFERENCES menu_categories (id) ON DELETE CASCADE,
    display_order INTEGER NOT NULL DEFAULT 0,
    story TEXT NOT NULL DEFAULT '',
    story_en TEXT NOT NULL DEFAULT '',
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_by BIGINT,
    UNIQUE (branch_id, category_id)
);
CREATE INDEX homepage_sections_branch_idx ON homepage_sections (branch_id, display_order, id);
