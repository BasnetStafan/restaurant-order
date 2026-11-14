-- Session 3 fix: the routing decision is part of the order
-- snapshot. A print job renders the items routed to its
-- target AT PLACEMENT TIME; if staff later retargets an item,
-- reprints of old orders must still follow the original
-- routing.
ALTER TABLE order_items
    ADD COLUMN printer_target TEXT NOT NULL DEFAULT 'kitchen'
        CHECK (printer_target IN ('kitchen', 'counter'));
