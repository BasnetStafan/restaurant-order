# Code review — UX Wave 2 (commits 5068838 + ea00fcf)

Reviewed 2026-12-12, line by line over the full diff
`94291b0..ea00fcf` (84 files, +3,155 / −340). Scope: C1 payment
panel, C3 Take payment, C6 Popular today, K6 board presets,
M1 grouped Home with badges, M6 sold-outs list, X3 one feedback
system, X4 number fields, X7 empty states. This replaces the
Wave 1 Batch C review that previously lived here; that review
is closed (its fixes landed in `94291b0`).

This is a static review. The builder's own record (workbook
§12) reports all 22 suites green and 195/195 browser checks;
those were not re-run for this review.

## Verdict

Sound. No money, tax or permission rule changed anywhere —
the wave's own rule held. No blocking defects. The findings
below are minor or judgment calls.

## Findings and fix proposals

### W2-F1 — Nit (docs): the workbook names a route that was not built
Workbook §3's cross-check calls the Home badge fragment
`/admin/home/badges`. The built route is `/admin/home/tiles`
(the spec text in `staff-shell.md` names no route, so only
the workbook drifts).
**Fix proposal:** correct the one line in workbook §3 at the
next workbook touch. No code change.

### W2-F2 — Nit (accessibility): the Home poll can drop keyboard focus
`home_groups.html` re-renders the whole tile nav every 30 s
(`hx-swap="outerHTML"`). A keyboard user tabbing through the
tiles loses their place on each swap. The same pattern exists
on other polled regions, so this is consistent, not new —
recorded because Home is the page staff land on.
**Fix proposal:** none for now. If it ever bites, pause the
poll while focus is inside the region, as the cart poll
already does for its quantity field.

### W2-F3 — Judgment call: Popular today's void coverage rests on the void flow
`popular_item_ids_today` excludes orders whose status is
cancelled or voided. A voided *session's* lines stop counting
only because the void flow marks its orders voided — the same
assumption the reports make. The suite proves the cancelled
half directly (UW2-30).
**Fix proposal:** none. Recorded so the assumption is visible
if the void flow ever changes.

### W2-F4 — Minor (disclosed by the builder): a crafted post can set the flag on a locked row
The sold-outs list renders a stock-0 row ticked, disabled and
without its `w_<id>` field, so a browser cannot change it —
but a hand-crafted post can still set `is_sold_out` on it.
That matches the existing single-item toggle exactly, and the
item stays sold out either way (stock derives it).
**Fix proposal:** none. Parity with the single toggle is the
safer property.

### W2-F5 — Judgment call: Record payment starts disabled on the bill page
With Cash preselected and no tender typed, the panel disables
Record payment until a tender is entered (UQ2-1 (a)). A
cashier paid the exact amount must tap Exact or type it —
one extra tap versus the old always-enabled button. The
measured target flow (§8: 3 taps from the tile to the change
card) already includes this, so the cost is accepted by the
measure.
**Fix proposal:** none.

## Verified correct (checked against the code, not assumed)

- **X3:** every out-of-band flash now goes through
  `oob_flash`; successes are `role="status"` + `data-toast`,
  errors stay inline as `role="alert"` (UQ2-6 (a)). The toast
  lift runs on load, `htmx:afterSettle` and
  `htmx:oobAfterSwap`; background polls never raise the
  connection toast. Hard-coded "Saved." strings were replaced
  by the catalogued `cat_saved` at every touched producer.
- **M6:** `save_sold_outs` locks the rows (`FOR UPDATE`),
  scopes by branch, checks every loaded flag before writing
  anything (all-or-nothing stale), and the controller audits
  each applied change exactly like the single toggle. A
  foreign item answers 404 and a no-`menu` account 403
  (suite UW2-57, UW2-58). The `/admin/items/sold-outs` route
  is not shadowed by `/admin/items/{id}` (static segment
  wins; both verbs proven by the suite).
- **M1:** badges reuse the screens' own queries
  (`count_today_by_status`, `count_bill_requested`,
  `failed_counts`, open calls). A count that fails to load
  yields no badge — Home itself never fails on a badge. The
  Printers badge excludes test prints through
  `UNRESOLVED_FAILED` (suite UW2-51). Tiles stay behind their
  sections' own gates; a group with no tile is not rendered.
- **C1:** the panel is display-only. The server still refuses
  a crafted short tender (suite UW2-17); part payments keep
  DV-20 semantics and leave the session `bill_requested`
  (UW2-19). The amount field moving into the "Pay part"
  disclosure is safe because it is pre-filled with the full
  amount to collect. The S-08 panel's submit is its own
  button, so Pay at pickup never inherits the panel's
  disabled state.
- **C3:** the tile is a card with two sibling links (no
  nested anchors; suite UW2-27). The `status == "bill"` gate
  covers Bill requested, Bill started and Paying at register:
  all three are `bill_requested` sessions in the tile query
  (`billing.rs`: `status: if bill_requested { "bill" }`).
- **C6:** the query ranks by quantity on the branch's
  business date, excludes cancelled/voided, and the register
  fetches the top 40 IDs, filters to items addable right now
  (active, not sold out, inside their window), then takes 8 —
  so sold-out leaders cannot starve the row.
- **K6:** presets are a client-side view only; rows carry
  `data-status`/`data-kind`; the print-problems section shows
  under every preset; the first preset is server-rendered
  from the role (UQ2-3 (a)) and the choice is per-device.
- **X4:** no server parser changed (the suite asserts the
  three parsers are untouched since `94291b0`); separators
  are stripped on both htmx posts (`htmx:configRequest`) and
  plain posts (submit listener). `yenValue` also fixes the
  legacy change readouts, which previously parsed "1,000"
  as 1.
- **Register suite change:** RG-02/RG-07 now run against a
  cashier fixture that bills without `register_admin`,
  because the install account was granted `register_admin`
  by the owner on 2026-12-12. The gate itself is unchanged;
  the workbook (§12) records the grant, the stray-float
  deletion and its pg_dump.

## Process note

The wave was committed by the builder session with the
owner's approval before this review ran (the same pattern as
Wave 1 Batch C). This review therefore lands after the commit
it would normally gate. Its findings are all non-blocking;
W2-F1 is the only one asking for an edit, and it is a
workbook line.
