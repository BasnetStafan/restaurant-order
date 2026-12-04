-- Exactly one system ("Uncategorised") category per branch.
--
-- ensure_system_category checked before inserting, but two
-- concurrent transactions could both pass the check and both
-- insert (the 2026-12-04 usage audit found the invariant was
-- convention, not structure: 61 system categories existed,
-- one per accumulated fixture branch, with nothing at the
-- database level preventing two for one branch). This
-- partial unique index makes the invariant structural; the
-- repository insert now resolves conflicts against it.
CREATE UNIQUE INDEX menu_categories_one_system_per_branch
    ON menu_categories (branch_id)
    WHERE is_system;
