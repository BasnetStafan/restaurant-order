# Workbook — Persona-Driven Visual Tests (Admin, Mobile)

Date opened: 2026-12-03 · Base: HEAD `1127032` · Everything lands
UNCOMMITTED on this base.

## Persona (summary; full text in the programme workspace,
## persona-visual-tests/PERSONA.md)

Dipak, 38, working manager / floor lead of Everest Kitchen, a small
Indian/Nepali restaurant in Koganei (18 tables, 43 items). He runs
floor + register from his own iPhone (390x844), one-handed, on his
feet, in 2-3 second glances, interrupted constantly, in bright lunch
glare and dim evening light. He reads shapes, colours and numbers,
not paragraphs. Secondary: Suman, 27, kitchen — KDS on the counter
tablet (768x1024), wet/floury hands, knuckle taps, never types.

Pass bar (his, not the developer`s): first screen answers the
moment`s question; no horizontal scroll; no clipped/squished text;
no mid-token wraps; tap targets >=44px; HTMX swaps with zero layout
jump, preserving scroll, tab and in-progress input; EN and JA both
pass (JA is his working language).

## Scenarios (full text: persona-visual-tests/SCENARIOS.md)

PV-01 KDS rush self-arrival · PV-02 advance one-handed · PV-03 sold
out in <=3 taps · PV-04 find one order · PV-05 payment from tiles ·
PV-06 staff call · PV-07 3-second dashboard glance · PV-08 register
slip edits · PV-09 signals without hunting · PV-10 closing at 22:00 ·
PV-11 interruption recovery · PV-12 glare contrast · PV-13 no jump
under the thumb · PV-14 home as hallway · PV-15 low stock standing
up · PV-16 JA is the working language.

Viewports: 375x812, 390x844, 414x896; 768x1024 where the counter
tablet is named. Languages: EN + JA.

## Baselines (must hold)

Suites (WORKBOOK_VERIFICATION.md): billing 42/0, counter_entry 22/0,
register 20/0, kitchen 22/0, tamper 101/0, branches 37/0, cms 21/0,
dashboard 52/0, dine_in 56/0, i18n 10/0, locking 14/0, menu 37/0,
options 19/0, printer_settings 38/0, printing 23/0, rbac 136/0,
reskin 45/0, staff 34/0, stock 31/0, takeout 36/0, tax 7/0.
Showcase state after final cleanup: 8 categories / 43 items /
Table-1..Table-18.

## Run log

### First run (before fixes)
207 harness checks: 106 pass / 101 fail. Triage separated harness
artefacts (sr-only 1px clips, a line-count heuristic that misfired
on tall buttons, a tendered regex that missed the full-width yen
sign, two wrong selectors) from real defects. The real defects,
ordered by persona impact, are D1-D8 below; every one was fixed
and re-tested. Scenario-level results after all fixes are in the
outcome table at the end.

### Defects found and fixed

D1. Service view, JA, phone: the pickup-complete button was
squeezed into a 65x152px tower, its label stacked one character
per line (the pickup form's flex row inside the stacked phone
table cell). Fix: at <=767px the form wraps - method select and
phone input share a row at >=44px, the submit takes the full
width below. Re-test: label on one/two lines, full-row button.

D2. Orders board, phone: the inline payment form is a no-wrap
flex row, so the JS-built tender keypad collapsed to ~14px-wide
slivers and the 1000/10000 keys clipped. Fix (rounds 2-3,
board-scoped): the form wraps at <=767px, fields flex, the
keypad takes the full row; board keypad keys use a smaller
type size so every label fits (47x44px keys, no clipped label).
The bill page keypad is untouched.

D3. Bill detail: the State badge showed the raw status token
(bill_requested) - developer language on the money page. Fix:
the badge now renders a staff-facing label from the text
catalogue (Open / Bill requested / Settled / Voided;
JA: 利用中 / お会計依頼 / 精算済み / 取消済み), computed in the
billing controller; the raw status still drives template
branching elsewhere. Verified in EN and JA.

D4. Contrast below the 4.5:1 floor on info-carrying text:
dashboard alert meta and chip labels in the muted tone
(measured 3.78-4.03) moved to the stronger muted tone (7.75);
the bill-requested tile status in dark gold on tint (4.45)
deepened (6.42); category chips whose palette background fails
with white text (c0, c1, c2, c4, c5, c8, c11) now use dark text
(4.55-6.4), and c6's background deepened so white passes (5.33).
Re-measured in the browser: no failures remain on home,
kitchen, billing, dashboard, items.

D5. Header tap targets under 44px at phone widths: the icon
logout button (37x33), the account-menu language buttons
(37px; a more specific rule held them at 36px min-height) and
the account-menu rows, the topbar branch switcher (84x40).
Fix: 44px floors for the logout button (centred icon), the
branch switcher, account-menu links and language buttons
(higher-specificity rule), and the base language buttons.

D6. Topbar account summary hard-clipped the staff name
("Manage..." with no working ellipsis; a <=767px flex rule
defeated the ellipsis rules). Fix: the name is wrapped in a
dedicated span carrying overflow hidden + ellipsis + nowrap,
and the summary is allowed to shrink. Verified: the name now
truncates with a true ellipsis; the full name stays in the
title attribute.

D7. Dashboard analytics, JA, 375px: the quantity column header
wrapped one character per line in a 47px column. Fix: numeric
table headers no longer wrap (the table scrolls inside its
wrapper by design).

D8. Two one-line-header wraps at 375px JA: the KDS back link
(3 lines in 61px) now stays on one line, and the quick-register
sheet's category header no longer wraps inside its scroller.

### Scenario outcomes (after fixes)

PV-01 PASS - a takeout order placed in the customer flow
appears on the KDS within one 5s poll, no reload (Placed 6->7,
page state intact), 768x1024.
PV-02 PASS - one tap advances a ticket in place; counts move.
PV-03 PASS - sold out set from the items list in <=3 taps.
PV-04 PASS - typing a pickup number + Filter swaps the board
in place; the input keeps its text; counts narrow to the match.
PV-05 PASS - bill-requested tile opens a price-led bill (hero
amount on the first screen); the keypad fills the tendered
field and the change line answers (exact payment shows no
change line by design - see F2).
PV-06 PASS - a customer staff call appears on the service
view with its table; resolving swaps the board fragment, no
page reload (verified with a liveness marker). Method note:
table URLs are shown once by design (hash-only storage), so
the test used a throwaway table and a token regeneration.
PV-07 PASS - today's sales figure is on the first dashboard
screen at 390px.
PV-08 PASS - register: tile tap opens the item sheet, Add
puts the line on the slip in place (390x844, takeout mode).
Dine-in mode first asks for a table - the refusal names the
reason and returns to the entry screen.
PV-09 PASS - low-stock and bill-requested signals visible on
billing/dashboard without opening anything.
PV-10 PASS - closing: an account without the register
permission gets the in-shell refusal naming who can close;
the register-admin fixture account reaches the real flow.
PV-11 PASS - KDS poll preserves scroll position and the
active tab; swaps do not lose in-progress state.
PV-12 PASS after D4 - contrast sweep clean on the five
measured pages.
PV-13 PASS - the bill amount region does not move while
tendering (document-relative measurement).
PV-14 PASS - Home is the 21-tile hallway; whole-tile taps;
topbar targets meet the floor after D5/D6.
PV-15 PASS - the low-stock filter lists the item with its
quantity; the in-card stock adjust updates in place (set
2 -> 5, restored to 2).
PV-16 PASS after D1/D7/D8 - JA geometry sweep at
375/390/414: no horizontal overflow, no clipped text, no
shattered narrow text on the swept pages.

Geometry/contrast sweeps: 182 retest checks, all defect-class
checks pass after the fixes; the remaining first-run failure
classes were harness artefacts (documented in the triage).

### Friction points (not defects)

F1. The items page body is largely untranslated in JA
(headings/buttons still EN). This is the known full-sweep
i18n backlog, not a new defect.
F2. The bill change line appears only when change is due
(> 0). At an exact payment it stays blank, so the operator
gets no explicit "no change" confirmation.
F3. Voided bills now show the state label badge plus the
older separate Voided badge - a duplicated signal (cosmetic).
F4. The orders board's stacked value column is ~157px at
390px; the payment controls fit after D2 but remain snug.
F5. KDS topbar staff name truncates with an ellipsis at
tablet width (accepted: the name is not operational info).

### Suite battery (after fixes, full run)

billing 42/0, branches 37/0, cms 21/0, counter_entry 22/0,
dashboard 52/0, dine_in 56/0, i18n 10/0, locking 14/0,
menu 37/0, options 19/0, printer_settings 38/0 (sim) + 11/0,
printing 23/0, rbac 136/0, register 20/0, reskin 45/0,
staff 34/0, stock 31/0, takeout 36/0, tamper 101/0, tax 7/0.
check.sh: fmt/clippy clean, 115 + 8 unit tests pass; the two
standing advisories (url, cookie) unchanged.

kitchen: 20/2 in the battery, 21/1 isolated (K-12 passed on
re-run). K-09 fails on data state, not on this diff - see O1.

### Owner decision

O1. Pickup numbers can duplicate on a busy day. The sequence
is count(today's takeout orders for the branch) + 1
(ordering_service.rs / count_todays_takeout); when earlier
orders are deleted (suite teardowns do this), the count drops
and a number still live on the kitchen board is reissued -
observed live pairs on branch 1: T-005 x2, T-007 x2, T-009 x2,
T-015 x3. The kitchen suite's K-09 locates tickets by pickup
number and then measures the wrong card, so it flakes when a
duplicate is live; the same duplication could confuse a real
hand-off at the counter. Making the sequence duplicate-proof
(e.g. deriving from the maximum ever issued, or a per-day
sequence record) changes issuance behaviour and is an owner
decision. No change made here.

### Cleanup

scripts/cleanup_fixtures.sh run after the battery: backup
restore-proven (backups/restaurant-order/
restaurant_order-20261204-000408.sql), showcase verified at
8 categories / 43 items / Table-1..Table-18. App restarted
via scripts/lib.sh restart_app; :3200 = 200, EC :3000 = 200.

### Files changed (uncommitted on 1127032)

views/assets/css/admin.css (three appended fix sections,
presentation only) - views/staff/layouts/base.html (staff
name span) - views/staff/parts/bill_body.html (state label) -
app/src/views/staff/billing.rs, app/src/controllers/staff/
billing.rs, app/src/staff_text.rs (state label plumbing +
catalogue strings) - this workbook.

## Follow-up fixes (owner: "fix them all")

O1 - pickup numbers. RESOLVED. Issuance now derives from
the highest pickup sequence issued for the branch's
business day (max over the day's T-numbers), never from a
count of the day's orders: a count drops when an earlier
order is removed and reissued a number still live on the
board. Placement already runs under a per-branch advisory
lock inside one transaction, so concurrent placements
cannot race the same number; no schema change was needed.
The takeout suite's prediction follows the same formula,
and a new case (TO-08B) places two orders, hard-deletes
the earlier one, places a third, and asserts the new
number continues the sequence and is unique among the
day's live orders. Kitchen K-09 is stable again.

O1 - follow-up 2026-12-06 (owner brief, Part B): the max-over-day
rule still reissued a number when the *highest* order of the day was
removed. Issuance now comes from a per-day sequence record
(migration 48, `pickup_sequences`, keyed by branch and business
date; `INSERT … ON CONFLICT DO UPDATE … RETURNING` inside the
placement transaction), so a number is never reused, even after its
order is deleted. The format (T-###) is unchanged; the record was
seeded from the highest number already issued each day. Suite case
PB-02 (takeout) removes an order and checks that the next number
continues the sequence. K-09: passes (kitchen 23/0). The kitchen
checks now find cards by order ID: an older day's still-open order
can share a T-number with today's, since numbers restart each
business day.

F1 - items page language. RESOLVED. The items page's own
chrome (heading, buttons, filter labels, table columns,
stock actions, pager, empty state) now comes from the
staff text catalogue in both languages; item and category
names remain data. Verified in a browser at 390x844 with
the interface in Japanese: no English chrome remains on
the page.

F2 - explicit no-change line. RESOLVED. When the tendered
amount equals the amount due, the payment readout and the
bill's change block show the catalogue's explicit
no-change line ("No change" / the Japanese equivalent)
instead of staying blank. Presentation only; no money
calculation changed. Verified live in a browser (exact
tender shows the line, over-tender still shows the change
amount) and on a settled bill's page in both languages.

F3 - duplicated voided badge. RESOLVED, with a correction
to the original finding: a voided bill keeps its
underlying status (open / bill requested) with the void
stamp recorded separately, and the state label derived
from status alone - so the separate badge was in fact the
only voided signal, and simply removing it would have
left none. The state label now takes the void stamp into
account (a voided bill's label reads Voided in both
languages) and the separate badge is removed: exactly one
voided signal renders. Verified on a voided bill's page
in both languages (badge count = 1).

F4 / F5 - left as accepted (no change).

Suite note (test hygiene, no product change): the
register suite's day-closing case counted closing rows
across all branches when deciding whether the shifted
business date was already closed, while its probe acts on
the main branch; other suites close their own fixture
branches, which tripped the case. Its counts and reads
are now scoped to the branch it operates on, and the
late-movement probes count only their own probe rows.
The assertion is unchanged: movements on a closed date
are refused.

### Final battery (after all fixes, full run)

billing 42/0, branches 37/0, cms 21/0, counter_entry
22/0, dashboard 52/0, dine_in 56/0, i18n 10/0, kitchen
22/0, locking 14/0, menu 37/0, options 19/0,
printer_settings 11/0 (+ simulator 38/0), printing 23/0,
rbac 136/0, register 20/0, reskin 45/0, staff 34/0,
stock 31/0, takeout 37/0 (36 + TO-08B), tamper 101/0,
tax 7/0 - all 21 suites at baseline, zero failures.
check.sh: fmt/clippy clean, 115 + 8 unit tests pass; the
two standing advisories (url, cookie) unchanged.

### Cleanup (final)

scripts/cleanup_fixtures.sh run after the final battery;
showcase verified at 8 categories / 43 items /
Table-1..Table-18. App healthy on :3200, the neighbouring
project on :3000 healthy.
