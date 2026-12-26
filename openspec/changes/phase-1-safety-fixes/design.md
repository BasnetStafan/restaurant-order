# Design

## Context

See proposal.md (Why). The facts that shape the approach:

- Bill-discount shares already exist per order and tax class (`order_discount_shares`, written by `services/discount_shares.rs` with largest-remainder `split`). The return fix can reuse them; no new allocation algorithm is needed.
- Tax extraction is centralised in one helper (floor once per class). Every slip and report already goes through it, and this change keeps that.
- The billing controller has a per-surface `gate()` and a `refund_gate` (`register_admin`). `unlock` is the one handler that skips both.
- `models::jst::business_day_sql(column, branch, date)` already expresses "inside this branch's business date"; the floor screens use a calendar-day predicate instead.
- Print jobs carry `reprint_of`, `refund_id`, `closing_id` and `formal_receipt_id`; `print_service::reprint_kind` maps kinds, and `queue_reprint` writes the formal link in a second statement outside the insert.
- The staff IP guard resolves the client address in one function (`staff_ip_guard::effective_ip_with`), shared by the allowlist and every IP-keyed throttle.
- The production gate is `configuration::production_problems`, run at boot when `environment = "production"`.
- Next migration number: `20261114000065`.

## Goals / Non-Goals

**Goals:**
- Each fix sits at the narrowest server-side choke point (controller gate, service check or repository predicate), so a template change alone can never re-open the hole.
- No change to tax rounding, money types or the append-only ledger.
- Every fix ships with suite cases, and expected results are written in the workbook first.

**Non-Goals:**
- Refactoring the billing or print modules beyond what each fix needs.
- Any Square behaviour change other than the production refusal.

## Decisions

1. **Unlock gate.**
   - Reuse `refund_gate` (`register_admin`) in `billing::unlock`, before `guard_session`. Add a required `reason` form field, validated like the void reason and written to the `billing.unlock` audit detail.
   - The bill page's unlock control gains the reason input and the shared confirm sheet.
   - *Alternative:* a new `unlock` permission. Rejected: the spec already names `register_admin`.
2. **Void scope.**
   - In `refund_service::void_bill`, take `SELECT … FOR UPDATE` on the session (or order) row first, then refuse unless `status = 'closed'`.
   - `record_counter_payment`, `start_session_payment`, order placement and the session join refuse a session with `voided_at`.
   - The template shows the void form only for closed, unvoided sessions.
   - *Alternative:* "void = cancel + close". Rejected by the owner, 2026-12-25.
3. **Return amount.**
   - The line's discounted amount `L' = line_total − share`. The share is the line's part of its order's stored discount share for that tax class, split across the order's lines of that class by largest remainder (the same `split` routine).
   - The return refunds `L' × q / Q`, and the last unit takes the exact remainder, so the sum over all units equals `L'`.
   - Cumulative refunds per line are checked against `L'` inside the refund transaction.
   - *Alternative:* `floor(L × B_r/S_r)` per unit. Rejected: it does not sum exactly to `L'`.
4. **Void slip lines.** Rate rows come from the frozen bill per rate, minus the earlier returns' per-rate amounts. Across split payments, `refund.amount_yen` is apportioned over those rates by largest remainder, and tax is extracted once per rate. Lines sort by order id, then line id.
5. **Return then void, in reports.** `report_repository` (day and range) and the `register_service` closing figures subtract `kind = 'return'` refunds only when the refund's order is not `voided` or `cancelled`. The void already refunds only the remainder, so after this the totals net to zero.
6. **Receipts on voided bills.**
   - `queue_formal_receipt` and `reprint_receipt` refuse when `voided_at` is set. The formal amount is capped at captured minus refunded, and refused at ¥0.
   - The buttons are hidden on voided bills.
7. **Takeout corrections.** Add void and refund forms (reason required, `register_admin` only, shared confirm sheet) to the takeout card's details block on the orders board. They post to the existing `/admin/orders/{id}/void` and `/refund` routes with the board's htmx return pattern.
8. **Reprints.**
   - A `reprint` flag (derived from `reprint_of IS NOT NULL`) is passed to every renderer:
     - it suppresses the drawer kick;
     - it prints 【再印刷】 on customer paper and reports (kitchen copies keep "** REPRINT **");
     - formal receipts also print （再発行）.
   - `orders::reprint` checks the permission by kind:
     - customer paper needs `billing`;
     - `report` needs `register_admin`;
     - `drawer` is refused;
     - kitchen tickets keep board access.
   - `reprint_kind` gains `refund` and `report` arms.
   - `queue_reprint` copies `refund_id`, `closing_id` and `formal_receipt_id` in the INSERT itself (one statement), which also closes the non-atomic link.
   - *Note:* the "byte-identical CloudPRNT copy" property is kept per job (a re-fetch of the same job), not across jobs.
9. **Branch printer settings.**
   - `branch_admin::create_branch` inserts a default `printer_settings` row (both stations unset) in its transaction.
   - Migration `20261114000065_branch_printer_settings_backfill.sql` inserts a row for every branch without one.
   - The Printers form's ticket logic also tolerates a missing row (defence in depth).
10. **CF header trust.**
    - New config `trust_cf_connecting_ip: bool` (env `TRUST_CF_CONNECTING_IP`, default false).
    - `effective_ip_with` honours the header only when the flag is on and the peer matches `trusted_proxy_ips`. The implicit loopback trust is dropped.
    - The dev `.env` and docs gain the flag for the tunnel.
    - Unit tests cover a forged header with the flag off and a trusted tunnel with it on.
11. **Production gate.**
    - `production_problems` refuses any allowlist entry with prefix < 8 (v4) or < 32 (v6).
    - It refuses `square_configured()` unless `square_payments_approved` (env `SQUARE_PAYMENTS_APPROVED`) is on.
    - It always refuses `square_api_base`.
    - Unit tests cover each case.
12. **Business date on floor screens.**
    - Replace the calendar-day predicate in `list_floor_orders`, `TODAY_WHERE`, the status counts, `list_today_table_options`, `find_takeout_for_status`, `list_today_by_phone`, `BILLABLE_WHERE` and `FAILED_TODAY` with `business_day_sql(…, branch, current_business_date)`.
    - The current business date comes from the existing branch business-day helper.
    - The KDS leftovers strip keeps "before the current business-day start", so the two lists partition the open orders.
13. **Counter entry.**
    - The `resolve_owner` and `resolve_takeout_draft` GET paths become lookups only.
    - The add-line POST opens the table session or creates the draft when none exists (in its transaction).
    - A free table renders a "No order yet: add an item to start" state.
14. **Guest add.**
    - `menu.js` drops the `form.submit()` fallback. A network failure re-enables the button, keeps the modal open and raises the connection bar.
    - The server answers a refused add with the cart toast in its refusal form plus an `HX-Trigger: cart-refused` header. The JS decides success from that header, not from the presence of `#cart-count`.
    - The option names on the cart and bill come from `display_name(name, name_en, en)`.
15. **Reduced motion.**
    - Remove `transform: none !important` from the reduced-motion block in `design.css`, and keep the animation and transition duration overrides.
    - Centre the fixed bars with `left:0; right:0; margin-inline:auto` so they no longer rely on transforms.
16. **FR-05 suite.** Capture `FR_SID` right after FR-01 and use it in FR-05.

## Risks / Trade-offs

- [The dev tunnel stops resolving guest IPs once loopback trust is dropped] → Document `TRUST_CF_CONNECTING_IP=1` plus `trusted_proxy_ips = ["127.0.0.1"]` for the tunnel in `.env.example` and HARDWARE.md. The tamper suite asserts both modes.
- [Staff used to voiding open bills] → The refusal message names the alternative (cancel or comp). The workbook records it as a deliberate behaviour change.
- [Return amounts change for discounted bills] → This is a money rule, owner-approved. A reconcile case proves receipts, refunds, Day report and Z still agree.
- [Floor screens' date predicate is a hot query] → `business_day_sql` resolves to a `created_at` range on the existing index. EXPLAIN is checked before and after.
- [Reprint permission tightening breaks existing habits or suites] → The rbac and printing suites are updated in the same change. Kitchen keeps kitchen-ticket reprints.
- [Existing fixture data has voided open sessions] → The guard applies to new actions only. No data migration of past voids.

## Migration Plan

1. Take a proven `pg_dump` with `scripts/backup_db.sh` (restored into a scratch DB) before the first rebuild that runs migration 0065.
2. Migration 0065 is additive (INSERTs only) and idempotent (`WHERE NOT EXISTS`). Rollback is not needed for correctness; the rows are harmless defaults.
3. Deploy order is irrelevant: everything ships in one build. After the build, run `touch app/src/lib.rs` before `cargo run` so the embedded migration is picked up.
4. Configuration: production adds nothing (Square stays unset). The dev `.env` adds `TRUST_CF_CONNECTING_IP=1` only if the tunnel is used.
