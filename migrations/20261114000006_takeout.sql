-- Session 4: takeout order fields. Dine-in rows leave these
-- NULL. The pickup number is a per-day sequence formatted
-- T-001, assigned inside the placement transaction.
ALTER TABLE orders
    ADD COLUMN pickup_number TEXT,
    ADD COLUMN customer_name TEXT,
    ADD COLUMN customer_phone TEXT,
    ADD COLUMN payment_method TEXT
        CHECK (payment_method IN ('pickup', 'komoju'));
