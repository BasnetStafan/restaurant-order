# Restaurant Order System - Spec

Decided 2026-11-14 by Basnet. Stack: the same as agentic-commerce -
Rust / Axum workspace (server / app / configuration), Askama +
htmx + vanilla JS, PostgreSQL via sqlx, server-rendered Japanese
UI, integer yen everywhere. Basnet builds on sagar, guided
step by step; nothing is committed before his review.

## What it is

A single-restaurant order system. Customers order from their own
phones - no app install, no account:

- **Dine-in**: scan the QR code on the table, order to that table,
  add more rounds, ask for the bill, pay at the end.
- **Takeout**: order from the phone, get an order number, pick up
  at the counter. The customer chooses how to pay: at pickup, or
  prepaid online (KOMOJU hosted page - both systems, decided
  2026-11-14).
- **Dine-in payment**: the bill is paid at the table, by phone
  (KOMOJU hosted page), without going to the counter - decided
  2026-11-14. Counter payment with staff stays as the fallback
  for cash and for anyone who prefers it.

## Language rule (decided 2026-11-14)

- Customer surface (ordering pages, phone bill/receipt view):
  Japanese by default. The dine-in front carries a language
  toggle (Japanese / English) - Japanese is the default, the
  choice is kept per phone session and applies to the UI text
  and to menu item English names/descriptions where registered
  (menu_items carries optional name_en / description_en from
  Session 1). The takeout front is Japanese only for now; the
  toggle extends to it if a session decides so.
- Staff surface (admin, floor screen, billing screen): English.
- Kitchen tickets: labels in English, menu item names exactly as
  registered (they may be Japanese).
- Printed receipts are a customer document: Japanese, with the
  tax breakdown the invoice system requires.
This reverses the EC store's all-Japanese UI rule for this
project only.

The server runs on a PC inside the restaurant LAN. That is a hard
requirement, not a preference: kitchen printers live on the LAN,
and neither a customer phone browser nor a cloud server can print
to them. (The Sakura VPS pattern from the EC store does not apply
here.)

## Customer flow - dine-in

1. QR per table carries a signed, unguessable table token. Scan
   opens (or joins) that table's open session.
2. Menu by category, photos, sold-out items greyed out, options
   (size, toppings, spiciness), quantity, free-text note
   (allergies). A Japanese / English toggle sits in the menu
   header; Japanese is shown first.
3. Everyone at the table shares one bill and sees all rounds.
4. Place order (multiple-click proof, as everywhere) -> the
   kitchen ticket prints. Additional rounds any time.
5. Buttons: call staff, request the bill. Status on the phone:
   cooking -> served.
6. Requesting the bill freezes the total: no new rounds can be
   added (staff can unlock). The phone shows the itemised bill
   with the tax breakdown.
7. Pay at the table by phone: KOMOJU hosted page (card, PayPay
   and the other hosted methods). The result is never trusted
   from the redirect - the server re-fetches the session and the
   webhook confirms capture, the EC store's rules unchanged.
8. Split payment is supported by design: each captured phone
   payment is recorded against the table session, the phone and
   the floor screen show the remaining balance, and the session
   closes only when captured payments cover the bill.

## Customer flow - takeout

1. Phone opens the takeout menu (QR in the window / link), builds
   an order, leaves a name.
2. The customer picks one of the two payment systems:
   - **Pay at pickup**: order prints in the kitchen immediately,
     payment is recorded at the counter on pickup.
   - **Prepay online**: KOMOJU hosted page first; the order is
     placed (and prints) only after the payment is captured -
     a failed or abandoned prepay never reaches the kitchen.
3. Order prints in the kitchen with a pickup number; the phone
   shows the number and status (preparing -> ready).

## Kitchen print (the load-bearing piece)

- Placing an order commits in ONE database transaction that also
  inserts its `print_jobs` rows. No order can exist without a
  print job.
- A supervised background worker (Session 3) claims jobs, renders
  ESC/POS, sends them to the printer over TCP 9100, marks them
  printed. Failure: retry with backoff, then a red alert on the
  staff floor screen. A printer outage never blocks ordering.
- Routing by menu category: food -> kitchen printer, drinks ->
  counter printer. One printer can serve both in the minimum
  setup.
- Ticket content: table number (large), time, order id, items and
  quantities, options, allergy notes highlighted, takeout pickup
  number where applicable. A reprint is a new job stamped as a
  reprint, so a duplicate is never read as a new order.
- Print layer design: a `Printer` trait with two implementations -
  a preview/file printer for development, and the ESC/POS network
  printer. Everything is provable before any hardware is bought.
- Printer config (host, port, role) lands as typed fields in
  config.toml with Session 3.

## Billing and receipt

- Dine-in bills are paid at the table by phone (above); the staff
  billing screen is the fallback and totals the table session
  (all rounds) for counter payment. It also shows phone payments
  already captured against the session and the remaining balance.
- Tax: dine-in 10%, takeout food 8% (reduced rate). The receipt
  shows the per-rate breakdown of totals and tax, the shop name,
  address and invoice-system registration number. Rounding follows
  the typed `tax_rounding` config, once per tax class per bill -
  the EC store's rule.
- Counter payment is recorded (cash with change, or card/QR
  settled on an external terminal). Phone payments arrive via
  KOMOJU. No card data ever touches this server either way.
- On full payment: a receipt print job is created for the counter
  printer (the customer picks the paper receipt up, or staff
  bring it to the table), the cash drawer kicks (counter cash
  only), and the table session closes.

## Data model (first cut)

- `dining_tables` (label, token hash), `table_sessions`
  (opened_at, closed_at, status)
- `menu_categories`, `menu_items` (price yen, tax rate, printer
  target, sold-out flag, photo), `item_options`, `item_option_values` (Session 2)
- `orders` (kind: dine_in / takeout, table_session or pickup
  number, status), `order_items` (name / price / tax snapshots -
  the EC store's order-line pattern)
- `print_jobs` (order, target printer, kind: kitchen / receipt /
  reprint, status, attempts)
- `payments` (order/session, method, amounts, change; KOMOJU
  rows also carry the session/payment ids and status, and a
  session may have several - split payments)
- `staff` (Session 1), `staff_audit_logs` (append-only; already
  named in the db.rs grant classes)
- Every mutable table: `updated_at` via the shared trigger from
  the foundation migration; staff-edited tables also `updated_by`.

## Order status

placed -> cooking -> served -> billed -> paid -> closed.
Takeout: placed -> cooking -> ready -> picked_up (paid per the
open decision). Cancel is a staff action with a reason, audited;
a cancel after printing prints a cancellation ticket.

## Sessions plan

- **Session 0 - foundation (DONE 2026-11-14)**: workspace and
  infra brought in from agentic-commerce (see
  BRING_IN_INVENTORY.md), landing page, healthz, live boot proven.
- **Session 1 - staff auth + admin foundation (DONE
  2026-11-14)**: session store, CSRF and logging layers adapted
  from the EC store (staff identity instead of the member/admin
  pair), staff login with throttle, bootstrap staff from the
  STAFF_EMAIL/STAFF_PASSWORD pair, append-only audit log, and
  the English staff screens: dashboard, menu categories, menu
  items (with the sold-out quick toggle), dining tables (QR
  token shown exactly once; only its SHA-256 hash is stored).
  Config trimmed in the same session (886 -> 471 lines; the
  KOMOJU fields return as typed fields in Session 5 with the
  machinery). Item options move to Session 2, with the menu
  display they belong to. Verified: full check gate passed
  (36 tests), live flow 19/19 (login incl. CSRF 403 and the
  failed-login redirect, category/item/table CRUD, one-time
  token display, logout), audit rows and updated_by proven in
  the database. First commit made 2026-11-14 at Basnet's approval.
- **Session 2 - dine-in ordering**: tables + QR tokens, menu
  display, shared table cart, order placement, order status.
- **Session 3 - printing**: print_jobs, worker, ESC/POS renderer,
  preview printer, kitchen monitor, reprint, offline alerts.
- **Session 4 - takeout**: takeout flow, pickup numbers, status page.
- **Session 5 - billing + payments**: bill request and freeze,
  pay-at-table by phone, takeout prepay - the KOMOJU hosted-page
  machinery (client, payment service, webhook, return re-check)
  is brought in from agentic-commerce here and adapted; counter
  payment fallback, split payments, tax breakdown, receipt
  print, drawer kick, session close.
- **Session 6 - hardening + in-store deploy**: printer-offline
  drills, backup of the shop PC, LAN deploy guide, real-hardware
  test.

## Open decisions (Basnet's calls)

1. Config trim: DONE in Session 1 (see the session entry
   above). The KOMOJU fields were removed with the rest; they
   return as typed fields in Session 5 when the KOMOJU
   machinery is brought in.

Resolved 2026-11-14: printer is the Epson TM-m30III-H (native
ESC/POS; cheaper options keep being watched - see HARDWARE.md).
Takeout offers BOTH payment systems (pay at
pickup and KOMOJU prepay); dine-in bills are paid at the table by
phone, counter payment as fallback; staff surface in English,
customer surface in Japanese.
