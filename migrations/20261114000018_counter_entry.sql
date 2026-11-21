-- Counter order entry (2026-11-20): two marks.
--
-- staff.permissions is the project's first staff
-- permission list, ported from the EC store's model:
-- granted permission-area keys on the account row,
-- empty by default (default deny). The one key today
-- is 'order_update' — the counter-entry capability,
-- granted per staff member on the account form and
-- checked server-side on every register request.
--
-- orders.entered_by_staff_id stamps an order that a
-- staff member entered at the counter (the register's
-- audit mark); phone orders leave it NULL.
ALTER TABLE staff
    ADD COLUMN permissions TEXT[] NOT NULL DEFAULT '{}';
ALTER TABLE orders
    ADD COLUMN entered_by_staff_id BIGINT REFERENCES staff(id);
