# WORKBOOK — HTMX build (native-feel admin)

Governing docs: `HTMX.md` (foundation rules), `admin-audit/ADMIN-AUDIT-SPEC`
(desktop audit, §8 conversion map + §9 priorities), `admin-audit/ADMIN-AUDIT-SP-SPEC`
(SP audit, §10 merged P1 list, N1–N7). Where they differ, the specs' per-page
targets win. The merged P1 set is this build's gate; P2/P3 ride only on files
already open, and every ride/skip is recorded in §6.

## 0. Invariants (never broken by this build)

- No money-rule, totals, tax, refund/discount-semantics, or permission-model
  change. Same endpoints, same validation, same writes; only the response
  shape differs for HX requests.
- Every converted endpoint keeps its full-page response as the no-JS
  fallback; the suites exercise the fallback paths and must stay green
  without hook weakening.
- Submit buttons still disable in flight: htmx requests carry
  `hx-disabled-elt` on the triggering form's submit controls (and the
  `htmx-request` class styling shows the working state).
- No migration expected. Any schema need stops the build for a workbook
  amendment + restore-proven backup first.

## 1. Foundation

- **Asset**: `views/assets/js/htmx.min.js` is already vendored (customer
  surface). The staff shell (`staff/layouts/base.html`) and the standalone
  KDS layout (`staff/pages/kitchen.html`) load it with `defer` BEFORE
  `admin.js`. No CDN anywhere.
- **CSRF**: the middleware already honours the `x-csrf-token` header and
  injects `csrf_token` hidden fields into every non-GET form of every HTML
  response (fragments included). `admin.js` registers one
  `htmx:configRequest` listener: for same-origin requests it reads the
  current token from the page's first `input[name="csrf_token"]` and sets
  the `x-csrf-token` header. The shell always carries the logout form, so
  a token field always exists on shelled pages; the KDS page carries its
  logout form too. Token rotation only happens on principal/credential
  change (middleware-owned), which are full-page flows — fragments never
  race a rotation.
- **Rust helpers** (`controllers/staff/mod.rs`, mirroring the customer
  surface's own pair): `is_hx(&HeaderMap) -> bool` and
  `fragment<T: Template>(view) -> String` (render failure logs and yields
  an empty fragment, never a 500).
- **Fragment convention**: a handler that today redirects after a POST
  answers an HX request with the re-rendered fragment(s) of the region
  the action changed (HTTP 200), and keeps the redirect for non-HX.
  A refused action answers HX with the same fragment carrying the
  refusal line in an out-of-band flash region (`#hx-flash`,
  `hx-swap-oob`), never a bare error page. GET page handlers answer HX
  with the page's main fragment when the request targets a fragment
  region (poll/search), full page otherwise.
- **Native-feel bar**: swaps are `innerHTML`/`outerHTML` on named
  regions; scroll is preserved because regions swap in place (board
  polls additionally skip the swap while the operator is interacting —
  a focused field or an open `<details>` inside the region defers the
  poll, the RP-09 lesson carried over). Sticky bars stay outside the
  swapped regions. `hx-push-url` is used only where a swap changes the
  screen's identity (report date/tab steps).
- **Poll guard** (`admin.js`): a delegated `htmx:beforeRequest` hook —
  requests carrying `data-poll` are aborted when the target region
  contains the focused element or an open details with a dirty input.

## 2. Fragment inventory per page

| Page | Fragment(s) | Trigger | Stays full-page |
|---|---|---|---|
| Counter Entry | `#current-order` (slip, `parts/slip.html`), OOB `#pos-actionbar`, OOB `#hx-flash` | tile add, line update/remove, tax-kind, line discount, delete-selected, custom add | place, hold, discard, mode entry, recall |
| Register item | `#item-sheet` sheet (parts/item_sheet.html) over the register; sheet total line | tile tap (optioned), option/qty change → POST `/counter-entry/item/{id}/price` | the standalone item page (no-JS) |
| Register (tax context) | slip fragment via HX GET of home | tax seg switch; tile adds read the slip's current context from `#current-order[data-tax-context]` in `configRequest` (single source of truth; no-JS forms keep their rendered hidden fields) | — |
| Orders board | `#board` (parts/orders_board.html: alert banner + problem sections + calls + rows + pager) | 30 s poll (`data-poll`), advance/priority/cancel/reprint/resolve/call-resolve posts | — |
| Kitchen | `#kds-board` (parts/kds_board.html: leftover strip + 3 columns) | 10 s poll (`data-poll`), advance/priority posts | reject-with-reason stays a form post → board fragment answer |
| Service | `#service-board` (parts/service_board.html: calls + pickup + serve + served) | board poll, advance/resolve posts; change-due is display-only JS from the server-printed `data-due` (server re-validates at submit — the §5.4 rule is untouched) | — |
| Billing list | `#billing-rows` (parts/billing_rows.html) | settled toggle, board-cadence poll | opening a bill |
| Billing detail | `#bill-summary` + `#bill-payments` (parts/bill_fragments.html) | pay, discount posts | freeze, close, unlock, void, refund (existing confirmations) |
| Register cash | `#cash-movements` (list + expected figure) | float/in/out posts | drawer (already a post action) |
| Day closing | `#closing-diff` | denomination input (debounced post of the count form's values to the existing check computation, read-only) | the close itself |
| Dashboard (analytics) | `#dash-alerts`, `#dash-stats` | manual Update button, return-to-page | — |
| Reports (day/range/items/categories) | `#report-body` | date change, prev/next, tab switch, name filter, best/worst toggle; `hx-push-url` | print view |
| Home (menu) | `#home-menu` category grids (lazy), search results grid | category open → GET `/admin/menu-category/{id}`; search input (debounced) → GET `/admin?fragment=search` | — |
| Items | `#items-body` rows; per-row swap for sold-out/stock | filter change (debounced), sold-out toggle, stock adjust | edit forms |
| Options registry | `#options-body` | name filter | values editor |
| Item options | attached-rows table fragment | row save (single form), attach | — |
| Categories | per-row save state; the sheet stays one page | row save posts | full edit page |
| Staff list | `#staff-body` | search, active-only toggle | edit forms |
| Sessions | per-row removal | revoke post | — |
| Audit | `#audit-body` | person/date/family filters | — |
| Branches | `#branches-body` | active filter | edit form |
| Tables | per-row swap | rename post | regenerate (confirm → sheet flow) |
| Printers | per-station status strip + card | poll, test print, save | — |
| Item edit / Shop profile | `#form-errors`, tax line, receipt preview | submit (errors), price blur, save (preview) | the forms themselves |
| Notices / Pages | storefront preview | editor input (debounced) | the forms themselves |
| Bulk | operation-dependent fields | radio change (JS show/hide; no server fragment needed) | preview/apply ceremony |

## 3. P1 fixes (the gate) — disposition plan

1. **Register conversion** (§3.1/§3.2) — §2 rows 1–3. Plus: prose
   paragraph deleted (#22 ride), tax footer gains the one-line rate
   summary ("2 lines at 8% · 3 lines at 10%"), takeout name/phone stay
   in the place form (already required-validated server-side; the
   spec's pinned strip is a layout change — the place form already
   sits inside the slip column under the lines; recorded as done by
   placement, the inline-on-blur validation fragment is P2 and is
   NOT taken).
2. **Summary-table component** (§3.8/§4.2) — one shared markup/CSS
   fix for the `.summary-table` used by billing detail and reports
   day; screenshot-diff pair added to the htmx verification set.
3. **Refusals in-shell** (§3.9) — new `forbidden_in_shell` helper:
   renders inside the staff shell, names the missing permission and
   a current holder of it in the working branch (name + email).
   Register cash/closing gates use it; other `forbidden()` callers
   with staff+session in hand switch too. Dashboard gains the
   "no closing holder" alert (§4 below).
4. **Service amounts** (§3.6) — pickup rows lead with amount due
   (server figure), change-due shown inline on tendered input.
5. **KDS hygiene** (§3.5) — board splits by BUSINESS date (shop
   profile cutoff, per branch): today's orders in the columns;
   older open orders collapse into one "leftovers" strip (count +
   expandable cards keeping their existing advance/cancel paths).
   `age_badge` renders "1 h 05" past an hour (JA: 1時間05分).
   Undo toast: NOT taken — no reverse transition exists in the
   state machine and adding one is a behaviour change, which the
   spec's own foundation note forbids in this pass. Recorded §6.
6. **Payment alerts** (§3.4) — collapsed banner with count + newest
   age; expanded rows rewritten in operator language (amount,
   what may have happened, what to do), provider reference as small
   print; resolve becomes a two-step named confirm (details +
   submit restating the assertion); resolver name already audited,
   now also shown on the banner count line after resolution via the
   board fragment answer.
7. **Home lazy loading** (§5.1) — operational strip (held count,
   open calls, today's pulse, 4 jumps) replaces the tile wall;
   categories render as an index: first category's grid inline,
   the rest fetched on first open; search swaps the results grid.
   Dish cards gain sold-out/low-stock dots.
8. **Items sold-out run** (§5.2) — filter swaps body on change
   (no Filter button for HX; button stays for no-JS), toggles swap
   their row, compact density default + Photos grid toggle.
9. **Branch-switch safety** (§2) — register/billing carry a branch
   chip; changing the header branch select while a slip with lines
   is on screen asks for confirmation first (admin.js, keyed on
   `[data-slip-active]`).
10. **N1 topbar** (SP §10) — account menu (name ▸ Change password),
    truncating staff name, compact branch control; the bar fits
    768 px in EN and JA with Log out visible. Geometry becomes a
    Playwright assertion at 390/768/1024/1280 × EN/JA.
11. **N2 portrait boards** — KDS columns become tab panels with
    counts below 900 px (tabs in the fragment, JS toggles);
    register in portrait keeps slip + menu reachable via its
    existing stacked layout with the sticky action bar (the "rail"
    is the sticky slip summary — recorded as the implementation of
    the rail intent at phone sizes; portrait TABLET register gets
    the two-pane layout from 700 px up instead of stacking).
12. **N3 labelled cards** — stacked tables carry `data-label` on
    every figure cell; CSS prints the label in card mode, lead
    figure (Remaining) large. Applied to billing list first, then
    service, staff, audit, orders board tables.
13. **Staff list mobile P1** (§6.3 raised) — active-only default,
    name/email search fragment, permissions collapse to count +
    exceptions, Active Sessions becomes a button.
14. **Categories at SP sizes** (§5.5 raised) — below tablet
    landscape the sheet becomes stacked per-category cards with
    per-row save (never one tower form); deletes leave the sheet
    entirely (per-row named confirm form). Drag order: up/down
    buttons are the accessible path taken; pointer drag is P3.

## 4. Dashboard alert addition (§3.9 ride)

`register_admin` holders are counted for the working branch when
the analytics page loads; zero holders adds a "Needs attention"
alert row: "No one in this branch can close the register" linking
to the staff list. Presentation only — no permission changes.

## 5. Expected results (acceptance)

- Register: a six-item order (incl. one optioned item via the
  sheet) completes with zero full-page navigations; fragment
  responses only in the network log; scroll never moves; totals
  match the postback flow to the yen (counter-entry suite green).
- Boards: three poll cycles while scrolled + an open row action
  survive untouched; advancing a card swaps in place.
- No-JS: the same flows complete via full pages (suites green,
  plus a JS-disabled Playwright pass on the register + boards).
- Geometry: topbar fits at 390/768/1024/1280 in EN+JA; no
  horizontal overflow on the P1 pages at 390/768.
- Battery: 21 suites + tamper at baselines; check.sh green
  (the two W12 advisories untouched).

## 6. Deviations and dispositions (filled during the build)

Deviations from the workbook plan:
- D-1 Item-sheet live total is computed in the browser from
  data-base-yen / data-delta-yen (display only; the server
  prices the add). The planned POST price-preview endpoint
  was not built — same accepted pattern as the change-due
  readouts.
- D-2 KDS undo toast SKIPPED: no reverse transition exists
  in the order state machine; adding one is a behaviour
  change outside this build's mandate.
- D-3 Home lazy categories: the no-JS fallback follows the
  category link to the items list filtered by category
  (the full grid is not server-rendered without JS, by
  design — that is the point of the change).
- D-4 Billing "bill requested" elapsed badge reads the
  session's updated_at as the waiting-time proxy; there is
  no dedicated bill-requested timestamp.
- D-5 Categories: per-row save endpoints and drag ordering
  NOT built. The bulk-save sheet is the reskin build's
  approved design from the same morning; the audit's
  safety asks are met on top of it — data-labels on every
  cell, up/down order buttons (swap values + move the
  row), and a delete button that confirms with the
  category's own name before ticking its delete box and
  saving the sheet.
- D-6 Register cash/closing: check and close stay full
  PRG posts (they end the day; a fragment answer would
  strand the operator). The counted-vs-expected difference
  is a live display-only readout; the server records its
  own computed difference.

P2 rides — taken: reports tab bar + best/worst sort +
name filter (#15); dashboard register_admin alert (#16
partial: severity styling and a "Still to collect" line
not added); audit humanised filters (#19); JA orders
board rename 注文→注文ボード and the KDS header no-wrap
(#18); N7 numeric pattern on billing/service tendered
inputs; tables regenerate-token named confirm verified
already present (#12 confirm half already satisfied).
P2 rides — skipped with reasons: sessions device /
signed-in-at (#21: the session record exposes neither —
collecting them is a data-model change); item-options
single-save (#14: merging the forms changes submit
semantics on a money-adjacent page); item-edit sticky
bar + error fragment, shop-profile receipt preview,
notices debounced preview (no fragment renderer exists
for any of them; each is its own small build); bulk
disarm defaults (#20: the bulk page's field contract is
pinned by the menu suite and the change is not a cheap
ride); tables rename row-swap (#12 second half).

Phone shell defects (Basnet, live report 2026-12-03,
added to P1 scope): fixed in one authoritative
max-width:860px block at the end of admin.css — the
sidebar leaves the flow entirely (fixed off-canvas
drawer under the sticky topbar, full labels even when
the desktop preference is the icons rail, always starts
closed on phones), the shell becomes a single block
column so content starts directly under the header (the
empty band), and the topbar is one nowrap row whose
pieces shrink and truncate instead of clipping.

Suite hook updates (equal strength, never weakened):
- test_dine_in DI-27: asserts the htmx poll mechanism
  (hx-trigger + data-poll + the admin.js poll guard)
  instead of the removed RP-09 inline reload script.
- test_reskin RS-01: the fixture item is asserted in the
  eagerly rendered first section OR through its
  category's lazy fragment endpoint (with the fragment
  wiring asserted on the home page) — the lazy design is
  the spec's target, so the initial page no longer
  contains every item by design.

Addendum (2026-12-03, Basnet's live defect reports #1/#2
and Directive #3, all folded into this build as P1):
- Report #1 (phone shell): sidebar rail strip, the
  ~60% empty band above the content, and the clipped
  header at 390px. First fixed with an off-canvas
  drawer block; then SUPERSEDED by Directive #3.
- Report #2 (tiles): D-A every accent-filled selected /
  primary state now pairs the accent background with
  explicit #fff text and icon (never a theme token, so
  no storefront theme can make it blue-on-blue);
  D-B the tile is the tap target (tile buttons fill
  their cell; the home menu card's Edit link stretches
  over the whole card); D-C the home ops strip and the
  menu actions are one uniform tile grid in the menu's
  tile language (even tiles, icon over label).
- Directive #3 (supersedes Report #1 item 1): NO
  sidebar at all at or below 1180px — no rail, no
  burger, no drawer. Navigation on phone and tablet is
  the Home tile grid; the header brand is the Home
  link. Parity: Home gained the six sidebar
  destinations it lacked — Options, Branches, Active
  Sessions, Notices, Pages, Audit Log — each behind the
  same permission gate the sidebar used (audit ungated,
  as in the sidebar), plus the language switcher moved
  into the header account menu at these widths (the
  sidebar foot carried it). Desktop (>1180px) keeps the
  sidebar exactly as built; the shared markup stays for
  the desktop path and is display:none below the
  breakpoint.
