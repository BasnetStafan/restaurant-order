# Workbook: Square safety (phase 5)

OpenSpec change: `openspec/changes/phase-5-square-safety/`. Audit B1 (CR-1..11, MONEY-1, 2, 6–10, ROB-1, 2, 4). Square stays OFF in production; every case runs against `scripts/square_stub.py` through `scripts/test_square.sh` (SQ-12 onward), or as a unit test.

## 1. Expected results

| ID | Check | Expected |
|---|---|---|
| SQS-01 | Pending ¥1,300 checkout on a ¥1,300 bill; counter cash ¥1,300 | Refused with "remaining ¥0"; no payment row; the bill stays bill_requested |
| SQS-02 | ¥800 checkout pending on a ¥1,300 bill; cash ¥500 | Accepted; the bill stays open until the checkout settles |
| SQS-03 | Checkout completes after staff closed the bill by other means | Payment captured; one `capture_on_closed_bill` alert; a second sweep adds no alert |
| SQS-04 | Two identical one-unit returns of a three-unit Square line | Two refunds at the stub with different idempotency keys (`sq-ref-<request id>`); two ledger refund rows, each with its own Square refund id |
| SQS-05 | Square refuses a refund | No ledger refund row; the request is marked REFUSED; `refund.square_failed` audited; staff see the catalogue message |
| SQS-06 | Square hangs on a refund (stub hang, 14 s > 10 s timeout) | The request returns within ~11 s; the request stays `SENDING` and nothing is in the ledger yet; staff see "being confirmed"; the sweep re-sends the same key and the ledger row is written once, with Square's refund id; the stub holds one refund for that key |
| SQS-06b | While that request is `SENDING`, return the same unit again | Refused (the unit is held back); the bill lists the waiting refund as "being confirmed with Square" |
| SQS-07 | `refund.updated` webhook COMPLETED | The request's square_status is COMPLETED; the ledger rows are unchanged (append-only) |
| SQS-08 | Refund FAILED at Square | The request's square_status is FAILED, one `refund_failed` alert, and the bill tags the refund "not completed by Square" |
| SQS-09 | Void a closed bill with a captured Square payment | Refused with the catalogue message; no refund rows; not voided |
| SQS-10 | Void a bill whose Square payment was fully refunded | Allowed (the counter rules apply to the rest) |
| SQS-11 | Z-close while a checkout is pending | Refused naming the pending Square payment; no closing row |
| SQS-12 | Z-close while a refund is `SENDING` | Refused; no closing row |
| SQS-13 | Day with an ¥800 Square capture, then Z-close | Closing row `square_sales_yen` = 800; closing page and Day report (closed date) show Square ¥800; X shows it before the close |
| SQS-14 | Receipt and closing-slip label for a Square payment (paper is Japanese) | Receipt 「カード(Square)」; slip 「カード(Square)売上」 |
| SQS-15 | Create checkout refused by Square (stub refuse) | Payment failed; staff see "terminal unreachable"; the pay panel returns |
| SQS-16 | Create checkout hangs (stub hang) | Pending row with no checkout id; waiting panel; the next poll/sweep re-sends the same key and attaches the stub's checkout; completing it settles the bill |
| SQS-17 | Unit: client timeouts | `CONNECT_TIMEOUT` 5 s, `REQUEST_TIMEOUT` 10 s; 4xx → Refused, transport/5xx → Unknown |
| SQS-18 | Repeated amount mismatch (two sweeps) | Exactly one open `amount_mismatch` alert |
| SQS-19 | Open alerts visible | The bill page lists the open alert; the dashboard attention list counts open payment alerts |
| SQS-19b | A register admin marks the alert checked | Alert status resolved with resolved_by and resolved_at; `payment_alert.resolve` audited; the alert leaves the bill |
| SQS-20 | Regression | check.sh; suites square, billing, register, reconcile, tamper, printing, dashboard standalone, 0 failed; Square off afterwards (app restarted clean) |
| SQS-21 | The checkout is made at Square but its id cannot be saved (2026-12-28) | The payment stays pending and the bill shows the waiting panel, never "failed": the terminal can still take the card. A second start for the same amount is refused. The next poll or sweep re-sends the same key, attaches the checkout, and its completion settles the bill once |

## 2. Outcomes (2026-12-26, against the local Square stub; Square stays off)

| ID | Result | Evidence |
|---|---|---|
| SQS-01 | PASS | Cash for the whole ¥1,300 bill refused while ¥1,300 pending; no cash row; bill stays bill_requested |
| SQS-02 | PASS | ¥500 cash beside an ¥800 pending checkout taken; the checkout's completion closed the bill |
| SQS-03 | PASS | Capture on a settled bill recorded; exactly one `capture_on_closed_bill` alert after a replayed webhook |
| SQS-04 | PASS | Two one-unit returns: two ledger rows, two Square refund ids, two distinct keys at the stub |
| SQS-05 | PASS | Refused refund: refund count unchanged, request REFUSED, `refund.square_failed` audited (SQ-11) |
| SQS-06 | PASS | Hung refund: the request returned in 10 s; request SENDING, ledger unchanged, staff told "being confirmed"; the sweep re-sent the same key within 45 s, the ledger row was written once with Square's id; 3 refunds at the stub in all (no duplicate) |
| SQS-06b | PASS | Returning the held unit again was refused; the bill listed the waiting refund as "being confirmed with Square" |
| SQS-07 | PASS | `refund.updated` COMPLETED stored on the request; ledger still 2 rows |
| SQS-08 | PASS | FAILED stored, one `refund_failed` alert, the bill tags the refund "not completed by Square" |
| SQS-09 | PASS | Void of a bill with an unrefunded Square payment refused with the catalogue message; no void rows |
| SQS-10 | PASS | Void allowed once the Square payment was fully refunded |
| SQS-11 | PASS | Z-close refused naming "payment #N"; no closing row |
| SQS-12 | PASS | Z-close refused while a refund request was SENDING; no closing row |
| SQS-13 | PASS (X) | The X check recorded `square_sales_yen` equal to the day's Square captures; the closing page shows "Card (Square) sales (not drawer money)" / 「カード（Square）売上（ドロワー外）」 at 390/768/1440 EN+JA. A real Z was not run on branch 1 (the suite must never close the showcase day); the Z writes the same summary field (`insert_closing` binds it) and the closed-date Day report reads it from the row |
| SQS-14 | PASS (unit) | `receipt_label_for_square`: 「カード(Square)」; `closing_slip_square_row`: 「カード(Square)売上」 prints only when the day has Square sales |
| SQS-15 | PASS | Refused create marks the payment failed |
| SQS-16 | PASS | Hung create (returned in 10 s) left a pending row with no checkout id; the poll re-sent the same key (stub checkout count unchanged), attached it, and completion closed the bill |
| SQS-17 | PASS (unit) | `square_calls_are_bounded`, `square_statuses_classify` (408/429/5xx Unknown; other 4xx Refused) |
| SQS-18 | PASS | Three polls of a mismatched checkout: exactly one open `amount_mismatch` alert |
| SQS-19 | PASS | Bill lists the alert; dashboard shows "Square payments to check" / 「確認が必要なSquare決済」; browser-checked at 390/768/1440 EN+JA, no overflow, buttons 44–48 px |
| SQS-19b | PASS | Resolved with who and when, audited, gone from the bill |
| SQS-20 | PASS | check.sh (182 unit tests); square 40, billing 68, register 39 (yesterday pre-closed branch), reconcile 24, tamper 107, printing 66, dashboard 61, i18n 24, rbac 153 — all 0 failed; app restarted without Square settings |
| SQS-21 | PASS (2026-12-28) | test_square, with the save blocked in the database. Before the fix the payment was marked failed and a second start sent a second checkout. After: pending, second start refused, the retry attached the same checkout and settled the bill once |

**Incident during the build (fixed).** The first square-suite run recorded a real Z-close for branch 1 on 2026-12-26 (closing row 200) because the refund cases ahead of SQS-12 failed, so nothing blocked the close. The row (and no slip job) was deleted at 02:13 JST; its audit row stays. The suite now attempts each close only while its blocker is verified in place, and asserts at the end that it recorded no Z-close.

**Design correction during the build.** Refunds and refund_items are append-only by database grants. The first draft (a SENDING ledger row deleted on refusal) was refused by the database; the request now lives in `square_refund_requests` (migration 0068) and the ledger row is written once.
