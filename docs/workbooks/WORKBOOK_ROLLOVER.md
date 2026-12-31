# Workbook: a safe 04:00 business-day rollover

Owner request, 2026-12-31. On Dec 31 at 00:20 a register close on a
branch whose day starts at 00:00 closed Dec 31 (20 minutes old) instead
of Dec 30. The day is to start at 04:00, so a close between midnight and
04:00 belongs to the day that traded.

The setting is `shop_profile.business_day_start`, one row per branch
(not a column of `branches`), edited in the shop form.

## 1. Audit: who derives a business date

The rule lives in `app/src/models/jst.rs`; `services/all_day.rs` and
`report_repository.rs` build on it.

| Consumer | Follows the setting |
|---|---|
| Kitchen, service and order boards, leftovers, all-day counts (`all_day`, `kitchen`, `service`, `orders`) | Yes |
| Pickup numbers, floor, takeout lookup (`order_repository`) | Yes |
| Print problems (`print_job_repository`) | Yes |
| Billing list (`table_session_repository`) | Yes |
| Sales, tax, item, payment and refund reports, exports, popular items (`report_repository`) | Yes |
| Analytics and Home badges (`dashboard_repository`, `dashboard`) | Yes |
| Register: float, cash in/out, X, Z, day lock (`register_repository`, `register_service`, `register`) | Yes |
| Refunds, discount shares, bill sale date (`refund_service`, `discount_shares`) | Yes |
| Visit-ended and returning-guest rules (`table_phone_repository`, `customer/access`) | Yes |
| Rollover worker: empty visits, calls, takeout carts, held receipts (`day_rollover`) | Yes; runs every 5 minutes, so effects land by 04:05 |
| **Audit log date filter and its export (`audit_repository`)** | **No: calendar date. Fixed.** The day report links to it with a business date |
| Home greeting date (`format_today`) | Calendar on purpose: today's date, no figures |
| Menu availability windows, tax rate start dates | Calendar/clock on purpose |
| Printed and displayed times, formal receipt date | Real time on purpose |
| Takeout wait estimate, long-open visits | Rolling hours, no day boundary |
| Templates and JavaScript | Derive no dates |

Suites that assumed the calendar date, now on the branch's business date
through `biz_date_of` / `biz_today` in `scripts/lib.sh`: `test_register`,
`test_branches`, `test_takeout`, `test_ux_wave2`, `test_ux_wave3`.
`test_dashboard` pins its branch to 00:00 and stays.

## 2. Expected results (RO-nn), day start 04:00, D trades, N is the next date

`scripts/test_rollover.sh` runs its own app and database on a shifted
clock. "Midnight" is the same run with a 00:00 day start; "Before" is the
code without this change at 04:00.

| ID | Case | Expected | Result | Midnight | Before |
|---|---|---|---|---|---|
| RO-00 | Clock and setting | App and database read the moved clock; the shop form stores the day start | Pass | Pass | Pass |
| RO-01 | 23:59 | Closing screen is for D | Pass | Pass | Pass |
| RO-02 | 00:20 | Closing screen is for D | Pass | Fail | Pass |
| RO-03 | 00:20, EN and JA | The date is large, with the weekday; the close question names it | Pass | Fail | Fail |
| RO-04 | 00:20 | The page says midnight has passed and the day changes at 04:00 | Pass | Fail | Fail |
| RO-05 | Float set at 00:20 | Stored on D | Pass | Fail | Pass |
| RO-06 | Order and payment at 00:20 | Sales and tax of D; N is empty | Pass | Fail | Pass |
| RO-07 | Rollover at 00:20 | Clears nothing | Pass | Fail | Pass |
| RO-08 | Open evening order at 00:20 | Not a leftover | Pass | Fail | Pass |
| RO-09 | Phone billed 23:59, back at 00:20 | Same day's guest | Pass | Fail | Pass |
| RO-10 | Z at 00:20 on a second branch | Closes D; N's register is open at 04:01 | Pass | Fail | Pass |
| RO-11 | 03:59 | Closing screen is for D | Pass | Fail | Pass |
| RO-12 | 03:59 | Rollover clears nothing; billed phone still the same day's guest | Pass | Fail | Pass |
| RO-13 | Register record of D | Float 5,000 + cash sales 5,500 (tax 500) = 10,500 | Pass | Fail | Pass |
| RO-14 | Page opened 03:59, posted 04:00 | Refused; nothing closed | Pass | Pass | Pass |
| RO-15 | 04:00 and 04:01 | Closing screen is for N | Pass | Pass | Pass |
| RO-16 | Rollover at 04:00 | Empty visit, call, held receipt, cart cleared; open bill stays | Pass | Pass | Pass |
| RO-17 | Open evening order at 04:00 | A leftover | Pass | Pass | Pass |
| RO-18 | Phone billed 23:59, back at 04:00 | A new guest | Pass | Pass | Pass |
| RO-19 | Order and payment at 04:01 | Count to N; D unchanged | Pass | Fail | Pass |
| RO-20 | Audit log filtered by date | 00:20 entries under D, not N | Pass | Fail | Fail |

Browser, 00:20 clock, 390/768/1440 px, EN and JA: date 24 px on a phone
and 42 px above, no overflow, no console errors, the question names the
date.

## 3. Outcome record

2026-12-31, dev only, not committed; waits for the owner's review.

- `scripts/test_rollover.sh`: 28 passed, 0 failed. With a 00:00 day start:
  18 fail. The code before this change: 5 fail (RO-03, RO-04, RO-20).
- Gate: fmt, clippy, template lint, docs, dependency audit clean; 258 unit
  and doc tests pass.
- All other suites pass, except SQS-06, SQS-06b and SQS-12 in
  `test_square.sh`, which fail the same way on the committed code: the
  30-second refund sweep lands on that step. With the step moved by 10 or
  18 seconds the suite passes 42 of 42.
- Fixture faults fixed on the way: the quiet branch in `test_ux_wave2`
  had no shop profile (takeout is off by default, UW2-33).

### Switching a branch from 00:00 to 04:00 (measured on the shifted clock)

| Flip | Result |
|---|---|
| 10:00, 00:20 sale of 2,200 yen, previous day already closed | Date and float unchanged. The 2,200 yen leaves today's expected drawer (8,300 to 6,100) and is not in the previous day's Z; that day shows "Changed after the close" |
| 02:00, previous day closed, today's float set | The register goes back to the closed day and is locked until 04:00; today's float is out of sight and returns at 04:00 |
