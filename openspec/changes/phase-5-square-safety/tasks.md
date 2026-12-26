# Tasks

## 1. Workbook

- [x] 1.1 Write `docs/workbooks/WORKBOOK_SQUARE_SAFETY.md` with expected results (SQS-01…). Verify: every scenario maps to an SQS ID

## 2. Square service

- [x] 2.1 Client timeouts and call outcomes; checkout create unknown-outcome handling, re-send and attach in poll and sweep; cancel without a checkout id. Verify: SQS-15, SQS-16, SQS-17
- [x] 2.2 Capture under the register lock; closed-bill and closed-day alerts; alert dedupe. Verify: SQS-03, SQS-18

## 3. Money paths

- [x] 3.1 Counter payment subtracts pending checkouts. Verify: SQS-01, SQS-02
- [x] 3.2 Record-first Square refunds (request table, append-only ledger) with per-request keys; sweep and `refund.updated` follow-up. Verify: SQS-04..SQS-08
- [x] 3.3 Void refuses with Square money outstanding. Verify: SQS-09, SQS-10
- [x] 3.4 Z refuses with pending checkouts or sending refunds; Square in summary, closing, slip, Day report; receipt label. Verify: SQS-11..SQS-14

## 4. Visibility

- [x] 4.1 Open alerts on the bill page and in the dashboard attention list (catalogue EN/JA). Verify: SQS-19

## 5. Verify and record

- [x] 5.1 Stub extensions and `test_square.sh` SQ-12…; check.sh; suites standalone; cleanup. Verify: SQS-20
- [x] 5.2 Workbook outcomes, self-review, decisions log, phase-5 snapshot. Verify: workbook complete
