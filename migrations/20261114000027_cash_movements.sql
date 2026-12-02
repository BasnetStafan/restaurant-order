-- AirREGI programme Phase 4 (design section 4.2): the
-- register cash ledger. float SETS the day's opening
-- amount (the latest row of the date wins); in/out are
-- additive movements with a mandatory reason. Append-only:
-- a mistake is corrected by an opposite movement.
CREATE TABLE cash_movements (
    id BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    business_date DATE NOT NULL,
    kind TEXT NOT NULL CHECK (kind IN ('float', 'in', 'out')),
    amount_yen BIGINT NOT NULL CHECK (amount_yen >= 0),
    reason TEXT,
    staff_id BIGINT NOT NULL REFERENCES staff (id),
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX idx_cash_movements_date ON cash_movements (business_date, id);
