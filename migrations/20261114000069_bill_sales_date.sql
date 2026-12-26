-- MONEY-5: one business date per bill (WORKBOOK_BILL_BUSINESS_DATE).
--
-- `sales_at` is the instant an order's bill settled: the session
-- closing for dine-in, the payment for takeout. Every sales and tax
-- figure (Day report, X/Z summary and closing, item, category, range
-- and tax reports) reads the business date of this instant, so a
-- bill counts once, on the date it was paid, together with its
-- payments. NULL means the bill is not settled yet: it counts on no
-- date until it is.
ALTER TABLE orders ADD COLUMN sales_at TIMESTAMPTZ;

-- History keeps its dating (owner decision OD-1): every order whose
-- bill is already settled, and every order whose placement date is
-- already Z-closed, counts on its placement instant as before.
-- Orders of bills still open stay NULL and take the settlement
-- instant when they settle.
UPDATE orders o SET sales_at = o.created_at
 WHERE
   -- dine-in: the session is no longer open
   (o.kind = 'dine_in' AND EXISTS (
       SELECT 1 FROM table_sessions ts
        WHERE ts.id = o.table_session_id AND ts.status IN ('closed', 'voided')))
   -- dine-in without a session (defensive)
   OR (o.kind = 'dine_in' AND o.table_session_id IS NULL)
   -- takeout: finished, cancelled, voided, or already paid
   OR (o.kind = 'takeout' AND (
       o.status IN ('picked_up', 'cancelled', 'voided')
       OR EXISTS (SELECT 1 FROM payments p
                   WHERE p.order_id = o.id AND p.status = 'captured')))
   -- any order whose placement business date is already Z-closed
   OR EXISTS (
       SELECT 1 FROM register_closings rc
        WHERE rc.branch_id = o.branch_id AND rc.kind = 'close'
          AND rc.business_date =
              ((o.created_at AT TIME ZONE 'Asia/Tokyo')::date
               - CASE WHEN (o.created_at AT TIME ZONE 'Asia/Tokyo')::time
                           < COALESCE((SELECT sp.business_day_start FROM shop_profile sp
                                        WHERE sp.branch_id = o.branch_id), '00:00'::time)
                      THEN 1 ELSE 0 END));

CREATE INDEX orders_branch_sales_at ON orders (branch_id, sales_at);
