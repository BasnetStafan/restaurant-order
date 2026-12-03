-- W3 (platform programme): the staff account's stored
-- language preference for the admin i18n framework.
--
-- staff.lang holds the account's admin-UI language
-- ('en' / 'ja'); NULL means no stored preference, which
-- resolves to English. The value is validated in code on
-- every read and write (staff_text::Locale::parse), the
-- same posture as staff.role (migration 34): the column
-- records a preference, never an authority — the session
-- key written from it is re-resolved per request, and a
-- value outside the two known strings falls back to
-- English instead of breaking a render.

ALTER TABLE staff ADD COLUMN lang TEXT;
