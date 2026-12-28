# Workbook — UX Wave 1 (quick wins)

| | |
|---|---|
| **Purpose** | Build the 14 Wave 1 quick wins of `docs/UX_IMPROVEMENT_PROPOSAL.md` (§11), as now written into the spec and the page specs |
| **Scope** | Only what the cross-check (§3) found **not done** or **partly done** after spec-alignment Phase 7 |
| **Opened** | 2026-12-07 |
| **Baseline** | HEAD `f7c7d20` (spec-alignment Phase 7, committed; owner review of Phase 7 still pending) |
| **Approval** | Proposal Q1–Q7 approved by the owner 2026-12-06, all as recommended (decision record in the programme files; spec §17) |
| **Specs** | `RESTAURANT_ORDER_SPEC.md` §5.2, §7.4, §7.5, §9, §17 · `docs/pages/README.md` §1.2 P6, §1.4 · `customer-dine-in.md` C-05…C-09 · `customer-takeout.md` C-14 · `staff-orders.md` S-05…S-07 · `staff-counter.md` S-08 · `staff-billing.md` S-12 · `staff-settings.md` S-40 |
| **Money** | **No Wave 1 item changes a money, tax or permission rule.** C2, G4 and G6 only display amounts the server already computes and records. If a build step seems to need a money change, it stops and goes to the owner |
| **Status** | Owner answered UQ-1…UQ-6 on 2026-12-07, all as recommended (§1). Batch A committed (7f5ebf9), Batch B committed (3e90f16), Batch C committed (944907c, with the browser-proof fixes after it; §12.7–12.9). Wave 1 is built |

---

## Contents

1. [Owner questions](#1-owner-questions)
2. [How this workbook runs](#2-how-this-workbook-runs)
3. [Cross-check against Phase 7](#3-cross-check-against-phase-7)
4. [Pre-flight (every batch)](#4-pre-flight-every-batch)
5. [Batch A — shared patterns and the board](#5-batch-a--shared-patterns-and-the-board)
6. [Batch B — guests](#6-batch-b--guests)
7. [Batch C — kitchen display and printers](#7-batch-c--kitchen-display-and-printers)
8. [Task measures (proposal §12)](#8-task-measures-proposal-12)
9. [Suite plan](#9-suite-plan)
10. [Browser proof](#10-browser-proof)
11. [Found during the cross-check](#11-found-during-the-cross-check)
12. [Outcome record](#12-outcome-record)

---

## 1. Owner questions

The specs leave these genuinely open. Nothing that depends
on an open question is built until it is answered. Each
recommendation is a suggestion only.

| # | Item | Question | Options | Recommended |
|---|---|---|---|---|
| UQ-1 | G1 | The proposal's banner says "You've asked for the bill". The bill also freezes when **staff** start billing (DV-13), when the guest asked for nothing, and the menu also shows the frozen state once the session is closed. Which wording? | (a) Three texts by who froze it and the state (C-05 table: guest request / staff start / closed), from data the session already holds. (b) One neutral text for all: "Your bill is being prepared. Please ask staff if you'd like to add more." / 「お会計の準備を進めています。追加のご注文はスタッフにお声がけください。」 | (a): the guest never reads something untrue |
| UQ-2 | K8, K2 | The proposal fixes Placed = marigold and Cancelled = maroon outline. The theme file (`docs/themes/theme-marigold.css`) defines `--chip-placed-*` as sand and `--chip-cancelled-*` as grey-rose, and notes that cancelled is deliberately not maroon so it doesn't read as the brand colour. The dark kitchen theme also needs new colour values. CLAUDE.md: improve within the theme, never replace it unasked. May the theme file change? | (a) Change the two chip tokens as README §1.4 lists (placed: cream fill + 2px `--gold` border; cancelled: no fill, `--primary` border and text: an outline, so it stays distinct from the filled brand buttons), and add a kitchen-dark block: page `#1C1215`, card `--ink` `#2A1A1E`, rule `#4A3439`, text `--on-primary` `#FFF7E8`, accent `--gold`, late-age red `#FF7A66` (every pair checked to WCAG AA in UW1-29 and UW1-43). (b) Keep the theme's chip tokens unchanged (placed sand, cancelled grey-rose); build only cooking, ready and served as specified. Dark theme from existing tokens only | (a): it is what Q1 approved, and the outline keeps the theme's distinctness intent |
| UQ-3 | G4 | If another phone changes the cart while the review sheet is open, should **Send order** be refused ("Your table changed the cart. Please check it and send again.")? This adds a new refusal to the guest placement (a product rule, spec §5.2 step 3) | (a) Yes: the sheet carries the cart signature (UX-G5); a mismatch places nothing and re-renders the cart. (b) No: Send order places whatever the cart holds at that moment, as today | (a): it is the purpose the proposal gives for G4 |
| UQ-4 | M3 | A test print needs a print job of a new kind, `test`. The job-kind check allows only kitchen, receipt, reprint, refund, drawer and report, so **one migration** is needed (it widens the check; no new table or column). The proposal listed Wave 1 as needing no new data. Also: how is a test job handled? | (a) Migration + kind `test`; one attempt, no retry schedule; never counted as a printing problem (board, dashboard alert, Printing tab); audited `print.test`. (b) Migration + kind `test`, retried and listed like any job. (c) No migration: TCP stations only, sent directly without a job; CloudPRNT stations get no test print | (a): the result belongs on the Printers page, and a test failure must not raise an alarm on the floor |
| UQ-5 | K1 | "Off by default per device" — does the toggle switch the **flash** off too, or only the sound? | (a) Sound only; the flash is always on (silent, harmless). (b) One toggle for both | (a) |
| UQ-6 | K4 | The proposal's table moves only **Reject** into the ⋯ menu; its sketch shows **Urgent** there too. Also, a whole-header button makes an accidental Start cooking more likely, and the status machine has no way back from Cooking (spec §6.2). | (a) Urgent and Reject both in ⋯ as sketched; no undo (adding one would change the status machine and is not Wave 1). (b) Only Reject in ⋯; Urgent stays as a visible button. Either way, no undo | (a); watch for accidental bumps in the shift simulation and raise an undo separately if they occur |

**Owner answers (2026-12-07).** All six answered as
recommended; these are now the contract.

| # | Answer | Applies in |
|---|---|---|
| UQ-1 | (a) Three frozen texts by who froze it and the state (guest request / staff start / closed) | Batch B (G1) |
| UQ-2 | (a) The theme file may change. Placed = cream fill (`--surface`) + 2px `--gold` border, `--ink` text; Cancelled = no fill, `--primary` border and text. The kitchen-dark block is approved; it lands with K2 in Batch C, not in Batch A | Batch A (K8 chips), Batch C (K2 dark) |
| UQ-3 | (a) The G4 review sheet carries the cart signature; a mismatch places nothing and re-renders the cart | Batch B (G4) |
| UQ-4 | (a) One migration for the `test` job kind; one attempt, no retry; never counted as a printing problem; audited `print.test` | Batch C (M3) |
| UQ-5 | (a) The K1 toggle silences the sound only; the flash is always on | Batch C (K1) |
| UQ-6 | (a) Urgent and Reject both move into the ⋯ menu; no undo | Batch C (K4) |

---

## 2. How this workbook runs

| Rule | Detail |
|---|---|
| Specs first | Done: every item below is written into the spec or a page spec. A conflict found while building goes back to the spec before the code |
| Three batches | A, B and C (§5–7) are each built, verified, presented, and committed only after the owner approves. Batches are not combined |
| Order | **A** first: the confirm sheet, status chips and change card are shared patterns the other batches reuse. **B** next. **C** last, because M3 depends on UQ-4 and is the only item that may need a migration |
| Check IDs | `UW1-nn`. Each goes into the named suite, the lint, or the browser proof (§9, §10) |
| Strings | Every new string goes into the catalogues (`staff_text.rs`, `customer_text.rs`) in EN and JA with the exact wording in the page specs. At most one `{}` per string (lint G4). No hard-coded text in templates or JavaScript |
| Submit buttons | Every new button that submits disables in flight (P2) |
| Device choices | K1 and K2 settings are stored in the browser only (spec §7.4). No new column, no new account setting |
| Suite counts | A changed count is recorded in §12 and in CLAUDE.md |
| Showcase data | After every battery: `scripts/cleanup_fixtures.sh`, then branch 1 has 43 items, 9 categories, 18 tables, shop TIMuRu; account 1 `super_admin` with lang `en` |

**Build order**

| Batch | Items | Risk | Migration |
|---|---|---|---|
| A | X2, K8, C2, C7, K7 | Low–medium: X2 touches every confirmation | No |
| B | G1, G6, G7, G5, G4 | Low–medium: G5 adds a poll; G4 may add a refusal (UQ-3) | No |
| C | K2, K4, K1, M3 | Low (K) · medium (M3) | M3 only, if UQ-4 (a) or (b) |

---

## 3. Cross-check against Phase 7

Checked against the code at `f7c7d20` on 2026-12-07. The
verdict decides the scope: **done** items are not rebuilt;
**partial** items build only the remainder.

| Item | Overlap | Verdict | Evidence | Remaining scope |
|---|---|---|---|---|
| G1 Frozen-bill menu banner | PD-1 | **Partial** | `views/customer/pages/menu.html:5-6` renders a `.menu-frozen` notice and `parts/menu_card.html:4` renders no add control while frozen (`dine_in.rs:444`). But the notice is the generic refusal text "The bill is being processed, so new orders can't be added." (`customer_text.rs:501-503`), with no title, guidance or bill link; and `pages/item.html:30` still renders the add form while frozen (refused only after the tap) | Shared banner with title, guidance and bill link (UQ-1 wording) on C-05, C-06, C-07; no add form on C-06 |
| G4 Review before sending | — | **Not done** | `parts/cart_lines.html:48-50`: Place order is a plain form post with no summary step | All |
| G5 Shared-cart toast + cart bar refresh | — | **Not done** | No poll on C-05 or C-07: the only timed refresh in `assets/js/app.js:337-370` is the `data-page-refresh` marker (orders, bill, takeout status). The cart bar (`parts/cart_bar.html`) updates only from this phone's own actions | All |
| G6 Bill hand-off card | — | **Partial** | `parts/bill_body.html:63-69` shows "Please pay at the register: ¥…" as a normal-size line; no table label; the note still offers paying by phone (`customer_text.rs:290`, 383; a DV-18 leftover) | The large card with table and amount; the corrected note |
| G7 Takeout ready signal | — | **Not done** | `parts/status_result.html:1-16` shows the status as plain text; the 30 s refresh exists (`app.js:337-370`) but there is no ready state and no vibration | All |
| K1 KDS/service sound + flash | — | **Not done** | No audio, sound toggle or flash in `kitchen.html`, `service.html` or `admin.js` | All |
| K2 Dark theme, +20% text, boxed allergy rows, bold quantity | — | **Partial** | Bold quantity before the name is built (`kds_card.html:11`, `.kds-qty { font-weight: 800 }` `admin.css:3125-3126`). No dark theme; line text is 19px (`admin.css:3119`) and notes 15px; the note is a plain coloured span with no box or ⚠ (`kds_card.html:13`, `admin.css:3134-3139`) | Dark theme, +20% text, boxed note rows |
| K4 Whole-header bump targets, Reject in ⋯ | — | **Not done** | `kds_card.html:2-7`: the header is plain text; Start/Mark ready is a separate 44px button (`admin.css:3151-3154`); Reject is a `details` under the card | All |
| K7 Today's print failures banner + Reprint all | DV-9 | **Partial** | DV-9 built: unresolved-only, today's first (`print_job_repository.rs` `UNRESOLVED_FAILED`, `list_failed`), reprint clears, dismiss with reason; dashboard alert counts unresolved only. Missing: no red banner (a plain `admin-section`, `orders_board.html:18-35`), no "Earlier (n)" collapse, no Reprint all; the heading "Printing problems" and column labels are hard-coded English (`orders_board.html:20, 23`) | Banner, Earlier collapse, Reprint all, catalogued labels |
| K8 One status vocabulary + fixed colours | DV-7 | **Partial** | Words done: one staff set via `StaffText::status_word` (`staff_text.rs:1950-1965`), used by board, dashboard and KDS. Colours not done: only served/picked up and cancelled get a class (`orders.rs:371-375`, `dashboard.rs:417-421`); placed, cooking and ready have none. The theme's `--chip-*` tokens are not used anywhere in `views/assets/css/` | Colour classes on every status chip; KDS and service bars (UQ-2) |
| C2 Change card for 5 s | — | **Partial** | After a cash payment S-12 shows the change in the page hero (`bill_body.html:11-14`); S-08 Pay now shows a one-line notice "Paid {} · change {}" (`counter_entry.rs:529`). No full-width card, no 5 s behaviour, nothing on the S-05/S-07 pickup | The shared change card on all four cash points |
| C7 Clear wording; Hold disabled with reason | DV-19, DV-10 | **Partial** | Wording done: Pay at pickup / Pay now (`staff_text.rs:1645-1646`, DV-19, Phase 4) and the action bar's Place order (Phase 7). DV-10 done server-side: an empty Hold is refused with `counter_hold_empty` (SA-10-01). But Hold is **hidden** on an empty slip (`pos_actionbar.html:5-7`), not disabled with the reason shown | Hold shown disabled with the reason |
| M3 Per-station test print | — | **Not done** | No route or button; the job-kind check (migration `20261114000026_refunds.sql:49`) has no `test` kind | All (UQ-4) |
| X2 One styled bilingual confirm | PD-16 | **Partial** | PD-16 built one pattern: the question comes from the catalogue via `data-confirm` / `hx-confirm` (15 sites, all EN+JA). But every one still opens a browser `confirm()` box: `admin.js:173` and `:190`, and htmx's built-in confirm for `hx-confirm`. Six messages are still hard-coded English in JavaScript (`admin.js:120` log out, `:129` price change, `:138` staff deactivate, `:150` record payment, `:1353` branch switch, `:1571` category delete). S-08 Delete slip and Delete selected have no confirm, although S-08 requires one | The confirm sheet for every site; the six strings catalogued; S-08's two confirms |

**Summary:** 0 done · 8 partial (G1, G6, K2, K7, K8, C2, C7,
X2) · 6 not done (G4, G5, G7, K1, K4, M3). Every item stays
in scope, each limited to its remainder.

---

## 4. Pre-flight (every batch)

| Step | Detail |
|---|---|
| 1 | `git status` clean apart from the known `.serena` deletions and the untracked `.claude/` folder (not ours; never staged) |
| 2 | `. ~/.cargo/env`, `scripts/check.sh` green on the baseline |
| 3 | Batch C with UQ-4 (a) or (b) only: `scripts/backup_db.sh` before the migration, proven by a scratch restore; then `touch app/src/lib.rs` |
| 4 | Restart only with `scripts/lib.sh` `restart_app`; poll healthz. Never a broad kill; :3000 and :3100 untouched |
| 5 | Log in once per suite through the lib helpers (cookie jar); never hand-probe login |

---

## 5. Batch A — shared patterns and the board

### 5.1 UX-X2 One confirm sheet

**Current state.** See §3. 15 catalogued questions plus 6
English ones, all shown in browser boxes; S-08's two confirms
missing.

**Design.** README §1.4 *Confirm sheet*: a native modal
`dialog` with title, consequence, **Go back** / **戻る** (left,
focused) and the action's own verb (maroon if destructive).
One handler serves plain forms (`data-confirm`) and htmx
forms (`hx-confirm`, intercepted at `htmx:confirm`). The
consequence and action label travel with the form as
`data-confirm-detail`, `data-confirm-action` and
`data-confirm-tone="danger"`. Every string is in the
README §1.4 table (21 confirmations), including the split
of today's combined strings. The six JavaScript messages
move to catalogue strings passed through data attributes.
A new lint rule fails on any `confirm(` call.

| ID | Expected result | Where |
|---|---|---|
| UW1-59 | `lint_templates.py` reports 0 for the new rule; the shipped `admin.js` and `app.js` contain no `confirm(` call | check.sh (lint) |
| UW1-60 | S-12 Void bill and Remove order render the sheet attributes with the catalogue title, consequence and action label, in EN and in JA | billing |
| UW1-61 | Go back (and Esc) sends nothing: no void, no cancel, no delete is recorded; the action button sends exactly one request | browser |
| UW1-62 | S-08 Delete slip and Delete selected carry the confirm attributes; a confirmed delete-slip removes the cart, Go back leaves it | counter_entry + browser |
| UW1-63 | Every confirmation in the README §1.4 table has a non-empty JA title and action label that differs from the EN one | i18n |
| UW1-64 | Focus lands on Go back when the sheet opens and returns to the opening button when it closes; Tab stays inside the sheet | browser |
| UW1-65 | Branch switch with a slip open shows "Switch to {branch}?" with the slip's branch in the consequence (JA: 「{branch}に切り替えますか？」) | browser |
| UW1-66 | Item price change shows the new price in the title and the old one in the consequence; no sheet when the price is unchanged | browser |

### 5.2 UX-K8 Status colours

**Current state.** Words done (DV-7). Colours: only
served/picked up and cancelled have classes.

**Design.** README §1.4 *Status chips*. Every staff status
badge gets `status-{status}` for all eight statuses; the
colours come from the theme tokens (UQ-2 decides placed and
cancelled). The S-06 columns and S-07 sections get a 6px
left bar in the matching chip colour.

| ID | Expected result | Where |
|---|---|---|
| UW1-40 | Board rows: a placed order's badge has `status-placed`, cooking `status-cooking`, ready `status-ready`, served `status-served`, cancelled `status-cancelled` | kitchen (the suite that drives the board) |
| UW1-41 | Dashboard recent orders use the same classes | dashboard |
| UW1-42 | KDS column headings and S-07 section headings carry the bar class | kitchen |
| UW1-43 | Every chip's text/fill pair is ≥ 4.5:1 (cancelled outline: text on page background) in light and in the KDS dark theme | browser (computed styles) |

### 5.3 UX-C2 Change card

**Current state.** S-12 shows change in the hero; S-08 a
notice line; S-05/S-07 pickup nothing beyond the live
readout.

**Design.** README §1.4 *Change card*. The server renders
the card (`data-change-card`) from the **recorded**
payment's change, tendered and amount, only after a
successful cash payment; a small script removes it after
5 s or on tap/Esc. No calculation in the browser.

| ID | Expected result | Where |
|---|---|---|
| UW1-44 | S-12 cash ¥3,000 on ¥2,754 → the response holds the change card with ¥246 and "Tendered ¥3,000 · Paid ¥2,754" | billing |
| UW1-45 | S-12 card payment → no change card | billing |
| UW1-46 | S-08 Pay now cash ¥3,000 on ¥2,500 → the change card with ¥500 | counter_entry |
| UW1-47 | S-05 and S-07 cash Picked up ¥3,000 on ¥2,500 → the change card with ¥500 | kitchen |
| UW1-48 | Exact tender → the card says "No change" / 「お釣りなし」; in the browser it closes after 5 s, and at once on tap | billing + browser |

### 5.4 UX-C7 Hold disabled with the reason

**Current state.** Wording done; Hold hidden on an empty
slip.

**Design.** S-08 *Button wording and Hold*: on a takeout
slip Hold is always rendered; empty → `disabled` plus the
reason line "Add an item to hold this receipt." /
「商品を追加すると保留できます。」 linked by `aria-describedby`.

| ID | Expected result | Where |
|---|---|---|
| UW1-49 | Empty takeout slip: Hold rendered `disabled` with the reason, EN and JA | counter_entry |
| UW1-50 | After one line: Hold enabled, no reason line | counter_entry |
| UW1-51 | A crafted Hold post on an empty slip is still refused (SA-10-01 kept) | counter_entry |

### 5.5 UX-K7 Today's print failures first

**Current state.** DV-9 built; no banner, no Earlier, no
Reprint all; English labels.

**Design.** S-05 *Printing problems, today first*. New
route `POST /admin/print-jobs/reprint-today` (board keys):
in one transaction, one reprint per unresolved failed job
from today (JST), each `reprint_of` the original and audited
as a single reprint is; flash "{n} reprints queued" /
「{n}件を再印刷に回しました」. Banner and Earlier labels from the
catalogue.

| ID | Expected result | Where |
|---|---|---|
| UW1-34 | A failed job from today → the board shows the banner "⚠ 1 print job failed today" with Reprint all | printing |
| UW1-35 | A failed job from yesterday only → no banner; the job is under "Earlier (1)" | printing |
| UW1-36 | Two of today's failures → Reprint all creates exactly two reprint jobs, each linked to its original, and two audit rows; the banner is gone on the next render | printing |
| UW1-37 | Reprint all leaves yesterday's failure untouched (still under Earlier) | printing |
| UW1-38 | From Home at 390 and 1440: Orders tile, then Reprint all = 2 taps (measure §8) | browser |
| UW1-39 | In JA the banner, Earlier, column labels and buttons are Japanese | i18n |

---

## 6. Batch B — guests

### 6.1 UX-G1 Frozen-bill banner

**Current state.** Menu notice and no add buttons (PD-1);
generic text; C-06 still renders its form.

**Design.** C-05 *Frozen banner*: one shared part used by
C-05, C-06 and C-07; wording per UQ-1; **View bill** link
except on C-09. C-06 renders no options, quantity, note or
Add while frozen.

| ID | Expected result | Where |
|---|---|---|
| UW1-01 | Guest requests the bill → C-05 shows "You've asked for the bill" + guidance + a link to /bill; no add control | dine_in |
| UW1-02 | Staff start billing (DV-13) → C-05 shows "Your bill is being prepared" (per UQ-1) | dine_in |
| UW1-03 | Frozen → C-06 shows the banner and no add form; a crafted add post is refused | dine_in |
| UW1-04 | Frozen → C-07 shows the same banner (replacing today's plain notice) | dine_in |
| UW1-05 | Closed session → the closed text (if UQ-1 (a)) | dine_in |
| UW1-06 | Every banner text in JA mode is the JA string | i18n |

### 6.2 UX-G6 Bill hand-off card

**Current state.** A normal-size line; no table label; the
note offers phone payment (DV-18 leftover).

**Design.** C-09 *Hand-off card*.

| ID | Expected result | Where |
|---|---|---|
| UW1-14 | After Pay at the register: the card shows "Show this screen to the cashier", the table label and the remaining amount | dine_in |
| UW1-15 | No text on C-09 mentions paying by phone (EN and JA) | dine_in |

### 6.3 UX-G7 Takeout ready signal

**Current state.** Plain status text; 30 s refresh.

**Design.** C-14 *Ready state*. The result block carries
`data-status` and the order id; the marigold card renders
server-side for `ready`; the vibration is client-side, on
the transition only, once per order per browser session.

| ID | Expected result | Where |
|---|---|---|
| UW1-16 | A ready order's lookup → the marigold card with "Ready for pickup", the pickup number and the guidance | takeout |
| UW1-17 | The same in JA: 「できあがりました」 and 「カウンターでこの受け取り番号をお見せください。」 | takeout + i18n |
| UW1-18 | Page open on a cooking order; staff mark it ready → within 30 s the card appears and `navigator.vibrate` is called once with [200, 100, 200] | browser (stubbed `vibrate`) |
| UW1-19 | Reload with the order already ready → card shown, `vibrate` not called | browser |

### 6.4 UX-G5 Shared-cart awareness

**Current state.** No poll on the menu or cart.

**Design.** C-05 *Shared-cart refresh*. New read-only route
`GET /cart/summary` (table-session bound like `/cart`)
returning the cart bar and the signature (line count, total
quantity, highest line id, newest `updated_at`), all derived
from `cart_lines`. Every cart-changing response also returns
the signature, so a phone never toasts its own change.
15 s, paused while hidden or frozen, silent on failure.

| ID | Expected result | Where |
|---|---|---|
| UW1-11 | `/cart/summary` returns the count, total and signature; without a table session it is refused like `/cart`; it writes nothing | dine_in |
| UW1-12 | Phone B adds an item → phone A's next summary differs; in the browser, phone A shows the toast and the new cart bar within 15 s | dine_in + browser |
| UW1-13 | Phone A adds an item itself → no "updated" toast on A | browser |

### 6.5 UX-G4 Review before sending

**Current state.** Plain post.

**Design.** C-07 *Review sheet*, with the strings there.
The sheet is rendered server-side inside the cart part (so
lines and total are the server's), opened by Place order;
without JavaScript the form posts as today. UQ-3 decides the
signature check.

| ID | Expected result | Where |
|---|---|---|
| UW1-07 | The cart part holds the sheet with "Send 3 items to the kitchen?" (or the n = 1 form), the lines and the cart total | dine_in |
| UW1-08 | Back to cart / Esc → no order is created | browser |
| UW1-09 | Send order → one order; a double tap still makes one (C07-A1 kept) | dine_in + browser |
| UW1-10 | (UQ-3 (a) only) a post whose signature no longer matches → no order, the cart re-rendered with the message | dine_in |

---

## 7. Batch C — kitchen display and printers

### 7.1 UX-K2 Kitchen display legibility

**Current state.** Bold quantity done; nothing else.

**Design.** S-06 *Kitchen display legibility*; spec §7.4.
Dark theme: a `kds-dark` class on `body` set from
`localStorage` before first paint (no flash of the light
theme). Token values per UQ-2.

| ID | Expected result | Where |
|---|---|---|
| UW1-26 | Line name 23px, options and note 18px (computed), in both themes | browser |
| UW1-27 | A line with a note renders a boxed ⚠ row (`kds-note-box`) | kitchen |
| UW1-28 | Dark on, reload → still dark; the same account on a second browser context → light | browser |
| UW1-29 | Dark theme: text, accent and age colours each ≥ 4.5:1 against their background | browser (computed) |

### 7.2 UX-K4 Bigger bump targets

**Current state.** Plain header; separate 44px buttons;
Reject in `details`.

**Design.** S-06 *Bigger bump targets*; UQ-6 decides where
Urgent sits.

| ID | Expected result | Where |
|---|---|---|
| UW1-30 | A placed card's header is a single submit button to `advance` with `to=cooking`, ≥ 64px high (computed) | kitchen + browser |
| UW1-31 | A takeout cooking card's header button marks it ready | kitchen |
| UW1-32 | Ready cards have no header button (dine-in cooking had none either until 2026-12-28, see UW1-67) | kitchen |
| UW1-33 | Reject is reached through ⋯ and still needs a reason (S06-A3 kept) | kitchen + browser |

#### Dine-in Mark ready (added 2026-12-28)

A dine-in order gains an optional `ready` step: cooking →
ready is the kitchen's, ready → served is the service area's.
Cooking → served stays legal, so an order the kitchen never
marked is not stuck. Takeout is unchanged. No migration (the
status CHECK already allows `ready` for either kind).

| ID | Expected result | Where |
|---|---|---|
| UW1-67 | A dine-in order goes placed → cooking → ready from the kitchen screen alone: the cooking header is "✓ Mark ready", each move writes one event naming the kitchen account | kitchen |
| UW1-68 | The ready dine-in card sits in the Ready column and its count, has no header button, shows "With service" and never "Ready for pickup" | kitchen + browser |
| UW1-69 | The service view keeps a ready dine-in order in its table's card with Mark served, and never in Ready for pickup; serving it writes ready → served naming the server. The kitchen account is refused that move | kitchen |
| UW1-70 | A dine-in order straight from cooking is still served from the service view (cooking → served) | kitchen |
| UW1-71 | Takeout unchanged: cooking → ready → picked_up; cooking → served and ready → served refused; the ready card still says "Ready for pickup" | kitchen |
| UW1-72 | The guest's order page and bill show a ready dine-in order as "Cooking" / 「調理中」 until it is served, with the three-step progress on Cooking; never "Ready for pickup" | kitchen + browser |

#### Leftovers and the ready alert (added 2026-12-28)

A dine-in order still open after the day start can be
finished from the KDS leftovers strip: **Mark served** from
placed, cooking or ready. Only the strip shows these orders,
so any account that can open the board may do it. Today's
orders keep the normal steps and areas. The service view tells a
ready dine-in order from a cooking one and alerts on it.
No migration, no payment change.

| ID | Expected result | Where |
|---|---|---|
| UW1-73 | A dine-in leftover in placed, cooking or ready has a Mark served button; the kitchen account's tap moves it to served with one event naming that account, and the card leaves the strip | kitchen |
| UW1-74 | Today's dine-in orders have no such button, and placed → served is refused for them, also for an account with every permission | kitchen |
| UW1-75 | A takeout leftover has no Mark served button and served is refused | kitchen |
| UW1-76 | Marking a leftover on a paid bill served changes neither the order total nor the payment rows | kitchen |
| UW1-77 | The open leftovers strip stays open after a tap and across refreshes, and does not hold the board's refresh | browser |
| UW1-78 | On the service view a ready dine-in order shows the "Ready to serve" / 「提供準備完了」 chip and carries an alert id; a cooking one has neither | kitchen + browser |
| UW1-79 | When the kitchen marks a dine-in order ready, the open service view flashes that row with the New tag and raises one alert (chime when sound is on); it does not repeat on the next refresh | browser |
| UW1-80 | Under a later day start, last night's dine-in order placed after that start is still today's: no Mark served button, and the kitchen account's placed → served is refused with no event | kitchen |
| UW1-81 | When the day start cannot be read, nothing is closed as a leftover: the tap answers with an error and the order keeps its status and events. Once it can be read again, a real leftover closes as in UW1-73 | unit test + scratch database |

### 7.3 UX-K1 Alert sound and flash

**Current state.** None.

**Design.** S-06 and S-07 *Alert sound and flash*; spec
§7.4–7.5. Client-side: the KDS and service parts expose the
ids in Placed / open calls / ready-for-pickup as data
attributes; the script compares them with the ids it has
seen since the page opened. The chime is made with Web Audio.
Each alert also dispatches a `timuru:alert` event, so the
browser proof can timestamp it.

| ID | Expected result | Where |
|---|---|---|
| UW1-20 | First visit: the KDS top bar shows "🔕 Sound off" with `aria-pressed="false"` (JA 「🔕 音オフ」) | kitchen + browser |
| UW1-21 | Sound on; a guest places an order → `timuru:alert` fires and the card flashes within 10 s | browser (measure §8) |
| UW1-22 | Opening the KDS with orders already placed → no alert | browser |
| UW1-23 | A leftover from an earlier day never alerts | browser |
| UW1-24 | Sound on, reload → still on (or the "Tap to allow sound" state where the browser blocks audio); another browser context → off | browser |
| UW1-25 | S-07 with sound on: a new staff call and a takeout order marked ready each alert within 30 s; with sound off, no chime | browser |

### 7.4 UX-M3 Test print (after UQ-4)

**Current state.** None; no `test` kind.

**Design.** S-40 *Test print*; spec §9. Per UQ-4 (a): a
migration widening `print_jobs_kind_check` with `test`;
`POST /admin/printers/test` (`settings`), `GET
/admin/printers/test/{id}` for the inline state; the worker
makes one attempt for `test`; `UNRESOLVED_FAILED`, the
board's in-flight list and the Printing tab exclude
`kind='test'`.

| ID | Expected result | Where |
|---|---|---|
| UW1-52 | TCP station, fake printer on :9100 → the captured paper holds テスト印刷, the station and the branch name | printer_settings |
| UW1-53 | The state route then reports printed; the page line reads "✓ Printed at {time}" | printer_settings + browser |
| UW1-54 | Nothing listening → state failed after one attempt; the line shows the error, or "No answer…" after 60 s | printer_settings |
| UW1-55 | The failed test job is absent from Printing problems, the dashboard print alert and the Printing tab count | printer_settings |
| UW1-56 | CloudPRNT station: `cloudprnt_sim.py` collects the job; state printed | printer_settings |
| UW1-57 | An account without `settings` → 403 on the test post | rbac |
| UW1-58 | The audit row `print.test` names the station; no credential appears in it | printer_settings |

---

## 8. Task measures (proposal §12)

Recorded before and after the build on the showcase data
(branch 1), by the browser rig with timestamps and tap
counts, plus one stopwatch run by hand.

| Measure | Target | Before (today) | How it is measured |
|---|---|---|---|
| A new kitchen ticket is noticed | ≤ 10 s, by sound | Visual only; no sound exists. KDS refresh 5 s | KDS open at 1440 with sound on (one tap to enable). A second browser context, a guest at a showcase table, places 2 items. The rig records the order-placed response time and the `timuru:alert` time; target: the difference ≤ 10 s on 5 runs (expected ≤ 6 s with the 5 s poll). The hand run confirms the chime is audible |
| Today's failed print found and reprinted | ≤ 2 taps from Home | 2 taps to reach the Reprint of the first job (Orders tile, then Reprint), one more per extra job; no "today" signal | A fixture: 2 failed kitchen jobs dated today (station host pointed at a closed port, as `test_printing.sh` does) and 1 from yesterday. From Home at 390 and 1440: count taps to the point where both of today's jobs have a reprint queued. Target 2 (Orders tile, Reprint all). Fixtures removed afterwards |
| A printer is set up and confirmed with a test print | ≤ 2 min | Not possible in the app | `scripts/fake_printer.py` on :9100 stands in for the printer (and `cloudprnt_sim.py` for CloudPRNT). From Home: open Printers, set the kitchen station to TCP 127.0.0.1:9100, save, tap Test print, read "✓ Printed". Stopwatch by hand, plus the rig's timestamps. **Known limit:** no physical printer on the dev machine; a real-hardware run at the shop is recorded as a gap until done |

A measure that misses its target is recorded in §12 with
the reason (proposal §12).

---

## 9. Suite plan

Counts are the Phase 7 baseline (workbook spec-alignment
§12.5). Each suite runs standalone with its own log; never
piped through grep.

| Suite | Baseline | New checks | Batch |
|---|---|---|---|
| test_dine_in | 69 | UW1-01…05, 07, 09, 10 (UQ-3), 11, 12, 14, 15 | B |
| test_takeout | 39 | UW1-16, 17 | B |
| test_kitchen | 23 | UW1-20, 27, 30…33, 40, 42, 47 | A (40, 42, 47), C |
| test_printing | 23 | UW1-34…37 | A |
| test_dashboard | 60 | UW1-41 | A |
| test_billing | 53 | UW1-44, 45, 48, 60 | A |
| test_counter_entry | 25 | UW1-46, 49…51, 62 | A |
| test_printer_settings | 12 | UW1-52…56, 58 | C |
| test_rbac | 147 | UW1-57 | C |
| test_i18n | 21 | UW1-06, 17, 39, 63 | A, B |
| lint (check.sh) | 0 findings | UW1-59 (new rule) | A |

All other suites run unchanged on each batch (billing keeps
SA-18-07's status as recorded; menu keeps its 3 known
pre-existing failures).

---

## 10. Browser proof

Owed for every batch, with the Playwright rig
(`~/tools/vp-venv`, `LD_LIBRARY_PATH=~/tools/chromelibs`), at
**390, 768 and 1440**, in **EN and JA**, with no horizontal
scroll, and screenshots kept with the results.

| Batch | Screens and states |
|---|---|
| A | Confirm sheet on S-12 (Void), S-05 (Cancel order), S-08 (Delete slip), S-25 (Regenerate), shell (Log out, branch switch); status chips on S-05, S-30, S-06, S-07; change card on S-12, S-08, S-07; Hold disabled on S-08; printing banner and Earlier on S-05; UW1-38, 43, 48, 61, 64–66 |
| B | C-05, C-06, C-07 frozen (guest and staff start); C-07 review sheet (open, n = 1, n = 3); C-05 toast after another phone's add; C-09 hand-off card; C-14 ready card; UW1-08, 09, 12, 13, 18, 19 |
| C | S-06 light and dark, with a long note, urgent card, ⋯ open, sound off / on / tap-to-allow; S-07 sound toggle; S-40 test print states (sending, printed, failed); UW1-21…26, 28, 29, 53 |

Kitchen screens are also checked in landscape at 1024 × 768
(a wall tablet), in addition to the three standard widths.

---

## 11. Found during the cross-check

Recorded for the owner; outside Wave 1 unless noted.

| # | Finding | Handling |
|---|---|---|
| F-1 | C-09's register note still says "You can still pay by phone instead if you prefer." / 「スマホでのお支払いに切り替えることもできます。」 (`customer_text.rs:290`, 383): a DV-18 leftover | Fixed by G6 (the new note), UW1-15 |
| F-2 | S-08 requires a confirmation for Delete slip and Delete selected; neither has one | Supplied by X2, UW1-62 |
| F-3 | S-05 "Printing problems" heading and column labels, and S-08 "Delete selected", are hard-coded English (DV-16 remainder) | The board labels are catalogued by K7; "Delete selected" by X2. The wider sweep stays with UX-X1 (Wave 3) |
| F-4 | The S-06 spec said "refreshes every 10 s"; the build polls every 5 s | Spec note added (either meets the spec); no change |
| F-5 | The decision record for Q1–Q7 is in the programme files on the agent VM, which this machine cannot read; this workbook relies on the owner's statement of 2026-12-06 | Recorded in spec §17 |

---

## 12. Outcome record

| Batch | Built | Suites | Browser proof | Measures | Committed |
|---|---|---|---|---|---|
| A | 2026-12-07 (X2, K8, C2, C7, K7) | All green; see §12.1 | 390/768/1440 × EN/JA, §12.2 | K7: 2 taps at 390 and 1440 (target 2) | 7f5ebf9 |
| B | 2026-12-07 (G1, G6, G7, G5, G4) | All green; see §12.4 | 390/768/1440 × EN/JA, §12.5 | — | 3e90f16 |
| C | 2026-12-12 (K2, K4, K1, M3) | All green; see §12.7 | 390/768/1024×768/1440 × EN/JA × light/dark, §12.8 | K1: max 3.8 s over 5 runs (target 10 s). M3: 5.1 s by the rig (target 2 min; hand and real-printer runs owed) | 944907c + browser-proof fixes |

### 12.1 Batch A — per item

| Item | Result | Checks |
|---|---|---|
| UX-X2 confirm sheet | Built. One `<dialog>` sheet in the staff layout (title, consequence, Go back + action; destructive action in maroon). Every `data-confirm` / `hx-confirm` site and admin.js's own calls go through it; htmx's built-in confirm is intercepted (`htmx:confirm`). The six admin.js strings (log out, price change, staff deactivate, record payment, branch switch, category delete) are catalogued EN+JA. S-08 Delete slip and Delete selected now confirm. Lint rule G6 forbids `confirm(` in own JS and templates | UW1-59 (lint, 0 findings), 60 (billing), 61, 64, 65, 66 (browser), 62 (counter_entry + browser), 63 (i18n) — all pass |
| UX-K8 status colours | Built. `status_class()` gives every status its own chip class on the board, dashboard, analytics recent orders, and the dashboard count chips; KDS columns and S-07 sections carry a status bar. Theme file and served CSS changed together per UQ-2 (a): placed = cream fill + 2px gold border, cancelled = no fill, maroon border and text. Words untouched (DV-7) | UW1-40, 42 (kitchen), 41 (dashboard), 43 (browser, light: placed 16.1:1, cooking 6.8:1, ready 6.3:1, served/picked up 5.6:1, cancelled/voided 9.2:1). **UW1-43 dark half deferred to Batch C** — the KDS dark block lands with K2 there |
| UX-C2 change card | Built. One shared card (`staff/parts/change_card.html`), display only, from the recorded payment row (tendered, change). S-12, S-05/S-07 pickup and S-08 Pay now send it out of band into `#change-card-slot`; S-08's full page also renders it after the redirect. Closes after 5 s, on tap, or Esc | UW1-44, 45, 48 (billing), 46 (counter_entry), 47 (kitchen), 48 browser (closed at 4.8 s; tap closed at once; exact tender reads "No change") |
| UX-C7 Hold disabled | Built. Hold always rendered on takeout; disabled with `aria-describedby` and the reason line on an empty slip. Server refusal unchanged (DV-10) | UW1-49, 50, 51 (counter_entry) |
| UX-K7 print failures | Built. Today's (JST) failures first: red banner "⚠ n print jobs failed today" with Reprint all; older ones under "Earlier (n)". `POST /admin/print-jobs/reprint-today`: one transaction under a branch advisory lock, one copy per unresolved failed job of today with none queued, each `reprint_of` its original, audited `print.reprint` like a single reprint. Originals untouched; DV-9's resolution rule unchanged. Panel heading, columns, buttons and in-flight labels catalogued | UW1-34…37 (printing), 39 (i18n), 38 (browser) |

Suite counts (each standalone, own log, 2026-12-07):

| Suite | Before | After |
|---|---|---|
| test_billing | 53 | 57 |
| test_counter_entry | 25 | 31 |
| test_kitchen | 23 | 26 |
| test_printing | 23 | 30 |
| test_dashboard | 60 | 61 |
| test_i18n | 21 | 23 |
| test_register | — | 35 |
| test_dine_in | 69 | 69 |
| test_takeout | 39 | 39 |
| test_rbac | 147 | 147 |
| test_tamper | — | 105 |
| test_branches | — | 51 |
| test_reskin | 45 | 45 |
| test_stock | 29 | 29 |
| test_menu | — | 40 (no failures this run) |
| test_options / cms / staff / locking / tax / reconcile / printer_settings | — | 19 / 23 / 36 / 14 / 7 / 24 / 12 |
| check.sh | lint 0 | lint 0 (G6 added), 128 unit tests; `cargo audit` shows the same pre-existing advisories only |

Fixtures removed with `scripts/cleanup_fixtures.sh` (restore-proven backup first); showcase verified: branch 1 has 43 items, 9 categories, 18 tables, shop TIMuRu; account 1 super_admin, lang en.

### 12.2 Batch A — browser proof

Evidence (outside the repo): `~/workspace/ux-wave1-2026-12-07/batchA/`.

- `after/` — 89 screenshots: the confirm sheet on S-05 Cancel, S-08 Delete slip, S-12 Void, S-25 Regenerate, shell Log out and branch switch (each at 390/768/1440 × EN/JA); S-12 Record payment and S-19 price change; status chips on S-05, S-30, S-06, S-07 (6 each); Hold disabled on S-08 (6); printing banner and Earlier open on S-05 (6 each); change card on S-12 (¥246 and "No change"), S-07 (JA) and S-08 (JA). No horizontal scroll at any width; no script errors. Logs: `run-main.log`, `run-k7.log`.
- `pair/before` and `pair/after` — the same four views on the HEAD build and on this build: S-12 Void confirm (before: the browser's own box, "Void this bill?"), board chips, S-12 after a cash payment, the failures panel.

Measure (§8): Home → Orders tile → Reprint all = **2 taps** at 1440 and at 390; both of today's jobs had a reprint queued and the banner was gone on the next render.

### 12.3 Batch A — judgment calls and review findings

- **Banner vs. DV-9.** A job stays unresolved until its copy prints (DV-9), so the banner (and Reprint all) leave out today's jobs whose reprint is already queued; their rows stay listed with a "Reprint queued" badge. Without this, UW1-36's "banner gone on the next render" could not hold without changing DV-9.
- "Earlier (n)" counts every unresolved earlier job of the branch; the list shows the newest 20 of them.
- **Fixed during Batch B (a Batch A defect):** the panel read one list of 20 rows, today first, so a day with 20 or more failures pushed every earlier job — and the Earlier summary itself — off the panel (found by UW1-39 on branch 1, which had 100 failures from today's runs). Today and earlier are now two lists of up to 20 each; the old single-list query is removed. New check in test_printing: 21 of today's failures still leave Earlier (1) in place. Browser: branch 1 at 390 and 1440 shows today's 20 rows and "Earlier (141)" (`batchA/after/s05-print-busy-day-earlier-en-*.png`).
- Board pickup (S-05/S-07): the existing pay-at-pickup confirm is kept, now on the sheet, and it names the amount (it was empty before).
- The change card reaches S-12, S-05/S-07 and S-08 through htmx (out of band). Without JavaScript the existing confirmation lines stay as they were; S-08's full page also renders the card.
- Where a browser lacks `<dialog>`, actions proceed without a question (all supported browsers have it; `confirm()` is now banned by lint G6).
- The sheet keeps Tab between its two buttons (found during the browser proof; fixed).
- S-08 Pay now did not show the card through htmx (found during the browser proof; fixed in the place answer).
- The UW1-49 JA assertion read a helper's truncated output (found on the rerun; fixed to read the page).
- The dashboard count chips get the same swatches; the status bars sit on the KDS/S-07 sections rather than on the headings.
- "Delete selected" and the in-flight table's heading, note and labels were catalogued too (F-3).
- Out of scope, seen: the S-05 board's page header, filters, the order table's `data-label`s, "print failed", and the status-count `aria-label` are still English in JA (UX-X1, Wave 3). In the S-05 order table at 1440 a ready takeout row's Cash/Tendered fields reach the table's right edge (layout from before this batch).

### 12.4 Batch B — per item

| Item | Result | Checks |
|---|---|---|
| UX-G1 frozen banner | Built. One part (`customer/parts/frozen_banner.html`) on C-05, C-06 and C-07: title and guidance by who froze the bill (UQ-1 (a): guest request / staff start / closed) and View bill. C-06 renders no options, quantity, note or Add while frozen. The read-only menu, item and cart pages now resolve a **closed** sitting (as the bill page already did), so the phone reads "Your bill is complete" instead of the rescan refusal; every post still refuses a closed sitting, and the token and inactive-table evictions are unchanged | UW1-01…05 (dine_in), 06 (i18n). SA-PD-01 (billing) now asserts the banner in place of the old notice |
| UX-G6 hand-off card | Built. After Pay at the register, the bill page leads with the card: lead, table label, Amount to pay (the remaining amount, display only), note. The note drops the phone-payment sentence (F-1). The old register block and its unused string and CSS are removed | UW1-14, 15 (dine_in) |
| UX-G7 ready card | Built. The status result carries `data-order-status` / `data-order-id`; `ready` renders the marigold card. The page vibrates once (200/100/200) only on a change to ready seen on this page, once per order per browser session | UW1-16 (takeout, plus a not-ready check), 17 (takeout + i18n), 18, 19 (browser) |
| UX-G5 shared cart | Built. `GET /cart/summary` (read-only, table-bound like `/cart`) returns the cart bar and the signature: line count, total quantity, highest line ID, newest line time, plus an ID-weighted quantity sum (catches a +1/−1 swap). The cart bar and the cart lines carry the signature, so a phone's own change never toasts. 15 s poll; pauses while hidden, waits while a quantity field has focus, a post is in flight or the review sheet is open; stops when frozen; silent on failure | UW1-11, 12, 13 server half (dine_in); 12, 13 (browser: 14.6 s and 15.0 s) |
| UX-G4 review sheet | Built. The sheet is rendered in the cart part (server's lines and total), opened by Place order; Back to cart / Esc / backdrop close it; Send order disables in flight. UQ-3 (a): the sheet posts the signature and the placement compares it with the lines it would place, inside the placement transaction, so nothing races; a mismatch places nothing and re-renders the cart with the message. Without JavaScript Place order posts as before (no signature, no check) | UW1-07, 09, 10 (dine_in), 08, 09 (browser) |

Suite counts (each standalone, own log, 2026-12-07):

| Suite | Before (after Batch A) | After |
|---|---|---|
| test_dine_in | 69 | 83 |
| test_takeout | 39 | 42 |
| test_i18n | 23 | 24 |
| test_printing | 30 | 31 (busy-day check) |
| test_billing | 57 | 57 (SA-PD-01 retargeted) |
| all other suites | as §12.1 | unchanged, all passing |
| check.sh | lint 0 | lint 0, 128 unit tests; `cargo audit` pre-existing advisories only |

### 12.5 Batch B — browser proof

Evidence (outside the repo): `~/workspace/ux-wave1-2026-12-07/batchB/`.

- `after/` — at 390/768/1440 × EN/JA: C-05/C-06/C-07 frozen by the guest, C-05/C-07 frozen by staff, the review sheet with n = 3 and n = 1 (title correct, focus on Back to cart, buttons aligned), the C-09 hand-off card, the C-14 ready card; plus the shared-cart toast (C-05) and refresh (C-07), the C-08 page after Send order, and C-14 cooking → ready. No horizontal scroll at any width, no script errors. 25 checks passed (`results.json`).
- Behaviour: UW1-08 Back, Esc and the backdrop send nothing and focus returns to Place order; UW1-09 a double tap on Send order makes one order; UW1-12 the other phone's add shows on phone A in 14.6 s (menu) and 15.0 s (cart); UW1-13 phone A's own add shows only "added"; UW1-18 ready appeared after 29.9 s with exactly one `vibrate([200, 100, 200])`, still one after a further refresh; UW1-19 a reload shows the card with no vibration.
- `pair/before` and `pair/after` (390, JA): the frozen menu (plain red notice → banner), Place order (plain post → review sheet), the bill after Pay at the register (block offering phone payment → hand-off card), the ready status (plain text → card).

### 12.6 Batch B — judgment calls and review findings

- Closed sittings: the read-only pages resolve them (needed for UW1-05's closed text); posts do not. On such a menu Call staff is still shown, and tapping it gives the rescan refusal.
- The signature adds an ID-weighted quantity sum to the spec's four parts; `cart_lines.updated_at` is never written after insert, so the line's creation time stands for "newest change".
- The signature check sits inside the placement transaction (against the very lines being placed), not in the controller.
- The pickup number on the ready card does not use tabular figures (they spread "T-229" apart).
- The out-of-band "Added" toast replaces `#toast-region` without its data attributes, so a later toast's close label falls back to Japanese (from before this batch; not changed).
- DI-26 (dine_in) needs enough tables on branch 1 to paginate; straight after `cleanup_fixtures.sh` it can fail until a run adds tables (data-dependent, from before this batch).
- The cart signature has no unit test of its own; UW1-10/11/12 cover it end to end.

### 12.7 Batch C — per item

| Item | Result | Checks |
|---|---|---|
| UX-K2 legibility + dark | Built. Line text 23px, options and notes 18px in both themes. Every line note is a boxed ⚠ row (2px `--danger` frame in light, `--gold` in dark). A ◐ Dark toggle (device only, `localStorage` `kds-dark`) is applied before first paint by one inline line, so there is no light flash. The kitchen-dark block is added to the theme file (UQ-2 (a)), which is canonical; admin.css carries a copy of the values | UW1-26, 28, 29 (browser), 27 (kitchen). UW1-43's deferred dark half is covered by UW1-29 |
| UX-K4 bump targets | Built. On Placed and takeout Cooking cards the whole header is the submit button (≥ 64px: ▶ Start cooking / ✓ Mark ready). Dine-in Cooking and Ready cards keep a plain header with their chip. Mark urgent / Clear urgent and Reject… (reason required, as before) move into the ⋯ disclosure (UQ-6 (a), no undo). The menu closes on an outside tap or Esc, because an open menu holds the board's refresh | UW1-30…33 (kitchen + browser) |
| UX-K1 alert sound + flash | Built. KDS Placed cards (never leftovers), S-07 open calls and pickup rows carry `data-alert-id`; the first render is the baseline. A new id flashes (3 marigold pulses, then an outline and a New tag for 10 s; with reduced motion, no pulse) and raises `timuru:alert`. With sound on it plays a 0.6 s two-tone Web Audio chime, once per refresh. Sound is off by default, saved per device (`kds-sound`, `service-sound`); after a reload the browser may block audio, and the button then turns amber with "Tap to allow sound" (UQ-5 (a): the flash is always on) | UW1-20 (kitchen + browser), 21…25 (browser), 25 markup (kitchen) |
| UX-M3 test print | Built (UQ-4 (a)). Migration 54 adds the job kind `test`. `POST /admin/printers/test` and `GET /admin/printers/test/{id}` sit behind `settings`. Tests are queued under a branch+station advisory lock, one at a time per station. One attempt: `release_claim` fails a test on its first release. The worker fails a test still pending after 60 s ("No answer"), so a printer switched on later never prints a stale slip. `UNRESOLVED_FAILED` and the in-flight list exclude `test`; Reprint refuses it. Audited `print.test` (station and branch, never a credential). The slip: テスト印刷, the station, branch, JST time and channel, and 「この用紙が出れば設定は正常です」 | UW1-52…56, 58 (printer_settings), 57 (rbac), 53/54 (browser) |

Suite counts (each standalone, own log, 2026-12-12):

| Suite | Before | After |
|---|---|---|
| test_kitchen | 26 | 36 |
| test_printer_settings | 12 | 21 |
| test_rbac | 147 | 148 |
| test_register | 35 | 39 (count from earlier work, all passing) |
| all other suites | as §12.4 | unchanged, all passing |
| check.sh | lint 0 | lint 0, 128 unit tests; `cargo audit`: 5 advisories in existing dependencies (cookie RUSTSEC-2026-0594, serde_json 0649/0650/0659, url 0592), published 20 Nov – 6 Dec. No dependency changed in this batch; an upgrade waits for the owner |

### 12.8 Batch C — browser proof

Rig: `~/workspace/ux-wave1-2026-12-12/batchC/` (setup.sh, guest.sh, proof.py; screenshots in `after/`). 64 checks OK, 0 NG, no console or page errors. S-06 at 390, 768, 1024×768 and 1440, EN and JA, light and dark, with no horizontal scroll. Dark contrast: line text 15.6:1, options 10.1:1, header button text 7.7:1, amber age 7.7:1, red age 6.5:1. The header is 64px at 1440 and 81–86px at 390. K1: five guest orders were alerted in 2.7–3.8 s with the chime played, the flash and the New tag. Opening the page with orders placed raised no alert, and a backdated leftover raised none. On S-07, a staff call alerted in 28.9 s and a takeout marked ready in 29.7 s (sound off: no chime). The tap-to-allow state was reproduced with the browser's default autoplay policy. S-40: Sending… → ✓ Printed at HH:MM on the kitchen station, Failed: … on a closed port, at three widths in both languages. The button stays disabled while a test is pending, and a second tap queues nothing.

Known limits: the headless browser has no emoji font, so 🔕/🔔 draw as narrow boxes in the screenshots (real devices have the font). No physical printer: the real-hardware test print and the hand-stopwatch setup run are still owed at the shop.

### 12.9 Batch C — judgment calls and review findings

- Code review (`docs/CODE_REVIEW.md`): F2, F4, F5 and F6 fixed. F1 is not a defect (a dine-in Cooking card has no action, so its With service chip renders; UW1-32 asserts it). F3 accepted as designed. F4's guard matches a pending test of any age and a claimed one within 60 s. Matching a claim of any age would block the button for the whole CloudPRNT claim timeout.
- F6 changed the S-06 page spec: the ⋯ panel is a disclosure with `role="group"`, not `aria-haspopup="menu"`, because its contents are forms and buttons.
- Found by the browser proof, fixed after 944907c: (1) the test-print state line inherited the settings form's `hx-target`, so its first poll replaced the whole form. The form now has `hx-disinherit="*"`, and the line targets itself. (2) The page-wide in-flight bridge disabled Save for the poll and never restored it, because the polling line swaps itself out. A control declaring `hx-disabled-elt="this"` now disables only itself, and the poll line opts out (`data-inflight-skip`). (3) The header button measured 51px at 1440: the older `.kds-card button` 48px floor outranked it, and the selector is now `.kds-card .kds-head-button`. The suites could not see any of the three, which shows why the browser proof is required.
- S-07's "To serve" section had the Ready bar; it now has the Cooking bar, as the page spec says.
- The Printers page itself is still mostly English in JA (from before this batch; the full i18n sweep stays with UX-X1, Wave 3). The new test-print strings are catalogued EN+JA.

### 12.10 Dine-in Mark ready (2026-12-28) — outcome

| Case | Result | Evidence |
|---|---|---|
| UW1-67, 69, 70, 71 | Pass | `test_kitchen.sh` (46 checks) |
| UW1-68, 72 | Pass | `test_kitchen.sh`; browser at 390, 768 and 1440, EN and JA (the kitchen screen is English for every account), no horizontal scroll, no page errors |

- **KDS chip.** A ready dine-in card reuses "With service". That chip moved from the cooking card, whose header is now the Mark ready button.
- **Guest wording.** The customer words for `ready` are about collecting a takeout order, so a table's order page and bill keep "Cooking" / 「調理中」 until the order is served.
- **Service view.** It built its serve list from `cooking` alone, so a ready dine-in order would have left the page. The list now takes both. Telling them apart, and the alert, followed in §12.11.
- **Follows from existing rules.** A ready order can no longer be rejected or cancelled, only removed from the bill by a register admin (DV-3). Its stock is not restored.
- **Leftovers.** Paying the bill does not complete an order, so one never marked served stayed in the KDS leftovers with no action to finish it. Fixed in §12.11.

### 12.11 Leftovers and the ready alert (2026-12-28) — outcome

| Case | Result | Evidence |
|---|---|---|
| UW1-73…76, 78 | Pass | `test_kitchen.sh` (51 checks) |
| UW1-77, 79 | Pass | Browser: the page's own 5 s and 30 s refreshes, chime playing |
| UW1-80 | Pass | `test_kitchen.sh` (52 checks) |
| UW1-81 | Pass | Unit test, and a spare instance on a scratch database with the day-start query made to fail: before the fix the kitchen account got an error page but the order moved placed → served; after it, the order and its events are unchanged |
| Layout | Pass | Service at 390, 768 and 1440 in EN and JA; the strip at the same widths (the kitchen screen is English for every account), light and dark; buttons ≥ 44px, no horizontal scroll, no page errors |

- **Who may close a leftover.** Any account that can open the board. A Service-only account cannot open the KDS, and no other screen shows these orders, so the Service area rule would have left a kitchen-only screen unable to finish them. Today's orders keep the rule: the kitchen still cannot serve them (UW1-69, 74).
- **Unreadable day start.** The lookup used to fall back to midnight, which could make tonight's order look like a leftover. It now returns the error, so the tap, the kitchen board and the all-day counts answer with an error instead of guessing.
- **The strip.** It used to close after every tap, and while open it held the board's refresh, and with it the new-order alert. It now uses `data-keep-open`, like the order card's Details.
- **Not covered.** A takeout leftover in `ready` still has no finishing action: its hand-over can take money, so it needs its own decision.
