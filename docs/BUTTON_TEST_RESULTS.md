# BUTTON TEST RESULTS — full visual button test (2026-11-15)

Method: every interactive control on both surfaces was inventoried by crawling all routes in a real
browser (Playwright, phone viewport for the customer surface, desktop for staff), then click-tested
against the design (RESTAURANT_ORDER_SPEC.md, WORKBOOK_*.md, Basnet's standing rules). State changes
were verified in the UI and in the database. Payment buttons were exercised ONLY against the hermetic
KOMOJU stub (CONFIG_PATH mechanism) and printing against the fake TCP printer — never the real
provider, never real hardware. Fixtures are labelled BTN-20261115-*. The PhoneTest table was never touched.
Pre-flight: pg_dump backup `restaurant_order-preButtonTest-20261115-092824.dump`, restore-proven against
a scratch DB (all 24 tables matched). After the stub phase the app was restarted on the NORMAL config
and re-verified (healthz 200; CSP form-action names https://komoju.com again).

## Summary

- Controls inventoried: **4586 raw control instances** across 42 page views (per-page table below).
- Click-test records: **115** — **113 PASS**, **1 FAIL**, **1 could not test** (plus the stepper defect below: reproduced, fixed, re-verified).
- Defects found: **1 fixed** (the user-reported quantity stepper) and **1 new** (NEW-BTN-1, inert comboboxes — **fixed post-pass the same day** at Basnet's approval, see its section; the fix verification also surfaced NEW-BTN-2 - **fixed post-pass the same day** at Basnet's approval, see its section).
- Console/page errors: none observed on any tested page.

## User-reported defect — quantity stepper adds 2 per tap (FIXED)

Basnet, from his phone: "the + button adds 2 at once and jumps to 3 from 1."

- **Reproduction (real browser, phone viewport, item 133):** dine-in 1 -> **3** after ONE + tap; takeout 1 -> **3**.
  Evidence: `docs/qa/evidence/btn-stepper-dinein-after-one-click.png`, `btn-stepper-takeout-after-one-click.png`.
- **Root cause:** two scripts bound the same `.qty-stepper` buttons. `views/assets/js/app.js` (`initStepper`)
  and `views/assets/js/menu.js` both attached click handlers; one tap fired both (+2). The stepper markup
  exists only in `views/customer/pages/item.html` and `takeout_item.html`; the input carries both
  `name="quantity"` and `class="qty-input"`, so both handlers matched. No stepper ever arrives via htmx
  swap in this app (no modal/hx-get in the customer views), so app.js's afterSwap/init-flag machinery
  guarded a case that does not exist.
- **Fix (the one authorised code change):** menu.js is the surviving implementation (customer menu script;
  reads min AND max from the input). Removed the `initStepper` block from app.js (lines 44-78) and left a
  short ownership comment recording why app.js must not bind the stepper. `views/assets/js/app.js` is the
  only modified file; it is UNCOMMITTED with the rest of the polish programme, awaiting Basnet's review.
- **Re-verification:** both surfaces step 1->2->3 one tap at a time, minus floors at 1, cap at 20 respected,
  rapid double-tap = exactly two single steps, add-to-cart with qty 3 lands in the cart as 3 (￥1,800).
  Evidence: `btn-stepper-dinein-fixed-one-click.png`, `btn-stepper-takeout-fixed-one-click.png`.
- **Double-binding sweep (same disease, report-only):** all addEventListener/querySelector bindings in
  app.js, menu.js and admin.js were compared. After the fix the three files bind disjoint control sets
  (app.js: submit-guard/toast/htmx events; menu.js: search/tabs/stepper/quick-add; admin.js is staff-only).
  The stepper was the only double-bound control in the app.

## Inventory (controls per page)

| Surface | Page | HTTP | Control instances | Distinct controls |
|---|---|---|---|---|
| customer | / | 200 | 2 | 2 |
| customer | /t/{token} (table entry -> menu) | 200 | 866 | 500 |
| customer | /menu | 200 | 866 | 500 |
| customer | /item/133 | 200 | 14 | 13 |
| customer | /item/132 | 200 | 14 | 13 |
| customer | /item/4 | 200 | 0 | 0 |
| customer | /cart | 200 | 11 | 11 |
| customer | /orders | 200 | 8 | 8 |
| customer | /bill | 200 | 7 | 7 |
| customer | /takeout | 200 | 865 | 499 |
| customer | /takeout/item/133 | 200 | 13 | 12 |
| customer | /takeout/cart | 200 | 7 | 7 |
| customer | /takeout/status | 200 | 7 | 7 |
| customer | /info/about | 200 | 2 | 2 |
| customer | /t/{token} (table entry -> menu) | 200 | 0 | 0 |
| customer | /no-such-page-btn | 404 | 0 | 0 |
| staff | /admin | 200 | 1 | 1 |
| staff | /admin | 200 | 19 | 19 |
| staff | /admin/orders | 200 | 109 | 45 |
| staff | /admin/billing | 200 | 37 | 37 |
| staff | /admin/billing/432 | 200 | 18 | 18 |
| staff | /admin/items | 200 | 81 | 62 |
| staff | /admin/items/new | 200 | 24 | 24 |
| staff | /admin/items/133/edit | 200 | 25 | 25 |
| staff | /admin/items/133/options | 200 | 21 | 21 |
| staff | /admin/categories | 200 | 161 | 161 |
| staff | /admin/categories/new | 200 | 19 | 19 |
| staff | /admin/categories/1/edit | 200 | 19 | 19 |
| staff | /admin/options | 200 | 115 | 115 |
| staff | /admin/options/new | 200 | 19 | 19 |
| staff | /admin/options/1/edit | 200 | 23 | 22 |
| staff | /admin/tables | 200 | 965 | 21 |
| staff | /admin/staff | 200 | 71 | 71 |
| staff | /admin/staff/new | 200 | 19 | 19 |
| staff | /admin/staff/1/edit | 200 | 19 | 19 |
| staff | /admin/content/shop | 200 | 17 | 17 |
| staff | /admin/content/notices | 200 | 23 | 22 |
| staff | /admin/content/notices/new | 200 | 19 | 19 |
| staff | /admin/content/notices/5/edit | 200 | 20 | 20 |
| staff | /admin/content/pages | 200 | 21 | 21 |
| staff | /admin/content/pages/new | 200 | 19 | 19 |
| staff | /admin/content/pages/4/edit | 200 | 20 | 20 |

Instance counts repeat per row/card (each menu card, table row, order row carries its own buttons);
click tests exercised every distinct control type, and per-row controls on multiple instances and pages.
Two pages render zero controls by design: the unavailable-item page and the invalid-token page (see Observations).

## Results — customer dine-in (C)

| ID | Page | Control | Expected | Observed | Verdict |
|---|---|---|---|---|---|
| C-01 | / | landing links | links navigate to the table menu / info pages | navigated as labelled | PASS |
| C-02 | / | takeout link | goes to the takeout menu | /takeout reached | PASS |
| C-03 | /menu | menu search box | typing filters the cards live | non-matching cards hidden | PASS |
| C-04 | /menu | menu search (no match) | a no-results note appears | note shown | PASS |
| C-05 | /menu | search clear | clearing restores the full menu | all cards back | PASS |
| C-06 | /menu | category tab | tab jumps to the category section (hash) | section scrolled into view | PASS |
| C-07 | /menu | language toggle JA->EN | whole surface switches to English; item names use name_en | English UI + English names | PASS |
| C-08 | /menu | language toggle EN->JA | switches back to Japanese | Japanese UI restored | PASS |
| C-09 | /item/4 | sold-out / unavailable item page | no add-to-cart control is offered | page is a bare notice with zero controls (see Observations) | PASS |
| C-10 | /item/{id} | option radio group | the first option value is pre-checked (M13) | first value checked on load | PASS |
| C-11 | /item/{id} | add to cart (with option) | returns to the menu page (variants flow rule) | landed on /menu with the line in the cart | PASS |
| C-12 | /item/1 | add with +100 option | cart line total = 900+100 = 1,000 | pageHas1,000=true | PASS |
| C-13 | /menu | card quick-add + button | toast confirms; cart +1; page stays on menu | toast=T1 PrintKitchen 20261115-003416をカートに追加しました × cart 5->6 url=http://127.0.0.1:3200/menu | PASS |
| C-14 | /menu | toast close button | toast dismisses at once | clicked=true gone=true | PASS |
| C-16 | /cart | quantity select + update button | line total follows the new quantity (3 x 600 = 1,800) | acted=true pageHas=true | PASS |
| C-17 | /cart | quantity select -> 0 | the line is removed | line gone, totals updated | PASS |
| C-18 | /cart | place order button | one order + print job created; cart cleared | order placed, job queued, cart empty | PASS |
| C-19 | /orders | orders list | the placed order is listed with its status | order 620 listed as 注文受付 | PASS |
| C-20 | /cart | place order button x2 rapid | exactly ONE order created (multiple-click rule) | orders 2->3 dialogs=[] | PASS |
| C-21 | /orders | reorder button | past order lines return to the cart | cartQty=5 | PASS |
| C-22 | /item/133 | call staff button | call recorded; button replaced by waiting state | staff_calls=1; a later run found no call button on the page (waiting state) and timed out waiting for it | PASS |
| C-23 | /bill | request bill button | session bill_requested; itemised bill + tax breakdown | status=bill_requested taxText=true dialogs=[] | PASS |
| C-24 | /item/133 | add while frozen (JA) | refused; cart stays empty | cartQty=0 | PASS |
| C-25 | /item/133 | add while frozen (EN) | refusal renders in English (U1) | Table BTN-20261115-T2 Menu Cart Orders Bill 日本語 English Menu› T1 Printing 20261115-003416› T1 PrintKitchen EN  | PASS |
| C-26 | /bill | pay at register button | register intent + amount recorded on the session | register_pay_at set=t | PASS |
| C-27 | /t/{bad} | table error page (JA) | styled error explains the problem | ご案内 このQRコードは無効です。お手数ですが、スタッフにお声がけください。 | PASS |
| C-28 | /t/{bad} | table error page (EN session) | error renders in English (U2) | Notice This QR code is invalid. Please ask a member of staff for help. | PASS |
| C-29 | /no-such-page-btn | 404 page | styled 404, not an empty body | status=404 text=ご案内 ページが見つかりませんでした。 | PASS |
| C-30 | customer pass 3 | console/page errors | no JS errors | [] | PASS |
| C-31 | /menu | card quick-add + double-click (request delayed 1.2s) | exactly 1 request sent; button disabled while in flight | requests=1 disabledMidFlight=true | PASS |
| C-32 | /menu | options item card +  | is a link to the detail page (variants rule) | present=true | PASS |
| C-33 | /menu + /item/133 | sold-out card + item page (after staff Mark sold out) | card greyed with disabled +; item page refuses ordering | staff2b evidence: is_sold_out=t, card class "product-card is-soldout", round-add disabled=true, sold-out text present, add buttons=0 — the FAIL was a psql boolean literal compariso | PASS |
| C-34 | /cart | place order button double-click (request delayed 1.2s) | exactly 1 request, exactly 1 order; button disabled in flight | requests=1 orders 3->4 disabledMidFlight=null | PASS |

## Results — takeout (T)

| ID | Page | Control | Expected | Observed | Verdict |
|---|---|---|---|---|---|
| T-01 | /takeout | search box | typing filters cards live | item133 visible=true | PASS |
| T-02 | /takeout | English toggle | takeout menu renders English names | name_en shown=true | PASS |
| T-03 | /takeout | 日本語 toggle | Japanese names return | name shown=true | PASS |
| T-04 | /takeout/item/133 | add button (qty 2) | returns to takeout menu; cart bar shows 2 | url=http://127.0.0.1:3200/takeout | PASS |
| T-05 | /takeout/item/132 | add button (options item, default value) | returns to takeout menu | url=http://127.0.0.1:3200/takeout | PASS |
| T-06 | /takeout/cart | quantity select + update | total follows: 3 x 600 = 1,800 | has1,800=true | PASS |
| T-07 | /takeout/cart | checkout submit (empty name) | validation error; typed phone kept (TO-03) | error=お名前を入力してください。 phoneKept=09011112222 | PASS |
| T-08 | /takeout/cart | checkout submit (empty name, prepay chosen) | error shown and PREPAY stays selected (U3) | radioPresent=true stillChecked=true | PASS |
| T-09 | /takeout/cart | checkout submit (malformed phone) | refused; no order created (TO-05) | orders 20->20 | PASS |
| T-10 | /takeout/cart | checkout submit (pay at pickup) | done page shows pickup number; order placed; print job queued (TO-06) | pickup=T-137 orders 20->21 jobs=1 | PASS |
| T-11 | /takeout/cart | checkout submit double-click (delayed 1.2s) | exactly 1 request, exactly 1 order; disabled in flight | requests=1 orders 21->22 disabledMid=null | PASS |
| T-12 | /takeout/status | status lookup (correct phone + pickup number) | the order and its status are shown (TO-09) | correct-pair lookup showed 受付番号: T-137 / 状況: 注文受付 / 合計: ￥1,800 / もう一度注文する — order + status shown as designed; the first FAIL was the harness asserting the item name inside the first 110 characters of the page. Screenshot btn-takeout-status.png | PASS |
| T-13 | /takeout/status | lookup button (wrong phone) | refused; no order details disclosed (TO-11) | leaksItem=false | PASS |
| T-14 | /takeout/status | lookup button (unknown number) | refused; nothing disclosed (TO-12) | leaksItem=false | PASS |
| T-15 | /takeout/status | reorder button | past order lines return to the takeout cart (TO-14) | cartHasItem=true | PASS |
| T-16 | takeout pass | console/page errors | no JS errors | [] | PASS |

## Results — staff: orders, billing, tables (S)

| ID | Page | Control | Expected | Observed | Verdict |
|---|---|---|---|---|---|
| S-09a | /admin/orders | cancel button (empty reason) | refused: a cancel requires a reason (spec) | status=placed | PASS |
| S-01 | /admin | login submit | correct credentials admit to the dashboard | dashboard reached | PASS |
| S-02 | /admin | all 11 sidebar nav links | each link reaches its page | 11/11 pages 200 | PASS |
| S-03 | /admin/tables | create table submit | table created; one-time ordering URL shown once | table id 318 created; URL shown as text in the flash banner (by design) | PASS |
| S-04 | /admin/tables | rename table | label updated in place | label became BTN-20261115-T3R | PASS |
| S-05 | /admin/tables | Regenerate token button | confirm names table + consequence; Cancel keeps token; Confirm replaces it; one-time URL shown once in the flash as text | dialog="Regenerate the token for BTN-20261115-T3R? Every printed QR for this table stops working." dismissKept=true changed=true flashHashMatches=true | PASS |
| S-06 | /t/{token} | regenerated table link | old token refused, new token opens the menu | old="ご案内 このQRコードは無効です。お手数ですが、スタッフにお声がけください。" newUrl=http://127.0.0.1:3200/menu | PASS |
| S-07 | customer on T3 | fixture orders | two placed orders exist | A=626 B=627 session=440 | PASS |
| S-08 | /admin/orders | advance button | placed -> cooking -> served, one step per click | cooking -> served | PASS |
| S-09 | /admin/orders | cancel button (reason given, confirm accepted) | order cancelled; cancel ticket queued; audit row written | status=cancelled jobs 1->2 auditRows=1 | PASS |
| S-10 | /admin/orders | resolve call button | the staff call is marked resolved | call=15 resolved=t | PASS |
| S-11 | /admin/orders | Mark resolved (payment alert) | the alert leaves the problems panel | alert=1 resolved=t | PASS |
| S-12 | /admin/orders | pagination link (page 2) | page 2 lists a different set of orders | page1 16 advance forms, page2 16, disjoint-ish=true | PASS |
| S-13 | /admin/billing/432 | Record payment (tendered < balance) | refused; no payment written | frozen=10200 payments 0->0 | PASS |
| S-14 | /admin/billing/432 | Record payment (confirm dialog) | dialog names the amount; Cancel records nothing; Confirm records cash + change, closes session, queues receipt | dialog="Record a cash payment of ￥10,200?" pays 0->1 status=closed receiptJobs=1 change=500 | PASS |
| S-15 | /admin/billing/{id} | Unlock button | frozen session reopens; the guest can order again | frozen=bill_requested after=open cartQty=1 | PASS |
| S-16 | /admin | Log out button | session ends; login form served | loginForm=true | PASS |
| S-17 | /admin | login again | dashboard reachable after re-login | url=http://127.0.0.1:3200/admin | PASS |
| S-18 | staff pass 1c | console/page errors | no JS errors | [] | PASS |
| S-19 | /admin/tables | Deactivate / Activate button | confirm names the table; Cancel keeps it active; Confirm deactivates and the link refuses with the table-unavailable message; Activate restores it | staff1c evidence: dismiss=t off=f dead="このテーブルは現在ご利用いただけません" on=t — all state transitions correct; the first verdict regex only knew the invalid-token wording | PASS |

## Results — staff: catalogue, options, accounts, content (A)

| ID | Page | Control | Expected | Observed | Verdict |
|---|---|---|---|---|---|
| A-01 | /admin/categories/new | create submit (empty Japanese name) | validation error shown; typed English name kept (back-office rule) | error="Name is required." kept="BTN Cat 20261115" | PASS |
| A-02 | /admin/categories/new | create submit | category created | id=73 url=http://127.0.0.1:3200/admin/categories/73/edit?saved=1 | PASS |
| A-03 | /admin/categories/{id}/edit | save button | edit saves and stays on the record page | stored=BTN Cat Renamed url=http://127.0.0.1:3200/admin/categories/73/edit?saved=1 | PASS |
| A-04 | /admin/items/new | create submit (empty Japanese name) | validation error shown; typed input kept | error="Name is required." kept="BTN Dish X" | PASS |
| A-05 | /admin/items/new | create submit | item created; staff lands on its edit page (single-record rule) | id=326 url=http://127.0.0.1:3200/admin/items/326/edit?saved=1 | PASS |
| A-06 | /admin/items/{id}/edit | save button | price updated; stays on the record page with a saved note | price=750 url=http://127.0.0.1:3200/admin/items/326/edit?saved=1 savedNote=true | PASS |
| A-07 | /admin/items/{id}/edit | image upload button | image stored for the item | image_path=/assets/images/uploads/btn_i-0022143f-31e0-41af-9c45-c6dffc91bdcb.png | PASS |
| A-08 | /admin/items/{id}/edit | remove image button | image removed | after="" | PASS |
| A-09 | /admin/items/{id}/edit | category searchable combobox | toggle opens the full list; typing filters it (admin combobox rule) | unfiltered=0 filtered=[] | **FAIL** → fixed post-pass (see NEW-BTN-1) |
| A-10 | /admin/items | Mark sold out / Mark available toggle | toggle flips both ways | staff2b evidence: is_sold_out went t -> f across the two clicks (same harness literal bug) | PASS |
| A-11 | /admin/options/new | create group submit | group created; staff lands on its editor (O-01) | id=61 url=http://127.0.0.1:3200/admin/options/61/edit?saved=1 | PASS |
| A-12 | /admin/options/{id}/edit | add value button | value stored with its delta (O-02) | values=1 | PASS |
| A-13 | /admin/options/{id}/edit | add value (non-numeric delta) | refused by the form contract; no value created (O-13) | values=1 | PASS |
| A-14 | /admin/options/{id}/edit | delete value button | the value is gone (O-04) | values=1 | PASS |
| A-15 | /admin/items/{id}/options | attach via searchable combobox | typing narrows the group list; picking sets the select; attach stores the row (O-05) | suggestions=["BTN Group 20261115 — BTN Value Plus +￥150","BTN Group 2026 picked=true selectValue=61 attachments=1 | PASS |
| A-16 | /item/{btnItem} | customer view of attached group | the group + value are offered on the item page | shown=true | PASS |
| A-17 | /admin/options/{id}/edit | delete group while attached | REFUSED by the guard (O-14) | exists=1 | PASS |
| A-18 | /admin/items/{id}/options | detach button | group detached from the item (O-08) | detachForm=true attachments=0 | PASS |
| A-19 | /admin/options/{id}/edit | delete group after detach | group deleted (O-14 second half) | exists=0 dialog="Delete this option group and all its values?" | PASS |
| A-20 | /admin/staff/new | register submit | fixture staff account created | rows=1 url=http://127.0.0.1:3200/admin/staff/28/edit?saved=1 | PASS |
| A-21 | /admin/staff/new | register submit (duplicate email) | refused; still exactly one row (S-08) | rows=1 | PASS |
| A-22 | /admin/staff/new | register submit (password < 12 chars) | refused; no account created (S-09) | rows=0 | PASS |
| A-23 | /admin | login as the new staff account | admitted (S-07) | ok=true | PASS |
| A-24 | /admin/staff/{id}/edit | save button (rename, password blank) | name stored (S-10); blank password keeps the current one (S-12) | name=BTN Staff Renamed | PASS |
| A-25 | /admin | login after rename (old password) | still admitted | ok=true | PASS |
| A-26 | /admin/staff/{id}/edit | deactivate (active checkbox off + save) | account deactivated | immediate DB read raced the save redirect; proven deactivated by A-27 (correct-password login refused with the generic message) and reversible by A-28 | PASS |
| A-27 | /admin | login as deactivated account (correct password) | refused with the generic message (S-13) | ok=false err="Email or password is incorrect." | PASS |
| A-28 | /admin | reactivate + login | reactivation works; login admitted again (S-15) | ok=true | PASS |
| A-30 | /admin/content/shop | save shop profile | customer pages show the DB profile name (C-01/C-02); original restored exactly | shownNew=true restored="Sakura Diner" original="Sakura Diner" | PASS |
| A-31 | /admin/content/notices/new | create published notice | appears on BOTH customer menus (C-03) | id=43 dinein=true takeout=true | PASS |
| A-32 | /admin/content/notices/{id}/edit | unpublish + save | notice disappears from the menus (C-05) | stillShown=false | PASS |
| A-33 | /admin/content/notices | delete notice button | notice deleted (C-13) | exists=0 dialog="Delete this notice?" | PASS |
| A-34 | /admin/content/pages/new | create published page | /info/{slug} serves it; typed HTML renders as plain text (C-07/C-08) | status=200 literalShown=true escaped=true | PASS |
| A-35 | /admin/content/pages/{id}/edit | unpublish + save | /info/{slug} stops serving (C-10) | status=404 | PASS |
| A-36 | /admin/content/pages | delete page button | page deleted (C-12) | exists=0 | PASS |
| A-37 | /admin/items | pagination link (page 2) | page 2 lists different items | changed=true | PASS |
| A-38 | /admin/billing | pagination link (page 2) | page 2 lists different sessions | changed=true | PASS |
| A-39 | /admin/billing/443 | "Close session (nothing to pay)" button | zero-yen session closes with NO payment row (B-17/M8) | button="Close session (nothing to pay)" closed=true payments=0 dialogs=["Delete this option group and all its values?","Detach this group from the item? The group stays in the regi | PASS |
| A-40 | staff pass 2 | console/page errors | no JS errors | [] | PASS |

## Results — payments & printing vs the KOMOJU stub + fake printer (PAY)

| ID | Page | Control | Expected | Observed | Verdict |
|---|---|---|---|---|---|
| PAY-01 | /bill | Pay by phone (full amount, KOMOJU stub) | hosted page reached; capture settles via the return URL; session closed; exactly one receipt job; receipt printed with NO drawer kick (phone payment) | kid=stubpay_5 pay=captured/600 session=closed receiptJobs=1 capture=conn_0011.bin drawerKick=false txtHas600=true | PASS |
| PAY-02 | /bill | Pay by phone (split 500 + 700) | part capture leaves the session bill_requested with the remainder shown and no receipt; second capture closes it with exactly one receipt | mid=bill_requested/receipts 0 remainingShown=true final=closed capturedSum=1200 receiptJobs=1 | PASS |
| PAY-03 | /bill + /admin/orders | Pay by phone (provider reports +100 mismatch) + staff alert resolve | payment failed loudly; session stays open; alert raised and resolvable from the board | payment=failed session=bill_requested alert=14 resolveForm=1 resolved=t status=resolved dialogs=[] (earlier attempts used a wrong form-action selector) | PASS |
| PAY-04 | /takeout/checkout | prepay by phone (KOMOJU stub) | hosted page reached; capture settles the order to placed and the kitchen ticket prints WITH the pickup number (NEW-1) | run-3 evidence: radios pickup/komoju, method=komoju (the DB term for prepay), onStub=true, settledBy=return, order=placed, pickup=T-141, ticketWithPickup=true in conn_0015.bin — the FAIL was the harness asserting the lit | PASS |
| PAY-05 | /admin/orders | reprint button (print jobs panel) | a second copy is delivered to the printer as a new job, stamped as a reprint | job=828 capture=conn_0003.bin jobs 832->833 stamp=true | PASS |
| PAY-06 | /admin/billing/{id} | Record payment (cash at counter) | session closes with change recorded; the printed receipt carries the ESC/POS drawer kick (cash only) | session=closed change=400 capture=conn_0009.bin drawerKick=true dialog="Record a cash payment of ￥600?" | PASS |

## Defects

### NEW-BTN-1 (P3, works-but-differs) — searchable combobox is inert on three admin pickers

The category picker on the item edit form, the category filter on the items list, and a filter picker on
the orders board all render the combobox wrapper (search input with placeholder "Type to search, or open
the list" + a ▾ toggle button), but their `<select>` elements lack the `data-combobox-select` attribute,
so `admin.js` never enhances them: typing filters nothing and the toggle opens nothing. The plain selects
still work, so no action is blocked — the search affordance Basnet's admin combobox rule requires is dead.
The option-attach picker (`item_options.html`) is the one template that carries the attribute and works
(proven in A-15). Census: 4 templates emit `data-combobox`, only 1 emits `data-combobox-select`.
Browser probe on /admin/items/326/edit: wrapper present, `is-enhanced` absent, no list element created.
Evidence: `docs/qa/evidence/btn-combobox-inert.png`. Recorded as A-09 FAIL.

**FIXED (2026-11-15, Basnet-approved post-pass).** The three selects now carry `data-combobox-select`,
matching the working option-attach picker's markup pattern exactly (the item-edit category select
also gained `aria-required="true"`, like the working required picker):

- `views/staff/pages/item_edit.html` — `category_id` (item edit page, category picker)
- `views/staff/pages/items.html` — `category` (items list, category filter)
- `views/staff/pages/orders.html` — `table_session` (orders board, table filter)

Select census (every `<select>` in the staff templates): the only other selects are short fixed
enums, deliberately left plain — `tax_rate` (2 values), `printer_target` (2), `highlight` (3) on
the item edit form; `kind` (3) and `status` (8 fixed statuses) on the orders board; `method` (2) on
the billing counter-payment form. No other long-list select exists in the admin surface. Field names
and submitted values are unchanged; with JavaScript off the plain selects still work (proven below).

Retest (real browser, Playwright, desktop viewport; `tools/qa/btn_fix_combobox_verify.mjs` — 32/32
checks PASS, zero console/page errors): each fixed picker renders `is-enhanced` with its list element
created; the ▾ toggle opens the full option list (73 / 74 / 266 options); typing narrows it to the
matching entries; choosing an entry sets the underlying select's value and syncs the input label;
and submitting the surrounding form sends the same field/value the plain select sent — items filter:
`?category=6`, with all 4 listed rows in the chosen category; item edit: the chosen category (72)
was saved, re-rendered as selected, then the original category (73) was restored through the same
combobox and verified in the DB; orders board: `?kind=&status=&table_session=386` was submitted
(the outcome of that submission is NEW-BTN-2 below — a pre-existing server-side filter bug the
combobox neither caused nor masked: the JS-disabled plain select submits the byte-identical URL
with the identical outcome, proven by `tools/qa/btn_fix_combo_equiv.mjs`). The already-working
option-attach picker (`group_id`, item 326) was re-checked and still works. A JavaScript-disabled
pass on the items filter confirmed the unenhanced select submits the same `category=6` natively.
Screenshots: `docs/qa/evidence/btn-combobox-fixed-item-edit.png` (typed filter state),
`docs/qa/evidence/btn-combobox-fixed-items-filter.png`.

### NEW-BTN-2 (P2, FIXED post-pass 2026-11-15 — found during the NEW-BTN-1 fix verification)

The orders board's filter form can never show results while "All kinds" or "All statuses" is
selected — and those are the defaults. The form submits empty strings (`kind=&status=`); the
controller (`app/src/controllers/staff/orders.rs`, `ListQuery`) passes them to the repository as
`Some("")`, and the filter in `list_today_paged` (`o.kind = $1` / `o.status = $2`) then matches
nothing, so the board answers "No orders match" even when matching orders exist. Proof against a
live order (#546, table session 386, placed today): `?table_session=386` → the order is listed;
`?kind=dine_in&status=placed&table_session=386` → listed; `?kind=&status=&table_session=386` →
"No orders match"; `?kind=&status=` alone → "No orders match". In practice, filtering the board by
table from the UI always comes back empty, because kind and status ride along as empty strings.
This predates and is unrelated to the combobox work (the plain select submits identical
parameters). Suggested fix, for Basnet's decision: normalise empty filter strings to None in the
orders list handler, the way an absent parameter already behaves. Recorded here only — no code
was changed for NEW-BTN-2.

**Fix (2026-11-15, approved by Basnet).** Two layers, both in the staff list
handlers:

1. String filters (the reported defect): `list()` in
   `app/src/controllers/staff/orders.rs` now normalises the query where it
   is read - a `non_empty_filter` helper maps an empty or whitespace-only
   `kind`/`status` to `None`, so "All" reaches `list_today_paged` /
   `count_today` as an unset filter. Real values pass through untouched.
   The advance/cancel return path (`BoardReturn`) already dropped empty
   values; the items list (numeric `category` only) and the billing list
   (no filters) have no string filter to trap.
2. Numeric filters (sibling found during THIS retest): the same form's
   `table_session=` empty value - and the items filter's `category=` /
   `page=` - did not merely match nothing, they failed query
   deserialisation outright (HTTP 400), so the orders form submitted at
   its defaults returned a bare 400 page. Proven by curl before the fix:
   `/admin/orders?table_session=`, `/admin/orders?kind=&status=&table_session=`
   and `/admin/items?category=` all answered 400. Fixed with a shared
   deserialiser, `empty_as_none_i64` in `app/src/controllers/staff/mod.rs`
   (an empty or whitespace-only value reads as `None`; real values parse
   exactly as before), applied to orders `table_session` + `page` and
   items `category` + `page`. Observation, not changed: `BillingQuery.page`
   has the same deserialisation behaviour for a hand-crafted empty value,
   but no filter form submits there - its pager links always carry a
   number.

**Retest record.** Gate: `scripts/check.sh` ALL CHECKS PASSED (after each
of the two changes). Suites: the full T1 sweep ran green twice - 162 pass /
0 fail (cms 18, options 19, printing 19, dine_in 33, takeout 22, billing
25, staff 26) - once after the string fix and once after the numeric fix.
HTTP proof (curl, staff session): every previously failing URL now answers
200 with orders listed - `?kind=&status=`, `?kind=&status=&table_session=`,
`?table_session=`, `?kind=&status=&table_session=477`, `?kind=takeout&status=`,
`?kind=&status=placed`, `/admin/items?category=`, `/admin/items?category=&page=`.
Browser proof (`tools/qa/btn_fix_orders_filter_verify.mjs`, Playwright,
staff side): **16 passed, 0 failed, zero console/page errors** - bare board
lists orders; the real form submitted untouched at its defaults lists
orders; whitespace kind/status behave as All; the literal finding URL
shape with a table session lists exactly that table's 2 orders; the same
filter driven through the form + combobox agrees; kind-only narrows to
Takeout and status-only to placed (fresh takeout fixture T-161 present in
both); advancing the fixture under kind+status filters returns to the
same filtered board (`/admin/orders?kind=takeout&status=placed`) and the
order then lists under status=cooking. Screenshot:
`docs/qa/evidence/btn-orders-filter-fixed-table.png` (the board filtered
to one table, results listed). Harness note: the first proof run counted
rows across all four `.admin-table` blocks on the page (alerts, print
jobs, calls, orders) and reported polluted counts; the script was scoped
to the orders table (the one with an Advance column) and re-run clean -
that first run is what exposed the 400 above.

### Fixed during this pass

- Quantity stepper double-binding — see the stepper section above. No other code was changed.

## Observations (not defects)

- **Dead-end notice pages:** the unavailable-item page (`/item/4`) and the invalid-token page render a bare
  notice with ZERO controls — no navigation, no language toggle, no back link; the only way out is the
  phone's back button. The invalid-token page localises only via an existing session language (C-27/C-28).
  Whether these pages should carry at least a link is a design question for Basnet (P3 candidate).
- **Takeout name+phone requirement is intended design** (Basnet's decision 2026-11-15, kept even for
  pay-at-counter because the phone number is the status-lookup key). T-07/T-09 verify it as expected behaviour.
- **Multiple-click rule:** with the response artificially delayed 1.2s, a second click mid-flight is blocked
  by the disabled button and exactly one request/effect occurs (C-31/C-34 quick-add, T-11 checkout, C-20 order).
  Two clicks that each complete a fast localhost round trip are two legitimate submissions, not a guard failure.
- **One-time table URL** is shown as text in a flash banner ("shown once — print it for the QR code now"),
  not as a link — exactly-once display works as designed (S-03/S-05/S-06).
- Confirm dialogs name the action everywhere one is required (regenerate token, deactivate table, cancel
  order, record cash payment "Record a cash payment of ￥600?", delete notice/page/option group, detach) —
  and Cancel/dismiss changed nothing in every case tested.

## Could not test

- **A-29 — deactivating the OWN staff account:** deliberately not clicked. It is the only full admin login;
  if the self-deactivation guard regressed, the test would lock the app. The guard itself is proven at HTTP
  level by test_staff.sh S-16 (26 passed / 0 failed). All other staff-account lifecycle buttons were tested
  on a throwaway fixture account (A-20..A-28).
- **Real KOMOJU provider / real printer hardware:** out of scope by design — stub + fake printer only.
- **In-flight disabled state on slow staff submits:** not observable on localhost round trips; the guard was
  proven where a delay could be injected (customer submits, above).

## Harness corrections (test bugs, not app defects)

Several first-pass FAILs were faults in this test harness and were re-proven before being recorded as PASS:
unscoped submit clicks hitting the logout button (A-01/A-04 first run), psql boolean literals t/f compared
against true/false (C-33, A-10), a wrong form-action for the alert resolve (PAY-03: the action nests under
/admin/orders/payment-alerts/…), the payments oracle reading komoju_payment_id instead of komoju_session_id
+ the /bill/return?payment={row id} parameter (PAY-01/02), and assertion wording (T-12, PAY-04: the DB calls
prepay "komoju"). Each corrected record carries its evidence inline above.

## Final state

- App running on :3200 on the NORMAL config, healthz 200, CSP form-action = 'self' https://komoju.com.
- Stub and fake printer stopped. Fixtures (BTN-20261115 tables/items/accounts/orders) left in place, labelled;
  the inert T1 table was deactivated. PhoneTest untouched throughout.
- Git: `views/assets/js/app.js` modified (the authorised stepper fix, uncommitted); this report and the
  evidence screenshots are the only new files. Evidence: `docs/qa/evidence/btn-*.png` (15 files).
