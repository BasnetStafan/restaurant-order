-- W5 (workbook section 3): scheduled availability. Items
-- and categories each gain an optional availability window:
-- a date range, a weekday mask (bit 0 = Monday .. bit 6 =
-- Sunday) and a time-of-day range (start > end reads as an
-- overnight window). Every column NULL = always available,
-- so all existing rows behave exactly as before. The window
-- is evaluated in ONE place (menu_repository::window_allows)
-- against JST now.

ALTER TABLE menu_items ADD COLUMN available_from DATE;
ALTER TABLE menu_items ADD COLUMN available_to DATE;
ALTER TABLE menu_items ADD COLUMN available_weekdays SMALLINT;
ALTER TABLE menu_items ADD COLUMN available_start_time TIME;
ALTER TABLE menu_items ADD COLUMN available_end_time TIME;

ALTER TABLE menu_categories ADD COLUMN available_from DATE;
ALTER TABLE menu_categories ADD COLUMN available_to DATE;
ALTER TABLE menu_categories ADD COLUMN available_weekdays SMALLINT;
ALTER TABLE menu_categories ADD COLUMN available_start_time TIME;
ALTER TABLE menu_categories ADD COLUMN available_end_time TIME;
