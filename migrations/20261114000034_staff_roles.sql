-- W2 (platform programme): named roles + the area permission keys.
--
-- staff.role stores the named role a save applied (NULL =
-- Custom: the stored grant set was ticked by hand). The grant
-- set in staff.permissions stays the only input to the
-- request-time checks; the role is how a set gets assigned,
-- never a second check path.
--
-- ACCESS INVARIANT: the eight new area keys (menu, orders,
-- billing, tables, content, reports, kitchen, service) gate
-- surfaces that ANY signed-in account could open before W2.
-- Every existing row therefore gains exactly those eight
-- keys here — the backfill restores precisely the reach each
-- account already had, no more (no existing key is added and
-- the three old gates are untouched) and no less (no
-- login-only surface closes on anyone). New accounts get
-- their keys from the account form / role bundles only.

ALTER TABLE staff ADD COLUMN role TEXT;

CREATE INDEX idx_staff_role ON staff (role);

UPDATE staff
SET permissions = permissions || ARRAY(
    SELECT k
    FROM unnest(ARRAY['menu', 'orders', 'billing', 'tables',
                      'content', 'reports', 'kitchen', 'service']) AS k
    WHERE NOT (k = ANY(permissions))
);
