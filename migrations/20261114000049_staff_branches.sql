-- Spec alignment Phase 5, DV-4: branch reach by role.
--
-- An Administrator may use their home branch plus the
-- branches listed here. Owner and Super Administrator reach
-- every active branch; every other role (Custom included)
-- works in its home branch only. The table starts empty.
CREATE TABLE staff_branches (
    staff_id  BIGINT NOT NULL REFERENCES staff (id),
    branch_id BIGINT NOT NULL REFERENCES branches (id),
    PRIMARY KEY (staff_id, branch_id)
);
CREATE INDEX idx_staff_branches_branch ON staff_branches (branch_id);

-- Owner decision 2026-12-07: the install account (id 1) was
-- created as Super Administrator; a later save stored it as
-- Custom. It gets its role back so it keeps every branch.
UPDATE staff SET role = 'super_admin' WHERE id = 1 AND role IS NULL;
