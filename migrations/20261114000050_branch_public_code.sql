-- Spec alignment Phase 5, DV-5: takeout per branch.
--
-- Each branch gets a short public code for its takeout link,
-- /takeout/b/<code>. Existing branches start as b<id>.
ALTER TABLE branches ADD COLUMN public_code TEXT;
UPDATE branches SET public_code = 'b' || id;
ALTER TABLE branches
    ALTER COLUMN public_code SET NOT NULL,
    ADD CONSTRAINT branches_public_code_key UNIQUE (public_code),
    ADD CONSTRAINT branches_public_code_check
        CHECK (public_code ~ '^[a-z0-9][a-z0-9-]{0,31}$');

-- Table labels are unique inside a branch, not across the shop
-- (two branches may both have "Table 1").
ALTER TABLE dining_tables DROP CONSTRAINT dining_tables_label_key;
ALTER TABLE dining_tables
    ADD CONSTRAINT dining_tables_branch_label_key UNIQUE (branch_id, label);

-- The branch each phone takeout cart belongs to. A cart key
-- with no row here is the default branch's (carts made before
-- this change).
CREATE TABLE takeout_carts (
    cart_key   TEXT PRIMARY KEY,
    branch_id  BIGINT NOT NULL REFERENCES branches (id),
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
