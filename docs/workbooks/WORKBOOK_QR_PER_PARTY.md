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

## 4. Print QR in one click (owner request, 2026-12-31)

"Regenerate token" and "Make a new QR" become one button, **Print QR**, on
Tables and on every free tile of the Billing floor. One click makes the new
QR and sends its slip to the receipt printer. It needs the `tables`
permission, as before.

- **Free table:** no question. If guests sat down after the page was
  loaded, nothing is made: their phones would lose the table.
- **Table with guests:** only on Tables, and the button is disabled, because
  the QR and the phones in use would stop working.
- The slip goes to the counter (receipt) printer.
- **Slip not sent** (no receipt printer set up): the QR is made and shown on
  Tables, with the reason, to print from there.
- Tables still shows the new QR and its link once, for the printable sheet
  or a second slip.

| ID | Case | Expected | Outcome |
|---|---|---|---|
| PQ-01 | Print QR on a free row of Tables | One click: new QR, one slip queued at the receipt printer, a message naming the table; no question | ✓ test_qr_per_party |
| PQ-02 | Print QR on a free Billing tile, QR used or not | The same, and staff stay on Billing | ✓ test_qr_per_party |
| PQ-03 | The printed slip | Holds the new link, and that link opens a visit; the old one is dead | ✓ test_printing |
| PQ-04 | A table with guests | Billing: no button. Tables: the button is disabled and the row says Occupied | ✓ test_qr_per_party; browser |
| PQ-05 | Guests sat down after the page was loaded | Refused with a message on Tables and on Billing; their QR works; no slip | ✓ test_qr_per_party |
| PQ-06 | No receipt printer set up | The QR is made and shown on Tables with the reason; no slip | ✓ test_qr_per_party; browser |
| PQ-07 | Account without `tables` | No button; a direct post is refused | ✓ test_qr_per_party |
| PQ-08 | Print jobs and the audit log | One audit row for the QR, one for the slip; no link in either | ✓ test_qr_per_party; test_printing TQ-03 |
| PQ-10 | After any button on Tables is pressed | A disabled Print QR and "Regenerate all and print" stay disabled | ✓ browser |
| PQ-09 | 390/768/1440, EN and JA | Buttons fit, nothing overflows, no console errors | ✓ browser, 45 checks |

Found and fixed while testing:

- After any button on Tables was pressed, every disabled button on the page
  came back on, "Regenerate all and print" included: the in-flight rule
  matched the whole page. It now covers only the form that was pressed.
- The audit log had no sentence for a printed table QR.

Open: a visit nobody ordered on (guests scanned and left) keeps the table
Occupied, so its Print QR stays disabled until the 04:00 rollover clears it.
