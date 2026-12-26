-- Every branch has its printer settings row (FN-1, workbook
-- WORKBOOK_SAFETY_FIXES SF-22).
--
-- New branches are now created with the row. Branches made
-- before that had none, and their Printers form could not
-- save. This gives each of them an empty row (both stations
-- unset, so the branch keeps printing through the configured
-- defaults until someone saves the form). Insert-only and
-- idempotent: a rerun finds every branch covered.
INSERT INTO printer_settings (id, branch_id)
SELECT (SELECT COALESCE(MAX(id), 0) FROM printer_settings)
           + row_number() OVER (ORDER BY b.id),
       b.id
FROM branches b
WHERE NOT EXISTS (SELECT 1 FROM printer_settings p WHERE p.branch_id = b.id);
