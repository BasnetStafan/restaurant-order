-- Migration 59: the setup checklist's "not applicable"
-- marks (UX Wave 4, M2; owner answers UQ4-1/UQ4-2,
-- 2026-12-12).
--
-- Every other checklist step is read from the data it
-- describes (the shop profile, a test print that printed,
-- active items, tables, staff). The one thing the data
-- cannot say is that a step does not apply to this
-- branch, so that alone is stored: one row per branch and
-- step, removed again when the mark is undone. Both moves
-- are audited.

CREATE TABLE setup_checklist_marks (
    branch_id BIGINT NOT NULL REFERENCES branches(id),
    step TEXT NOT NULL CHECK (step IN
        ('shop', 'invoice', 'day_start', 'printers', 'menu', 'tables', 'staff')),
    marked_by BIGINT REFERENCES staff(id),
    marked_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (branch_id, step)
);
