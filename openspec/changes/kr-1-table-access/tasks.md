# Tasks

## 1. Data
- [x] 1.1 Proven backup; migration 70 (phones, access events, orders.phone_id, grants)
- [x] 1.2 `table_phone_repository` (join, find, list, remove, reset, events, tile summaries)

## 2. Guest side
- [x] 2.1 The gate `table_right` with ended notes; every changing handler uses it
- [x] 2.2 `/t/{token}` refusal and phone join; `/visit-ended` (C-04c)
- [x] 2.3 Placement re-check inside the transaction; `orders.phone_id`
- [x] 2.4 "Phone n" on C-08

## 3. Staff side
- [x] 3.1 S-11 tile: phones, New phone, Blocked attempt; Remove / Reset tools and routes
- [x] 3.2 "Phone n" / "Staff entry" on S-12 and S-05; blocked attempts on the board
- [x] 3.3 Catalogue keys EN+JA; spec §15.4 and pages marked built

## 4. Verify
- [x] 4.1 Suites: tamper probes, dine_in TA cases, rbac TA-09, counter_entry, i18n
- [x] 4.2 Gate (check.sh), regression suites, browser pass at tablet width EN+JA (plus 390/1440)
- [x] 4.3 Workbook outcomes, cleanup, snapshot
