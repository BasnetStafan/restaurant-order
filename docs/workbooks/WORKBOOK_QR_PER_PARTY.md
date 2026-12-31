# Workbook: a paid table clears itself; one QR per party

Owner request, 2026-12-31. Two guests sit at table A and get table A's
QR. They pay. The next group at table A gets a freshly made QR. This
replaces "a table's QR is printed once and kept" (2026-12-12) and "a
paid guest may order again by scanning the same QR" (2026-12-28).

## 1. Rules

When a bill is **fully paid** (cash, card, Square, or a zero-yen close),
in the same transaction as the payment:

- every order of the visit still placed, cooking or ready becomes
  **served**, with its history event, so the table leaves the Orders,
  Kitchen and Service screens;
- the visit's open staff calls are resolved;
- the table's QR stops working. The table itself stays, with its label,
  seats, floor place and history.

A part payment does none of this. The rollover closing an empty visit is
not a payment and keeps the QR. No amount, tax or sales date changes.

Staff make the next QR with one tap, from the Free tile on Billing or
from Tables; it needs the `tables` permission as before. Staff can still
enter an order at the counter for a table without a working QR.

## 2. Expected results (QP-nn)

| ID | Case | Expected | Outcome |
|---|---|---|---|
| QP-01 | Part payment | Orders, call and QR unchanged | ✓ test_qr_per_party |
| QP-02 | Rest paid; orders placed, cooking, ready, one cancelled | The three are served with one event each, by the cashier; the cancelled one stays cancelled | ✓ test_qr_per_party |
| QP-03 | Kitchen, Service and Orders screens after QP-02 | The table is on none of the working lists; its call is resolved | ✓ test_qr_per_party |
| QP-04 | Old QR scanned after payment, by a new phone and by the paid phone | A page says the bill is paid and to ask for a new QR (JA/EN); no visit opens | ✓ test_qr_per_party |
| QP-05 | Billing floor and Tables | "New QR needed" and a one-tap button on both | ✓ test_qr_per_party |
| QP-06 | Make a new QR | The new one opens a visit; the old one stays dead; the mark is gone | ✓ test_qr_per_party |
| QP-07 | Second party pays | The second QR stops too | ✓ test_qr_per_party |
| QP-08 | Another table during all this | Its orders and QR are untouched | ✓ test_qr_per_party |
| QP-09 | Staff enter an order at the counter for a table without a working QR | Accepted | ✓ test_qr_per_party |
| QP-10 | Zero-yen bill closed | Same as a payment | ✓ test_qr_per_party |
| QP-11 | Square payment completes a bill | Same as a payment | ✓ test_square |
| QP-12 | An account without `tables` on the Billing floor | Sees the mark, no button | ✓ test_qr_per_party |
| QP-13 | Table deleted while its bill is being paid | Refused; the payment goes through | ✓ test_qr_per_party |
| QP-14 | Bill, tax and day report before and after | Same figures | ✓ test_qr_per_party |
| QP-16 | A paid bill is voided; its orders were never served by hand | Their stock comes back, as before; a dish staff served themselves keeps its decrement | ✓ test_stock S-09 |
| QP-15 | Screens at 390/768/1440, EN and JA | Nothing overflows; one tap leads to the new QR with its print button | ✓ browser, 32 checks, no console errors |

## 3. Outcome record

Built and verified on the dev database, 2026-12-31 (migration 77).

- `scripts/test_qr_per_party.sh`: 19 passed. Suites that reused a paid
  table's QR now have it reissued first (`qr_reissue` in `lib.sh`).
- **Found while testing:** a void puts back the stock of dishes that were
  never served. With the payment marking everything served, it put nothing
  back (test_stock S-09). The void now treats an order served by the payment
  itself as not served.
- A payment and a table delete could wait on each other; the delete now
  refuses at once while the visit is being worked on (QP-13).

What this changes in practice:

- After the update, each printed table QR in the shop stops at that table's
  first paid bill.
- If guests pay before the food is cooked, the order leaves the kitchen
  screen. The printed kitchen slip stays.
- Making a QR needs the `tables` permission.
