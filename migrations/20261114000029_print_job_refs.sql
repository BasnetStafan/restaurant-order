-- AirREGI programme: print jobs for the new kinds need a
-- record to render from. Refund slips render their refund;
-- closing reports render their closing row. (Drawer-kick
-- jobs render nothing but the kick itself.)
ALTER TABLE print_jobs
    ADD COLUMN refund_id BIGINT REFERENCES refunds (id),
    ADD COLUMN closing_id BIGINT REFERENCES register_closings (id);
