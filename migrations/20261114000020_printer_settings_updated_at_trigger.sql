-- Migration 20: the printer_settings updated_at trigger
-- (code review 2026-11-21, CR-04).
--
-- Migration 19 created printer_settings without the
-- shared set_updated_at() trigger every comparable table
-- carries, so the save path stamped updated_at by hand.
-- Attach the trigger; the save path's hand-written stamp
-- is removed in the same change, and the row's stamp now
-- follows the one house rule.

CREATE TRIGGER trg_printer_settings_set_updated_at
    BEFORE UPDATE ON printer_settings
    FOR EACH ROW EXECUTE FUNCTION set_updated_at();
