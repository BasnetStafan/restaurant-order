-- UX-M7 / UQ5-9 (owner, 2026-12-12): the permission key
-- qr_reset, held only by the Super Administrator and
-- Restaurant Owner presets. Existing accounts saved with
-- either role get it; every other account (Custom included)
-- is untouched. Permissions stay a TEXT[] checked in code.
UPDATE staff
   SET permissions = array_append(permissions, 'qr_reset')
 WHERE role IN ('super_admin', 'owner')
   AND NOT ('qr_reset' = ANY (permissions));
