# Workbook — Full Service Shift Simulation (2026-12-04)

Autonomous run directed by Basnet 2026-12-04 00:08 (veto granted:
presentation/interaction judgement calls are the runner's; defects
against the system's own documented contracts are fixed without
asking; genuine product-policy choices beyond the contracts are
logged as owner notes, never invented).

Method: every staff and customer action is driven in a real
browser (Playwright/Chromium on this machine); SQL and HTTP verify
state underneath. Webhooks run through the repo's KOMOJU stub and
signing helper only — never the real provider. Printer drills use
the repo's fake printer / CloudPRNT simulator. Expected behaviour
is the app's own contract set (EXPECTED-RESULTS.md, the workbooks,
RESTAURANT_ORDER_SPEC.md, SYSTEM_ARCHITECTURE.md); where the run's
scenario text and the app's documented model differ, the app is
tested against its own contract and the mismatch is logged.

Pre-shift backup (restore-proven):
~/backups/restaurant-order/restaurant_order-20261204-011008.sql
The shift's data is test data: the end state restores this dump;
code fixes stay.

## Phase log

### Phase 1 — Pre-open (all PASS)

- 1a Auth: unauthenticated /admin/orders, /admin/items,
  /admin/register/closing all land on the login form, no data
  leak. CSRF: missing token 403, forged token 403; the
  x-csrf-token header channel and the form-field channel both
  accepted (proven by staff.lang flipping ja->en in the DB).
  Pair throttle: 5 failed logins lock the (email, IP) pair —
  the correct password is then refused with the generic notice;
  IP throttle: 20 failures across 5 fresh pairs lock the IP —
  a fresh pair is refused. App restarted via restart_app after
  each burst (in-memory counters cleared), per the standing
  trap. Language toggle through the shell account menu flips
  staff.lang EN->JA->EN with the UI following.
- 1b Gating: fixture staff created through the real form
  (Shift Manager: all 11 permissions; Shift Floor:
  order_update/orders/billing/kitchen/service). Bootstrap
  admin (no register_admin) is refused in-shell at register
  cash and closing; Floor is refused at shop settings, register
  cash and the staff list, and reaches counter-entry; Manager
  reaches cash and closing.
- 1c Printers/shop: station port saved through the page;
  live-effect proven without a restart — a drawer job queued
  while the counter port pointed at a dead port failed with
  "Connection refused", and the same job printed after the
  port was restored through the page. CloudPRNT credential:
  stored (hashed, length 97), the credential string appears
  nowhere in the reloaded page DOM or the app log, and the
  field reloads blank (write-only). The username renders back;
  it is not the secret. Shop profile save round-trips;
  notice create/delete through the list works (dialog +
  fragment swap).
- 1d Items: quick-register creates an item via fragment swap;
  option-group attach works through the searchable combobox;
  sold-out toggles via HTMX fragment both ways; optimistic
  locking: tab A saves, tab B's stale submit is refused with
  "This record was changed after you opened this form, so
  your save was refused and nothing was overwritten." and the
  database keeps tab A's value.
- 1e Float: opening float 30,000 yen and a 1,500 yen cash-in
  recorded through the forms; #cash-movements swaps in place,
  zero full navigations.

### Phase 2 — Dine-in rush (all PASS, one defect fixed in Phase 2c)

- 2a Two phones, one table: Table-2's token regenerated
  through the admin tables page and verified against the
  stored SHA-256 hash before use (an earlier unscoped harness
  click regenerated Table-1 instead — app behaved per
  contract; the raw token is shown exactly once). Phone A
  stays JA, phone B switches to EN through the /lang form;
  languages are independent, both share the one open session.
  Unbound contexts get the clean guidance page on /menu,
  /cart and /bill with no ordering forms.
- 2b Options, race, placement: curry with the 4 辛口 option
  and a coriander-free note plus a counter-target beer.
  With the curry marked sold out mid-cart, a double-click
  plus two parallel placement posts were all refused with a
  message naming the item; zero orders, zero print jobs, cart
  intact. After clearing sold-out, one placement created
  exactly one order (1,700 yen): item snapshots carry name,
  price, tax rate (8/10), note and printer target; the option
  snapshot carries group/value names; one print job per
  target (kitchen, counter), both printed.
- 2c Counter entry: Floor adds masala chai to the live table
  slip, applies a 10% line discount (350 -> 315, snapshot
  35/percent/10) and places it onto the customer session —
  entered_by_staff_id set, print job queued, "Staff entry"
  badge on the orders board. Revoking order_update refuses
  the very next add with 403 and a clean permission page;
  re-granting restores access.
- DEFECT D-01 (fixed): the slip's line-discount form
  overflowed the slip column (see defect log).

### Phase 3 — Kitchen, floor, printer outage (all PASS)

- 3a Poll guards: on the KDS (5s poll) an opened details
  and the scroll position survive repeated ticks; on the
  orders board (30s poll) a focused filter input keeps its
  value and focus across a full tick. Status flow: the KDS
  advances placed -> cooking; cooking -> served belongs to
  the service view by the app's own card contract (the KDS
  card renders no advance once cooking) and was verified
  there. Customer staff-call records a call that the board
  resolves.
- 3b Stock and cancels: tracked stock decrements at
  placement (2 -> 1). Cancelling a placed order restores it
  (back to 2) and prints a cancellation ticket at the
  kitchen carrying the big cancellation header. A served
  order can still be cancelled from the board, and then the
  stock is NOT restored (stays 1) — the per-status rule
  holds in both directions.
- 3c Outage: with the printer path dead, the job retried
  with backoff through attempts 1..8 and landed failed with
  "connect failed: Connection refused"; the orders board
  raised the print-failure alert. After recovery, reprint
  created a NEW job row (kind=reprint) on the snapshotted
  counter target, and the ticket carries the reprint
  header.

### Phase 4 — Takeout, dual payment paths (all PASS)

- 4a Pay at pickup: checkout (name + phone) places the
  order at once; the pickup number follows the max-based
  sequence (T-068 after T-067, the earlier duplicate-number
  defect stays fixed); the kitchen ticket prints immediately
  with the takeout header. The status page tracks
  received -> cooking (KDS) -> ready (KDS) -> the customer
  view shows the ready wording; pickup on the service view
  takes the tendered cash and captures the payment with
  server-side change (1,050 due, 2,000 tendered, 950
  change). An empty tendered field refuses the pickup.
- 4b Prepay: the order is born awaiting_payment with zero
  print jobs, absent from the kitchen queue, and staff
  cannot advance it. Webhooks: a bad HMAC gets a 400 and
  changes nothing; a correctly signed capture places the
  order, captures the payment and queues exactly one print
  job set; a replayed capture is idempotent. An
  amount-tampered capture (signed, but the total disagrees
  with the payment row) is refused deliberately: the
  payment is marked failed, the order keeps waiting, nothing
  prints, and the customer can pay again with a fresh
  payment, which then places the order. (An amount edit
  that only touched the payload's secondary amount field
  was correctly ignored — the app reads the provider total
  and checks it against its own row.) The abandoned prepay
  was cancelled by the sweeper with nothing printed (the
  30-minute staleness was set by ageing created_at in SQL;
  the sweep itself ran live).

### Phase 5 — Bill freeze and split payments (all PASS, one defect fixed)

- Freeze: the customer's bill request freezes the session
  at 2,315 yen. The per-class tax breakdown was verified to
  the yen against an independent recomputation from the
  order lines (8%: base 1,665 incl. the discounted chai at
  its net 315, tax 123; 10%: base 650, tax 59 — floored once
  per class per bill, matching the frozen snapshot exactly).
  While frozen, customer add and place posts and the
  counter-entry place are all refused; staff unlock restores
  ordering, and the cart could be emptied again before
  re-requesting.
- Split payment: 1,000 yen online from the customer's phone
  (provider capture via the stub) leaves the session open
  with Paid/Remaining updated; the counter then takes the
  1,315 yen remainder in cash against a 2,000 tender — the
  server computes 685 change, the session closes, and the
  Japanese tax receipt prints at the counter with the
  drawer-kick for the cash part.
- DEFECT D-02 (fixed, owner-flagged): the bill change
  block's label rendered "Change to return" in English
  under a Japanese staff UI while its value localized. The
  label now comes from the staff text catalogue
  (billing_change) in all three render spots; verified live
  in JA (お釣り 685 yen). The same partial's other chrome
  labels remain English — that is the standing W11 i18n
  sweep's scope, logged as an owner note, not changed here.

### Phase 6 — Closing (all PASS)

- The denomination check records counted 31,200 yen
  against a server-computed expected 36,665 yen
  (difference -5,465) and the summary fragment swaps
  WITHOUT wiping the denomination inputs and without a
  full navigation. Closing the day (Z) writes the close
  row with all three figures, the landing notice restates
  them, the closed day refuses further cash movements,
  and the closing report prints at the counter.

## Defect log

### D-01 — Register slip line-discount form overflowed the slip (FIXED)

- Step: Phase 2c, counter entry, setting a line discount on
  the register slip.
- File: `views/assets/css/admin.css` — the shared
  `.admin-inline-form` is a no-wrap flex row whose controls
  cannot shrink.
- Reproduction: open the register slip for a table, use the
  per-line discount form; the Set discount button lands
  outside the 400px slip, underneath the menu column
  (hit-test at the button's centre returns a menu tile).
- Expected vs actual: the form must fit the slip it lives
  in; it overflowed and the button was unclickable.
- Fix: scoped rules — `.pos-line-discount form` may wrap;
  its select and number input may shrink
  (flex-basis/min-width). Verified geometrically after
  rebuild: the button sits fully inside the slip at full
  touch height and is topmost at its centre.
- Regression home: layout geometry is invisible to the
  HTTP suites; the browser programmes (this shift, the
  persona pass) own it.

### D-02 — Bill change label ignored the staff language (FIXED)

- Step: Phase 5, closing a split-paid bill under a
  Japanese staff UI (flagged by the owner before the run).
- Files: `views/staff/parts/bill_body.html` hardcoded the
  English hero label "Change to return" (two spots) and
  the JavaScript readout prefix (one spot) while the
  amount localized.
- Reproduction: settle a bill with change, switch the
  staff UI to Japanese, open the bill — the label stays
  English.
- Expected vs actual: the label is staff chrome and must
  follow the staff language like its neighbours; it did
  not.
- Fix: the label comes from the staff text catalogue
  (new key `billing_change`, following the existing
  no-change-label pattern), wired through
  `app/src/staff_text.rs`, `app/src/views/staff/billing.rs`,
  `app/src/views/staff/orders.rs`,
  `app/src/controllers/staff/billing.rs` and
  `app/src/controllers/staff/orders.rs`; the template
  renders the variable in all three spots. Verified live
  in Japanese: the block reads お釣り with the amount.
- Regression pin: check I18N-12 in `scripts/test_i18n.sh`
  (documented in WORKBOOK_I18N.md) stages a settled bill
  with change and asserts the Japanese label and the
  absence of the English string.

No other defects were found. Several apparent failures
during the run were traced to the test harness itself
(selector scoping, a helper's return shape, one arithmetic
slip); in each case the application behaved per its
contracts, and the phase log says so where it happened.

## Owner notes (policy choices not made)

- The bill partial's remaining chrome labels (Items,
  Payments, Refunds, Method...) are English-only. That is
  the queued full-i18n sweep's scope; not changed here.
- Dine-in and takeout order lines record a blank tax-kind
  label alongside their tax rate; the rate drives all
  math and the bill breakdown is correct. Cosmetic data
  note only.
- The first full battery ran against the shift-polluted
  database and showed small failure counts in five suites
  (register, kitchen, tamper, branches, stock) — all
  traced to shift residue (the executed day close, the
  consumed stock unit, the extra catalogue item, stored
  printer credentials). After restoring the pre-shift
  backup, the authoritative battery passed every suite at
  baseline with zero failures, and check.sh was clean
  apart from the two standing audit advisories tracked in
  the security workstream. End state: backup restored,
  fixtures cleaned, app on the default config, staff
  language English, changes uncommitted on 3190007.

## Follow-up (2026-12-04): table picker binding + slip quantity steppers

Two register fixes landed after the simulation, both in
the counter-entry surface.

**Table picker binding.** The dine-in table picker is a
combobox over a native select inside a GET form; the
register binds a table only when that form submits and the
page re-renders with the table in the URL. Picking a table
in the combobox updated the select on the client only, so
pressing an item tile's Add straight after choosing sent
the add with no table at all, and the register answered
"Choose a table first." — the selection never reached the
server. The picker form now submits itself when the
selection changes (the same submit-on-change convention
the header branch switcher uses), so choosing a table —
by mouse pick, by type-and-Enter, or by keyboard — binds
the register before any Add is pressed. The no-JS path is
unchanged: pick in the native select and press Open
register. Coverage: CE-17 in test_counter_entry.sh asserts
the wiring (the auto-submit form, the admin.js hook, no
tile form carrying a table before binding, the bound page
carrying it), the no-table refusal, and the add landing on
the chosen table's session.

**Quantity steppers on the slip.** Each slip line's
quantity now carries − and + stepper buttons flanking the
typed input. A tap sets the input and posts through the
same line endpoint the Update button uses; the slip
fragment that answers re-renders the line amount, the
slip total, the tax rows and the item count from the
server in the same swap, so the totals can no longer sit
stale behind an edited count. Bounds follow the update
path's existing semantics exactly: quantity 0 removes the
line (so − at 1 removes it), quantities clamp at the
20-per-line cap (the + button renders disabled at the
cap), and the typed input + Update remains as the
fallback path, unchanged. Labels are catalogue strings in
both languages ("Decrease quantity" / "Increase quantity";
数量を減らす / 数量を増やす); the buttons are 44px touch
targets and disable in flight through the standard bridge.
Coverage: RG-08 in test_register.sh asserts the stepper
markup and the recalculated fragment totals after
stepper-shaped updates, including the removal at 0.

**Other surfaces checked.** The same slip component
renders the takeout draft lines, so held and recalled
drafts carry the steppers too. No other staff surface
edits line quantities: the orders board works at order
and round level and has no line-quantity editing, and the
customer cart uses its own quantity select — both
deliberately left as they are.
