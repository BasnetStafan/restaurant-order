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
