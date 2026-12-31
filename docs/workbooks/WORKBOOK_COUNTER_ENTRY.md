# Workbook — Counter order entry (staff register)

The register screen Basnet authorised 2026-11-20,
reversing the 2026-11-15 phone-only decision: a
customer who orders verbally gets the order entered by
staff, for dine-in tables AND takeout. Suite:
scripts/test_counter_entry.sh. The Playwright drive
(tools/qa) covers the JS behaviour the suite cannot
see.

Access model (Basnet's clarification, 2026-11-20):
the order-update capability is a permission
(`order_update`) that must be GIVEN to a staff member.
Default deny — holding any other access does not
imply it; it is granted/revoked per staff member on
the staff account form; it is checked server-side on
every counter-entry request (never cached in the
session), so revocation bites on the very next
request. This project had NO staff permission model
before this build (every signed-in staff account
could reach every admin screen); the model added
here follows the EC store's pattern (a permissions
key list on the account, a catalogue with labels,
checks at the surface).

| ID | Scenario | Expected result |
|---|---|---|
| CE-01 | A staff account WITHOUT order_update opens /admin/counter-entry directly | 403; and the sidebar of every staff page shows no Counter Entry link for them |
| CE-02 | The same account POSTs to the counter-entry add/place endpoints directly | 403 on each; no cart line and no order is created |
| CE-03 | Grant order_update on the account form (the real admin UI), then the account opens the register | The sidebar link appears and the register page loads (200) |
| CE-04 | Revoke order_update again while the account is signed in | The VERY NEXT counter-entry request is 403 (no re-login needed, no session caching) |
| CE-05 | Dine-in: pick a table with no live session, add a kitchen item ×2, place the order | A session opens with the QR flow's semantics; the order is on that session with total = menu price × 2; a kitchen print job exists for it; the fake printer receives the ticket with the item name and the table label |
| CE-06 | Dine-in: the table already has a live session with a phone order on it | The staff order joins the SAME session (no second session row); both orders appear under it |
| CE-07 | Dine-in: the table's bill was already requested (session frozen) — staff tries to add and to place | Both refused with a staff-facing message, exactly the phone flow's rule (add_to_cart / placement freeze check); no order is created; after staff unlock the bill on the billing screen, entry works again |
| CE-08 | Takeout: enter name + phone, add an item, place | The order is takeout, status placed, payment_method pickup, with the stated name/phone and a pickup number; it is listed on the orders board; walking the board lifecycle to picked_up settles it (the existing pay-at-pickup path) |
| CE-09 | Takeout with an empty name or an invalid phone | Refused with a validation message; no order is created (the phone checkout's own validation rules) |
| CE-10 | Fixed basket totals, computed by hand: item A ¥500 @8% ×1 + item B ¥5,100 @10% ×1 in one dine-in order | Order total ¥5,600; the register's tax summary shows 8% class base ¥500 / 内消費税 ¥37 and 10% class base ¥5,100 / 内消費税 ¥463 (floor of class total × rate/(100+rate), the OQ-1 rule — NOT the app's arithmetic echoed back) |
| CE-11 | A sold-out item (and an inactive item) | Neither can be added from the register (refused, and shown unavailable on the menu); an order containing one is never created |
| CE-12 | Audit mark: the CE-05 and CE-08 orders on the staff orders board | Both carry the "Staff entry" label naming the entering staff member; a phone-placed order on the same board carries none; orders.entered_by_staff_id holds the maker's id |
| CE-13 | Options: an item with a required option group is added with a choice | The placed order line carries the option and its price delta, priced exactly as the phone flow prices it (same add_to_cart path) |
| CE-14 | Browser drive (tools/qa Playwright): sign in as a granted account, open the register, pick a table via the searchable combobox, step a quantity up, place a dine-in order | The order appears on the orders board with the Staff entry label; screenshot kept; the submit button disables while the place request is in flight |
| CE-15 | Discard on a frozen (bill-requested) dine-in session whose cart is shared with the customer's phone | The register refuses with the frozen session's staff wording; the cart line and the frozen session survive untouched. After billing unlocks the session, the same discard empties the cart (CR-23, fix pass 2026-11-21) |
| CE-16 | Register: add two different items, then change one line's quantity and remove the other line (RP-10) | The quantity change posts to the register's line endpoint and the cart follows the customer cart's own rule (set_quantity under the owner predicate, capped at 20); setting quantity 0 — or the line's Remove action — deletes just that line and the rest of the cart survives. On a frozen dine-in session both are refused with the frozen wording, exactly like Discard (CR-23). Placement afterwards contains exactly the edited lines |
| CE-17 | Register: add an item from its item page (F-6, Batch 3b) | The register returns to the register page AT the cart (#current-order): the cart section is scrolled to and focused, and the line just added — or merged into — is highlighted in the gold tint. The round-trip itself is unchanged: one full server-rendered page load to the item page and one back, exactly as before; what changed is only where the cashier lands and that the touched line is apparent. If the line lookup fails, the plain register return still happens |
| CE-18 | Takeout on a phone or tablet (≤ 900px), an item added, slip closed (owner report 2026-12-31) | The bar's main button reads "Name & payment" / 「お名前・お支払い」. Tapping it places nothing: it opens the slip at Customer name, with phone, bill discount and payment below. The button then reads Place order |
| CE-19 | CE-18, then Place order with the name or the phone missing | No order. The slip stays open, the field to correct is on screen, focused, and not covered by the message |
| CE-20 | CE-18, then name + phone, Pay at pickup, Place order | One order with the typed name and phone. The slip closes, the menu and the "Takeout order placed" line show |
| CE-21 | CE-18 with Pay now chosen and no cash typed; close the slip | The bar's button stays usable and opens the fields again; everything typed is kept. With the slip open it is off until the cash is enough, as before |
| CE-22 | Above 900px, and dine-in at any width | Unchanged: Place order places at once |

CE-18..CE-22 outcome (2026-12-31): PASS in the browser at 360, 390, 768 and 1440 in EN and JA, on a separate app and database copy. Cause: at 900px and below the slip is a sheet that starts closed, and Place order only answered "Enter the customer's name" with no field on screen. The sheet's top also sat under the page header; it now stops below it. A real phone's keyboard was not tested.

Notes:

- The register shares the phone flow's cart for a
  dine-in session (CartOwner::TableSession): a phone
  at the table and the register see one cart, exactly
  like a second phone joining the session.
- The takeout register cart is a per-staff transient
  cart key; placement is place_takeout_order with
  prepay=false — no KOMOJU redirect inside the staff
  flow.
- Money rules are untouched: placement re-proves
  orderability and the freeze under its transaction,
  and the bill stays the billing surface's business.
