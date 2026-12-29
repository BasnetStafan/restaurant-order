# Workbook: fixes from the test campaign of 2026-12-29

Expected results were written before building; outcomes are recorded here.
Bug ids are the ones in the campaign report. Every row has a suite check
(`scripts/test_fixes_*.sh`), a unit test or a browser proof, named in its
Outcome column. "Before" is release ff6ebe7.

## 1. Rules decided for this round

The owner's instruction of 2026-12-29: do not wait for a decision, take the
recommended fix. These change a money or business rule and are listed so each
one can be reversed on its own.

| ID | Question | Rule built |
|---|---|---|
| CF-D1 | Should Unlock clear the bill discount? (COUNTER-B1) | Yes, as its sheet says: kind, value, label, amount and shares are cleared with the frozen total. The discount is entered again when the bill is started again |
| CF-D2 | Tax table on a formal receipt after a partial refund (COUNTER-B2) | Net per rate: each rate's taxable amount less what was returned at that rate, and the tax contained in the net. The rates add up to the amount on the receipt |
| CF-D3 | A price rises after the guest saw the total (ADMIN-B1) | The order is not sent. The guest is told the total changed, sees the new one and confirms again. Never charged more than the total confirmed. The same for any difference, up or down |
| CF-D4 | Deactivating a table with an unpaid visit (ADMIN-B2) | Still allowed (DI-25 stands), but the question names the open visit and its unpaid amount, and Billing keeps showing the table until the visit is closed |
| CF-D5 | Who looks after a drinks-only order? (KITCHEN-B4) | Floor staff: an order with nothing for the kitchen shows on Service and under the Service preset from the moment it is placed, and is marked served from there. It stays off the kitchen display |
| CF-D6 | Cash at takeout pickup (TAKEOUT-B3) | Opens the drawer and prints a receipt, as cash at the counter does. Card prints a receipt and leaves the drawer shut |
| CF-D7 | Receipt screen of a voided bill (COUNTER-B7) | Marked VOID / 取消済み, no thank-you line, no Print or Save. The guest's bill page says it was cancelled, not paid |
| CF-D8 | Bulk price change when a price moved after the preview | Refused; the preview is shown again with the current prices |
| CF-D9 | Kitchen progress on guests' dine-in pages (owner, 2026-12-29) | Removed from Orders and the bill: staff are too busy to keep it current. Staff screens keep every status. A cancelled round still says so. Takeout's status page is unchanged |

## 2. Shared foundation

| ID | Case | Expected | Outcome |
|---|---|---|---|
| CF-F1 | A number typed as `１０００`, `1,000`, `￥1,000`, `1000円` in any staff or guest number field | Read as 1000 | Pass 2026-12-29: `test_tamper.sh`, `test_fixes_admin.sh`; unit test in `validation.rs` |
| CF-F2 | A number typed as `12.5`, `800.00`, `1,00`, `abc` | Refused with a message; no character is ever dropped to make a number | Pass 2026-12-29: `test_fixes_admin.sh`, `test_fixes_counter.sh`; unit test in `validation.rs` |
| CF-F3 | Full-width digits entered with a Japanese keyboard in a yen field | Kept, shown as half-width with separators | Pass 2026-12-29: browser proof shared |
| CF-F4 | Any staff action the server refuses with an error status | The server's own message appears on screen and stays until dismissed | Pass 2026-12-29: browser proof shared |
| CF-F5 | Phone number in full-width digits | Accepted, stored as half-width | Pass 2026-12-29: `test_fixes_takeout.sh`; browser proof takeout_2; unit test in `validation.rs` |

## 3. Guest

| ID | Case | Expected | Outcome |
|---|---|---|---|
| CF-GUEST-B1 | Menu at 390 (EN and JA) after calling staff with one, two and four reasons | The search box stays on its own line, at least 200 px wide, and can be typed in; the call button and its sheet are whole and on screen; the page is no wider than the phone at 390, 768 and 1440 | Pass 2026-12-29: `test_fixes_guest.sh`; browser proof guest_1 |
| CF-GUEST-B2 | The dish sheet opened from a menu card: a dish with tags, one without tags, one not checked | The sheet shows the allergens in words and the "ask staff" note, as the full page does | Pass 2026-12-29: browser proof guest_1 |
| CF-GUEST-B3 | Staff resolve a call while the guest stays on Menu, Item or Orders | Within 20 s, without a reload, "Staff has been called" goes and every reason can be used again. Nothing is redrawn while the reason sheet is open | Pass 2026-12-29: `test_fixes_guest.sh`; browser proof guest_1 |
| CF-GUEST-B4 | Staff reset the phones, make the QR code anew or take the table out of use; the guest taps +, the sheet's Add, the cart stepper, Call staff or Request bill | A full page "Please scan the QR code again" (EN and JA). Never a page inside the page, never "Connection failed", never nothing. Nothing is added, ordered or called | Pass 2026-12-29: `test_fixes_guest.sh`; browser proof guest_1 |
| CF-GUEST-B5 | 1 in the cart and add 20; then 20 in the cart and add 5, from the item page and with + | "…so we added 19 more", then "Not added: your cart already has 20 of this dish…". The cart holds 20 | Pass 2026-12-29: `test_fixes_guest.sh`; browser proof guest_2 |
| CF-GUEST-B6 | An English guest sends a cart with a sold-out dish; a Japanese guest does the same | The message names the dish as the guest sees it ("Kulfi" / 「クルフィ」); that line is marked and has a Remove button; nothing is ordered | Pass 2026-12-29: `test_fixes_guest.sh`; browser proof guest_2 |
| CF-GUEST-B7 | Phone A shows 2; phone B makes it 5; A taps + before the refresh | The cart stays 5. A sees 5 and is told that someone at the table had already changed it | Pass 2026-12-29: `test_fixes_guest.sh`; browser proof guest_2 |
| CF-GUEST-B8 | A shop notice of three lines or more on the menu at 390 | Two whole lines, then "…"; no part of a third line. Tapping More shows all of it | Pass 2026-12-29: browser proof guest_1 |
| CF-GUEST-B9a | Two phones send the same cart at the same moment | One order. The slower phone lands on Orders and reads "This order has already been sent." | Pass 2026-12-29: `test_fixes_guest.sh` |
| CF-GUEST-B9b | Order again from an old page while the bill is being settled | The message is about the bill, not "some items are not available". Nothing is added | Pass 2026-12-29: `test_fixes_guest.sh` |
| CF-GUEST-B9c | The menu of a phone whose bill is paid | "To order again, scan the QR code on your table, or ask our staff." | Pass 2026-12-29: `test_fixes_guest.sh` |
| CF-GUEST-B10 | Cart, bill and review sheet at 390 with short and long names, a line at 20, eight lines | Prices line up at the right edge; every control is 44 px high or more; + at 20 looks disabled; the review sheet opens at its first dish; the last bill line is whole | Pass 2026-12-29: browser proof guest_2 |
| CF-GUEST-B11 | An unreadable or refused add on the item page, then switch the language | The item page in the other language. An error page is headed with the shop's own name | Pass 2026-12-29: `test_fixes_guest.sh`; browser proof guest_2 |
| CF-GUEST-B12 | Orders with three rounds, two of the same dish with another option, one with a note | Newest first; each line shows its options and note | Pass 2026-12-29: `test_fixes_guest.sh`; browser proof guest_2 |
| CF-ADMIN-B1a | The guest opens the review sheet at ￥500; staff make it ￥600; the guest sends | Nothing is ordered. "The total has changed…"; the cart shows ￥600. Sending again orders at ￥600 | Pass 2026-12-29: `test_fixes_guest.sh` |
| CF-ADMIN-B1b | The same with the price lowered | The same: nothing sent until the new total is confirmed | Pass 2026-12-29: `test_fixes_guest.sh` |
| CF-ADMIN-B1c | A post without a total (a page from before the rule), or with an unreadable one | Nothing is ordered; "Your order has not been sent yet…"; the cart shows the total to confirm | Pass 2026-12-29: `test_fixes_guest.sh` |
| CF-ADMIN-B11 | A required option left unchosen, or a dish refused, EN and JA | The message names the option group or the dish in the guest's language | Pass 2026-12-29: `test_fixes_guest.sh` |
| CF-TAKEOUT-B4g | Order again for a round with an optional group left at "None", and one with a sold-out dish | The first is added whole. The second adds the rest and names what was left out; when nothing could be added it says so | Pass 2026-12-29: `test_fixes_guest.sh` |
| CF-TAKEOUT-B6g | Language switched at `/takeout/done?pickup=…`; crafted `next` values | The same page with the pickup number. Any other address, or a pickup value that does not look like one, goes to the menu or loses the value | Pass 2026-12-29: `test_fixes_guest.sh` |
| CF-D7g | Staff void a paid bill; the guest's phone still has the bill page open | "This bill was cancelled", not paid; the payment reads cancelled | Pass 2026-12-29: `test_fixes_guest.sh` |

## 4. Kitchen and floor

| ID | Case | Expected | Outcome |
|---|---|---|---|
| CF-KITCHEN-B1 | Kitchen display, several cards in one column: tap a header, tap the same spot again 180, 350 and 600 ms later | One order moves, once. The next card, which slid under the finger, stays where it was. A tap on another card that has not moved still works, also while the first is being sent | Pass 2026-12-29: `test_fixes_kitchen.sh`; browser proof kitchen_1 |
| CF-KITCHEN-B1b | A post from a button drawn for an earlier status (another screen moved the order) | Refused, nothing written: "… is already Ready. Nothing was changed." The same on Orders and Service | Pass 2026-12-29: `test_fixes_kitchen.sh` |
| CF-KITCHEN-B2 | Orders board: tap Start cooking, tap again 200 or 350 ms later | The order is Cooking, not Served. The server refuses a second step by the same person within 0.7 s of the first | Pass 2026-12-29: `test_fixes_kitchen.sh`; browser proof kitchen_1 |
| CF-KITCHEN-B3 | Cancel an order the kitchen has just marked ready, from the kitchen display, Orders and (Remove from bill) Service | The screen is redrawn with the order's real status and says why nothing was cancelled. A plain form post is still a 403 page | Pass 2026-12-29: `test_fixes_kitchen.sh`; browser proof kitchen_1 |
| CF-KITCHEN-B4 | A drinks-only dine-in order, just placed | On Service in its table's card, with the "From the counter" chip and Mark served; under the Service preset of Orders with Mark served; not on the kitchen display, not under the Kitchen preset. Service staff can mark it served from placed. An order with one kitchen line keeps today's flow | Pass 2026-12-29: `test_fixes_kitchen.sh`; browser proof kitchen_2 |
| CF-KITCHEN-B4b | The same order left open overnight | In Service under "Leftovers from earlier days", with Mark served | Pass 2026-12-29: `test_fixes_kitchen.sh`; browser proof kitchen_2 |
| CF-KITCHEN-B4c | A drinks-only takeout order, just placed | On Service in the pickup list with Mark ready, then Mark picked up as any other | Pass 2026-12-29: `test_fixes_kitchen.sh` |
| CF-KITCHEN-B5 | 25 orders today, 10 of them to serve and the oldest: Orders under the Service preset | All 10 on page 1. Presets and tabs choose the rows on the server; the tab counts and the pager follow the preset | Pass 2026-12-29: `test_fixes_kitchen.sh`; browser proof kitchen_2 |
| CF-KITCHEN-B6 | An order card with Details and Cancel open, 390 / 768 / 1440, EN and JA | The reason box and its button lie inside the card's body, whole, beside and not on the big button | Pass 2026-12-29: `test_fixes_kitchen.sh`; browser proof kitchen_1 |
| CF-KITCHEN-B7 | A refused action on the kitchen display while scrolled down | A red box, on screen wherever the board is scrolled, still there after the next two refreshes, until dismissed or the next action. Never "from Ready to Ready" | Pass 2026-12-29: browser proof kitchen_1 |
| CF-KITCHEN-B8 | A long dish name in the All day strip at 390 | It wraps; the page is no wider than the phone, on the kitchen display and on Orders, EN and JA | Pass 2026-12-29: browser proof kitchen_1 |
| CF-KITCHEN-B9 | Search, preset, tab, filters and page 2 on Orders, then any action (advance, urgent, cancel, reprint, call), done or refused | The same search, preset, tab, filters and page afterwards | Pass 2026-12-29: `test_fixes_kitchen.sh` |
| CF-KITCHEN-B10 | An order placed first and served last | First in Just served, with the time it was served. An order placed yesterday and served today is there too | Pass 2026-12-29: `test_fixes_kitchen.sh` |
| CF-KITCHEN-B11 | Service, and the takeout return lines on Orders, for an English account | English dish names, the stored name when a dish has none; Japanese names for a Japanese account | Pass 2026-12-29: `test_fixes_kitchen.sh` |
| CF-KITCHEN-B13 | The refusal page's "Who can do this" list in branch B | Only active accounts that can work in branch B (home branch, assigned branch, or a role that reaches every branch); its own accounts first | Pass 2026-12-29: `test_fixes_kitchen.sh` |
| CF-L-B3 | Printing problems and In-flight jobs at 768 in Japanese | Every column readable, buttons on one line; the status chip is 「送信待ち」 or 「送信中」, "Waiting" or "Sending" in English | Pass 2026-12-29: `test_fixes_kitchen.sh`; browser proof kitchen_2 |
| CF-TAKEOUT-B2 | A Pay now takeout order on Orders | "Payment: Paid" while placed, ready and picked up; an unpaid one still reads "Pay at pickup" | Pass 2026-12-29: `test_fixes_kitchen.sh`, `test_takeout.sh` |
| CF-TAKEOUT-B8 | Mark picked up with cash short, empty or unreadable, on Service and on Orders | The message is at that order, in view, and the typed amount and method are still in the form | Pass 2026-12-29: `test_fixes_kitchen.sh`; browser proof kitchen_2 |
| CF-TAKEOUT-B13s | Service pickup list at 768, EN and JA | Names and dishes read in whole words; the form does not squeeze them | Pass 2026-12-29: `test_fixes_kitchen.sh`; browser proof kitchen_2, takeout_2 |
| CF-KDS-PRINT | The kitchen printer does not answer: a slip has failed, or waits after a failed try or for over a minute | A strip at the top of the kitchen display says so, light and dark; it goes when the slips print | Pass 2026-12-29: `test_fixes_kitchen.sh`; browser proof kitchen_2 |
| CF-KS-QTY | A dish name that fills its line on the kitchen slip | The quantity stays with the name's last word: "Timmur Momo Sadheko" / "(Veg) x1". Nothing is lost and no line is wider than the paper | Pass 2026-12-29: `test_fixes_kitchen.sh` |

## 5. Counter

| ID | Case | Expected | Outcome |
|---|---|---|---|
| CF-COUNTER-B1a | Bill with 10% off, Unlock | Kind, value, label, amount and saved shares are all empty on the open visit; the audit log records the discount as removed. Starting the bill again asks for the full amount | Pass 2026-12-29: `test_fixes_counter.sh` |
| CF-COUNTER-B1b | Bill with no discount, Unlock | As before; the audit entry holds the reason alone | Pass 2026-12-29: `test_fixes_counter.sh` |
| CF-COUNTER-B2a | Bill of ￥1,080 (8%) and ￥2,200 (10%); the 10% dish returned; formal receipt issued | Amount ￥1,080; one rate row, 8% ￥1,080 with tax ￥80; no 10% row | Pass 2026-12-29: `test_fixes_counter.sh` |
| CF-COUNTER-B2b | The same with a bill discount, two refunds, or two payments | Each rate is its discounted amount less what was returned at that rate; the rows add up to the printed amount | Pass 2026-12-29: `test_fixes_counter.sh` |
| CF-COUNTER-B2c | A formal receipt issued before a refund, printed again after it | The amount and rate rows of the day it was issued | Pass 2026-12-29: `test_fixes_counter.sh`; unit test in `billing_service.rs` |
| CF-COUNTER-B3a | Discount typed, not yet saved, then Record payment | The discount is saved first; the question then names the discounted amount; that amount is recorded | Pass 2026-12-29: `test_fixes_counter.sh`; browser proof counter_1; unit test in `billing_service.rs` |
| CF-COUNTER-B3b | The payment post carries another balance than the bill's | Refused with a message, nothing recorded; the screen shows the right balance | Pass 2026-12-29: `test_fixes_counter.sh` |
| CF-COUNTER-B3c | The payment post carries a discount that is not the saved one | Refused with a message, nothing recorded | Pass 2026-12-29: `test_fixes_counter.sh` |
| CF-COUNTER-B4a | Bill discount `1,000`, `１０００`, `10%`, `１０％` | Applied as ￥1,000 or 10% | Pass 2026-12-29: `test_fixes_counter.sh` |
| CF-COUNTER-B4b | Bill discount `abc`, `12.5`, `101` percent | Refused beside the field, which keeps what was typed and can be corrected at once | Pass 2026-12-29: `test_fixes_counter.sh` |
| CF-COUNTER-B5a | Return quantities `1` on one dish and `x`, `-1` or more than were sold on another | The whole return is refused with a message; nothing is refunded; the typed values are kept | Pass 2026-12-29: `test_fixes_counter.sh` |
| CF-COUNTER-B5b | Return quantity `１` or `2` followed by a space | Read as 1 and 2 | Pass 2026-12-29: `test_fixes_counter.sh` |
| CF-COUNTER-B5c | Record return pressed | The confirm sheet asks first and says how many are being returned; Go back records nothing | Pass 2026-12-29: `test_fixes_counter.sh`; browser proof counter_2; unit test in `refund_service.rs` |
| CF-COUNTER-B6 | Receipt screen of a paid bill with an 8% dish, a discount and a label | Payment date and time, methods in words, ※ on the 8% dish and its footnote, subtotal with item count, the discount with its label: the same rows as the printed receipt | Pass 2026-12-29: `test_fixes_counter.sh`; browser proof counter_2 |
| CF-COUNTER-B7 | Receipt screen of a voided bill | Marked 取消済み, still listing what had been sold; no thank-you line; no Print or Save button | Pass 2026-12-29: `test_fixes_counter.sh`; browser proof counter_2 |
| CF-COUNTER-B8 | Cash received of 20 digits, `12.5` or `abc` | Refused with a message on the bill, nothing recorded; the amount can be corrected | Pass 2026-12-29: `test_fixes_counter.sh`; browser proof counter_1 |
| CF-COUNTER-B9 | A 100% discount on a started bill, then changed to 50% or removed | The discount form is there while the balance is ￥0; the balance follows the change | Pass 2026-12-29: `test_fixes_counter.sh`; browser proof counter_1 |
| CF-COUNTER-B11 | One of three returned, then the bill is voided | The void slip lists two of that dish; a dish returned in full is not listed | Pass 2026-12-29: `test_fixes_counter.sh`; unit test in `refund_service.rs` |
| CF-COUNTER-B12 | A Japanese keyboard or `1,000` in the cash and part fields, and on the key pad | Read as typed; change and split follow | Pass 2026-12-29: browser proof counter_1 |
| CF-COUNTER-B13 | Bill screen in Japanese | The rate row reads 8%対象; payment methods and statuses are Japanese words | Pass 2026-12-29: `test_fixes_counter.sh`; browser proof counter_1 |
| CF-ADMIN-B2t | A table deactivated while its visit has orders | Its Billing tile stays, marked inactive, until the visit is closed; rearranging the other tiles still saves | Pass 2026-12-29: `test_fixes_counter.sh` |
| CF-L-B1 | Payment after the day was closed | Says that no more payments can be recorded today; shown once | Pass 2026-12-29: `test_fixes_counter.sh` |
| CF-L-B2 | Close the day | One closing report is queued with the closing; none when the counter has no printer, and the closing still stands. Printing it again is marked 再印刷 | Pass 2026-12-29: `test_fixes_counter.sh` |
| CF-N1 | Set float, cash in, cash out | The "no float" notice goes when the float is set; the fields are empty after a success and kept after a refusal | Pass 2026-12-29: browser proof counter_2 |
| CF-N4 | Record payment tapped twice quickly | The question stays open; nothing is recorded until its own button is pressed | Pass 2026-12-29: browser proof counter_1 |

## 6. Admin

| ID | Case | Expected | Outcome |
|---|---|---|---|
| CF-ADMIN-B2 | Deactivate a table whose visit is open with an unpaid ￥1,800 | The question names the open visit and ￥1,800; confirming still deactivates. A table with no visit keeps the short question | Pass 2026-12-29: `test_fixes_admin.sh`; browser proof admin_2, counter_2 |
| CF-ADMIN-B3a | Open a dish, type a new name, upload a photo, Save | Saved with the new name; no "changed by someone else" | Pass 2026-12-29: `test_fixes_admin.sh` |
| CF-ADMIN-B3b | The same with a stock change instead of a photo | Saved with the new name; the new stock level stands | Pass 2026-12-29: `test_fixes_admin.sh`; browser proof admin_1 |
| CF-ADMIN-B3c | Someone else saves the dish while the form is open, then a photo is uploaded from the open form, then Save | Refused; everything typed is still in the form; the form can be saved again on purpose | Pass 2026-12-29: `test_fixes_admin.sh` |
| CF-ADMIN-B4a | A 48-megapixel JPEG (8000×6000 or 8064×6048) as a dish photo | Stored with its smaller copies and shown | Pass 2026-12-29: `test_fixes_admin.sh` |
| CF-ADMIN-B4b | A picture over 64 megapixels | Refused before storing, in the page language, naming the limit; the old photo stays | Pass 2026-12-29: `test_fixes_admin.sh` |
| CF-ADMIN-B5 | Price `-100`, `12.5`, `abc`; `１０００`, `1,000` on the dish form, quick register, options, bulk price, stock | The first three are refused with a message; the last two are read as 1000 | Pass 2026-12-29: `test_fixes_admin.sh`; browser proof admin_1 |
| CF-ADMIN-B6 | Category sheet at 390 and 768 | Order buttons, every field and Delete are reachable without sideways scrolling; fields are 44 px high | Pass 2026-12-29: browser proof admin_1 |
| CF-ADMIN-B7 | Stock change of `abc`, or removing more than there is, on the list and on the edit page | The message is on that dish; the typed quantity and reason are kept | Pass 2026-12-29: `test_fixes_admin.sh`; browser proof admin_1, admin_2 |
| CF-ADMIN-B8 | Quick register with three rows, the second without a price | Nothing is registered; all three rows are still filled in; the second is marked with its message. Correcting it registers all three | Pass 2026-12-29: `test_fixes_admin.sh`; browser proof admin_1 |
| CF-ADMIN-B9 | A refusal on Items, the dish form, Tables or Options, then an action that works | The old message is gone | Pass 2026-12-29: `test_fixes_admin.sh`; browser proof admin_2 |
| CF-ADMIN-B10 | Refusals for names, dates, orders, images, CSV rows, stock, notices, pages, branches; the printer column of the items list, all in Japanese | No English sentence and no raw code | Pass 2026-12-29: `test_fixes_admin.sh` |
| CF-ADMIN-B12a | Two people have the category sheet open; A renames row 1 and saves; B changes row 2 and saves | Both changes stand | Pass 2026-12-29: `test_fixes_admin.sh` |
| CF-ADMIN-B12b | A renames row 1; B also changes row 1, and row 2 | Nothing of B's is saved; the message names row 1; B's typed text is still there; saving again applies it | Pass 2026-12-29: `test_fixes_admin.sh` |
| CF-ADMIN-B13 | Delete on a category row, confirm | The row is marked and nothing is deleted yet; Undo clears the mark; Save all deletes it | Pass 2026-12-29: `test_fixes_admin.sh`; browser proof admin_1 |
| CF-ADMIN-B14 | Phone header at 360, 390 and 430 with the branch switcher, EN and JA | No two controls overlap; Log out can be tapped | Pass 2026-12-29: browser proof admin_2 |
| CF-ADMIN-B15 | A save is refused, then the person leaves the page | The unsaved-changes warning appears; the Save button works at once | Pass 2026-12-29: browser proof admin_1 |
| CF-ADMIN-B16a | Delete an option value that is in a cart | Refused with a message on the page saying why | Pass 2026-12-29: `test_fixes_admin.sh`; browser proof admin_2 |
| CF-ADMIN-B16b | Change a value's name, price or active switch | Saved; a cart holding it is priced as at sending, like a dish whose price changed; an inactive value is no longer offered | Pass 2026-12-29: `test_fixes_admin.sh` |
| CF-ADMIN-B17 | Random bytes named .csv | A refusal in the page language, not a 500; no script error in the preview page | Pass 2026-12-29: `test_fixes_admin.sh`; browser proof admin_2 |
| CF-ADMIN-B18 | Regenerate a table link far down the list | The new QR panel is scrolled into view and focused, with a notice | Pass 2026-12-29: `test_fixes_admin.sh`; browser proof admin_2 |
| CF-ADMIN-B19 | New staff account while working in branch B | Home branch is offered and starts at B; the account signs in to B | Pass 2026-12-29: `test_fixes_admin.sh`; browser proof admin_2 |
| CF-ADMIN-B20 | An info page created from the browser with two blank-line-separated paragraphs | Two paragraphs on the guest page, also for pages saved before this fix | Pass 2026-12-29: `test_fixes_admin.sh`; browser proof admin_2 |
| CF-ADMIN-B21 | Reports | The open tab is marked as the open one | Pass 2026-12-29: browser proof admin_2 |
| CF-ADMIN-B22 | A ￥1234567 dish in every admin list | ￥1,234,567 | Pass 2026-12-29: `test_fixes_admin.sh` |
| CF-ADMIN-D8 | Bulk price previewed; one price changes before Apply | Nothing is changed; the preview is shown again with the current prices and a message | Pass 2026-12-29: `test_fixes_admin.sh`; browser proof admin_2 |

## 7. Takeout and counter entry

| ID | Case | Expected | Outcome |
|---|---|---|---|
| CF-TAKEOUT-B1a | Counter entry, takeout, ¥3,852 on the slip (8% and 10% lines), 200 yen off, Pay now | To collect reads ¥3,652; ¥3,700 gives change ¥48; order, payment and receipt say ¥3,652 | Pass 2026-12-29: `test_fixes_takeout.sh` |
| CF-TAKEOUT-B1b | The same slip with 20% off, card | To collect is the server's figure (each rate rounded on its own), and it is the amount recorded | Pass 2026-12-29: `test_fixes_takeout.sh` |
| CF-TAKEOUT-B1c | The post carries another amount than the one that would be recorded (page not refreshed, no JavaScript, price moved) | Refused, naming the new total. No order, no payment. The slip shows the right amount and everything typed, so the next press works | Pass 2026-12-29: `test_fixes_takeout.sh` |
| CF-TAKEOUT-B1d | Discount `abc`, `101` percent, or a kind with no value yet | An unreadable value is named under the field; an empty one shows no message while typing; neither is recorded | Pass 2026-12-29: `test_fixes_takeout.sh` |
| CF-TAKEOUT-B1e | 100% off with Pay now | To collect ¥0, nothing to enter; the order is placed with no payment row | Pass 2026-12-29: `test_fixes_takeout.sh` |
| CF-TAKEOUT-B3a | Cash at pickup | One receipt job and one drawer job, in the transaction that records the payment | Pass 2026-12-29: `test_fixes_takeout.sh` |
| CF-TAKEOUT-B3b | Card at pickup | One receipt job, no drawer job | Pass 2026-12-29: `test_fixes_takeout.sh` |
| CF-TAKEOUT-B3c | Picked up pressed twice at once | One payment, one receipt, one drawer job | Pass 2026-12-29: `test_fixes_takeout.sh`; browser proof takeout_2 |
| CF-TAKEOUT-B4a | Order again on an order whose optional choice was left at None | The dish is added | Pass 2026-12-29: `test_fixes_takeout.sh` |
| CF-TAKEOUT-B4b | Order again with one dish now sold out | The rest is added; the cart page names what was left out | Pass 2026-12-29: `test_fixes_takeout.sh` |
| CF-TAKEOUT-B4c | Order again when nothing can be added | The cart page says that nothing was added | Pass 2026-12-29: `test_fixes_takeout.sh` |
| CF-TAKEOUT-B5 | A refused Place order (no name, bad phone, 150%, short cash) | Name, phone, discount kind, value and label, Pay now, method and amount received are all still there; the field to correct is marked | Pass 2026-12-29: `test_fixes_takeout.sh`; browser proof takeout_1 |
| CF-TAKEOUT-B5b | A dish is added to the slip after the form was filled in | The typed form is kept and To collect follows the new total | Pass 2026-12-29: `test_fixes_takeout.sh`; browser proof takeout_1 |
| CF-TAKEOUT-B6a | Language switched on the done page | The same page with the same pickup number, in the other language | Pass 2026-12-29: `test_fixes_takeout.sh` |
| CF-TAKEOUT-B6b | Language switched on a status result | The same result in the other language. Opening the status page afresh shows the empty form | Pass 2026-12-29: `test_fixes_takeout.sh` |
| CF-TAKEOUT-B7 | Order again on a cancelled order (status page and menu) | The dishes are added to the cart | Pass 2026-12-29: browser proof takeout_2 |
| CF-TAKEOUT-B9 | Slip open at 390 and 768 | Place order is in the bar; with Pay now chosen it reads Record payment & place and is off while the cash is short | Pass 2026-12-29: browser proof takeout_1 |
| CF-TAKEOUT-B10 | Phone in full-width digits at takeout checkout, on the status page and at counter entry | Accepted, stored as half-width. A wrong number is refused with the rule: 10 or 11 digits, starting with 0 | Pass 2026-12-29: `test_fixes_takeout.sh`; browser proof takeout_2 |
| CF-TAKEOUT-B11a | 20 of a dish in the cart, one more added (item page, menu "+", counter entry) | Says that the most is 20 and nothing was added | Pass 2026-12-29: `test_fixes_takeout.sh` |
| CF-TAKEOUT-B11b | 18 in the cart, 5 more added | Says that 2 were added and the most is 20 | Pass 2026-12-29: `test_fixes_takeout.sh`; browser proof takeout_2 |
| CF-TAKEOUT-D3 | A price rises after the guest opened the checkout | Nothing is placed; the new total is shown with a message, name and phone kept; the next press places it at the shown total | Pass 2026-12-29: `test_fixes_takeout.sh`; browser proof takeout_2 |
| CF-TAKEOUT-B12 | Done page | Says to pay at pickup, by cash or card, while the order is unpaid. The status link opens with the pickup number filled in | Pass 2026-12-29: `test_fixes_takeout.sh`; browser proof takeout_2 |
| CF-TAKEOUT-B13 | Takeout cart cards at 390, 768 and 1440 | Line total at the right edge; Update beside the stepper, 44 px high | Pass 2026-12-29: `test_fixes_kitchen.sh`; browser proof kitchen_2, takeout_2 |
| CF-TAKEOUT-B14 | Quantity changed on the takeout cart | No error in the console | Pass 2026-12-29: `test_fixes_takeout.sh`; browser proof takeout_1, takeout_2 |
| CF-COUNTER-B4 | Line discount typed as `1,000`, `10%` or full-width digits | Applied. `12.5`, `abc` and 101% are refused with the message under the field, which keeps what was typed | Pass 2026-12-29: `test_fixes_counter.sh`, `test_fixes_takeout.sh`; browser proof counter_1, takeout_1 |
| CF-COUNTER-B14 | A refused action at counter entry, then one that works | The message is gone (messages from a full page load included) | Pass 2026-12-29: `test_fixes_takeout.sh`; browser proof takeout_1 |
| CF-COUNTER-N2 | A refused custom item | The panel stays open with what was typed and the reason is shown; nothing is added | Pass 2026-12-29: browser proof takeout_1 |
| CF-COUNTER-N3 | An empty draft (left by Hold, or by removing the last line) | Not in the held list, the receipts count or the closing page's count | Pass 2026-12-29: `test_fixes_takeout.sh` |
| CF-EN1a | Counter entry, takeout and table mode, staff account in English | Categories, tiles, list view, item sheet and page, option groups and values, slip lines, held receipts, messages and labels read in English; a name with no English form shows its Japanese one | Pass 2026-12-29: `test_fixes_takeout.sh` |
| CF-EN1b | The same screens, staff account in Japanese | Japanese names, as before; no English text | Pass 2026-12-29: `test_fixes_takeout.sh` |
| CF-EN1c | Search by the Japanese or the English name, in either language | The dish is found; a barcode scan works as before | Pass 2026-12-29: `test_fixes_takeout.sh` |
| CF-EN1d | An order placed from the English screens | The stored lines, the kitchen slip, the bill slip and the receipt are the same as when placed from the Japanese screens | Pass 2026-12-29: `test_fixes_takeout.sh` |
| CF-EN1e | A custom item | Shown as it was typed, in both languages | Pass 2026-12-29: `test_fixes_guest.sh`, `test_fixes_takeout.sh`; browser proof takeout_1 |

## 8. Gate, suites and browser record

2026-12-29, on the dev app.

- The five new suites were run first on ff6ebe7, where they fail as intended
  (guest 22, kitchen 16, counter 22, takeout 29, admin 29 failing checks).
- On the fixed build: guest 25/0, kitchen 18/0, counter 24/0, takeout 33/0, admin 35/0.
- Every other `scripts/test_*.sh` suite passes. Checks that described the old
  behaviour were changed with it: full-width digits are read (TM-V01, TM-V03),
  the guest's order pages carry no kitchen progress (UW1-72), placing an order
  posts the confirmed total.
- `scripts/check.sh` passes. Its audit step lists three unmaintained libraries
  (basic-toml, chrono, ttf-parser), which the gate allows.
- Browser proofs at 390, 768 and 1440 in English and Japanese: 11 scripts, no
  failing check.

Found while checking, and fixed:

| Where | What was wrong |
|---|---|
| Counter entry, phones | An older total bar lay on top of the slip and Place order buttons |
| Counter entry, desktop | Place order scrolled out of view beside a long slip |
| Receipt of a voided bill | It listed no dishes and counted 0 items |
| Homepage editor | Two order fields refused full-width digits |

Known limit: two different kitchen cards tapped within about a millisecond of
each other move only the first. From 30 ms apart both move. No wrong order moves.

Not done here: a print on the real Star printer.
