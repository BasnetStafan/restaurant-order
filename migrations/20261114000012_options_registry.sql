-- Phase D: options become a master registry. Until now an
-- option group belonged to exactly one menu item
-- (item_options.item_id) and the same size/topping group
-- was re-typed per dish. Now groups and their values are
-- registered once (option_groups / option_values) and
-- ATTACHED to items (item_option_attachments); the item
-- page offers the groups attached to it.
--
-- Conversion: existing per-item groups are deduped by
-- (name, name_en) plus an IDENTICAL value set (name,
-- name_en, price delta, display order, active flag) —
-- groups that merely share a name but differ in values
-- stay separate registry entries. Attachments reproduce
-- today's item -> groups mapping (with the per-item
-- display order), and cart_line_options rows are remapped
-- to the new value IDs before the old tables go away.
-- Order lines are pure snapshots and are not touched.

CREATE TABLE option_groups (
    id BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    name TEXT NOT NULL,
    name_en TEXT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_by BIGINT
);

CREATE TRIGGER trg_option_groups_set_updated_at
    BEFORE UPDATE ON option_groups
    FOR EACH ROW EXECUTE FUNCTION set_updated_at();

CREATE TABLE option_values (
    id BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    group_id BIGINT NOT NULL REFERENCES option_groups (id) ON DELETE CASCADE,
    name TEXT NOT NULL,
    name_en TEXT,
    price_delta_yen BIGINT NOT NULL DEFAULT 0,
    display_order INTEGER NOT NULL DEFAULT 0,
    is_active BOOLEAN NOT NULL DEFAULT true,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_by BIGINT
);

CREATE INDEX idx_option_values_group ON option_values (group_id, display_order, id);

CREATE TRIGGER trg_option_values_set_updated_at
    BEFORE UPDATE ON option_values
    FOR EACH ROW EXECUTE FUNCTION set_updated_at();

CREATE TABLE item_option_attachments (
    item_id BIGINT NOT NULL REFERENCES menu_items (id) ON DELETE CASCADE,
    group_id BIGINT NOT NULL REFERENCES option_groups (id) ON DELETE CASCADE,
    display_order INTEGER NOT NULL DEFAULT 0,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (item_id, group_id)
);

CREATE INDEX idx_item_option_attachments_item
    ON item_option_attachments (item_id, display_order, group_id);

-- The dedupe signature of every existing group: its names
-- plus the full ordered value set.
CREATE TEMP TABLE _option_sig AS
SELECT io.id AS old_id,
       md5(io.name || '|' || COALESCE(io.name_en, '') || '|' || COALESCE((
           SELECT string_agg(
               v.name || '|' || COALESCE(v.name_en, '') || '|' ||
               v.price_delta_yen::text || '|' || v.display_order::text || '|' ||
               v.is_active::text, ';' ORDER BY v.display_order, v.id)
           FROM item_option_values v WHERE v.option_id = io.id), '')) AS sig
FROM item_options io;

CREATE TEMP TABLE _option_group_map (old_id BIGINT PRIMARY KEY, new_id BIGINT NOT NULL);
CREATE TEMP TABLE _option_value_map (old_id BIGINT PRIMARY KEY, new_id BIGINT NOT NULL);

DO $$
DECLARE
    cls RECORD;
    rep item_options%ROWTYPE;
    new_group_id BIGINT;
    val item_option_values%ROWTYPE;
    new_value_id BIGINT;
BEGIN
    FOR cls IN SELECT sig, MIN(old_id) AS rep_id FROM _option_sig GROUP BY sig LOOP
        SELECT * INTO rep FROM item_options WHERE id = cls.rep_id;
        INSERT INTO option_groups (name, name_en, updated_by)
        VALUES (rep.name, rep.name_en, rep.updated_by)
        RETURNING id INTO new_group_id;
        INSERT INTO _option_group_map (old_id, new_id)
        SELECT old_id, new_group_id FROM _option_sig WHERE sig = cls.sig;
        FOR val IN SELECT * FROM item_option_values
                   WHERE option_id = rep.id ORDER BY display_order, id LOOP
            INSERT INTO option_values
                (group_id, name, name_en, price_delta_yen, display_order, is_active, updated_by)
            VALUES
                (new_group_id, val.name, val.name_en, val.price_delta_yen,
                 val.display_order, val.is_active, val.updated_by)
            RETURNING id INTO new_value_id;
            INSERT INTO _option_value_map (old_id, new_id)
            SELECT v.id, new_value_id
            FROM item_option_values v
            JOIN _option_sig s ON s.old_id = v.option_id
            WHERE s.sig = cls.sig
              AND v.name = val.name
              AND v.name_en IS NOT DISTINCT FROM val.name_en
              AND v.price_delta_yen = val.price_delta_yen
              AND v.display_order = val.display_order
              AND v.is_active = val.is_active;
        END LOOP;
    END LOOP;
END $$;

-- Attachments reproduce today's item -> group mapping.
INSERT INTO item_option_attachments (item_id, group_id, display_order)
SELECT io.item_id, m.new_id, io.display_order
FROM item_options io
JOIN _option_group_map m ON m.old_id = io.id;

-- Live carts point at the new value IDs.
UPDATE cart_line_options c
SET option_value_id = m.new_id
FROM _option_value_map m
WHERE c.option_value_id = m.old_id;

ALTER TABLE cart_line_options
    DROP CONSTRAINT cart_line_options_option_value_id_fkey,
    ADD CONSTRAINT cart_line_options_option_value_id_fkey
        FOREIGN KEY (option_value_id) REFERENCES option_values (id);

DROP TABLE item_option_values;
DROP TABLE item_options;
