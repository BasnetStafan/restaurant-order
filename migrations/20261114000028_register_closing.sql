-- AirREGI programme Phase 5 (design sections 5.2, 5.5):
-- the business-day cutoff on the shop profile, and the
-- closing ledger. kind='check' is the repeatable X-check;
-- kind='close' is the Z-close, at most one per business
-- date (unique partial index). A closed date's figures are
-- the values frozen on its close row.
ALTER TABLE shop_profile
    ADD COLUMN business_day_start TIME NOT NULL DEFAULT '00:00';

CREATE TABLE register_closings (
    id BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    business_date DATE NOT NULL,
    kind TEXT NOT NULL CHECK (kind IN ('check', 'close')),
    float_yen BIGINT NOT NULL,
    cash_sales_yen BIGINT NOT NULL,
    cash_in_yen BIGINT NOT NULL,
    cash_out_yen BIGINT NOT NULL,
    cash_refunds_yen BIGINT NOT NULL,
    card_sales_yen BIGINT NOT NULL,
    komoju_sales_yen BIGINT NOT NULL,
    gross_sales_yen BIGINT NOT NULL,
    refunds_yen BIGINT NOT NULL,
    net_sales_yen BIGINT NOT NULL,
    expected_yen BIGINT NOT NULL,
    counted_yen BIGINT NOT NULL,
    difference_yen BIGINT NOT NULL,
    denominations JSONB,
    open_sessions INTEGER NOT NULL DEFAULT 0,
    note TEXT,
    staff_id BIGINT NOT NULL REFERENCES staff (id),
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE UNIQUE INDEX uq_register_closings_close
    ON register_closings (business_date) WHERE kind = 'close';
CREATE INDEX idx_register_closings_date ON register_closings (business_date, id);
