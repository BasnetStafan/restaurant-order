# Workbook: one business date per bill (MONEY-5)

OpenSpec change `money-5-bill-business-date`. Audit finding MONEY-5 (release audit 2026-12-25).

## 0. Owner decisions (2026-12-26)

| # | Decision |
|---|---|
| OD-1 | A bill counts on the business date it is **paid** (settled). Bills paid before this change keep their current dating |
| OD-2 | The Z-report and the sales and tax reports read by that **same** business date, so the day-end numbers reconcile |
| OD-3 | A partly-paid bill **refuses the Z-close** (names the table). Staff collect the rest, or refund the part, then close |
| OD-4 | Suites run against a throwaway branch, never branch 1 |

## 1. How it works

- Each order carries `sales_at`: the instant its bill settled.
  - **Dine-in:** the session closes (the closing payment, a zero-yen close, or a Square capture that covers the bill). Every order of the session gets the same instant.
  - **Takeout:** its payment is recorded (at pickup, or "Pay now" at counter entry). A takeout order is paid in one payment.
- Every sales and tax figure reads the business date of `sales_at`, using the same cutoff formula as everything else:
  - the Day report (net sales, discounts, order counts, tax by rate)
  - the X/Z summary and the closing (gross sales, tax rows)
  - the item, category and range reports
- Payments keep their capture date. A settled bill's payments and its `sales_at` share one instant, and therefore one date.
- An unpaid bill has no `sales_at` and counts on no date until it is paid.
- **History.** The migration sets `sales_at = created_at` (placement, today's dating) for every order whose bill is already settled, and for any order whose placement date is already Z-closed. Orders on bills still open get the new rule when they settle. Certified closings are unchanged. A closing recorded before tax rows were stored still reprints from placement dates.
- **Closed dates stay closed.**
  - A void is refused when the bill's sales date is Z-closed; an item return is still allowed (dated today).
  - A comp or bill discount is refused on an order whose sales date is Z-closed. This can only happen to an open bill carried over from before the change.
- **Operational views are unchanged.** The KDS, service view, orders board, dashboard status counts and "popular today" stay on placement time.

## 2. Expected results

| # | Case | Expected |
|---|---|---|
| BD-01 | Dine-in bill, cutoff 00:00. Two orders, one placed "yesterday 23:50" and one "today 00:10", each ¥1,108 at 10%. Paid today | Today's Day report, X summary and tax rows hold the whole bill: base ¥2,216, tax ¥201, equal to the receipt's tax. Yesterday's figures hold none of it |
| BD-02 | The same bill before payment | Today's net sales, order count and tax rows do not include it |
| BD-03 | Takeout placed "yesterday", paid at pickup today | Counts today (sales and tax), with its cash payment today |
| BD-04 | Migration on existing data | Every order of a settled bill has `sales_at = created_at`. The Day report for an already Z-closed date gives the same net sales and tax as before the migration. No `register_closings` row changes |
| BD-05 | Z-close with a partly-paid open bill (throwaway branch) | Refused, naming the table; no closing row. After the rest is paid, the refusal no longer names that bill |
| BD-06 | Void of a settled bill whose sales date is Z-closed | Refused with the closed-date message (pointing to an item return); no refund row, orders unchanged |
| BD-07 | Comp or bill discount on an order whose sales date is Z-closed | Refused with the closed-date message; nothing changes |
| BD-08 | Day-end reconcile for the test date | Σ captured payments of bills settled that date = their net sales; the Z tax rows equal the Day report's tax rows |
| BD-09 | Regression | check.sh; reconcile, register, billing, dashboard, takeout, counter_entry, tamper, printing standalone, 0 failed; showcase intact |

## 3. Outcomes (2026-12-26)

All cases run on throwaway branches (never branch 1); the suite
guard compares a branch-1 fingerprint before and after each run.

| ID | Result | Evidence |
|----|--------|----------|
| BD-01 | PASS | test_reconcile: the bill straddling the cutoff counts wholly on the paid date, base ¥2,216 and tax ¥201, equal to the receipt's ¥201 (not 100 + 100); yesterday holds none of it |
| BD-02 | PASS | test_reconcile: unpaid, today's net is ¥0 with no tax rows; both orders unsettled (`sales_at` NULL) |
| BD-03 | PASS | test_reconcile: takeout placed yesterday and paid at pickup counts today, 10%: ¥3,324 / ¥301 |
| BD-04 | PASS | Migration on live data: 378 orders, 353 stamped `sales_at = created_at`, 25 open bills left NULL, 0 moved to another date. Range, category and Day reports captured before and after: the Z-closed dates (12-19, 12-24) are identical; the only differences are unpaid takeout orders that now count nowhere (12-07 5 / ¥4,500, 12-14 3 / ¥2,700, 12-25 2 / ¥1,000, 12-26 2 / ¥1,800). No NULL order sits on a Z-closed date; no `register_closings` row changed |
| BD-05 | PASS | test_reconcile: the Z-close is refused naming the part-paid table; no closing row. Once the rest is paid, BD-08's close goes through |
| BD-06 | PASS | test_reconcile: a void of a bill counting on a Z-closed past date is refused with the closed-date message while today is open; no refund, orders unchanged |
| BD-07 | PASS | test_reconcile: comp and bill discount refused on an order counting on the Z-closed date; nothing changed |
| BD-08 | PASS | test_reconcile: Z-close reconciles. Captured payments ¥4,432 = net sales ¥4,432 on the Day report and on the Z; Z tax rows = report tax rows (10%: ¥4,432 / ¥401); drawer difference 0; the unpaid table counts nowhere |
| BD-09 | PASS | check.sh green (fmt, clippy, 184 unit tests). Standalone, 0 failed each: reconcile 31, register 43, billing 68, dashboard 61, takeout 45, counter_entry 34, tamper 107, printing 69. Cleanup run; showcase intact (43 items, 8 categories, 18 tables, Timmur); branch-1 fingerprint unchanged |

Reconciliation by construction: the Z summary (`order_figures`,
`bill_rate_bases`) and the Day, range, item, category and tax
reports all date an order by `o.sales_at` (`report_repository::SALES_AT`).
Payments keep their capture time, which is the same settlement
instant that stamps `sales_at`, so a day's payments and its sales
and tax land on one business date.

Known transitional limits (from OD-2): a bill already open at the
migration whose earlier orders sit on a since-closed date keeps
those orders on their placement date. The Day report's order
count now follows the sales date.

Suite note: on one printing run the guard caught two leftover
`WHERE id = 1` writes to branch 1's shop profile (values written
back unchanged, `updated_at` moved). The suite was fixed, the
timestamp restored from the 09:23 backup, and the fingerprint
matched again before the clean rerun.
