-- Pay-at-the-register intent (Phase 7, 2026-11-14): on the
-- bill page the customer can choose to settle at the register
-- instead of by phone. The choice is recorded once, with the
-- remaining balance at that moment, so the floor sees it on
-- the staff billing screens; no money moves in the app for
-- this path - staff still record the counter payment the
-- usual way, which closes the session.
ALTER TABLE table_sessions
    ADD COLUMN register_pay_at TIMESTAMPTZ,
    ADD COLUMN register_pay_amount_yen BIGINT;
