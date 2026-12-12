-- Print cluster (owner decisions 2026-12-12).
--
-- A. The English order slip prints option names in English.
-- Option groups and values already carry name_en; the
-- snapshots taken onto cart lines and order lines kept only
-- the Japanese names, so the slip could not read them. Both
-- snapshot tables gain the English names, taken at selection
-- time like the Japanese ones. Rows written before this keep
-- NULL and the slip falls back to the Japanese name.
ALTER TABLE cart_line_options
    ADD COLUMN option_name_en TEXT,
    ADD COLUMN value_name_en TEXT;
ALTER TABLE order_item_options
    ADD COLUMN option_name_en TEXT,
    ADD COLUMN value_name_en TEXT;

-- C. A claimed CloudPRNT job's bytes are served once per
-- claim: the first fetch stamps this, and a second fetch under
-- the same token is refused, so a claimed job can never be
-- handed to the printer twice inside its claim window.
ALTER TABLE print_jobs
    ADD COLUMN cloudprnt_served_at TIMESTAMPTZ;
