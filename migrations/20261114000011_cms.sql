-- Content management (Phase B, 2026-11-14): the restaurant form
-- of the EC store's shop settings, notices and content pages.
--
-- shop_profile is a single-row record (id pinned to 1) edited
-- from the staff Content section and shown in the customer
-- footer. The receipt's shop name stays config-driven and is
-- not read from here.
--
-- notices replace the config customer_notice band: published
-- notices render at the top of both customer menus, and the
-- config string remains only as a fallback when no notice is
-- published. Bodies are plain text, always escaped on render.
--
-- content_pages are the free-standing information pages served
-- at /info/{slug}: plain-text bodies, blank line = paragraph.

CREATE TABLE shop_profile (
    id INTEGER PRIMARY KEY CHECK (id = 1),
    shop_name TEXT NOT NULL DEFAULT '',
    phone TEXT NOT NULL DEFAULT '',
    address TEXT NOT NULL DEFAULT '',
    opening_hours TEXT NOT NULL DEFAULT '',
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_by BIGINT
);

CREATE TRIGGER trg_shop_profile_set_updated_at
    BEFORE UPDATE ON shop_profile
    FOR EACH ROW EXECUTE FUNCTION set_updated_at();

INSERT INTO shop_profile (id, shop_name) VALUES (1, 'レストラン');

CREATE TABLE notices (
    id BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    title TEXT NOT NULL DEFAULT '',
    body TEXT NOT NULL,
    title_en TEXT,
    body_en TEXT,
    is_published BOOLEAN NOT NULL DEFAULT true,
    display_order INTEGER NOT NULL DEFAULT 0,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_by BIGINT
);

CREATE INDEX idx_notices_published ON notices (is_published, display_order, id);

CREATE TRIGGER trg_notices_set_updated_at
    BEFORE UPDATE ON notices
    FOR EACH ROW EXECUTE FUNCTION set_updated_at();

CREATE TABLE content_pages (
    id BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    slug TEXT NOT NULL UNIQUE,
    title TEXT NOT NULL,
    title_en TEXT,
    body TEXT NOT NULL DEFAULT '',
    body_en TEXT,
    is_published BOOLEAN NOT NULL DEFAULT false,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_by BIGINT
);

CREATE INDEX idx_content_pages_published ON content_pages (is_published, id);

CREATE TRIGGER trg_content_pages_set_updated_at
    BEFORE UPDATE ON content_pages
    FOR EACH ROW EXECUTE FUNCTION set_updated_at();
