# Proposal: KR-1, the visit ends at payment (owner-approved 2026-12-12; build ordered 2026-12-26)

## Why

Spec §15 KR-1 (UQ5-11): table QR links are permanent, so a link stays in every past guest's browser history. Reopening it later joins whatever party is seated at that table, and can add to their cart and place orders. No money is at risk (nothing is paid by phone, M7), but fake orders and a confused bill are possible.

## What Changes (spec §15.4, `docs/workbooks/WORKBOOK_TABLE_ACCESS.md`, TQ-1..TQ-4 as recommended)

- **Scan and order, unchanged for guests.** The first scan at a free table opens the visit as Phone 1. Every other phone that scans while it is open joins as Phone 2, 3… and orders at once. No staff step: no seating tap, no join window, no invite (owner requirement, 2026-12-12).
- **Phone right.** Joining records a `table_session_phones` row, and the phone's customer session holds its id. Every dine-in action that changes something checks the right on the server first, and the placement re-checks it inside the order transaction under the session lock. The checked actions are add, line change, place, reorder, call staff, request the bill, pay at register and the cart poll.
- **Rights end at close.** A closed session (paid or voided) ends every phone right of it.
- **The finished visit is remembered on the phone.** The phone keeps "visit to table T ended, business date D". For the rest of D, opening that table's link never joins another party's visit: it shows C-04c "Your visit to this table has ended". At a free table it opens a new visit (owner, 2026-12-28).
- **Refused, never silent.** A refused join, add, order or action never reaches the order transaction, and is recorded in `table_access_events` (append-only). It shows as "Blocked attempt · {time}" on the S-11 tile and the orders board for the rest of the business date. The cart poll is checked but not recorded, so a paid phone's open page does not flood the notice.
- **Visible to staff.** Each phone round carries `orders.phone_id` and shows "Phone n" on the board, the bill (S-12) and the guest's orders page (C-08), never the kitchen slip (TQ-3). Counter rounds show "Staff entry". The tile shows "{n} phones", plus "New phone · {time}" when a phone joined more than 15 minutes after the visit opened (TQ-2).
- **Optional staff tools.** Remove phone n (that phone sees C-04c for this visit) and Reset phones (every phone must scan again). Both need `service` or `billing`, are branch-scoped (404), CSRF-protected, double-submit guarded and audited.
- **Go-live (TQ-4 (a)).** A phone bound to an open visit before the deploy gets its phone row on its next request.

## Owner-message mismatch (flagged in the build report)

The 2026-12-26 build order says "seat/join window/invite" and "TQ-1 through TQ-6". The named authority, the workbook, has TQ-1..TQ-4 only. Its owner requirements (2026-12-12, also spec §15.4 and the decision log) explicitly drop the staff Seat step, the join window and invites. This change is built per the workbook. The rest of the build order matches it: one migration, rights ending at close, refused attempts logged, orders carrying the phone.

Gates:
- **Money rule**: none. Refused actions never reach the order transaction, and nothing already placed changes.
- **Security**: A2 unchanged. Table tokens stay random, permanent and hash-only.
- **Database**: one migration (70): `table_session_phones`, `table_access_events`, `orders.phone_id`, grants. A proven `pg_dump` first.
- **UI**: C-04c (new), C-08, S-11, S-12, S-05 labels and notices; Remove and Reset tools. EN+JA via the catalogues.
- **Removed functionality**: none.

## Capabilities

### New Capabilities
- `table-access`: per-visit phone rights for dine-in ordering.

### Modified Capabilities
- None.

## Impact

`controllers/customer/{mod,dine_in,billing}.rs` (the entry and the rights check), `services/ordering_service.rs` (in-transaction re-check, `phone_id`), a new `table_phone_repository.rs`, the staff billing tiles, bill and orders board, new staff routes, the catalogues, a migration, and the suites (tamper, dine_in, rbac, counter_entry, i18n).
