# Proposal: Phase 1 safety fixes

## Why

The release audit of 2026-12-25 (`docs/RELEASE_AUDIT_2026-12-25.md`) found defects that let money leave the shop wrongly or let the wrong person act. Examples: any staff account can unlock a frozen bill, a void leaves an unpaid bill payable, returns over-refund on discounted bills, kitchen staff can open the cash drawer through a reprint, and a return followed by a void is subtracted twice. Several were reproduced live. These must be fixed before any release. Phase 1 groups the fixes that are small, independent of the open owner decisions on deployment, brand and Square, and testable by the existing suites.

## What Changes

**Money and corrections (money rules: named explicitly, owner-approved 2026-12-25)**
- **Unlock a frozen bill** needs `register_admin` and a reason, which is stored in the audit row. Today any staff account in the branch can unlock.
- **Void** works only on a closed (settled) bill. It locks the session row first. A voided session refuses new orders and payments. Open bills are corrected with item cancel or comp, and the screen says so in EN and JA. **BREAKING** for staff habit: the void button is no longer offered on open bills.
- **Item return** refunds the line's share after the bill discount (spec §8.5 now reads "the line's discounted amount", allocated as in §8.3). Cumulative refunds per line are capped at that amount. Owner ruling 2026-12-25: discounted share.
- **Void refund slip** prints what was refunded: the frozen bill's rate rows, minus earlier returns, apportioned for split payments. Today it prints the whole undiscounted bill.
- **Return then void** is reported once: the Day report, the X/Z closing and the range report stop subtracting a return whose order was later voided.
- **Formal receipt and receipt reprint** are refused on a voided bill. The formal amount is capped at captured minus refunded.
- **Takeout void and refund** become reachable: the forms (reason required, `register_admin`) are added to the takeout card on the orders board. Today they exist only as routes.

**Printing**
- **Reprints never fire the drawer kick.** The drawer opens only on a cash payment or the explicit drawer action.
- **Customer-paper reprints** (receipt, formal receipt, bill slip, refund slip) need `billing`. Report and drawer reprints need `register_admin`. Kitchen-ticket reprints stay on the board permissions. Owner ruling 2026-12-25: `billing`.
- **Every customer-paper and report copy is stamped** 【再印刷】, and a formal-receipt copy also （再発行）, per spec O3. Kitchen copies keep their English "** REPRINT **" mark (kitchen tickets are English, owner decision 2026-12-12).
- **Refund-slip and closing-report reprints** render the right document. Drawer reprints are refused instead of printing a kitchen slip.
- **A new branch gets a printer-settings row** when it is created, and a migration backfills existing branches, so the Printers form can save and orders queue tickets.

**Access and the production gate**
- **`CF-Connecting-IP` is trusted** only when a new setting `trust_cf_connecting_ip` is on and the peer is in `trusted_proxy_ips`. Loopback alone is no longer trusted. **BREAKING** for the dev tunnel: set the flag in the dev environment.
- **The production gate refuses:**
  - any staff allowlist entry broader than /8 (IPv4) or /32 (IPv6), not only the literal wildcards;
  - Square configuration (`SQUARE_*`) unless a new setting `square_payments_approved` is on;
  - `SQUARE_API_BASE`, in all cases.
  So Square stays off in production until its own change lands.

**Correctness of daily screens**
- **Business date on the floor screens:** the KDS columns, service view, orders board, billing list, failed-print count and takeout status lookup use the branch's business date, not the JST calendar day. Open tickets no longer vanish between midnight and a later cutoff.
- **Counter entry** no longer writes on a GET. Choosing a table or takeout mode is read-only; the session or draft is created on the first added line.

**Guest ordering**
- **A failed add** (network) is never re-sent as a page submit. The modal stays open and the connection bar takes over.
- **A refused add** (sold out, option rules) shows its reason, and the modal stays open.
- **English guests** see the English option and value names on the cart and bill.
- **Reduced-motion mode** no longer removes layout transforms. The bottom nav, cart bar and staff-call sheet stay on screen.

**Tests**
- Suite FR-05 in `scripts/test_printing.sh` reads the right session.
- Each fix gets suite cases. Expected results go in `docs/workbooks/WORKBOOK_SAFETY_FIXES.md` before building.

## Capabilities

### New Capabilities
- `billing/bill-corrections`: unlock, void, item return, refund slips, formal receipt guards, return/void reporting, takeout correction entry points
- `printing/reprints`: who may reprint what, the copy stamp, no drawer kick on copies, the reprint kinds
- `printing/branch-printer-settings`: every branch has a printer-settings row from creation
- `access/staff-network-access`: how the client address is resolved for the staff IP guard and throttles
- `operations/production-gate`: configuration the server refuses to start with in production
- `kitchen/floor-business-day`: the "today" window used by the floor, kitchen and billing screens
- `register/counter-entry`: counter entry has no side effects on read
- `guest/cart-add`: guest add-to-cart behaviour, error handling and language

### Modified Capabilities
- None. `openspec/specs/` is empty; product truth is still `docs/RESTAURANT_ORDER_SPEC.md`. The spec sections touched (§6.1, §7.3, §7.7, §8.5, §9 O3, §2.5 note) are updated in the same change.

## Impact

- **Money rules:** yes, three, all owner-approved 2026-12-25: the return amount, void scope, and return-then-void reporting. No change to tax rounding (floor once per class) or to integer-yen handling.
- **Database:** one migration, a backfill of `printer_settings` rows for branches without one. No schema change to money tables. A proven `pg_dump` is taken before the rebuild (CLAUDE.md).
- **UI:**
  - the bill page: the unlock reason and the void form shown only on closed bills;
  - the orders board: the takeout void and refund forms;
  - counter entry: a "Start this table" state;
  - guest: the modal error and reduced-motion layout.
  All are verified at 390/768/1440 in EN and JA. New strings go in both catalogues.
- **Code:**
  - `controllers/staff/{billing,orders,counter_entry,printers,kitchen,service}.rs`
  - `services/{billing_service,refund_service,print_service,branch_admin}.rs`
  - `repositories/{order_repository,report_repository,refund_repository}.rs`
  - `staff_ip_guard.rs`, `configuration/src/config.rs`
  - `controllers/customer/{dine_in,takeout,billing}.rs`
  - `views/assets/js/menu.js`, `views/assets/css/design.css`
  - templates `bill_body.html`, `orders.html`, `counter_entry.html`
  - catalogues `staff_text.rs`, `customer_text.rs`
- **Suites:** billing, register, reconcile, printing, rbac, tamper, branches, printer_settings, kitchen, takeout, counter_entry, options, reskin.
- **Removed functionality:** none. Voiding an open bill is refused rather than removed; open bills keep cancel and comp.

## Out of scope

- The Square defects themselves (audit B1): phase 5. This change only keeps Square off in production.
- The deployment model, brand and multi-shop work, production build and backups, and the provisioning script (B5 decision, B6, B7, B8).
- MONEY-5 date alignment for bills crossing the cutoff (phase 6), ROB-5/6 print-claim timing.
- The admin and guest comfort pass (phase 3).
- KR-1.
