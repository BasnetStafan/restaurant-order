# WORKBOOK — UI Upgrade (2026-12-03)

Source: GAP-PLAN.md in ~/workspace/restaurant-platform-programme/ui-upgrade-2026-12-03/
Direction: adopt the gap plan's functional/component improvements in the
shipped Air-Regi design language. No money-rule, permission-model, or
token-model changes. Every new string bilingual via staff_text /
customer_text. One candidate (slip tax rows) closed before build: the slip already
renders per-rate tax rows — HAVE, no work.

## Item 1 — Billing summary stat cards
Change: billing list page gains three stat cards above the rows region
(outside the htmx fragment): Open balance (sum of compute_bill.remaining
over unsettled billable sessions), Unsettled bills (count_billable(false)
+ bill-requested sub-count), Settled today (count + sum of compute_bill
.total over sessions closed today JST). Sums iterate billable sessions
through the same compute_bill the rows use — no new money math. Guard:
if a population exceeds 500 sessions the money figure is skipped
(counts still shown) rather than approximated.
Expected: cards match a hand-check against the rows (open balance =
sum of Remaining over all unsettled rows incl. other pages; settled
today appears after a test session is paid and closed).

## Item 2 — Orders board status chips
Change: order_repository::count_today_by_status (FILTER counts mirroring
status_counts' mapping: placed/cooking/ready/served+picked_up/
cancelled+voided/awaiting_payment) over today's orders for the branch,
respecting kind/table/search filters, ignoring the status filter.
Rendered as dash-chip row at the top of the board fragment (refreshes
with polling).
Expected: chips equal a manual count of the board's dataset under the
same filters; changing the status filter does not change the chips;
changing kind/table/search does.

## Item 3 — Receipt preview page
Change: GET /admin/billing/{id}/receipt, gated exactly like the billing
detail (PERMISSION_BILLING + branch guard). Renders the bill as the
customer document: shop name/address/phone/invoice registration number
(cms profile), place, time, structured lines (name JA+EN, qty, unit,
amount, tax class), per-rate tax rows (base + tax included), subtotal,
bill discount, total, payments (method labels as on paper), tendered,
change, paid, balance. Format toggle 80mm/A4 (progressive-enhancement
class switch; 80mm default), Print button (window.print), print
stylesheet hides the shell. Linked from the billing detail page as
"Customer bill". Figures come from billing_service::compute_bill —
byte-identical numbers to the detail page and the paper receipt.
Expected: preview totals equal the detail page's for open, frozen and
closed sessions; other-branch id 404s; no-permission staff gets the
in-shell refusal.

## Item 4 — Audit CSV export
Change: GET /admin/audit/export with the page's filters (q/staff/
family/date), same access as the page (signed-in staff; the page is
ungated beyond that today). CSV via the csv crate with UTF-8 BOM (the
menu export convention), columns: timestamp (JST), staff, action,
target type, target id, detail. Cap 5000 rows. "Export CSV" button on
the audit page carrying the active filters.
Expected: row count equals count_filtered for the same filters (up to
the cap); unauthenticated request redirects to login; CSV opens clean
in a spreadsheet (BOM).

## Item 5 — Items stat strip
Change: menu_repository::menu_counts (active items; sold-out =
is_sold_out OR stock_quantity = 0 among active; active categories;
option groups) rendered as stat cards above the items filters.
Expected: counts equal hand counts from the items/categories/options
pages for the working branch.

## Item 6 — Customer menu "Popular now" rail
Change: MenuTemplate gains popular_items (highlight-flagged active
items, popular before recommended, menu order), rendered as a
horizontal photo-card rail after the category tabs when >= 2 exist.
Card markup extracted to customer/parts/menu_card.html and shared with
the category grid. New customer_text string popular_now EN/JA.
Expected: rail shows exactly the highlighted, orderable-state cards
(sold-out cards carry the same overlay as in the grid); tapping a card
opens the item page; no rail when fewer than 2 highlighted items.

## Item 7 — Customer orders status stepper
Change: RoundView gains steps (Placed/Cooking/Ready/Served with
done/current/todo states from status_label texts); cancelled rounds
keep the label only. orders.html renders the stepper; design.css adds
the component (accent = done/current, muted = todo, text stays
readable on both themes of the customer palette).
Expected: a placed round shows step 1 current; cooking step 2;
ready step 3; served all done; cancelled shows no stepper.

## Tamper additions
- TM: GET /admin/audit/export without a session -> login redirect, no data.
- TM: GET /admin/billing/{other-branch session}/receipt -> 404.
- TM: receipt page as staff without billing permission -> in-shell refusal.
- TM: audit export with a forged staff filter id -> no error, filtered/empty CSV only.

## Verification
check.sh green (two W12 advisories untouched); full battery at
baselines; suites' hooks updated at equal strength where markup moved.
Real-browser pass (Playwright): touched pages at 1440/768/390 in EN+JA.
Then the data-seed workstream and the full button test run against the
seeded dataset.


---

# Second pass (supplementary design review)

## Item S1 — Dashboard KPI enrichment
Add two stat cards to /admin/dashboard: kitchen queue (today's orders
currently placed or cooking in the working branch) and active staff
(active staff accounts). Figures come from repository counts, never
re-derived in the template.
Expected: both cards render with correct counts in EN and JA; the
dashboard suite stays green; a branch with no orders shows 0, not an
error.

## Item S2 — Sticky save bars
The submit row of the long editor forms (item edit, staff edit, shop
settings) sticks to the viewport bottom while scrolling.
Expected: the bar stays visible on a tall form at 390/768/1440; the
submit still posts the same form; no-JS behaviour unchanged (the bar
is CSS positioning only).

## Item S3 — Status-badge consistency
Order/billing/item status text takes one shared badge component
(classes only — the words do not change).
Expected: board rows, billing rows and items rows render statuses as
badges; suite text assertions unaffected; selected/active states stay
readable in both languages.

## Item S4 — Focus-visible states (WCAG AA)
Both shells gain a visible :focus-visible outline in the accent
colour; muted text contrast verified >= 4.5:1 in the visual pass.
Expected: keyboard tab order reaches interactive elements with a
visible ring at all widths; no layout shift from the outline.

## Item S5 — Surface polish (tokens)
Stat cards, home tiles and the receipt sheet take 14px radii and a
softer shadow inside the existing palette (no colour changes).
Expected: the reskin suite stays green; before/after screenshots show
the softer surfaces; no text clipping at any width.

## Item 8 — Empty optional numeric fields

Any form field that may legitimately be left blank must
read an empty submission as "not provided", never as a
parse failure: a blank submit must not surface a raw
framework error page. Optional numeric fields across the
staff and customer forms now share one empty-tolerant
deserialiser (an empty or missing value becomes None;
real values parse exactly as before).

Behaviour choice for the bill discount: choosing a
discount kind with an empty value is a REFUSAL with a
human message in the shell (the same wording pattern the
counter-entry placement already used) — it does not
silently apply a zero discount and does not clear an
existing one. Leaving the kind blank still clears the
discount, as before. A refused submit changes no totals
and no stored discount.

Expected results:
- Bill discount with kind=yen and an empty value: the
  billing screen answers in-shell with "Enter a yen
  amount over 0, or a percent between 1 and 100."; the
  stored discount and the frozen total are unchanged.
- Counter payment with an empty tendered amount behaves
  exactly like a missing one (payment for the exact
  remaining amount).
- Counter-entry bill/line discounts and the custom line
  (price, tax rate, quantity) accept blank optionals and
  refuse in-shell where a value is required.
- List filters and pagers accept empty numeric
  parameters as "unset".
- Suite coverage: RG-04 gains the empty-value case
  (message + unchanged totals); the tamper suite gains
  TM-O (clean 404s on a missing bill, no state change
  on a live one).

## Item 9 — Error backstop for framework refusals

Defence in depth behind Item 8: a middleware layer on
the staff and customer routers rewrites any bare
plain-text framework refusal (an unreadable form or
query the field-level tolerance did not cover, a wrong
method, an oversized body, a CSRF refusal) into the
surface's styled error page, in the visitor's language,
with the original status code preserved. Machine
surfaces (payment webhooks, the printer protocol,
health checks) are separate routers and keep their
machine-appropriate responses.

Expected results:
- A malformed value (for example a non-numeric discount)
  answers 400 with the styled page ("That request could
  not be read" / リクエストを読み取れませんでした）, never
  the framework's raw deserialisation text.
- A POST without a CSRF token answers 403 with the same
  styled page.
- The customer surface answers with its own styled page
  in the session's language.
- Suite coverage: tamper TM-P1..P3.

## Screen priority note

Smartphone (390px), tablet portrait (768px) and iPad
(1024px) are the primary surfaces for this product;
desktop is secondary. Layout and interaction choices
that trade off between small and large screens resolve
in favour of the small screens, and verification proves
390 / 768 / 1024 in both languages before desktop.

## Item 10 — Home is the navigation hub; tiles are never pre-selected

Owner direction (2026-12-03 16:35/16:36), two parts:

1. The catalogue block leaves Home entirely. Home renders the
   grouped tile grid and nothing else: no category sections, no
   item search, no catalogue action row. The catalogue lives on
   the Items and Categories screens and in Order entry, where it
   is used; Home's height is bounded by the tile grid. Removed
   with it: the sections fragment endpoint behaviour on
   GET /admin (a stray `q` now simply renders the hub), the
   sections view structs and builder, the home-search script
   hook, and the dead CSS families (home-menu, home-search,
   home-badge, home-op-primary — 25 rules). Suite coverage
   rewritten at equal strength: RS-01/RS-03 assert the
   catalogue's ABSENCE and the hub's presence; RS-06's
   short-name display check moved to the customer menu (the
   register half is unchanged); RS-07 reads the system
   category id after the delete, since the delete flow itself
   creates it on a fresh database.
2. Navigation tiles carry no selected appearance by default.
   The accent-filled tile style is reserved for genuine
   selected states (active filter/tab/toggle) and for the
   momentary press feedback while tapping. The one filled
   tile on Home (the tables order entry) is now a uniform
   neutral tile like the rest; the visual pass asserts zero
   accent-filled tiles on Home at first load.

Trade-off (screen priority): none — the hub is shorter on
every surface, most of all on phones.

## Item 11 — Compact control standard (owner direction 2026-12-03 16:54/16:56/17:08)

Buttons size to their content with economical vertical
padding; on SP/tablet vertical space is the scarcest
resource. Working bars: tappable controls 44-48px tall;
anything materially taller, or full-width without being
the page's single primary submit, is a defect.

Root causes found and fixed:
- The button classes carried no border-box sizing, so
  the 48px minimum height rendered as 74px (48 + 24
  padding + border) on small screens. The shared button
  bases now size border-box: a 48px button is 48px.
- At <=560px the filter-bar container stacked every
  control full-width. Filter bars now stay wrapping
  rows; their buttons are content-width; buttons inside
  an actions row stay content-width too.
- Date navigation is one row: [Prev] [date] [Next],
  all 44-48px, the date applying on change via the
  fragment swap (Enter still submits without scripts).
  The field's label leaves the row (screen-reader only);
  steps carry tighter padding so nothing touches.
- The same label-out-of-row treatment applies to the
  other filter bars (reports range/items/categories,
  audit log, items, day closing): labels are
  screen-reader only, fields flex, the apply button
  sits inline. Before/after form heights at 390px:
  reports day nav 68 -> 48, reports range 128 -> 48,
  audit filters 208 -> ~108 (two field rows).
- KPI stat cards compact to a strip on phones: cards
  share a row while figures fit (84px floor per card),
  small labels, compact figures, sub-captions dropped
  at <=560px. Billing's summary went ~380px -> 62px;
  the first bill is visible in the first screen.

## Item 12 — Billing floor tiles (owner direction 2026-12-03 17:09)

The billing entry opens on a floor of table tiles
(Tile/List toggle, tiles primary; the toggle swaps the
fragment, the compact list is the List view). One tile
per active table of the branch: label, live status
(free / occupied / bill requested), the open session's
total from the bill computation itself, and the elapsed
time since the session opened. Whole-tile tap opens
that table's bill; free tables are quiet, occupied
tiles carry the accent edge, a requested bill carries
the awaiting tint. Party size is not shown: sessions
record none. Stored floor positions and the
drag-to-arrange editor are the staged follow-up; the
tiles auto-arrange in a grid meanwhile. Suite: B-24
covers the default view, the toggle, and the fragment.

## Item 13 — Registered table names (owner direction 2026-12-03 17:15)

Registered tables are named sequentially Table-1,
Table-2, ... in registration order, the same form in
both languages. The dev database's branch-1 tables
were renamed in place (18 tables); sessions and bills
reference tables by id, so the floor is untouched.
Tables carry no capacity field in the current schema,
so there is no capacity data to vary.


## Item 14 — Billing floor rearrange (owner direction 2026-12-03 17:22)

The billing tile grid arranges in place: a long-press
on any tile (about half a second, touch or mouse)
enters rearrange mode — tiles drag to reorder with
the dragged tile lifted, a Done button ends the
mode, and the order saves on Done. The press timer
cancels on movement, so scrolling the grid or tapping
through to a bill never starts a drag by accident;
outside the mode tiles behave exactly as before.
Positions persist server-side per branch (a
floor_order column on the dining tables, migration
20261114000043, existing tables taking their label
order), so the arrangement is the shop's floor on
every device, not a per-browser preference. The save
endpoint sits behind the billing permission and
refuses a list that names a foreign table or leaves
one out — refused whole, floor unchanged. Mode
labels are catalogue strings (hint, Done, failure
line) in both languages. Suites: B-25 (save, restore,
refusal) and TM-Q (foreign/partial refusal, floor
untouched). The mode's Done rides a floating pill (fixed,
safe-area aware) so it stays tappable however far
the grid has scrolled, and the bar is display:none
outside the mode — absent from the page flow, not
merely unused. This completes the floor plan's stored
positions in the in-place form; the Tables & QR
entry keeps its list management.


## Item 15 — Styled select component (owner direction 2026-12-03 17:43)

One reusable dropdown in the design system replaces
the bare native select where the open OS list jarred:
a button + listbox panel in the shell's surface,
border, radius and accent (current value checked and
accented), full keyboard support (arrows/Home/End/
Enter/Escape, aria listbox semantics), closes on an
outside tap, flips when it would leave the viewport,
and works by touch at phone sizes. The native select
stays in the form as the value carrier: picking sets
its value and fires input + change, so every existing
handler sees an ordinary edit, and with scripts off
the native control is simply the control again.
Applied: the header branch switcher (its submit and
the register slip warning ride the same change
event), the bill detail's Method and discount Kind,
the Items stock filter, and the Audit person/kind
filters. Left native, deliberately: the searchable
category picker (already the combobox component),
the refund panel's payment picker and the quick-add
row selects (dense data pickers), and the settings
forms' selects (dense forms where the OS control
carries long option lists honestly).


## Item 16 — View state survives fragment swaps (owner reports 2026-12-03 17:59 + 18:01)

Two mode bugs on the register and one tab bug on the
kitchen board shared one shape: client-side view
state that a swap or a mode switch failed to carry.
- Register modes: leaving Custom mode now closes its
  panel (an untouched custom form never lingers over
  Tile/List/Search), and the tile grid's flex display
  no longer overrides the hidden attribute — List
  mode actually replaces the grid (the category rows'
  grid display got the same guard, which also repairs
  the search filter's panel hiding).
- Kitchen board: the active tab (Placed / Cooking /
  Ready) is kept as client state and re-applied after
  every board swap — action posts and the 10-second
  poll alike — so the board stays on the tab being
  worked. The slip's Receipt info / Order list tab
  gets the same treatment across slip swaps (and its
  clicks are now delegated, so swapped-in tabs work).
  The orders board was checked: its filters are form
  state in the URL and its toolbar sits outside the
  swapped region, so nothing was lost there.


## Item 17 — In-flight disabling for htmx forms (found by the button test)

Every htmx form opts into in-flight disabling with
hx-disabled-elt, but the bundled htmx build never
applies it: verified in the browser on the orders
board and the bill payment form (attribute present,
request in flight, the button stays enabled — a
double-tap could double-post). A small bridge in the
staff script honours the markup as written: on
htmx:beforeRequest the requesting form's submit
buttons disable, and on htmx:afterRequest they are
restored, whatever the outcome. Poll requests carry
no such form and are untouched.


## Item 18 — Register suite fixture holds the orders permission (decision 2026-12-03)

The register suite's day-closing check (RG-03) builds
a controlled sale and advances it on the orders board
before closing. Its fixture manager held order_update,
billing and register_admin but not orders, so the
board refused every advance, the sale was never
captured, and the closing formula missed it. The board
gate was working as designed; the fixture was not.

Decision: the permission model and the board gate stay
exactly as they are. The suite grants its fixture
manager the orders permission through the same staff
edit form it already uses for the other three, and the
setup assertion now checks for it alongside
register_admin.

Result: test_register passes 20/0 — the setup line
shows the manager holding {order_update, billing,
orders, register_admin} — and test_kitchen re-run as a
neighbour passes 22/0. In the confirming run the
shifted business date had already been closed by an
earlier run, so RG-03 passed through its pre-closed
branch (movements on a closed date are refused); the
full X/Z formula branch runs again on the next fresh
shifted date.

## Item 19 — Orders board: quiet rows and view tabs (owner direction 2026-12-04)

The floor board read as noise: every row carried three
full-weight control columns (a stacked print block, a
stacked advance block, an always-open cancel form), and
the print-job sections stacked above the orders whether
or not they were the operator's current concern.

Row changes (presentation only — every form, field and
endpoint is the one that was already there):

- One primary action per row (the state advance). The
  urgent toggle becomes a quiet text-weight button on
  the same baseline.
- The print cell compacts to the failed chip plus small
  reprint buttons in one wrapping line; the job number
  stays on the button.
- Cancel becomes a small text-weight summary that
  expands in place to the reason field and the confirm
  button. The expansion is a <details>, so the board's
  existing poll guard (no swap while a details is open
  or a field holds focus) protects a half-typed reason
  across poll ticks — proven in the browser over a full
  30-second tick.
- Status badges flow inline instead of stacking on
  <br>s; desktop row padding tightens. A row carrying a
  failed print measured 327px tall before and 116px
  after at desktop width; the same card measured 837px
  before and 427px after at phone width. Phone tap
  targets stay at or above 44px (tabs 48px+, primary
  48px, the quiet actions 48px).

Tabs (the kitchen display's pattern, in the board's
accent): All / In flight / Printing problems, as one
slim row above the orders, each carrying its count.
The active tab is client-held state, re-applied after
every board swap exactly as the kitchen display's
column tabs are, so a poll never bounces the operator
back to All. Filtering runs over the rendered rows:

- In flight membership is the row's own status:
  anything not served, picked up, cancelled or voided
  (a pay-at-pickup order waiting on its payment is in
  flight; its row view carries the derivation).
- Printing problems membership is the row's failed
  print jobs — the identical signal behind the row's
  print-failed chip, no second definition. When those
  jobs clear, the order leaves the tab.
- Counts are computed server-side over the rendered
  page's rows on every render, so they agree with the
  markers the filter uses; DI-27B pins that agreement.
- The failed-jobs and in-flight-jobs sections follow
  the tab they belong to (Printing problems keeps the
  failed-jobs detail; In flight keeps the queued-jobs
  detail; All shows both). Payment alerts and staff
  calls always show. Tab labels come from the staff
  catalogue in both languages.

Known edges, accepted: the tabs filter the rendered
page, so with more than a page of orders the counts
describe the page on screen (the pager still walks the
full filtered list); the pay-at-pickup rows keep their
taller profile because the tender keypad lives in the
advance form — that component is untouched.

Verification: browser proof on the live board (tab
filtering and counts, tab state surviving a poll tick,
advance / urgent / reprint / cancel-with-reason all
swapping in place with zero full-page navigations, the
typed cancel reason surviving a poll). Suites:
test_dine_in 57/0 (DI-27B new), test_kitchen 22/0,
test_billing 42/0, test_tamper 101/0. One proof-check
failure during verification was the fixture's own
assumption, not the board: an order staged as
print-clean had genuinely gained a failed job by proof
time (its chip showed on the board), so it correctly
belonged to the Printing problems tab.


## Item 20 — Customer surface: Tailwind-aligned visual language (owner direction 2026-12-04)

The customer pages (dine-in QR menu, takeout, item detail,
cart, checkout, order status, bill) were restyled to the
Tailwind design system's visual language — in the project's
own hand-rolled CSS. No framework, no utility classes, no
build step. The whole restyle is one layer appended to
views/assets/css/design.css (the customer-only stylesheet),
scoped to .customer-body, which only the customer layouts
carry; the staff surface is untouched, and no template,
form, field or endpoint changed. The three customer layouts
gained an Inter / Noto Sans JP webfont link (display=swap;
the stack falls back cleanly when the font is unreachable).

Token values adopted (on .customer-body): slate neutrals —
page #F8FAFC, surface #FFFFFF, ink #0F172A, muted #64748B,
muted-strong #475569, border #E2E8F0, tint #F1F5F9; accent
stays the house sky blue #0B8BD4 (hover #0A74B4, dark
#075E8F, tint #E0F2FE); danger #DC2626 on #FEF2F2 / #FECACA;
disabled #CBD5E1. Radius steps 6/8/12/16px + pills (buttons
8px, cards 12–16px). Shadows are the soft layered slate set
(sm/md/lg). Spacing normalised to the 4px scale in the
restyled components; type on the 14/16/18/20/24 steps with
semibold emphasis and -0.01em heading tracking; font stack
Inter first, Noto Sans JP for Japanese.

Components: menu cards (16px radius, soft shadow, ink price,
accent round-add), pill category tabs (active filled
accent, 44px touch height), item detail (option rows as
selectable cards — the chosen row takes the accent border,
tint and inset ring via :has(input:checked); steppers as
rounded-lg squares with accent glyphs), form fields
(rounded-lg, #CBD5E1 border, accent focus ring), buttons
(primary filled accent; secondary white with slate border;
danger and call-staff keep their own colours), status
badges as soft-tint pills, and the cart bar as a floating
dark pill (slate-900, pill radius, shadow-lg, accent badge
and pill call-to-action; the [hidden] state still hides it).

One defect fixed on the way: the phone menu grid overflowed
the viewport by 23px in English (a card's content minimum
held its 1fr track at 190px in a 350px grid). The layer sets
min-width: 0 on the card; the after-pass scroll check is
clean at every width.

Verification: real-browser before/after pass
(tools/qa/customer_tw_shots.py; shots in tools/qa/tw-shots/
{before,after}/, 36 per set: menu, item, cart, orders, bill,
takeout menu/item/cart/done at 390 + 768, EN + JA). The
after pass is 77/77 checks: full flow in both languages —
options item at quantity 2 → add (returns to menu) → cart →
place order → status; takeout add → cart → checkout at
pickup → pickup number issued — plus a scrollWidth check on
every page (all ≤ 1px). Suites: test_dine_in 57/0,
test_takeout 37/0, test_billing 42/0, test_tamper 101/0.
Cleanup ran after the battery; showcase verified at
8 categories / 43 items / 18 tables.
## Item 21 — Bill page: counter payment directly below Summary (owner direction 2026-12-04)

On the staff bill detail page, the Counter payment block
(Method, Tendered field, the JS-built numeric keypad, Record
payment) now sits directly below the Summary section instead
of at the foot of the page. The whole bill_requested branch
content moved with it — the close-session variant when
nothing is due, the paid-by-phone note, and the Unlock form,
which stays grouped with the payment block exactly as before.
Section order change only: the block lives in the same
#bill-body fragment as every other section, so no swap
boundary moved; every region id, form field and hx contract
is unchanged, and the moved markup is byte-identical. The
state chain at the foot keeps the open and closed branches;
its else branch is now guarded to non-bill_requested states
so the rendered output for every state is the same as before,
minus the new order. The orders board's cash capture is a
different template (it only shares the payment form class and
the keypad script) and is untouched. One pre-existing quirk
was left exactly as found: the Payments list section sits
inside the discount form's select markup (present at HEAD,
renders by browser leniency) — flagged here, not repaired,
as it is outside this change's scope.

Verification: real browser (tools/qa/bill_keypad_reorder_
proof.py) — DOM section order Summary > Counter payment >
Items > Bill discount > Refunds in EN and JA; screenshots at
390/768/1440 in both languages (/tmp/bill-reorder-shots/). A
real cash payment was recorded from the keypad in its new
position: collect ¥960, the 1000 key tendered ¥1,000, the
change readout showed ¥40, and the payment landed captured
(¥960 / tendered ¥1,000 / change ¥40) with the session
closed — all as fragment swaps, zero full-page navigations;
Unlock on a second bill swapped back to open the same way.
Suites: test_billing 42/0, test_tamper 101/0. Cleanup ran;
showcase verified at 8 categories / 43 items / 18 tables.

## Item 22 — Admin surface: Tailwind-aligned visual language (owner direction 2026-12-04)

The staff surface adopts the same Tailwind visual language
as the customer theme (Item 20), in the project's own CSS:
one layer appended to admin.css, everything hanging off
tokens redefined on .admin-body — slate neutrals (page
#F8FAFC, borders #E2E8F0, ink #0F172A, muted #64748B), the
house sky blue #0B8BD4 as accent, radius steps 6/8/12/16 +
pills, soft layered slate shadows, the 4px spacing rhythm,
type on 14/16/18/20/24 with semibold emphasis and -0.01em
heading tracking, Inter first with Noto Sans JP (font links
added to the staff layout and the standalone KDS layout;
display=swap, correct with fonts blocked). Component rules
restyle the topbar, Home operations strip, tables (calmer
headers, softer separators — no padding changes), sections
and cards, form fields (slate border, accent focus ring),
buttons (primary filled accent; secondary white on a slate
border), the styled select, badges as soft pills, dashboard
stat chips and alerts, the register slip and KDS cards
(colour, radius, shadow and type only — no geometry).

Preservation, verified in a real browser before/after
(tools/qa/admin_tw_shots.py; 48 shots per set in
/tmp/admin-tw-shots/{before,after}/ — home, orders board,
register, billing list + bill detail, KDS, service, items,
dashboard, shop settings at 1440/1024/768/390, EN + JA
subset; programmatic scrollWidth check on every page: zero
violations in both sets): the orders board keeps its quiet
rows (a print-failed row measured 95-139px), its tabs with
counts and the inline cancel expansion; Directive #3 shell
behaviour, KDS tabs and polling, register steppers and slip
layout, styled dropdowns, compact filter rows and the stat
strip are all unmoved, because the layer changes no layout
geometry on those surfaces. Click proof under the layer
(tools/qa/admin_tw_proof.py, 11/11): board advance, urgent,
reprint and cancel-with-reason all complete as fragment
swaps with zero full-page navigations; register table
binding via the combobox, an item add, and a stepper tap
(quantity 1 → 2, slip total ¥320 → ¥640). Suites at
baselines: test_dine_in 57/0 (see note), test_kitchen 22/0,
test_billing 42/0, test_register 23/0, test_counter_entry
25/0, test_dashboard 52/0, test_tamper 101/0, test_i18n
11/0. Note: the battery's first dine_in run failed DI-26
twice (55/57) on the freshly cleaned 18-table database —
the documented data-volume sensitivity of the tables pager
check; with suite fixture tables present the identical code
passed 57/0 on re-run.

## Item 23 — Whole site: Marigold & Maroon theme (owner decision 2026-12-04)

Both Tailwind-language layers (customer in design.css, admin
in admin.css) are recoloured to the Marigold & Maroon theme,
superseding #0B8BD4 as the primary everywhere on the site.
Token source: docs/themes/theme-marigold.css (copied from
the rated theme pack). Only colour values changed; the
Tailwind token structure (radius, shadow, spacing and type
scales) is exactly as built in Items 20 and 22, with shadow
tints warmed to the new ink. Landed values: primary maroon
#7F1D2D (hover #8C2438, dark #5C1220), on-primary cream
#FFF7E8, marigold gold #E8A317 as the secondary accent (the
promo badge and the gold token slots), page background
#FBF6EF, surface #FFFBF5, ink #2A1A1E, muted #7A5F66,
muted-strong #5F4750, borders #E7D5CC / #D8BBAE, primary
tint #F8E1DC. Deliberately untouched: the 12-colour category
palette (data colours, not brand accent) and the terracotta
call-staff button (already in the warm family).

The two tunings from the theme rating are applied. Urgent:
the theme's orange-red was deepened to #D2360B — white text
on it measures 4.91:1 (the original #E63E12 measured
4.15:1) — and the urgent family (board/KDS urgent badges,
the urgent KDS card frame) reads visibly louder than, and
hue-distinct from, the maroon primary. Danger separation:
danger stays the theme's bright red #DC2626 (4.68:1 on the
surface), a hotter pure red than the wine maroon, so
print-failed, cancelled and void signals never blend into
the brand colour. Contrast after the swap (computed, then
confirmed on rendered pages): cream on maroon 9.32:1, body
ink on the page background 15.44:1, muted 5.57:1,
muted-strong 8.14:1, state-badge ink on tint 10.75:1. Gold
is a decorative/large-element accent only, never body text.

Verification: rendered spot checks on live pages (board
active tab and primary buttons render maroon with cream
text at 9.32:1; an urgent badge toggled on renders #D2360B
at 4.91:1); customer pass re-run (tools/qa/customer_tw_
shots.py marigold — 77/77 checks, 36 shots in tools/qa/
tw-shots/marigold/); admin sweep re-run (tools/qa/admin_tw_
shots.py marigold — 50 shots in /tmp/admin-tw-shots/
marigold/, scrollWidth clean on every page); board and
register click proof re-run (tools/qa/admin_tw_proof.py —
all actions swap-only; the print-failed row measured 111px
on a searched page, and the Printing problems tab counts
it). Suites at baselines: test_dine_in 57/0, test_takeout
37/0, test_billing 42/0, test_kitchen 22/0, test_register
23/0, test_counter_entry 25/0, test_tamper 101/0,
test_i18n 11/0. The pre-work database backup was restored
at close-out so the seeded floor state is exactly as the
work found it; cleanup ran and the showcase verified at
8 categories / 43 items / 18 tables.

## Item 24 — Bill discount inside the counter payment card; two live defects fixed (owner direction 2026-12-04)

The standalone Bill discount section is gone. The discount
form (same endpoint, same kind/value/label fields, same
hx contract into #bill-body) now renders compactly — one
tinted block, one wrapping row — at the top of the Counter
payment card, above Method/Tendered, via the shared partial
views/staff/parts/bill_discount_form.html. In the open
state, where no payment card exists, the same block sits in
the Actions card above Start billing, so a discount can
still be set before the freeze. The card head shows the
active discount (kind, value, resulting amount, reusing the
summary string); blank kind still clears. The Payments
section, previously spliced inside the old form's select
markup, is now a clean standalone section in the same
position (Items → Payments → Refunds). In the
bill_requested sub-states with no counter collection due
(rest payable by phone, or nothing due), the service
refuses every discount save anyway (a payment made or
pending), so no working path loses its form.

Two defects the owner hit on the live card, both rooted in
the fragment-swap lifecycle, fixed in the same pass:

- Double dropdown on the discount Kind field. Proven from
  the live DOM: on a fresh load the styled select hides
  its native control correctly, but after the discount
  form's own htmx swap the swapped-in select ends up
  enhanced (wrapper and button built) yet without the
  styled-select-native class the hiding rule keyed on —
  the class is added by the enhancer and then dropped
  during the swap settle, on the submitted form's select
  only (the Method select in the same fragment keeps it).
  The native select then renders visibly above the widget.
  Fix: the hiding rule in admin.css now keys on the
  wrapper (.styled-select > select), the component's
  structural invariant, not the JS-added class.
- Keypad invisible after a discount save. The tender
  numpad is built by a one-shot script at page load; a
  #bill-body swap replaces the payment form and the pad
  was never rebuilt, so the cashier lost the keypad after
  the first swap of the page. Fix: the builder in
  admin.js is now a function, still called once at load,
  and re-called for the payment form inside #bill-body
  after each swap of that fragment (bill page only).

Verification (real browser, Playwright, 38/38 checks):
section order and placement at 1440/768/390 in EN and JA
with no horizontal scroll; the full discount cycle from
inside the card — 10% off (¥1,300 → ¥1,170), empty-value
refusal in the flash with totals unmoved, clear back to
¥1,300, ¥100 off (→ ¥1,200) with the receipt label
persisting, 10% again — all fragment swaps, zero full-page
navigations; the native kind select computed hidden
(absolute, opacity 0) on fresh load and after every swap;
the keypad present and visible between Tendered and
Record on fresh load and after every swap; keypad
payments recorded at the discounted totals in EN
(¥1,170 captured, payment on the page and in the
database) and in JA on an open-state session (discount
set in the Actions card, ¥720 after the freeze, ¥720
captured). Suites: test_billing 42/0, test_tamper 101/0.
Cleanup ran; showcase verified at 8 categories /
43 items / 18 tables.


## Functional usage audit + cart steppers + discount auto-apply + stacked bill page (2026-12-04)

A full functional USAGE audit (operate the app like a
person; census of 66 pages / ~740 controls in
~/workspace/restaurant-platform-programme/usage-audit-2026-12-04/)
ran on the Playwright + Chromium rig, admin persona,
tablet-led, EN + JA. Headline result: the invariant
sweep (tools/qa/usage_invariants.py, reusable as the
standing gate after any UI build) covers 360
page x width x language records - zero doubled styled
selects, zero duplicate ids, zero zero-size controls.
Axe after fixes: label / select-name /
aria-required-children all zero (were 912 / 240 / 4
nodes); the rechecked pages (dashboard, categories,
categories/new, tables, items, orders, KDS at 390/768)
report zero violations.

Critical defect found and fixed: customer cart
fragments (dine-in + takeout) were returned as bare
Strings (text/plain), so the CSRF middleware never
injected form tokens into the swapped HTML - any
SECOND quantity change, and checkout after any change,
died with 403. All nine customer fragment answers now
go through a fragment_response() helper (text/html),
mirroring the staff side. Proven in the browser:
takeout + then - then - to the empty-cart state,
dine-in order placed after stepper taps.

Also fixed: branch-switcher aria-label; bulk-category
and items/table-row label gaps; category swatch radio
labels; KDS tabs as a pressed-button group; board
sr-only table headers; board touch targets to 44px;
.badge-optional contrast. One regression the audit's
own fixes introduced (sr-only table-header spans
escaping their scroll container and widening the
document at 768) was caught by the invariant re-run
and fixed by anchoring the cells
(th:has(> .sr-only) { position: relative }).

System-category guard (owner item): migration 44 adds
a partial unique index (one is_system category per
branch) and ensure_system_category inserts with
ON CONFLICT DO NOTHING, re-reading the winner -
proven at the DB level and through the app path
(0 -> 1 -> 1 across two create/delete cycles).
cleanup_fixtures now also covers notices and content
pages (allowlist style, exactly-1-kept safety rails);
its first full run is the proof.

Cart steppers (owner item): both customer carts
(dine-in + takeout) replace the quantity dropdown with
- / + steppers on the register-slip pattern (44px,
catalogue aria-labels, server re-totals per tap, the
existing contract kept exactly: 0 removes the line,
cap 20, Update button remains the no-JS path).

Bill discount auto-apply (owner items): the Save
button is gone; edits auto-apply after a 1.8s debounce
(admin.js, delegated so it survives the #bill-body
swap). A chosen kind with an empty value never submits
(no unprompted flash, totals unmoved); blank kind
clears, and only when a discount is applied; in-flight
submits disable the block's fields. Wording is
catalogue-driven EN + JA ("Discount applied: {} off" /
"{}% off" - "off", never "off the bill"); both note
paragraphs were later removed at the owner's word,
with the orphaned CSS and catalogue entries cleaned
up. One real bug was caught by the proof itself: the
in-flight flag never cleared because htmx dispatches
afterRequest on the swap target, not the form - the
handler now matches via detail.elt.

Bill page stacked layout (owner item): the bill
detail page renders as one centred stacked column
(.bill-detail-stack, max-width 880px) at every width -
summary strip, payment card, items, payments, refunds,
actions - inside the unchanged admin shell.

Verification (real browser, Playwright): the discount
matrix at 1024 EN (debounce holds at 1s, lands by
~2.6s, rapid typing never fires mid-typing, guard,
percent re-apply, label persistence, blank-kind
clear, re-apply) and at 390 EN + JA; a keypad payment
at the auto-applied total captured exactly (session
closed, remaining 0); stacked-layout measurements at
390/768/1024/1440 EN + JA (column centred, gaps equal,
zero horizontal scroll) with payments completed at
1440 and 390; screenshots in the audit folder.
Suites: billing 42/0, tamper 101/0, takeout 37/0,
dine_in 57/0, branches 37/0. test_menu is 34/3 -
proven identical on the base tree (stash test), a
pre-existing failure in the bulk-preview / CSV-import
preview checks, recorded in FINDINGS.md. Cleanup ran;
showcase verified at 8 categories / 43 items /
18 tables / 1 notice / 1 content page. Everything
uncommitted for review.


## Item 25 — Premium-casual design upgrade in Marigold & Maroon (owner direction 2026-12-04)

The owner was shown a polished restaurant ordering design
and directed: close the gaps, keeping our originality. The
craft is adopted; the identity stays Marigold & Maroon —
maroon (#7F1D2D) takes the strong-primary role, our gold
(#E8A317) the accent, the cream ground is already ours.
Presentation layer only: no behaviour, money-rule or data
changes; every endpoint, field name and hx contract is
untouched. Gap → change → expected result:

1. Typography. The site linked Google Fonts, but the CSP
   (style-src/font-src 'self') blocked them, so every page
   rendered in fallback fonts. → Self-host two variable
   woff2 files under views/assets/fonts (Fraunces for
   display, Inter for UI; OFL licence files alongside),
   declare @font-face in style.css, drop the dead Google
   links from the customer layouts and the staff base.
   Serif applies to the wordmark, page H1s and display
   moments in EN; JA headings stay sans bold (the serif
   carries no kana). Expected: fonts actually load
   same-origin, no CSP change, no external request.
2. Geometry and shadow tokens (customer layer). → Primary
   buttons become full pills; cards settle on the 16px
   radius with the soft warm shadow steps; section rhythm
   opens to 20–24px. Urgent/danger tokens untouched; every
   text-bearing contrast stays ≥ 4.5:1. Expected: the same
   pages, visibly calmer and rounder, colours unchanged.
3. Customer shell. The header's inline nav links move out.
   → Header slims to brand (serif shop name) + table chip +
   language toggle; a floating bottom pill navigation
   (dine-in: Menu / Cart / Orders / Bill; takeout: Menu /
   Cart / Status) with the active entry filled maroon, set
   from the path by app.js (the menu tabs' scroll-spy is
   the same JS-owned pattern), and the floating cart pill
   becomes maroon with a gold count badge, stacked above
   the nav. Body bottom padding grows so no content can
   hide under either float. Expected: one-thumb navigation
   at every width, zero obscured controls in the gate.
4. Menu pages.Category tabs carry a small gold dot motif (a CSS ::before dot; cream when the tab is active) — no category imagery exists in the data, so no thumbnails are shown.
   The photo fallback asset (no-image.svg) is redrawn as a
   designed tile — marigold tint ground, gold ring, maroon
   serving-dome mark — because 0 of the 43 showcase items
   carry a photo today. The popular rail already exists and
   keeps its place. Expected: the reference's card rhythm
   with our data as it is.
5. Item detail page (the pop-up stays rejected; the
   richness pours into the page). → Large photo, category
   chip row, option groups as checklist-style rows with
   +¥ deltas (existing markup, new dress), the quantity
   stepper's buttons become circular, the note field —
   which already exists as a per-item note — becomes a
   textarea with the same name and limit, and the Add
   button becomes a full-width pill. Expected: the detail
   page carries the same information density as the
   reference's overlay, as a page.
6. Order status. The steps list already exists. → It is
   dressed as a tracker: connecting line, done steps get a
   maroon disc with a cream check, the current step a gold
   ring, upcoming steps quiet. Expected: Placed → Cooking →
   Served reads at a glance in both languages.
7. Customer bill. → The per-rate tax rows move into a
   pale-gold tinted breakdown box inside the summary card
   (a wrapping div in bill_body.html; the staff bill page
   keeps today's stacked layout, token polish only).
   Expected: the tax the customer sees is grouped and
   labelled, amounts unchanged.
8. Empty states. → The empty cart (dine-in and takeout)
   becomes a designed card: message plus a filled pill
   call-to-action back to the menu, replacing the bare
   paragraph and text link. Expected: an empty cart looks
   intentional, one tap back to ordering.
9. Admin login. → A centred calm card on cream with our
   own medallion: a maroon-ringed circle carrying a serif
   EK monogram above the existing brand line. Other admin
   screens hold for a separate pass. Expected: the login
   feels like the same house as the customer side.

Verification (planned, results appended below): cargo
build clean; the usage invariant gate at zero violations
(360 records); axe label/select-name stay zero; a real-
browser visual pass at 390/768/1024/1440 in EN and JA,
screenshots read by eye (home, menu, item, cart, orders,
bill, admin login); one dine-in and one takeout order
placed end to end; suites at baseline (dine_in 57,
takeout 37, billing 42, tamper 101, branches 37, i18n 11;
menu 34/37 is the known pre-existing state); cleanup and
showcase verify (8/43/18, notices 1, pages 1); a dedicated
self-review of the full diff. Everything uncommitted.


## Item 25 addendum A — admin pass (same rules: presentation only)

Mapping (gap -> change -> expected result):

- A1 KPI cards: the analytics page already renders stat cards; the
  lead card now carries the headline figure on maroon with cream
  type. Other list pages have no stat strip in their view data, so
  none was invented. Expected: one dark lead card, rest light, no
  duplicated strips.
- A2 Status pills: the existing badge family kept its class names
  and meanings; fills were harmonised into one vocabulary (gold
  tint = waiting/draft, sage = live/paid, rose tint = closed,
  pale red = failed). Expected: the same status reads the same
  colour on every screen that uses the shared badge.
- A3 Top bar: a global orders search (GET to the orders list's
  existing free-text query) and a maroon counter-entry shortcut
  pill were added to the top bar, each gated on the same
  permissions as their sidebar entries; the search hides below
  980px where the orders page's own search takes over. Expected:
  searching a pickup number or phone from any admin page lands on
  the filtered orders list.
- A4 Searchable dropdowns: styled selects with more than 8 options
  now open with a filter box at the top of the panel; typing
  filters rows, picking is unchanged, the native select remains
  the value carrier. Expected: long lists (categories, tables)
  can be narrowed by typing, with identical submitted values.
- A5 Register: the closing form's denomination counts (already a
  feature) are laid out as a compact grid; the cash page's
  existing Cash in / Cash out forms are presented behind a
  segmented toggle (both forms stay in the DOM with their own
  endpoints; without JS both stack as before). Expected: same
  data captured, faster to scan and record.
- A6 Settings affordance: editor forms that already opt into the
  unsaved-changes guard now keep their Save button disabled until
  the form is dirty; Delete buttons (danger / formaction) are
  never disabled by this. On/off settings in the labelled check
  rows render as toggle switches. Expected: no accidental
  no-change saves; switches read at a glance.
- A7 Dashboard alerts: the dashboard already surfaces print
  failures and staff calls as alert rows on the analytics page;
  no new signal was invented, so nothing changed here.
- A8 Seats/capacity on tables: NOT built — the tables data has no
  capacity field. Owner decision.
  **Update 2026-12-06: BUILT** (owner brief, Part B). Migration 47
  adds a nullable `dining_tables.seats` (1–99, blank = not set). The
  admin create form and each row's edit form take it (rename without
  the field keeps the seats; blank clears; 0, 100, `abc` and negatives
  are refused with a catalogue message). The tables list has a Seats
  column, and the billing floor tile reads "Table-3 · 4 seats" /
  "Table-3 · 4席". Suite PB-01 (dine_in); browser proof at
  768/390/1440 in EN and JA (WORKBOOK_SPEC_ALIGNMENT §12.1).

Reference-side defects noted during the study (not imported):
pagination/footer mismatches, a fully-paid bill listed as
unsettled, two words for one kitchen stage, duplicate sign-out
controls, category shares totalling 101%.

## Item 25 addendum B — defects found and fixed during this build

- D-8 (self-introduced, caught by eye in the visual pass): the
  bottom-nav cart badge conditional in both customer layouts
  carried a stray `}` after the template `{% endif %}`, rendering
  the attribute as `hidden}` — so the empty-cart badge showed a
  gold "0" on every customer page. Fixed at the template root in
  both layouts; the CSS `[hidden]` re-assertion stays as a guard
  for the flex-item badge. Before: badge "0" visible on menu,
  status and confirmation screenshots. After: badge absent at
  count 0, present with the count when the cart has items
  (re-proven in the visual pass).


## Item 26 — adoption raised to ~85% (owner direction 2026-12-04 19:22)

Three conversions join the build:

- M1 Item-detail modal: with JS, menu card photo/title clicks open
  the item in a modal over the menu (large photo, close button,
  chips, option groups, circular stepper, note field, Add pill
  with a live price that reprices on options and quantity). The
  modal loads the detail page and lifts its own blocks, so the
  page remains the single source of truth; without JS the same
  links land on the detail page as before, and deep links are
  unchanged. The add posts through the existing fragment
  contract, so the cart bar, badge and toast update exactly as
  the quick-add does. Expected: the in-menu experience matches
  the studied pattern while every existing path keeps working.
- M2 Dark admin sidebar: the desktop sidebar takes a warm-ink
  dark treatment (#2A1A1E family) — cream links, gold section
  headings, maroon active pill with a gold edge; the top bar
  stays light. No layout or responsive change (the sidebar is
  already absent at phone/tablet widths). Expected: the admin
  reads as one designed system with the customer side.
- M3 Hero in full: the home hero gains the large circular dish
  visual bleeding off the panel's right edge, serif headline
  (EN), gold pill CTA on the maroon panel. No suitable dish
  photo exists among the item images (the single upload is a
  test document screenshot), so the circle carries the designed
  cloche medallion as the fallback, ready to take a real photo
  by changing one image source. Expected: the landing makes the
  same first impression without borrowed imagery.

The adoption mapping is recomputed in the results addendum
against the ~85% target.

- D-9 (Item 26, caught by the modal click-through at 390px):
  the item modal's backdrop sat at z-index 90, below the
  floating bottom nav (250) and cart bar (200), so the nav
  intercepted taps over the sheet's lower area — the Add pill
  was unclickable at phone width. The backdrop now sits at
  280: above the nav and cart bar, below the toast region
  (300) so add confirmations and error toasts still land on
  top. Re-proven in the modal QA (add completes, toast and
  badge update, modal closes).

- D-10 (Item 26, caught by eye in the modal screenshot): the
  modal sheet's background referenced a --bg token that does
  not exist in the customer layer (the page background token
  is --paper), so the sheet painted transparent and the menu
  showed through the modal's text area. Fixed to var(--paper);
  re-proven in the follow-up modal pass.

- D-11 (Item 26, caught by the takeout modal add): two faults
  in the modal's hand-rolled submit. (a) It sent the form as
  multipart FormData; the form/CSRF layer reads urlencoded
  bodies only, so the token never arrived and the add was
  refused 403 — the submit now sends URLSearchParams, exactly
  like the native submit. (b) It treated the cart bar's
  presence as the only success signal; the probe showed the
  takeout answer in fact carries the bar fragment too, but
  the handler now swaps whichever of the bar / badge
  fragments the answer carries and closes on either, so it
  no longer depends on one flow's fragment set. Re-proven
  in the modal QA for both flows.

## Items 25+26 — results (2026-12-04, uncommitted on 39a88a6)

Verification, all on the final tree: cargo build clean;
cargo fmt --check clean; the usage invariant gate re-run end
to end — 360/360 records ok, zero violations, axe label and
select-name still zero (residual classes unchanged:
color-contrast, empty-table-header, link-in-text-block).
Suites at baseline, each proven standalone: dine_in 57/0,
takeout 37/0, billing 42/0, tamper 101/0, branches 37/0,
i18n 11/0. (A back-to-back battery showed dine_in 55/57 and
a stuck takeout run; both were traced to the suites sharing
the :3200 server lifecycle back-to-back, and both suites pass
clean standalone on the identical tree — recorded here so the
battery numbers are never mistaken for regressions.)
Real-browser passes: full takeout flow (menu → item → cart →
checkout → pickup T-101 → status) and full dine-in flow
(token → menu → stepper → order 5919 → bill with tax box);
modal proven for both flows — opens from photo and title,
live repricing by quantity (¥1,050 → ¥2,100) and by priced
option (¥700 → ¥930), note field carried, add closes the
modal with toast + badge/cart-bar updated, Escape closes,
no-JS lands on the detail page unchanged. Styled-select
filter probe passed (36-option branch list narrows to the
typed match, native value stays in sync). Cash in/out toggle
proven as a register-manager fixture account (the dev admin
lacks register_admin by design). Showcase restored after
cleanup: branch 1 = 9 categories (8 + exactly 1 system),
43 items, 18 tables, 1 notice, 1 page. Defects found and
fixed inside this build: D-8 (badge attribute), D-9 (modal
z-index), D-10 (modal background token), D-11 (modal submit
encoding + success signal) — see addendum B.

Adoption tally against the ~85% target — 28 patterns mapped:
19 adopted outright (cream/white cards, pill buttons, serif
display + sans UI, 16px radius + warm shadow system,
photo-forward cards, the item modal in full, floating bottom
nav, floating cart pill, 3-step tracker, pale-gold tax box,
designed empty states, bold prices, hero in full, status-pill
tint vocabulary, topbar search + New order pill, denomination
grid presentation, cash segmented toggle, dirty-state Save +
switch toggles, dark sidebar); 5 adapted (category pills carry
a gold-dot motif — no category imagery exists; KPI cards
aligned on analytics, the only page whose view model carries
stat data; dropdown search = filter inside the styled-select
panel with the native select as carrier; letterspaced
micro-labels applied where label elements exist; dashboard
alert pills were already present and needed no work);
4 not adopted, all blocked by data or structure rather than
craft — Popular row section (flags exist and surface as
badges/chips instead), the Seats field (no capacity column),
settings tabbed sections (no tab structure in our settings
pages), a takeout status tracker (the status page carries no
step data). 24 of 28 patterns adopted or adapted ≈ 86%.
Photo coverage: 1 of 43 items has an image, and that image is
a test-upload document screenshot, so every card and the hero
currently render the designed fallback visual; real dish
photography is the single largest remaining visual gap and is
a data task, not a design task.

## Item 27 — TIMuRu rebrand, category-pill centring fix, hero dish photo (owner direction 2026-12-04, uncommitted)

The restaurant's real name is Timuru, styled TIMuRu in
Latin display text. The admin shell branded itself with
the generic system name in the page titles, the topbar
brand and the login card; the shop profile still carried
the old showcase name, which drives the customer header,
the printed tickets and the refusal pages.

Rebrand, as built. Admin: the staff base layout title
suffix and topbar brand, the kitchen and service page
titles, the login page title and brand line now read
TIMuRu (with the existing Admin / 管理画面 suffix kept);
the login medallion's serif monogram changed from EK to
T in the same maroon-ring treatment; the staff error
page title now reads TIMuRu Admin. Customer: the base
layout's default title and the landing catalogue title
(EN and JA) are TIMuRu, so the home title and hero
headline carry the name; the config fallback shop name
(the value used when a branch profile name is blank)
is TIMuRu as well. Settings: branch 1's shop profile
name was set to TIMuRu, so the customer header, hero
profile card, receipts and kitchen tickets print the
real name. The i18n suite's landing-language probe was
re-pointed at the EN landing guidance sentence, since
the landing title is now language-neutral; the check's
intent is unchanged. Left alone deliberately: the
"Restaurant Owner" permission-bundle label (a role
name, not the shop's), code comments that describe the
system generically, the teal favicon glyph (no name in
it), and every crate / repo / database identifier.

Defect D-12 — the active category pill could rest
outside the visible strip (owner report 2026-12-04
20:53, phone screenshot: the maroon active pill sat cut
off at the strip's right edge, so the customer could
not see which category was selected). Named hunting
pattern: an active or selected control must never rest
outside its scroll container's visible area. Fix, in
menu.js (shared by the dine-in and takeout menus): a
centreTab step runs at every activation — a tap on a
tab, and every scroll-spy activation while the page
scrolls — and scrolls the strip itself horizontally so
the active pill sits centred. The computation reads the
pill and strip rectangles and sets only the strip's
horizontal scroll (smooth, or instant under
prefers-reduced-motion), so the page never moves
vertically, and the customer's own strip scrolling is
untouched between activations. Proof, Playwright at
390: takeout tap on the Tandoori tab — active pill
centre exactly at strip centre (delta 0), fully
visible; takeout scroll-spy into the Nepali section —
delta 0, fully visible, and window.scrollY identical
before and after the centring settled (3966 = 3966, no
vertical jump); takeout tap at 1024 — fully visible,
33px off centre where the strip reaches its scroll
end; dine-in tap at 390 — delta 0, fully visible.
Screenshots read by eye show the maroon pill centred
in the strip in every case.

Hero dish photo (owner direction 2026-12-04 20:54).
The landing hero's circular bleed-off visual was the
designed medallion asset; it is now a real dish photo.
Data path, within existing structures: a new menu
repository lookup returns the stored image of the
branch's recommended item (falling back to a popular
item, then any active imaged item; a lookup failure
degrades to no photo), the controller serves its
medium derivative, and the template renders it in the
same circular frame — the medallion asset remains the
rendered fallback whenever a branch has no item photo.
Hero layout, panel, headline and CTA are untouched.
On the showcase data the pick is the tandoori chicken
photo (recommended flag, first by display order).
Verified by eye at 390 and 1440, EN and JA: the real
photo sits in the gold-ringed circle bleeding off the
panel edge, layout unbroken. The no-photo fallback was
not re-shot: forcing it would mean stripping the photo
data the item-photo pass just uploaded; the fallback
render is the pre-change medallion state already on
record in this item's screenshot set. One pre-existing
trait noted, not changed (the hero layout is frozen by
the brief): at phone width the circular visual overlaps
the right end of the guidance line, exactly as it did
with the medallion.

Verification. cargo build clean, cargo fmt --check
clean. Suites at baseline: i18n 11/11, dine_in 57/57.
Cleanup run afterwards; showcase verified: branch 1 =
43 items (all 43 with photos), 9 categories, 18 tables,
1 notice, 1 content page, shop name TIMuRu. Sibling
servers healthy after every restart (EC 200, hiroba
404). Everything in this item is uncommitted, on top
of the uncommitted Items 25/26 tree.
