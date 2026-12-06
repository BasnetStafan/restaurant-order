-- Takeout pickup numbers from a per-day counter (Part B).
--
-- A pickup number (T-###) used to be "today's highest + 1",
-- read from the orders themselves. Removing orders (test
-- fixture cleanup, or any external delete) lowered that
-- highest, so a number could be handed out twice in one
-- day. The counter below only ever goes up: one row per
-- branch and business date, incremented inside the
-- placement transaction.
CREATE TABLE pickup_sequences (
    branch_id     BIGINT  NOT NULL REFERENCES branches (id),
    business_date DATE    NOT NULL,
    last_number   INTEGER NOT NULL CHECK (last_number >= 0),
    PRIMARY KEY (branch_id, business_date)
);

-- Seed from the numbers already issued, per branch and
-- business date (the branch's cutoff, JST), so the next
-- number continues above every existing one.
INSERT INTO pickup_sequences (branch_id, business_date, last_number)
SELECT o.branch_id,
       ((o.created_at AT TIME ZONE 'Asia/Tokyo') -
        COALESCE((SELECT sp.business_day_start FROM shop_profile sp
                   WHERE sp.branch_id = o.branch_id), '00:00'::time)::interval)::date,
       max(substring(o.pickup_number from 3)::integer)
  FROM orders o
 WHERE o.kind = 'takeout' AND o.pickup_number ~ '^T-[0-9]+$'
 GROUP BY 1, 2;
