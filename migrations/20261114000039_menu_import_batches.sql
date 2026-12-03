-- W5 (workbook section 4): CSV menu import batches. The
-- import flow is upload -> validate -> preview -> confirm;
-- the validated payload and its report must survive across
-- requests, so they are stored as a batch row (the EC
-- csv_import_batches pattern). A batch applies at most
-- once (applied_at) and only under the branch it was
-- uploaded in. The workbook records why this sub-build
-- takes a migration the plan did not sketch.

CREATE TABLE menu_import_batches (
    id BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    branch_id BIGINT NOT NULL REFERENCES branches (id),
    staff_id BIGINT NOT NULL REFERENCES staff (id),
    kind TEXT NOT NULL,
    payload TEXT NOT NULL,
    report TEXT NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    applied_at TIMESTAMPTZ
);

CREATE INDEX idx_menu_import_batches_branch
    ON menu_import_batches (branch_id, created_at DESC);
