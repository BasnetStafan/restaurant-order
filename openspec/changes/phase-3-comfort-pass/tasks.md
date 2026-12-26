# Tasks

## 1. Workbook and baseline

- [x] 1.1 Write `docs/workbooks/WORKBOOK_COMFORT_PASS.md` with expected results (CF-01…) for every scenario, and record a "before" baseline from the browser rig at 390/768/1440 EN/JA. Verify: every scenario maps to a CF ID; baseline numbers recorded

## 2. Admin shell and Home

- [x] 2.1 Top bar: logo size rule and inline brand (≤56 px bar); account menu 44 × 44 on phone; inputs 16 px on coarse pointers at ≤1180 px; small primary-path links 44 px on touch; safe-area padding on sticky bars; placeholder and error-banner contrast. Verify: rig measurements
- [x] 2.2 Home setup line below the tiles at ≤1180 px; full card unchanged at ≥1181 px. Verify: first tile within the first screen at 390 and 1024
- [x] 2.3 Page-help disclosure on the task and list screens (catalogue summary EN/JA). Verify: help pixels in the first screen drop; text still reachable

## 3. Bill, board, counter

- [x] 3.1 Bill order (state actions under totals), returns and voids only with payments inside a closed disclosure, return submit secondary danger, jump link only with its target. Verify: billing, register, reconcile, tamper suites standalone; rig positions
- [x] 3.2 Orders board: filters disclosure, print list under its banner, status chips one row, wide-open and remembered disclosures, print tab label, printer error classes (unit test). Verify: printing and dashboard suites; rig first-card position
- [x] 3.3 Counter at ≤900 px: fixed one-row bar with the count control, slip bottom sheet, hidden duplicate header and "Open register" under JS, sticky add row in the item sheet; doubled table label fixed. Verify: counter_entry suite; rig at 390 and 768
- [x] 3.4 Dashboard and closing two-column figures on phone; compact free billing tiles; KDS light-mode tokens. Verify: dashboard suite; rig

## 4. Guest pages

- [x] 4.1 Small logo with `srcset`; 320 px photo variant at upload plus backfill; card `srcset`. Verify: unit test for the variant path; network weights before and after
- [x] 4.2 Phone chrome (one-row header, merged cart control, 44 px chips), first dish higher (hidden title, one-line notice, call staff in header). Verify: rig fixed-chrome and first-card numbers
- [x] 4.3 Item sheet: sticky add row, photo cap, focus kept inside, Back closes it; dish names in add labels; photo link out of tab order. Verify: keyboard and Back checks in the rig
- [x] 4.4 Copy: tax once on cards (D16), full-width ￥ (home and sheet), "10% items", homepage fonts, sold-out filter and empty Visit, marquee pause, 3-line names with JA breaking, quantity 16 px, back-link and toast targets, error contrast. Verify: dine_in, takeout, options, i18n suites; rig

## 5. Verify and record

- [x] 5.1 `scripts/check.sh`; suites standalone: billing, register, reconcile, tamper, printing, counter_entry, dashboard, dine_in, takeout, options, i18n, reskin, ux_wave2, ux_wave3, kitchen; then cleanup and the showcase check. Verify: 0 failed (known pre-existing printer_settings excepted)
- [x] 5.2 Browser verification at 390/768/1440 in EN and JA with the "after" numbers, impeccable detector over the changed UI files, self-review of the diff, workbook outcomes, phase-3 snapshot tree. Verify: workbook complete
