# Workbook — takeout ordering (T1 Stage 2)

Suite: `scripts/test_takeout.sh` (the app runs against the
KOMOJU stub for this suite, so the prepay born-state is
hermetic; capture completion is the billing workbook's
territory). Design sources: RESTAURANT_ORDER_SPEC
(customer flow — takeout steps 1–3; Session 4 notes: daily
pickup numbers assigned under a lock counting ALL of the
day's takeout orders; Session 5: prepay orders wait in
awaiting_payment, print nothing and stay out of the kitchen
queue until capture), RESTAURANT_AUDIT §9 (pickup numbers
are never reused after a cancel; the pickup+phone pair is
the only credential for status; same-day history is
disclosed only after the pair matches; failed lookups are
throttled), audit U3 (a checkout validation error keeps the
customer's chosen payment method) and U8 (validation
re-renders keep typed input), and the QA programme's P1 fix
(a failed lookup must not leak the phone's other orders).

| ID | Scenario | Expected result |
|---|---|---|
| TO-01 | Guest opens the takeout menu | The menu answers 200 with the published items |
| TO-02 | Add an item (quantity 2) and open the cart | The cart shows the line and the correct total |
| TO-03 | Checkout with an empty name and a valid phone | Refused with a validation error; the typed phone is still in the form |
| TO-04 | Checkout with an empty name, a valid phone, and the KOMOJU prepay method chosen | Refused with a validation error, and the re-rendered form still has the PREPAY method selected (audit U3 intended semantics) |
| TO-05 | Checkout with a malformed phone number | Refused; no order is created |
| TO-06 | Checkout pay-at-pickup with valid name + phone | The order is placed at once: kind takeout, status placed, payment method pickup, a pickup number is shown, and its print jobs exist (it prints immediately) |
| TO-07 | A second pay-at-pickup order the same day | Its pickup number is exactly one higher than the first |
| TO-08 | Staff cancels the second order; a third order is placed | The third pickup number continues the sequence — a cancelled order's number is never reused |
| TO-09 | Status lookup with the order's pickup number + phone | The order and its current status are shown |
| TO-10 | The same lookup after staff advances the order to ready | The lookup shows the new status (ready) |
| TO-11 | Status lookup with the right pickup number but a wrong phone | Refused, and the response discloses nothing about the order (no items, no name, no status) |
| TO-12 | Status lookup with an unknown pickup number | Refused with the same not-found shape; nothing is disclosed |
| TO-13 | Staff walks a pay-at-pickup order cooking → ready → picked up | Each advance lands one step and the final status is picked_up |
| TO-14 | The guest reorders a past order (order-again with the phone number) | The order's lines are back in the takeout cart |
| TO-15 | Repeated failed status lookups for one phone, then a correct lookup | The correct lookup is refused while throttled (failed lookups are throttled per phone + IP) |
| TO-16 | Checkout with the KOMOJU prepay method (stub provider) | The order is born awaiting_payment: no print jobs exist for it, the staff floor list does not show it, and staff cannot advance it |
| TO-17 | A guest opens /takeout/done with an invented pickup number, or with a real number belonging to another phone's order (RP-04) | No confirmation is rendered: the guest is redirected to /takeout with a generic message, and nothing about any order is disclosed |
| TO-18 | A guest completes a pay-at-pickup checkout and lands on /takeout/done (RP-04) | The confirmation shows the order's own pickup number, its item lines and its total |
| TO-19 | A pay-at-pickup takeout order and a prepaid (KOMOJU) takeout order both sit on the staff orders board (RP-08) | Each takeout row carries a Payment cell: "Prepaid" for the KOMOJU order and "Pay at pickup" for the pickup order, so staff at pickup can tell whether money is still owed. Dine-in rows show no payment badge |
| TO-20 | On a takeout item, cart or status page, the guest taps the language toggle (C-05) | The language changes and the guest lands back on the SAME takeout page; a hostile or cross-front return target falls back to /takeout |
| TO-21 | A guest leaves the status page open on a found order (C-10) | Every 30 seconds the page re-runs the lookup with the pickup number and phone on the page, so a status change (e.g. ready) appears by itself — but only while the tab is visible, nothing is submitting, focus is outside the form controls, and the guest has not started typing a new lookup |
| TO-22 | A crafted link adds arbitrary ?error= text to a takeout item or pay URL (C-14) | The text never renders: those pages show only messages the app itself generated, carried one-shot in the session flash (the dine-in bill pattern). A failed pay start / an incomplete payment lands back on the pay page with the app's own notice, shown exactly once |
| TO-23 | A guest opens a takeout item link for an item that does not exist or is inactive (C-06) | The styled, localised refusal page renders with HTTP 404 — the same page the dine-in front uses — never a bare plain-text body |
| TO-24 | An item's option group has every value inactive (C-09) | The takeout item page renders no empty option group (the group's fieldset/legend never appears), exactly as the dine-in item page already filters it |
| OPEN-1 | Whether a pay-at-pickup order's counter payment is recorded in the system | The spec says payment is "recorded at the counter on pickup", but the design defines no payment record for pickup orders (payments rows exist for KOMOJU and dine-in counter flows). Whether staff should record pickup cash in the app is Basnet's call |
| OPEN-2 | The exact failure count and window of the status-lookup throttle | The design states throttling per phone + IP without numbers (the staff login numbers are specified; the lookup reuses the same counters module). The suite asserts the SHAPE (eventual refusal incl. the correct pair), not a count |
