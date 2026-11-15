-- M2: one live pending payment per order.
-- A takeout prepay start used to insert a fresh pending
-- payment every time, so a double-tap (or a back-button, or
-- a second tab) created two hosted sessions for one order
-- and both could be captured: a double charge with no
-- alert. The billing service now reuses the live pending
-- row; this partial unique index is the race backstop.
--
-- Residue from the defect itself is resolved first, the
-- same way the prepay sweeper treats dead sessions: all
-- but the newest pending payment per order are failed.
-- Nothing is deleted; the rows stay as the record.
UPDATE payments p
   SET status = 'failed'
 WHERE p.status = 'pending'
   AND p.order_id IS NOT NULL
   AND EXISTS (
         SELECT 1 FROM payments q
          WHERE q.order_id = p.order_id
            AND q.status = 'pending'
            AND q.id > p.id
       );

CREATE UNIQUE INDEX uq_payments_one_pending_per_order
    ON payments (order_id)
    WHERE status = 'pending' AND order_id IS NOT NULL;
