# WORKBOOK — Admin usage hunt (2026-12-05)

Method: operate the admin as a shift manager in a real
Chromium (Playwright rig), tablet-led (768), then 390 and
1024/1440, EN and JA; a fresh census of 45 admin pages x
4 widths records every visible control (renders once,
visible/tappable, does what its label says). Flows driven
end to end: counter dine-in (steppers x3, double-tap Place),
kitchen -> service, billing (discount, keypad, short tender,
settle), register cash (float, in, out x2, toggle) and
closing check (as a register-manager fixture), counter
takeout hold/recall x2, items filters + pager + Photos,
categories save/add/move, tables add/rename/regenerate,
reports cross-totals, staff create.

Expected results are written here BEFORE each fix is built;
outcomes are appended under "Results".

## Fixes (expected results)

U-1 Confirmations on htmx forms are decorative (CRITICAL,
data guard). The document-level submit confirmations run
after htmx has already sent the request, so declining
them changes nothing: the bill page's "Record a cash
payment of ¥320?" was dismissed and the payment was still
captured and the session closed. Same class: the item
price-change confirm and the staff deactivate confirm.
Expected: one confirmation function feeds both the plain
submit path and htmx's own confirm hook (htmx:confirm);
declining records nothing (no payment row, price and
staff status unchanged); accepting proceeds exactly once.

U-1b (found while proving U-2; same class, widened before
building) Inline onsubmit="return confirm(..)" on an htmx
form is decorative too: htmx does not honour the cancelled
submit. Proven: "Cancel this order?" declined (reason
filled) and the order was cancelled; "Regenerate the token
for HUNT'1?" declined and the token was regenerated.
Seven htmx forms carried this pattern (order cancel,
notice delete, page delete, option value delete, item
option detach, table regenerate, table deactivate).
Expected: each uses hx-confirm (htmx asks before it sends;
declining sends nothing); decline -> no change, accept ->
exactly one request.

U-2 Table confirm broken by an apostrophe (data guard).
The Regenerate/Deactivate confirms interpolate the table
label into an inline JS string; a label such as HUNT'1
breaks the handler and the action runs with NO
confirmation (token regenerated, printed QR dead).
Expected: the message is an hx-confirm attribute value
(HTML-escaped by the template, never parsed as script);
for any label the confirm shows with the label and
declining keeps the token. (A first attempt moved the
label to a data attribute: the dialog then showed, but
declining still regenerated — which exposed U-1b.)

U-3 Place order never disables in flight. The button lives
in the action bar (form="register-place-form"); the
form's hx-disabled-elt="find button" matches nothing
(console error on every place), and both JS guards only
look inside the form. Expected: the guards collect submit
buttons via form.elements (external buttons included);
Place order / Proceed to payment disables while the
request is in flight; no console error.

U-4 Notice and page Delete buttons do not disable in
flight (htmx forms without hx-disabled-elt). Expected:
both carry hx-disabled-elt like every other htmx form.

U-5 Items pager lies: page 1 of 43 items reads "Page 1 of
1  Next ->", page 2 "Page 2 of 2", page 3 "Page 3 of 3"
(two placeholders filled by String::replace, which fills
both with the first value). Expected: "Page 1 of 3",
"Page 2 of 3", "Page 3 of 3"; JA "1ページ目（全3ページ）".

U-6 Register cash: "Today's movements" renders nested
inside itself after the first movement (fragment root
carries id=cash-movements and is swapped innerHTML into
#cash-movements -> duplicate id, card in card). Expected:
outerHTML swap; exactly one #cash-movements after float,
in, out, out.

U-7 Categories "Add a category" dead after Save all (bound
once to the original button; the save swaps the sheet).
Expected: delegated handler; add works on a fresh page
AND after one and two saves.

U-8 Categories move-down crosses the system bucket: moving
the last real category down puts it under 未設定 and
swaps their order values (デザート=999999, 未設定=8).
Expected: up/down never cross the system row; the last
real row's down is a no-op, as is the first row's up.

U-9 Billing list shows raw state codes and the state twice
("Bill requested" + badge "bill_requested"; "open").
Expected: the catalogue labels already used by the bill
page (Open / Bill requested / Settled / Voided, EN+JA),
each state shown once.

U-10 Orders: one state, three names. Board row pills and
the Status filter show raw codes (served, picked_up,
awaiting_payment...), the stat chips say Pending /
Preparing, the KDS and the customer tracker say Placed /
Cooking. Expected (revised before building, see note):
the board's row pills and Status filter options use the
same EN+JA catalogue labels as the board's own status
chips (Pending, Preparing, Ready, Served, Picked up,
Awaiting payment, Cancelled; Voided from the existing
billing label) — no raw code on the orders page.
Note: renaming Pending/Preparing to the KDS words was the
first plan; the dashboard suite asserts the current chip
words (DASH-03) and the choice of word is copy, not
wiring, so the cross-page synonym is a decision (D-6).

U-11 "1 bills settled". Expected: "1 bill settled",
"2 bills settled"; JA unchanged (no plural).

U-12 One-time ordering URL (64 hex) does not wrap: the
tables page overflows 163px and the QR sheet 148px at
390. Expected: the URL wraps; zero horizontal overflow.

U-13 D-A1 wide tables at tablet. At 768 the orders board
(+99px), items (+362px; names wrap one glyph per line,
stock controls off-screen), categories (+155px, Visible /
Delete off-screen) and tables (+229px, Deactivate off-
screen) scroll sideways; items still +106px at 1024. At
390 the table row's Rename button sits entirely under
"Regenerate token" (a tap on Rename regenerates).
Expected: these four tables switch to the existing card
mode at <=1024 (opt-in class, other tables untouched);
no table overflows its container at 768/1024; every row
action visible and hit-testable (elementFromPoint at its
centre is itself) at 390/768/1024.

U-14 D-A2 notices (and pages) at phone width: the title
wraps one glyph per line and Edit/Delete sit off-screen;
option values (Edit option group) and item option
attachments push Save/Delete/Detach off-screen at 390.
Expected: card mode with labels at phone width; every
action visible and tappable at 390.

U-15 D-A3 billing tile contrast: the "Free" status text is
#867378 on the tile at 4.26:1 (11 axe nodes). Expected:
>= 4.5:1 inside the Marigold palette; axe colour-contrast
on /admin/billing 0 at 390/768.

U-16 D-A4 topbar brand clips to "TIM..." at 390.
Expected: the TIMuRu wordmark reads in full at 390 (and
320 is not worse than today); nothing else in the bar
moves off-screen.

U-17 D-A5 elapsed time in five formats: KDS/service
"1 h 05" / "1時間05分" (catalogue); billing tiles
"35 h 52" (English only); billing list "waiting 23 h 54"
(English only); orders prep "<1 min" (English only).
Expected: billing tiles and the billing list use the
shared age format (EN+JA), the list's wait prefix comes
from the catalogue; the orders prep time uses the shared
duration format (EN+JA).

U-18 D-A6 reports label shading: key/value table labels sit
on a shaded band that stops mid-row (only the th cell is
tinted). Expected: label cells read as labels without a
half-row band (no fill on kv th; row rule continuous);
axe stays 0 on reports.

## Results
Before/after measured by the hunt rig in Chromium (one
admin login reused). "Before" for the JS fixes (U-1, U-3,
U-7, U-8) was re-proven with HEAD's admin.js served to the
browser (and, for U-3, HEAD's hx-disabled-elt markup), so
it reflects the committed tree, not a work-in-progress one.

| ID | Before | After | Verdict |
|---|---|---|---|
| U-1 | payment confirm declined -> 1 payment, session closed; price decline -> 600; staff decline -> active=f | decline -> 0 payments, session bill_requested; accept -> 1 dialog, 1 payment, closed; price stays 500; staff stays active | PASS |
| U-1b | (HEAD JS) "Cancel this order?" declined -> POST sent, order cancelled (#6164); regenerate declined -> token changed | decline -> 0 POSTs, status placed / token unchanged; accept -> 1 POST each; 0 htmx forms with inline confirm on 6 pages | PASS |
| U-2 | label HUNT'1 -> no dialog, token regenerated | dialog "Regenerate the token for HUNT'1? ..."; decline keeps token | PASS |
| U-3 | Place order disabled in flight: false; console "find button returned no matches" | disabled in flight: true; no console error | PASS |
| U-4 | notice / page delete forms without in-flight disable: 1 / 1 | 0 / 0 | PASS |
| U-5 | "Page 1 of 1 Next", "Page 2 of 2", "Page 3 of 3" | "Page 1 of 3", "Page 2 of 3", "Page 3 of 3" | PASS |
| U-6 | #cash-movements count 2 (nested) | 1, not nested | PASS |
| U-7 | add row: fresh 9->10, after save 9->9, 9->9 | 9->10 on fresh, after one and two saves | PASS |
| U-8 | last real row down -> 未設定=8, デザート=999999 | デザート=8, 未設定=999999 (no-op across the system row) | PASS |
| U-9 | EN+JA list: "open", "Bill requested waiting 24 h 11 bill_requested" | EN "Open", "Bill requested waiting 24 h 26"; JA "利用中", "お会計依頼 24時間26分待ち" | PASS |
| U-10 | filter + pills raw codes (placed, picked_up, ...) | EN Pending/Preparing/Served/Ready/Picked up/Awaiting payment/Cancelled/Voided; JA 受付済み/調理中/...; pills match chips | PASS (filter's "All statuses" stays English: W11) |
| U-11 | "N bills settled" for every N | singular form for 1 (string verified in catalogue; live count was 6 / 9) | PASS |
| U-12 | overflow 163px (tables), 148px (QR sheet) at 390 | 0 / 0 | PASS |
| U-13 | scroll overflow at 768: orders 137, items 378, categories 155, tables 231; items 122 at 1024; Rename under Regenerate at 390 | 0 overflow and 0 unhittable/off-screen controls on all four pages at 390/768/1024 | PASS |
| U-14 | 390: notices/pages Edit+Delete off-screen (title cell 144px tall); option values 3x Delete; item options Save/order/Detach; 768: notice Delete | 0 off-screen at 390 and 768; title cell 20px | PASS (cards carry no per-cell captions: they would be new hard-coded English, W11) |
| U-15 | axe colour-contrast 9 nodes (Free at 4.26:1) at 768/390 | 0 / 0 | PASS |
| U-16 | brand clipped at 390/360/320 (50/46/40px) | full wordmark (60px), nothing off-screen; account name moves to accessible name below 420px | PASS |
| U-17 | tiles "36 h 14" in JA; list "waiting 24 h 11" in JA; prep "Prep <1 min" in JA | tiles "36時間21分"; list "24時間26分待ち"; prep "Prep 1分未満" (the "Prep" prefix is a template word, W11) | PASS |
| U-18 | kv th fill rgb(247,235,227) over 265 of 689px | no fill; axe contrast 0 | PASS |

Process note: while implementing U-7 an edit removed ~300
lines of admin.js (CSRF header, htmx in-flight bridge, poll
deferral, branch-switch confirm, KDS/board tabs, item sheet,
change-due readout). Caught in the diff self-review,
restored verbatim from HEAD, and every after-proof, the gate
and the suites were rerun on the restored file.

## Decisions (owner)

D-1 Session bill discounts missing from reports (MONEY). A
10% bill discount captured ¥1,071 on a ¥1,190 bill; the Day
report still shows "Sales from orders (after discounts)"
¥1,190, discounts ¥0, tax ¥88 (receipt ¥79); closing has the
same gap. report_repository.rs documents it ("not stored per
order and not apportioned"). Needs a money rule: apportion
per order line, or report session discounts as their own
line.
D-2 Dine-in counter lines take the item's registered rate
(8%) while the slip reads "Takeout"; "Tax for new lines" has
no default (CE-10 by design). Tax semantics.
D-3 Tender keypad 1000/10000 keys set the amount instead of
adding to it. Behaviour choice.
D-4 Fixture debris: 196 active staff fixture accounts (363
total) and 39 branches; the staff list has no pagination.
D-5 Every Hold leaves an empty held receipt (15 of 33 empty).
D-6 Status synonyms across pages: KDS/customer
Placed/Cooking vs board/dashboard Pending/Preparing
(DASH-03 asserts the latter). Copy decision.
D-7 Printing problems panel lists failed jobs from all days;
the chip counts today; 20 old rows push today's orders down.
D-8 Hard-coded English in JA beyond H1s (W11 class): Place
order, Billing, Sold out, flash messages, Dine-in, Prepaid,
Paying at register, confirm texts (incl. hx-confirm), keypad
aria-label, All statuses, payments method/status raw codes,
Name, Price (incl. tax), Prep, card captions.
D-9 External product names in code comments (~25 files and
migration 20261114000024): rule violation, separate scrub;
the migration must not be edited (checksum).
D-10 Tables sort lexically (Table-10 before Table-2).
D-11 Served orders still offer Cancel and Mark urgent
(can_cancel by design).
D-12 Staff-started billing shows "Bill requested".
D-13 Sessions open 35h+ and yesterday's staff calls never
expire.
D-14 Orders tab counts (All / In flight / Printing) count the
rendered page only (not reproduced beyond 20 orders).
D-15 cargo audit fails on two upstream advisories that
appeared after the last lock update: cookie
(RUSTSEC-2026-0594, fix >=0.18.3) and url
(RUSTSEC-2026-0592, fix >=2.5.9). Cargo.lock is untouched by
this work; the upgrade is a separate dependency change.

## Tooling added (gates)

- scripts/lint_templates.py, run first by scripts/check.sh:
  static guards for the classes this hunt found by hand —
  G1 inline confirm on an htmx form (U-1b), G2 template value
  inside an inline JS string (U-2), G3 hx-disabled-elt "find"
  with an external submit button (U-3), G4 a multi-placeholder
  catalogue string filled with String::replace (U-5). Proven:
  HEAD tree -> 12 findings (7 G1, 2 G2, 2 G3, 1 G4); this tree
  -> 0.
- tools/qa/usage_invariants.py: creates its output dir (gone
  after a reboot), writes a fresh JSONL per run (previous kept
  as .prev, counts no longer mix two sweeps), and ends with a
  verdict (SUMMARY / GATE PASS|FAIL, exit 1 on failure):
  overflow, duplicate ids, doubled selects, zero-size
  controls, page errors and axe label / select-name are
  gated; contrast and other axe rules reported. Proven on a
  synthetic bad record (FAIL, exit 1) and on this sweep (PASS).
- scripts/test_i18n.sh: I18N-11 looked for a Playwright venv
  in /tmp (wiped by a reboot -> false NG); it now uses the
  documented rig (~/tools/vp-venv + ~/tools/chromelibs) and
  keeps /tmp as a fallback. 11/11.

## Verification (final tree)

- check.sh: lint 0 findings, fmt, clippy -D warnings, 123
  unit tests, docs: pass. cargo audit: FAIL on D-15 only.
- Usage gate: 360/360 records, 0 violations; axe label 0,
  select-name 0; color-contrast 88 (counter-entry 80: POS
  category tiles + two sold-out showcase items; kitchen 8:
  empty-column text — styles this work does not touch;
  billing 9-11 -> 0 via U-15); link-in-text-block 90 -> 50;
  empty-table-header 102. Console: 16 = register pages 403
  for this admin account (RBAC, unchanged).
- Suites (standalone): dashboard 52, rbac 136, register 27,
  billing 42, reskin 45, tamper 101, i18n 11, branches 37,
  dine_in 57, takeout 37, kitchen 22, menu 37/37.
  Two first runs failed on state left by the preceding run
  (dashboard 38/52 right after the gate sweep; kitchen 20/22
  right after takeout, K-09 greps KDS line order); each was
  proven by stash: HEAD 52/52 and 22/22, this tree rerun
  52/52 and 22/22.
- Restart via restart_app; :3200 200. EC :3000 / hiroba :3100
  were not running since the machine rebooted (not touched).
- Cleanup: manager fixture 961 deactivated via the UI;
  cleanup_fixtures.sh run; showcase branch 1: 43 items, 43
  with photos, 9 categories, 18 tables, shop TIMuRu; admin
  language en.
