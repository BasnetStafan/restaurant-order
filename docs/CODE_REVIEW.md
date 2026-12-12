# Code review — UX Wave 1 Batch C (uncommitted changes)

Reviewed 2026-12-12, line by line over the full working-tree diff
(19 modified files + migration 54 + the new
`printer_test_state.html` part; +1,094 / −61). Scope: K2 kitchen
dark theme + legibility, K4 whole-header bump targets, K1 alert
sound + flash, M3 per-station test print.

Snapshot note: this review was taken while the build was still in
flight and before the batch's own gate (check.sh, suites, browser
proof) had run. It covers the code as it stood at review time.
Dynamic verification is still owed when the build finishes.

## Verdict

Sound to keep. No money rules touched anywhere. One real defect
(F1); the rest are minor findings or judgment calls, each with a
fix proposal below.

## Findings and fix proposals

### F1 — Defect: the KDS "with service" chip no longer renders on the cards it describes

`with_service` is set for dine-in cards in `cooking` status
(`app/src/controllers/staff/kitchen.rs`). Cooking cards always
have an advance action, and the new `views/staff/parts/kds_card.html`
renders the `with_service` / `ready_chip` chips only in the
no-action header branch — inside the head-button branch they are
absent. The "with service" chip therefore never appears on a
cooking dine-in card, the only card it exists for. (`ready_chip`
survives: ready cards have no action.)

**Fix proposal:** render the two chips in the head-button branch
too — inside the button next to the age span, or in a slim row
directly under the header form.
**Acceptance:** a cooking dine-in card shows the "with service"
chip at all three widths, in light and dark; a ready card still
shows its chip; UW1 kitchen checks extended to assert the chip on
a cooking dine-in card.

### F2 — Minor: K1's seen-id map grows for the life of the page

`views/assets/js/admin.js` keeps every alert id ever shown in a
`Map` that is never pruned. On a day-long kitchen display this is
hundreds of small entries — harmless in practice.

**Fix proposal:** when a swap no longer contains an id whose
fresh window has expired, delete it from the map.
**Acceptance:** the map's size stays bounded by the cards shown
in the last fresh window plus the current board; alerts still
fire exactly once per new card.

### F3 — Judgment call (accepted as designed): a slow test print can read "No answer" and then still print

`test_state_view` shows "No answer" for any test job older than
`TEST_ANSWER_SECS` (60 s), whatever its status, and polling stops
there. A claimed job that completes at, say, 65 s leaves the page
saying "No answer" while a slip comes out. The code's doc comment
states this is the intended answer-window behaviour, and
`expire_waiting_tests` fails truly-waiting jobs so nothing prints
late and stale.

**Fix proposal:** none. Recorded so the behaviour is a decision,
not a surprise. Revisit only if a real printer run shows the
window is too short in practice.

### F4 — Minor race: two test slips are possible in a narrow window

`queue_test` dedupes only against tests younger than 60 s. A
pending test older than 60 s that the worker has not expired yet,
plus a new tap, queues a second test; if the printer then collects
both, two test slips print. The window is one worker loop and the
consequence is a duplicate test slip only — no order or money
impact.

**Fix proposal:** widen the dedupe to any test of the station in
`pending` or `claimed`, regardless of age; the expiry pass
already guarantees an old pending test is failed within one
worker loop, so the button never stays blocked for long.
**Acceptance:** two rapid test taps 70 s apart with the printer
offline produce exactly one queued test; when the printer comes
back, exactly one slip prints.

### F5 — Nit: kitchen-dark tokens live in two files

The `--kd-*` values are defined in both
`docs/themes/theme-marigold.css` (`.kds-dark`) and
`views/assets/css/admin.css` (`.kds-body.kds-dark`). Values are
identical today and both files changed together, but the
duplication is a drift risk. The theme file also defines
`--kd-accent`, which the served CSS does not use (it uses
`--gold` directly).

**Fix proposal:** keep the theme file as the single source: the
served CSS should consume the tokens without re-declaring them,
or carry a comment naming the theme file as canonical and the
values as a copy that must change together.
**Acceptance:** one place to change a kitchen-dark value; the
dark board renders identically before and after.

### F6 — Nits

- The ⋯ summary carries `aria-haspopup="menu"` but the menu
  `div` has no `role="menu"`.
  **Fix:** add `role="menu"` to `.kds-more-menu` (and
  `role="menuitem"` is not needed — the children are forms and
  buttons, so `role="group"` with an aria-label is the honest
  alternative; pick one and keep it consistent).
- On a browser with no `AudioContext`, the sound toggle reads
  "blocked" forever. Acceptable for a kitchen tablet; no fix
  proposed.

## Verified correct (checked against the code, not assumed)

- **M3 gating and scoping:** both new routes sit behind the
  `settings` gate; the state endpoint 404s jobs of another branch
  or of any other kind; the reprint handler refuses `test` jobs.
- **M3 isolation:** `UNRESOLVED_FAILED` and `list_in_flight` both
  exclude `kind = 'test'`, so a failed test never reaches the K7
  banner or the in-flight list (UQ-4 (a)). `release_claim` fails
  a test job on its first release — one attempt, no retry.
- **M3 queueing:** branch+station advisory lock inside the queue
  transaction; a still-waiting test is returned instead of a
  second one; `expire_waiting_tests` runs on the worker loop.
- **M3 audit and slip:** `print.test` is audited only when a job
  was actually queued, with station and branch, no credential;
  the slip carries station, branch, time and channel — no order
  data, no drawer kick.
- **Migration 54** extends exactly the kind list migration 26 set
  (`kitchen, receipt, reprint, refund, drawer, report`) with
  `test`. Nothing else widens.
- **K4:** the whole header is a real submit button, ≥64 px, with
  `hx-disabled-elt`; Urgent and Reject both live in the ⋯ menu
  (UQ-6 (a), no undo); the menu closes on outside tap and Escape,
  returning focus to the summary.
- **K1:** the first render is the baseline and never alerts;
  leftovers never alert (`alert = placed && !is_leftover`); the
  toggle silences sound only — the flash always shows (UQ-5 (a));
  `prefers-reduced-motion` disables the pulse; both choices are
  device-local.
- **K2:** dark values match UQ-2 (a) exactly (page #1C1215, card
  #2A1A1E, rule #4A3439, text #FFF7E8, late #FF7A66); the
  pre-paint inline script prevents a light flash; line text is
  23 px and notes are boxed in a 2 px danger frame.
- **Service board bar change is correct:** the "To serve"
  section is built from `cooking_rows`
  (`app/src/controllers/staff/service.rs`), so
  `status-bar-cooking` is the right class — the earlier
  `status-bar-ready` there was the wrong one.
- **i18n:** every new staff string goes through the catalogue in
  both languages, including the previously hard-coded "Kitchen
  columns" aria-label.
- `.kds-actions` and the old reject styles were removed with no
  other users left in the tree.

## Still owed after the build finishes

1. The batch gate: check.sh, unit tests, the printing and
   kitchen suites extended for Batch C, and browser proof at
   three widths in both languages, dark theme included.
2. The F1 fix and its re-proof.
3. A workbook §12 entry for Batch C, then owner review and the
   commit decision. Nothing in this batch is committed or pushed.

## Fix record (2026-12-12)

| Finding | Outcome |
|---|---|
| F1 | **No change: not a defect.** A dine-in Cooking card has no advance action: `build_board` gives an action only to Placed cards and to takeout Cooking cards (`("takeout", "cooking")`), so `with_service` cards always take the plain-header branch, where the chip renders. Proven by `test_kitchen.sh` UW1-32, which asserts `<header class="kds-card-head">…With service` on a dine-in Cooking card (passing). |
| F2 | Fixed. After each board swap, an id that is no longer on the board and is past its 10 s fresh window is deleted from the map, so the map stays bounded by what the board shows. A card never comes back to an alerting place once it has left it. |
| F3 | Accepted as designed, no change. |
| F4 | Fixed, with one difference from the proposal: the duplicate guard now matches a **pending** test of any age, but a **claimed** test only within 60 s. A claim older than that belongs to a printer that took the slip and went quiet. Matching it regardless of age would block the button for the whole CloudPRNT claim timeout (600 s by default). Under the one-claim-per-station rule, a second job cannot be collected while that claim is outstanding. |
| F5 | Fixed. The theme file's kitchen-dark block is marked canonical, and admin.css says its values are a copy that changes with it. The unused `--kd-accent` was dropped; the accent is `--gold`. |
| F6 | Fixed. The ⋯ panel is a disclosure with `role="group"` and the "More actions" name, and the summary no longer claims `aria-haspopup="menu"` (its contents are forms and buttons, not menu items). The S-06 page spec row and the UW1-33 check were updated to match. |
