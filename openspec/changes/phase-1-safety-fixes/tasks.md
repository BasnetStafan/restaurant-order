# Tasks

## 1. Workbook and baseline

- [x] 1.1 Write `docs/workbooks/WORKBOOK_SAFETY_FIXES.md` with expected results and test IDs (SF-01…) for every scenario in this change's specs, citing the owner rulings of 2026-12-25. Verify: every spec scenario maps to at least one SF ID
- [x] 1.2 Take a proven backup (`scripts/backup_db.sh` prints PROVEN) and record the baseline suite counts. Verify: PROVEN line and counts in the workbook

## 2. Billing corrections (money rules)

- [x] 2.1 Unlock: `refund_gate` plus a required reason in `controllers/staff/billing.rs::unlock`, the reason stored in the audit detail, and the reason input with confirm sheet on the bill page. New EN/JA catalogue strings. Verify: billing and rbac suite cases (kitchen, service and cashier get 403, the bill stays frozen with its discount; a manager with a reason succeeds; an empty reason is refused)
- [x] 2.2 Void scope: row lock plus a closed-only check in `refund_service::void_bill`; payment start, counter payment, order placement and the session join refuse a `voided_at` session; the void form only on closed bills. Verify: billing suite (void on open refused; ordering or paying into a voided session refused)
- [x] 2.3 Return amount: a discounted-share computation reusing `discount_shares::split`, a per-line cumulative cap, and the slip showing the refunded amount and tax. Verify: billing and reconcile cases: 2 × ¥1,000 at 50% off, return 1 → ¥500 (tax ¥45, 10%); the second return totals ¥1,000; a third is refused
- [x] 2.4 Void slip lines from the frozen rates minus earlier returns, apportioned for split payments, in stable order. Verify: printing case "return ¥480 then void ¥9,550 bill" whose slips total ¥9,070 with no repeated line
- [x] 2.5 Return-then-void reporting in `report_repository` (day and range) and the `register_service` closing figures. Verify: reconcile case "return then void" with Day, X and Z net ¥0 and tax ¥0
- [x] 2.6 Formal receipt and receipt reprint refused on voided bills, the formal amount capped, and the buttons hidden. Verify: billing cases (refused, no record, no job)
- [x] 2.7 Takeout void and refund forms on the orders board card (`register_admin`, reason, confirm sheet, htmx return). Verify: kitchen or register suite cases, plus a browser check at 390/768/1440 in EN and JA

## 3. Printing

- [x] 3.1 Reprint flag through the renderers: no drawer kick on copies, 【再印刷】 on every copy, （再発行） on formal copies. Verify: printing cases on the fake-printer captures (no ESC p on a cash receipt reprint; the stamps present)
- [x] 3.2 Permission by kind in `orders::reprint` (customer paper needs `billing`, report needs `register_admin`, drawer refused, kitchen tickets on board access). Verify: rbac cases (a kitchen account reprinting a receipt gets 403; a kitchen ticket succeeds; a drawer reprint is refused)
- [x] 3.3 `reprint_kind` refund and report arms; `queue_reprint` copies `refund_id`, `closing_id` and `formal_receipt_id` in one INSERT. Verify: printing cases (a refund-slip reprint prints the slip; a closing-report reprint prints the report)
- [x] 3.4 Default `printer_settings` row in `branch_admin::create_branch`, migration `20261114000065_branch_printer_settings_backfill.sql`, and the Printers ticket tolerating a missing row. `touch app/src/lib.rs` before the run. Verify: a branches/printer_settings case creates a branch through the form, saves its printers through the form, places an order, and gets a kitchen job
- [x] 3.5 Fix suite FR-05 (`FR_SID` captured after FR-01). Verify: printing suite FR-05 OK

## 4. Access and production gate

- [x] 4.1 `trust_cf_connecting_ip` config/env (default off); `effective_ip_with` trusts the header only with the flag on and a listed peer. Document it in `.env.example` and HARDWARE.md. Verify: unit tests in `staff_ip_guard.rs` plus a tamper suite probe (a forged header with the flag off is ignored)
- [x] 4.2 `production_problems`: refuse prefixes broader than /8 (v4) or /32 (v6), Square configured without `square_payments_approved`, and `square_api_base` always. Verify: unit tests in `configuration` for each case, plus dev boot unchanged

## 5. Floor screens and counter entry

- [x] 5.1 Business-date predicate (`business_day_sql`) in the floor, board, billing-list, failed-print and takeout-lookup queries; EXPLAIN before and after. Verify: kitchen and takeout suite cases with a 04:00 business-day start on a fixture branch and an order before midnight visible after midnight (clock handled by business-start choice), plus unchanged results for a 00:00 start
- [x] 5.2 Counter entry GET read-only; session or draft created on the first add-line POST; the free-table state. Verify: counter_entry suite (a GET with a free table leaves `table_sessions` unchanged; a GET in takeout mode leaves `register_drafts` unchanged; the first add creates them), plus a browser check at 390/768/1440 in EN and JA

## 6. Guest ordering

- [x] 6.1 `menu.js`: no `form.submit()` fallback; on network failure keep the modal open and raise the connection bar. Verify: a Playwright offline check records exactly one POST and no error page
- [x] 6.2 Refused add: the toast in its refusal form plus `HX-Trigger: cart-refused`; the modal stays open with the message. Verify: dine_in or takeout suite case (sold-out add, message present, cart count unchanged) plus a browser check
- [x] 6.3 English option and value names on the guest cart and bill (`dine_in.rs`, `takeout.rs`, `billing.rs`). Verify: options suite EN cart assertion
- [x] 6.4 The reduced-motion CSS fix and fixed bars centred without transforms. Verify: a Playwright check with `reduced_motion=reduce` at 390/768: nav, cart bar and call sheet fully in the viewport; normal mode unchanged

## 7. Docs and verification

- [x] 7.1 Update `docs/RESTAURANT_ORDER_SPEC.md` §6.1, §7.3, §7.7, §8.5 and O3, plus the decision log (owner rulings 2026-12-25). Verify: the wording matches the specs in this change
- [x] 7.2 `scripts/check.sh` passes (lint, fmt, clippy, tests, doc, audit). Verify: ALL CHECKS PASSED
- [x] 7.3 Run every touched suite standalone (billing, register, reconcile, printing, rbac, tamper, branches, printer_settings, kitchen, takeout, counter_entry, options, reskin, dine_in), each to its own log. Verify: every suite reports 0 failed, and new counts are recorded in the workbook
- [x] 7.4 Run `scripts/cleanup_fixtures.sh`, then check the showcase (branch 1: 43 items, 18 tables) and that branch 1's printer row is unchanged from before the run. Verify: cleanup output plus a DB check
- [x] 7.5 UI verification in a real browser at 390/768/1440 in EN and JA for the bill page, orders board takeout card, counter entry and guest modal/cart (`~/tools/vp-venv`, `LD_LIBRARY_PATH=~/tools/chromelibs`). Verify: screenshots referenced in the workbook
- [x] 7.6 Record outcomes in `WORKBOOK_SAFETY_FIXES.md`; do a self-review pass over the final diff; present the changes for owner review. Verify: the review summary is delivered. No commit until the owner approves; never push

## Workflow follow-up

- After the owner approves: commit, then `openspec-archive-change` to merge these specs into `openspec/specs/`.
