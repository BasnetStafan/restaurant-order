-- Printer setup page (Basnet, 2026-11-20): the printer
-- settings move into the database so they can be edited
-- from the admin page; the server config file stays as
-- the fallback for every field left unset here.
--
-- Single-row table in the shop_profile shape (id = 1,
-- seeded by this migration). Every settings column is
-- nullable: NULL means "not set on the page — use the
-- config file's value", so a fresh install and every
-- existing suite behave exactly as before this page
-- existed. The CloudPRNT credential is stored like the
-- other values; it is only ever rendered back masked.
CREATE TABLE printer_settings (
    id BIGINT PRIMARY KEY,
    kitchen_channel TEXT,
    kitchen_host TEXT,
    kitchen_port INTEGER,
    kitchen_mac TEXT,
    kitchen_format TEXT,
    counter_channel TEXT,
    counter_host TEXT,
    counter_port INTEGER,
    counter_mac TEXT,
    counter_format TEXT,
    cloudprnt_username TEXT,
    cloudprnt_credential TEXT,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_by BIGINT REFERENCES staff(id)
);

INSERT INTO printer_settings (id) VALUES (1);
