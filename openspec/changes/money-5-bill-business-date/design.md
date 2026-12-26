# Design: MONEY-5 (planned)

1. Settlement sets `business_date` on the session (dine-in) or the order (takeout) inside the transaction that closes the bill, under the register lock. The date is the open business day there (`open_business_day_in_tx`).
2. Report queries replace `business_day_sql("o.created_at")` with `COALESCE(bill.business_date, <legacy per-order date>)`. Bills settled before the migration keep per-order dating, so certified closings are reproduced unchanged.
3. Payments keep their own capture dating for drawer figures (cash is counted when it moves). Sales and tax move to the bill date, so on the settlement date the two agree.
4. Closed-date guards on comp, discount and void use the bill's date when set, and the order's date otherwise.
5. Verification: reconcile gets cross-cutoff cases, and every existing reconcile check must still pass for single-date bills.
