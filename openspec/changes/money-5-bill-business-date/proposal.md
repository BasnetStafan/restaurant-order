# Proposal: MONEY-5, one business date per bill (PLANNED, owner decision needed, not built)

## Why

Release audit MONEY-5 found that a bill crossing the business-date change can't agree across the receipt, the Day report and the closing. Its orders are dated when each was placed, its payments when they were paid. Branch 1's cutoff is 00:00, so every late dinner crosses it.

Measured on 2026-12-19: Day-report gross was ¥124,840 against ¥141,880 of captured payments. Payments for sessions whose orders were dated 12-04, 12-05 and 12-12 landed on 12-19. Two of those dates are Z-closed and certified without that money.

Per-date tax slices also disagree with the receipt's tax on the whole bill: ¥200 against ¥201 in the worked example.

## What Changes (recommended option; the owner chooses)

- **A bill is dated once.** Recommended: the **settlement business date**, the date of the business day in which the bill closes. Every order, discount share, comp and payment of the bill counts on that date in the Day report, the tax-by-rate rows, the X/Z summary and the closing. A takeout order is a bill of its own, dated by its settlement in the same way.
- The bill's date is stored when the bill settles (`table_sessions.business_date`, and `orders.business_date` for takeout) and set under the register lock. Reports group by it, not by each order's `created_at`. An open bill counts nowhere until it settles. The closing screen already lists open bills with their balances and needs explicit confirmation.
- **Closed dates stay closed.** Comp, bill discount and void are refused on a bill whose date is Z-closed, as payments already are.
- **History.** Bills settled before the change keep their per-order dating: no rewrite of certified closings. A reconcile check compares the change date onward.
- New reconcile case: a bill with orders at 23:50 and 00:10, paid at 00:30 (cutoff 00:00), appears once, on the paid date, with tax equal to the receipt's.

Alternative (not recommended): date the bill by its **opening** date, the session's first order. Late dinners then count on the evening they started, but their payment lands after that day's Z-close, which AR-1 refuses. So bills would need to settle before the Z-close, or AR-1 would need an exception.

Out of scope: rewriting dates already Z-closed.

Gates:
- **Money rule**: yes, it changes which date sales and tax are counted on (spec §4.1 and §8; rules M5 and §14 #5). It needs the owner's decision before building.
- **Database**: a migration adds `business_date` to `table_sessions` and `orders`, backfilled for settled bills from their settlement time.
- **UI**: none beyond the figures.
- **Removed functionality**: none.

## Capabilities

### New Capabilities
- `bill-business-date`: one business date per bill across every money surface.

### Modified Capabilities
- None.

## Impact

`report_repository.rs` (bill_rate_bases, net_parts, day_order_totals, CAPTURE_EXPR), `register_service.rs` (daily_summary_on), `register_repository.rs` (captured_sales), `billing_service.rs` (settlement), `refund_service.rs` and the comp and discount paths (closed-date guards), a migration, `test_reconcile.sh`, spec §4.1 and §8.
