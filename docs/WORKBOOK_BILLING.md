# Workbook — billing & payments (T1 Stage 2)

Suite: `scripts/test_billing.sh`, with the provider replaced
at the HTTP boundary by `scripts/komoju_stub.py` (the QA
battery's pattern): session creation and the return-page
re-check resolve against the stub, and captures are
delivered through the return re-check and through
HMAC-signed webhooks the suite posts itself. Design
sources: RESTAURANT_ORDER_SPEC (steps 6–8 and Billing and
receipt: requesting the bill FREEZES the total; split
payments are recorded against the session and it closes
only when captured payments cover the bill; a receipt job
is created on full payment, the drawer kicks for counter
cash only; counter payment records cash with change or an
external card; a mismatch fails the payment loudly and
closes nothing — Session 5 notes), RESTAURANT_AUDIT
intended semantics for M1 (a capture landing after a cancel
must not take money for a dead order), M2 (one live pending
payment per prepay order), M3 (a live pending payment
reserves its amount against the remaining balance), M6
(the frozen total does not move), M8 (a zero-yen bill can
be closed), and audit §9 (webhook discipline: bad signature
is a 400; unknown payments are acked and ignored; capture
application is idempotent — AlreadyCaptured — and the
receipt queues inside the closing transaction).

MANUAL rows (never suite claims): a human completing card
entry on KOMOJU's real hosted page; real webhook DELIVERY
from KOMOJU to this server; the provider-side refund
procedure for an orphan capture (audit M7's staff surface
is a Stage 3 decision, not assertable behaviour today).

| ID | Scenario | Expected result |
|---|---|---|
| B-01 | Guest places orders, then requests the bill | The session is bill_requested; the bill shows the orders' total and the matching remaining balance |
| B-02 | After the bill is requested, staff cancels one of the session's orders | The bill total does NOT move: the frozen total stands (audit M6 intended semantics) |
| B-03 | Staff unlocks the bill after B-02 | The session reopens; the guest can order again |
| B-04 | Counter cash: staff records cash with more tendered than the remaining balance | One captured cash payment for exactly the remaining amount, tendered and change recorded; the session closes; exactly one receipt print job exists for the session |
| B-05 | Counter external card: staff records a card payment | One captured card_external payment for the remaining amount, no tendered amount, change 0; the session closes; exactly one receipt job |
| B-06 | Counter cash with too little tendered | Refused; no payment row is written and the session stays bill_requested; a correct retry then closes it |
| B-07 | Split phone payment, part 1: the guest starts a ¥500 KOMOJU payment on a ¥1,300 bill and it captures (stub + return re-check) | The payment is captured; the bill shows ¥500 paid / ¥800 remaining; the session is still bill_requested; no receipt job yet |
| B-08 | Split phone payment, part 2: the guest pays the ¥800 remainder and it captures | The session closes exactly at coverage; exactly one receipt job exists for the session across both captures |
| B-09 | The same capture for part 2 is delivered AGAIN (webhook redelivery after the return re-check already applied it) | Idempotent: still one captured payment row effect, still exactly one receipt job, session stays closed |
| B-10 | Pending-aware split: the guest starts a payment for the FULL remaining balance and abandons the hosted page, then starts another payment for the full balance | The second start is refused (or reuses the pending payment): a live pending payment reserves its amount (audit M3 intended semantics); at most one pending payment exists for the session |
| B-11 | A webhook arrives with a bad signature | Refused (400); nothing is applied or recorded as processed |
| B-12 | A webhook names a payment this server never made | Acked (200) and ignored; no state changes |
| B-13 | Amount mismatch: the provider reports a capture ¥100 higher than the payment row | The payment is marked failed loudly; the session does NOT close and the full balance is still due; a fresh payment for the correct amount then captures and closes the session |
| B-14 | Takeout prepay happy path: checkout prepay, start the hosted payment, capture lands (webhook) | The order flips awaiting_payment → placed and its kitchen tickets queue at capture (not before) |
| B-15 | M1 regression: takeout prepay order placed, staff CANCELS the order while its payment is still pending, then the capture lands (webhook) | The money is NOT taken for the dead order: the payment is not captured, the order stays cancelled, and no print jobs appear (audit M1 intended semantics) |
| B-16 | M2 regression: on one prepay order, the hosted payment is started twice | The second start is refused or reuses the first: exactly one pending payment exists for the order (audit M2 intended semantics) |
| B-17 | Zero-yen bill: a ¥0 order is placed and the bill requested | Staff can close the session explicitly with no payment row (audit M8 intended semantics) |
| B-18 | Pay-at-register: the guest taps "pay at the register" on a requested bill | The intent and amount are recorded on the session; staff sees it on the billing screen and settles it at the counter, closing the session |
| B-19 | The guest tries to start a phone payment before requesting the bill | Refused (redirect back to the bill); no payment row is created |
| B-20 | While a ¥500 phone payment is still pending on a ¥1,300 bill, staff record a counter cash payment tendered at the full ¥1,300 | The counter must not collect money the pending payment already covers: the captured total afterwards is at most the uncovered ¥800 (audit M3 intended semantics — a live pending payment reserves its amount against the remaining balance however the balance is settled) |
| B-21 | Staff record a counter cash payment tendered above the bill (¥2,000 against ¥1,300) | The payment form carries the live change readout (the raw amount to collect rides on the form, and typing a tendered amount shows the change before submitting); the pay redirect carries a change notice and the reloaded billing page displays the change to return (¥700) — the change is visible on screen, not only printed on the receipt |
| OPEN-1 | The zero-yen close's exact staff affordance (button? zero-amount record?) | The outcome is designed (M8: an explicit zero-total close), the UI mechanism is not specified; the suite tries the counter-payment endpoint with a ¥0 tender and reports the outcome either way |
| OPEN-2 | Whether an abandoned dine-in pending payment should expire (audit M3's second half) | The sweeper is takeout-only in the design as built; dine-in pending expiry has no specified lifetime |
