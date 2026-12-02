# Workbook — dine-in ordering (T1 Stage 2)

Suite: `scripts/test_dine_in.sh`. Design sources:
RESTAURANT_ORDER_SPEC (customer flow steps 1–6; Session 2
verification notes; order status placed → cooking → served;
requesting the bill freezes the session; sold-out items are
greyed and cannot be ordered), the language rule (customer
surface Japanese by default, EN toggle per phone session),
RESTAURANT_AUDIT intended semantics for M10 (freeze covers
reorder too), M12 (one quantity cap everywhere: the
single-add cap is 20), U1 (EN-mode errors render in
English), and audit §9 (placement is one transaction:
snapshots, one print job per distinct printer target, cart
cleared; pickup of the shared table cart by everyone at the
table).

| ID | Scenario | Expected result |
|---|---|---|
| DI-01 | Guest opens the table's QR link (/t/{token}) | Redirected to the menu; the phone session is bound to the table's open session |
| DI-02 | The table's token as stored in the database | Only the SHA-256 hash is stored; the hash equals sha256 of the raw token |
| DI-03 | Menu in the default language | Japanese item names are shown |
| DI-04 | Guest switches the toggle to English, then back to Japanese | English names (name_en) are shown in EN mode; Japanese again after switching back |
| DI-05 | Open an item that has option groups | The groups and values are offered, with price deltas shown |
| DI-06 | Add an item choosing a +¥100 option, quantity 2 | The cart line's unit price is item price + ¥100; the line total is 2 × that unit price |
| DI-07 | Add a second item; read the cart total | The cart total is the sum of the line totals |
| DI-08 | Change a cart line's quantity, then set it to 0 | The total follows the new quantity; at 0 the line is gone |
| DI-09 | Add 21 of one item in a single add | Refused: a single add is capped at 20, and the cart is unchanged |
| DI-10 | Set a cart line's quantity to 25 through the quantity update | Refused or capped at 20 — the same cap as a single add applies (audit M12 intended semantics) |
| DI-11 | Add 15 of an item, then add 15 more of the same item (merge) | The merged line never exceeds the cap of 20 (audit M12 intended semantics) |
| DI-12 | Staff marks an item sold out; guest opens the menu and tries to add it | The item shows as sold out and the add is refused; no cart line is created |
| DI-13 | Guest calls staff from the phone | A staff call is recorded against the table session; staff resolves it and the call is marked resolved |
| DI-14 | Place the order | One order row (placed) whose lines snapshot names, unit prices incl. option deltas, tax rates and printer targets; exactly one print job per distinct printer target among the lines; the cart is empty afterwards |
| DI-15 | Place a second round at the same table | A second order joins the same table session; the phone's order list shows both |
| DI-16 | Staff advances an order placed → cooking → served | Each advance lands exactly one step; the phone's order list shows the new status |
| DI-17 | Staff tries to skip a step (placed → served in one advance) | Refused; the status is unchanged |
| DI-18 | After serving, the guest reorders the same order | Its lines are back in the cart (order-again) |
| DI-19 | Guest requests the bill, then tries to add an item | The add is refused with the frozen message; the cart stays empty |
| DI-20 | Guest requests the bill, then tries to reorder a past order | Refused: the freeze covers reorder too (audit M10 intended semantics); the cart stays empty |
| DI-21 | In EN mode, the guest hits the frozen refusal | The refusal renders in English, not Japanese (audit U1 intended semantics) |
| DI-22 | Staff unlocks the bill | The session is open again and adding works |
| DI-23 | A second phone opens the same table's QR link mid-meal | It joins the same open session and sees the same orders (one shared bill per table) |
| DI-24 | Staff regenerates the table's QR token while a phone is bound under the old token (RP-06) | The bound phone is evicted at its next request: the menu answers the no-table-session refusal, and the old token is refused at entry. The table's open session (orders, bill) is untouched — a scan of the NEW QR rejoins the same sitting |
| DI-25 | Staff deactivates the table while a phone is bound (RP-06) | The bound phone is refused on the menu AND on the bill page while the table is inactive; reactivating the table restores the same binding (the token never changed) |
| DI-26 | Staff opens the Dining Tables page with far more tables than fit on one page (794 tables in dev, whose unpaginated render outgrew the CSRF middleware's 1 MiB HTML rewrite cap and silently lost every form token) (RP-17) | The list is paginated at the staff list page size (staff_per_page): one page of rows renders well under the cap, every form on the page carries an injected CSRF token, and create / rename / regenerate / activate-deactivate all work from the paginated list. Pager links move between pages, and a row action returns staff to the page the row was on |
| DI-27 | The orders board is left open during service (RP-09) | The board refreshes itself every 30 seconds, but only while the tab is visible and no staff action is in progress: a submission in flight (the multiple-click guard's submitting mark) or focus inside a board form control (a half-typed cancel reason, an open filter picker) defers the refresh to the next cycle — an in-progress action is never interrupted or lost. The board's filters ride the URL, so a refresh keeps them |
| DI-28 | On an item, cart, orders or bill page, the guest taps the language toggle (C-05) | The language changes and the guest lands back on the SAME page (the toggle carries the current path; the server returns only to known customer pages of the same front — an external, protocol-relative or cross-front target falls back to the front's menu, as does a toggle posted with no return path) |
| DI-29 | The guest leaves the orders page or the bill page open (C-10) | The page refreshes itself every 30 seconds, but only while the tab is visible, no submission is in flight, focus is not inside a form control, and the guest has not touched any form on the page (an amount typed on the bill page is never lost to a refresh). A deferred cycle simply tries again later |
| DI-30 | In Japanese mode, the guest searches the menu by an item's English name (and vice versa) (C-11) | The item is found: every card's search key carries both the Japanese and the English name, whatever the display language |
| DI-31 | In EN mode, a failure at QR entry (server error) or a failed quick-add (C-03, C-04) | The error page and the error toast render in English (the session language), never hard-coded Japanese |
| DI-32 | A guest with no table binding opens a customer page (C-07) | The refusal page names the shop and offers exits (back to the top page, and the takeout front) instead of being a dead end; the rescan guidance stays in the message |
| DI-33 | On the customer orders/status page (/orders), tap the call-staff button; then view the page again while the call is open (owner-requested addition, Batch 3b item 19) | The orders page carries the same call-staff block as the menu and item pages: the POST button (call_staff) when no call is open, and the waiting state (call_staff_waiting) while one is. The state is computed on every render from the session's open call, so the page's C-10 auto-refresh keeps showing the correct state |
| OPEN-1 | The exact English wording of customer error messages | The design fixes the LANGUAGE (English in EN mode), not the sentences; wording is the implementer's, only the language is asserted |
| OPEN-2 | Whether the two-phones-one-session check includes simultaneous cart edits merging | Design says the bill is shared; concurrent-edit semantics are not specified |
