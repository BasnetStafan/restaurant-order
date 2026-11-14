# Agentic Commerce reference audit

Written 2026-11-14 under Basnet's governing directive (19:44):
the existing Agentic Commerce application
(~/projects/agentic-commerce on sagar) is the primary
technical and functional reference for restaurant-order.
Inspect before changing anything; reuse its architecture,
patterns and working functionality; do not assume a feature
is complete because it exists — verify; never delete
existing functionality without justification and Basnet's
explicit approval.

Method: read-only inspection of the EC project (schema
migrations, models, repositories, services, controllers,
templates, scripts) on 2026-11-14, cross-checked against
this project's tree and live database. EC state values:
VERIFIED = implemented and evidenced in code/schema/tests;
PARTIAL = implemented with a named gap; ABSENT = no such
concept. Dispositions for the restaurant platform:
REUSE = the EC code/pattern already runs here or ports
directly; ADAPT = EC pattern, restaurant shape; NEW =
no EC counterpart, restaurant-born; OUT = deliberately
excluded by a fixed point.

Fixed points every disposition respects (Basnet's decisions,
2026-11-14): phone-only ordering with no account wall; the
server runs on a PC inside the restaurant LAN; dine-in +
takeout scope; KOMOJU payments as built in Session 5;
printed receipts stay Japanese; no silent changes to
financial rules; review-before-commit.

## Headline findings

1. The restaurant platform already stands on the EC
   skeleton: same workspace shape, configuration crate,
   session/CSRF/logging layers, design system, per-surface
   log files, PRG back-office rules, audit-trail discipline.
   The reuse programme is mostly a matter of finishing it,
   not starting it.
2. EC's sellable unit is the variant COMBINATION
   (axes -> options -> combination rows carrying stock and
   optional own price). EC has NO modifier/add-on concept
   and NO option registry — the restaurant's price-delta
   options (Session 2) and Basnet's Phase D master registry
   are restaurant-born designs with no EC original to copy.
   The EC pattern they should still honour is structural:
   register once in admin, snapshot name+price onto the
   order line at placement.
3. The biggest unverified-by-us EC machinery that the
   restaurant deliberately does NOT have: member accounts
   (excluded by the phone-only fixed point), product stock
   with its append-only ledger (the restaurant's sold-out
   flag is the deliberate substitute today; ingredient
   stock is a future, approval-gated domain), coupons
   (propose-only by the money rule), mail (no mail surface
   exists in this project at all).
4. One live lesson from this evening: the Phase 7 defect
   (register_pay_at fields pasted into the PrintJob struct,
   500ing /admin/orders and looping the print worker) is
   exactly the failure mode this audit exists to prevent —
   a row struct was extended in one place while its SELECT
   lists lived elsewhere. EC's discipline of one shared
   COLUMNS constant per repository table is the standing
   guard; §15 records the rule.

## 1. Architecture

EC state: VERIFIED. One Rust workspace (server / app /
configuration crates), Axum + Askama + htmx + vanilla JS,
PostgreSQL via sqlx, migrations embedded at compile time
and run at boot, integer yen (BIGINT) end to end, typed
config.toml with secrets only from the environment,
AppRole split (one process can serve storefront, admin or
all), supervised background workers, per-surface log files.

Restaurant: REUSE — already identical in shape (this
project was scaffolded from EC file-by-file in Session 0;
see the reconciliation in §17). Differences that are
deliberate: port 3200; two session layers (staff +
customer-phone) instead of EC's member + admin pair; no
AppRole split (one in-store process is the deployment
unit); background workers are the print worker and the
prepay sweeper instead of EC's mail/LLM workers.

Regression risk: none — the shapes are the same by
construction. The risk to guard is drift: new restaurant
modules must keep the one-way flow
routes -> controllers -> services -> repositories ->
models that both codebases share.

## 2. Schema and migrations

EC state: VERIFIED. 37 migration files; the initial schema
carries 51 tables (products and their satellites, members,
orders, payments, CMS, mail, stock ledger, agent). Money
columns BIGINT; every mutable table carries
created_at/updated_at with the shared set_updated_at()
trigger; staff-edited tables carry updated_by (added
project-wide by EC migration 20261101000037); ledger-style
tables are append-only with the runtime role denied
UPDATE/DELETE.

Restaurant: REUSE — the same conventions were adopted from
the foundation migration on (19 tables today). Two
convention gaps worth naming: (a) EC's audit-columns
migration shows the end-state discipline — every
staff-edited table gets updated_by; the restaurant has
followed it per feature so far and should keep doing so
per migration, not in a later sweep; (b) EC names one
COLUMNS constant per table in its repositories — the
restaurant does this for orders/payments/print jobs/table
sessions and must do it for every new table (see §15).

## 3. Auth and sessions

EC state: VERIFIED, two identities. Admins: `admins`
table (email, Argon2id password hash, display name,
last_login_at) plus migration 20261101000003 — role
('owner' | 'staff'), permissions TEXT[] of area keys
(sales, products, content, mail, store, settings),
is_active. The owner holds every area and manages the
other accounts; staff hold only their listed areas, and
the layout hides what they cannot use (layout.can_* in
the admin shell). Deactivation takes effect on the next
request; the account row is never deleted (audit rows keep
pointing at it). Members: full account system (see §7).

Restaurant: ADAPT — already done for the base shape. The
staff surface re-derived EC's admin session (own cookie,
path /admin, CSRF inside the session layer, IP guard
outermost, in-memory login throttle, credential
fingerprint over the staff row, append-only staff audit).
What the restaurant does NOT yet have is EC's
role/permissions layer and self-service admin management:
the staff table carries no role or permissions columns,
and accounts exist only via the bootstrap env pair. That
gap is exactly Phase E's brief; the audit's re-grounding
for Phase E is in the roadmap (single-role + active flag
now, EC's area permissions as the documented upgrade
path — the restaurant staff schema does not carry roles
today, and adding the matrix is a Basnet decision, not a
silent extension).

Customer side: EC's member accounts are OUT (fixed
point); the restaurant's phone-session identity (table
token hash for dine-in, phone-number verification for
takeout status/reorder) is the deliberate substitute, and
capabilities EC hangs off the account (favourites, order
history, reorder) were re-based onto the phone session in
the bring-in pass.

## 4. Admin dashboard and navigation

EC state: VERIFIED. Sidebar shell: brand, nav search,
sectioned nav （販売 / 商品 / コンテンツ / メール配信 /
店舗・設定） with per-area permission hiding and active
states, user/logout in the side foot. Dashboard: today's
orders and sales stat cards, attention cards (unshipped,
open inquiries, low stock), recent orders, a 7-day sales
chart, an operations-status table. Page composition
grammar: admin-page-head + primary action, admin-note,
admin-filters, admin-table with badges and right-aligned
numbers, admin-form-section blocks with required/optional
badges and field help, PRG saves returning to the record's
own page.

Restaurant: ADAPT — the shell was ported in Phase 5 of the
2026-11-14 build (sidebar with only the restaurant's
sections, English) and the page grammar was applied to
every staff page in Phase A of the current run, including
the class audit (every template class resolves in the
served CSS). The dashboard remains thinner than EC's
(counts + recent audit activity + today line); EC's
stat-card set has a clear restaurant form (today's
orders, today's sales, open sessions, failed print jobs,
open calls) — recorded as a roadmap item, not silently
expanded during Phase A.

Regression risk: the EC shell's admin.js logout-confirm
binding is Japanese-text-sensitive; the port already
sidesteps it (documented in the Phase 5 report). Any new
sidebar section (Content in Phase B, Options in Phase D,
Staff in Phase E) must register its nav key on every page
struct of that section or the active state silently drops.

## 5. Storefront

EC state: VERIFIED. Catalogue home with composed sections
(home_sections / home_slots: new arrivals, ranking,
events, staff picks), category pages, search with
suggestions, product detail with the variant picker,
reviews, favourites on the account, recently viewed,
postal-code autofill, breadcrumbs owned by the frontend.

Restaurant: ADAPT — the menu board is the storefront.
Brought over in restaurant form in the bring-in pass:
EC card grid (Theme A), category navigation as sticky
tabs + scroll-spy over one board (EC's separate category
pages are OUT — a menu is one board), live client-side
search filter instead of server search (the board is one
page; JS-first rule), quick-add with out-of-band toast /
badge / bottom bar, favourites and reorder re-based on
the phone session, server-rendered breadcrumbs (a
recorded deliberate divergence: the item page knows its
category server-side), the full tax-display rule. The EC
home showcase is OUT (the menu IS the home). Card photos
at 2:1 today; Phase C of the current run enlarges them.

Regression risk: menu.js measures header/tab heights at
runtime for the sticky offset, so layout changes to the
header or tab bar must be checked against the scroll-spy,
not just eyeballed (the Phase 6 chip shrink verified
this). Any change to card markup must keep the data-name
attribute the search filter reads.

## 6. Products and categories

EC state: VERIFIED. products (51-column table: tax-
inclusive BIGINT price, sale price + window, discount
percent as a label only, status public/draft/archived,
publish window, category_id FK RESTRICT, SEO/delivery
fields, cost price admin-only) + product_images gallery +
tags. Admin: full CRUD with filters/sorts/tabs/paging,
archive instead of hard delete, CSV export/import with a
preview batch, stock-history view. categories: one table
(name, unique slug, parent_id self-FK — hierarchy exists,
storefront effectively presents it flat), delete refused
while products or children exist, retirement =
is_active=false. Storefront reads filter
status='public' + publish window everywhere.

Restaurant: ADAPT — menu_items / menu_categories carry
the restaurant subset (JA + optional EN names and
descriptions, tax-inclusive price, bare tax rate 8/10
instead of EC's tax classes — see §10, printer target,
sold-out flag, highlight flag, single image instead of a
gallery, display order). Admin CRUD follows EC's page
grammar and the same no-hard-delete shape (items and
categories deactivate; there is no delete route). CSV
import/export for menu data is PROPOSED in the bring-in
inventory and still unbuilt (roadmap). EN name/description
fields have no EC counterpart (EC is Japanese-only) —
they are the restaurant's bilingual requirement, not a
divergence to fix.

## 7. Variants and options — the Phase D evidence

EC variants: VERIFIED, and they are the sellable unit.
Model (all in the initial schema):
- product_variant_axes (product_id, free-form name like
  サイズ or カラー, sort_order) — per product, never
  shared between products;
- product_variant_options (axis_id, value, sort_order),
  unique per axis;
- product_variants — one row per COMBINATION of one
  option per axis: option_signature (option IDs in axis
  order, '-'-joined; empty = the default variant of an
  axis-less product, which every product has), stock INT,
  optional own price_yen (falls back to the product's
  effective price), SKU/JAN (partial-unique), own image,
  is_enabled, incoming qty/date bookkeeping;
- product_variant_option_links joins combinations to
  their options.
Admin: no separate variant screens — axes, options and
the combination grid are sections of the product
create/edit form; limits 5 axes x 5 options x 125
combinations; saving regenerates combinations and
protects ones already referenced by orders. Customer:
the detail-page picker (JSON-driven) resolves a
combination; multi-variant products are never quick-added
from a card; cart_items.variant_id is the line identity;
placement freezes variant_id + variant_label + unit price
+ tax snapshot onto order_items.

EC options (add-ons/modifiers): ABSENT. There is no
product add-on, modifier or option-group table or flow
anywhere in EC. The nearest concept is order-level gift
options (noshi code + gift message on the order, free,
fixed code list, migration 20261101000021) — chosen once
per order at checkout, carries no price, attaches to no
product. Nothing in EC attaches a priced choice to a
single product except the variant combination itself.

Restaurant today: item_options / item_option_values
(Session 2) — per-item single-select groups whose values
carry a signed price delta; the customer picks exactly
one value per group on the item detail page; cart and
order lines snapshot option name + value name + delta
(order_item_options), so later registry edits never
rewrite history.

Disposition for Phase D (Basnet's master-registry
instruction): NEW — build as specified, because there is
no EC original to reuse and EC's variant combinations
answer a different question (which stock-bearing unit,
at which absolute price) than restaurant modifiers
(which priced extra on this dish). The EC discipline
Phase D must still honour: (a) registration lives in
admin, in the EC page grammar, with the searchable-
selector pattern for long lists; (b) the customer picks
on the detail page (Basnet's standing ruling — no
pop-up); (c) placement snapshots names and deltas, which
the current schema already does; (d) combination-style
absolute price variants (a size that is a different base
price rather than a delta) are NOT part of Phase D — if
a real menu needs them, EC's axis/combination model is
the reference and it arrives as its own phase with
Basnet's approval.

Regression risks Phase D must design against: cart lines
reference option_value_id (cart_line_options FK) while
also snapshotting names — the migration must remap live
cart references through the old->new value map, or clear
them deliberately; reorder-from-history resolves snapshot
options against current groups BY NAME, so renaming a
registry group silently breaks reorder matching for old
orders (the resolution already tolerates misses by
skipping the line — keep that tolerance); the menu
cards' has-options test (item_ids_with_options) must read
attachments after the migration, or optioned items would
wrongly quick-add.

## 8. Inventory

EC state: VERIFIED. Stock is an integer on
product_variants and nowhere else; an append-only
stock_adjustments ledger (delta, reason
order/cancel/refund/manual/initial, order_id, admin_id)
records every movement, written by the same transaction
that moves the quantity; placement decrements under
SELECT ... FOR UPDATE in variant-id order after
re-validating availability; cancel/refund restocks
exactly once (orders.stock_restocked_at guard); no
cart-time reservation — carts only cap quantity at
current stock; products can opt out (track_stock=false)
or oversell (allow_backorder); low stock (variant sum
<= threshold) surfaces on the dashboard and in a daily
alert mail.

Restaurant: OUT for products, by design — a kitchen does
not decrement a dish counter; the sold-out flag (manual,
per item, one tap on the items list) is the restaurant
substitute and it is what the floor actually uses.
ADAPT (future, approval-gated): the ledger pattern is
the reference for ingredient stock IF Basnet approves
that domain — ingredients would move by recipe
consumption at order placement, with the same
append-only movement discipline (StockMovement in the
target architecture). Nothing in the current phases
builds it; the sold-out flag must not be silently
replaced by a stock count.


## 9. Customer accounts and checkout identity

EC state: VERIFIED. users table (email + Argon2id hash,
profile and address fields, withdrawal timestamp),
pending_registrations (email-verification-first signup),
password_resets, user_identities (SNS login),
member_addresses (address book), email_changes,
user_recovery_codes, withdrawal_codes. Orders carry
user_id NULLABLE plus the full buyer/address snapshot on
the order row — but there is NO guest checkout in EC:
the store is members-only (user_id is NULL only on
AI-agent orders placed under a guest session). The
account is the only path (mypage, order history,
favourites, addresses, cart merge at login all hang off
it); a non-member's only capability is order lookup by
order number + email. Accounts also carry optional TOTP
two-factor (members and admins alike) and the
(email, IP) / (IP) login throttles this project reuses.

Restaurant: OUT for accounts (fixed point — and per
Basnet's 19:47 usability ruling, this is the correct
resolution: a diner at a table should reach the menu in
one scan, not a signup form; every account capability
has a phone-session form, §3). The restaurant's identity
substitutes: table token (hash only) for dine-in;
name + phone number at takeout checkout, verified by
re-entry for status and reorder. ADAPT note: EC's
order-row buyer snapshot discipline is already the
restaurant's (takeout orders snapshot name + phone).

Regression risk: takeout phone numbers are personal
data collected for pickup contact only — the bring-in
inventory already rules out campaigns; any future
feature that reads orders.customer_phone must honour
that purpose limitation.

## 10. Pricing, tax, discounts and coupons

EC state: VERIFIED (product-side fields in §6): all
prices integer-yen and
tax-inclusive; effective price = sale price inside its
window else list price; discount_percent is a display
label that never moves money; tax is modelled as CLASSES
(standard 10 / reduced 8 / exempt 0 / out-of-scope 0)
with dated RATES resolved for the order date, tax
extracted from the inclusive total once per class with
one configured rounding mode, and order_tax_breakdowns
persisted per order.
Coupons: VERIFIED. coupons (code, fixed discount_yen
> 0, min_subtotal_yen, max_uses usage cap, active flag,
starts_at/ends_at window) + user_coupons (per-member
grants, once-per-user enforced for members). One code
per order (the cart holds it until placement),
snapshotted as orders.coupon_code + orders.discount_yen;
the discount enters the totals before tax extraction,
so per-class breakdowns stay consistent with the
receipt.

Restaurant: REUSE for the tax core — the restaurant
carries EC's tax.rs model (tax_from_inclusive, once per
class, configured floor rounding) and both carts plus
the bill show per-class breakdowns. Deliberate
simplifications: the item carries a bare rate (8 or 10)
instead of a tax-class row (a menu has only the two
food rates; exempt/out-of-scope classes have no menu
counterpart today), and there are no sale prices or
discount labels. ADAPT (propose-only, money rule):
coupons — the bring-in inventory already works out the
only safe shape (discount inside tax-inclusive totals
before the per-class split, KOMOJU charges the
discounted total, the bill freeze snapshots the
discount). Phase status: NOT built; it stays a roadmap
item awaiting Basnet's explicit go-ahead, and the fixed-
yen EC coupon is the reference model if he approves it.

Regression risk: any future discount or fee (delivery
fee included) that is added AFTER the tax split would
silently break the 内消費税 reconciliation on receipts —
the audit fixes the rule here: money adjustments land
inside the inclusive totals before the split, always.

## 11. Payments and status handling

EC state: VERIFIED. payments table per order: provider,
method (credit_card, konbini, paypay, cod, agent_test),
status, amount + refunded amount, provider session /
payment IDs, external order number, deadline,
instructions URL, captured_at. A payment_gateway TRAIT
has two provider implementations — KOMOJU (cards,
konbini, PayPay; its refunds are dashboard-manual, the
app auto-cancels only pre-capture sessions) and Stripe
via Stripe Link (full/partial refunds in-app) — plus
cash-on-delivery with no gateway. The boundary
translates provider objects at the client edge;
webhooks are HMAC-verified over the raw body with an
event ledger (webhook_events); a supervised
reconciliation sweep re-checks sessions. The restaurant
brought over only the KOMOJU leg (Session 5) — Stripe
has no restaurant role today.

Restaurant: REUSE — Session 5 brought the KOMOJU
machinery over in adapted form (komoju.rs client, raw-
body HMAC webhook with the event-id ledger and the
forget-on-failure redelivery rule, return-page re-check,
idempotent capture application, amount-mismatch refusal)
and re-based it: dine-in payments hang off the TABLE
SESSION (a bill may be split across several payments —
a shape EC never has, because an EC order is paid once),
takeout prepay hangs off the order. Counter cash /
external card are first-class recorded methods with the
drawer kick only on cash receipts. The EC reconciliation
sweep's restaurant form is the prepay sweeper (expires
stale awaiting_payment orders).

Verified-open items (stated since Session 5, unchanged):
a human completing card entry on KOMOJU's hosted page,
and real webhook DELIVERY from KOMOJU, are both
unproven — the dev box has no public inbound URL; the
receiver, signature and application legs are proven
locally against the real KOMOJU test API.

Regression risk: the split-payment close rule (session
closes when captured total covers the frozen bill) is
money logic — any Phase B-E change that touches
billing_service must re-prove the Session 5 scenarios,
including the amount-mismatch refusal.

## 12. Orders

EC state: VERIFIED. orders (buyer/address snapshot,
subtotal, discount, shipping, COD fee, total, coupon
code, status received -> preparing -> shipped ->
delivered / cancelled / refunded (with payment-side
filter states such as awaiting_payment layered on top),
delivery date + slot, carrier +
tracking, placed_via storefront/agent) + order_items
with variant and tax snapshots + order_tax_breakdowns.
Admin: filtered/searched/bulk status, tracking-number
CSV import, packing slips, label CSV. Members cancel
their own orders inside a window (service-level rule).

Restaurant: ADAPT — written fresh in Session 2/4 against
the EC patterns because the restaurant order is a
kitchen object, not a shipment: statuses placed ->
cooking -> served (dine-in) / ready -> picked_up
(takeout), awaiting_payment for prepay, cancelled with a
reason; lines snapshot name, price, tax rate, printer
target and option name/delta; placement is one
transaction that also inserts the print jobs. Staff work
orders on the floor board (advance/cancel in place);
there is no order detail page (the billing detail is
the money view) — Phase A confirmed this is a shape
difference, not a gap: nothing in EC's order detail
answers a kitchen question the floor board + billing
detail do not.

Regression risk: order status strings are load-bearing
in three places at once (DB CHECK, staff advance map,
customer status labels in customer_text) — adding a
status is a three-surface change, as delivery would be
if Basnet ever approves it.

## 13. Email and notifications

EC state: VERIFIED for transactional mail
(order/shipping/payment notices) over a queued worker
(email_jobs -> email_deliveries, per-recipient status)
with notification templates as data and Brevo SMTP as
the sending provider. Marketing mail (email_campaigns,
segments, templates, subscriptions, consent logs) is
PARTIAL: fully built but sending is DISABLED BY DEFAULT
(a stub transport; real campaign sends are opt-in) —
recorded here so nobody cites campaigns as proven
machinery.

Restaurant: ABSENT, deliberately. This project has no
mail surface at all: no SMTP config, no mail worker, no
templates. The only customer notifications are on paper
(kitchen tickets, receipts) and on the phone screen in
front of the customer. Disposition: OUT for campaigns
(no customer list by design — §9); PROPOSED in the
bring-in inventory for exactly one transactional piece
(an emailed receipt for takeout prepay) — small, and it
would import EC's queue discipline, not a hand-rolled
send. Nothing in Phases A-E touches mail.

## 14. CMS and store settings

EC state: VERIFIED. shop_settings (single row: name,
tagline, description, contact email/URL, support note,
footer note, copyright, title/meta defaults, later
maintenance mode and invoice registration number);
notices (title, body, display_from/display_to window,
is_visible) shown on the home page, with duplicate
grouping in admin; content_pages (slug, kind
system/custom, title, body_md, format markdown|html,
meta description, status draft/published) +
content_revisions (every save snapshots the previous
content with its editor); home_sections/home_slots
compose the storefront home; content menus manage nav
links. Admin areas: content + store/settings, gated by
the matching permission areas.

Restaurant: ADAPT — Phase B of the current run (in
flight as this audit is written) builds the restaurant
subset in EC's shape: shop_profile single-row record
(name, phone, address, opening hours — the fields a
restaurant footer needs, NOT EC's SEO/contact set),
notices with JA + optional EN title/body, published
flag and display order (EC's date window deliberately
dropped — a restaurant notice is "on until staff turn
it off"; the config customer_notice remains only as a
fallback when nothing is published), content_pages
with slug + JA/EN title/body + published flag served at
/info/{slug}. Deliberate divergences from EC, recorded:
plain-text bodies instead of markdown/HTML (a shop
notice does not need markup, and plain text removes the
whole sanitisation problem); no revisions table (EC's
revision history is real value but Phase B's scope is
the register/publish loop — revisions are a roadmap
candidate, not a silent omission); no home composer
(OUT — the menu is the home, §5). Receipt shop_name
stays in config.toml by the Phase B brief — the audit
concurs: the receipt is a legal document whose name
should change with a config review, not a web form.

Settings split, stated plainly: EC keeps shop settings
in the DB and infra in config; the restaurant keeps
infra AND receipt identity in config.toml and moves
only customer-visible profile text to the DB (Phase B).
The bring-in inventory's open settings question (A:
config only / B: DB settings page) is thereby answered
in hybrid form by Basnet's Phase B instruction itself.

## 15. Templates, HTMX, logging, validation, security

EC state: VERIFIED across the board — this is the layer
the restaurant copied most directly. Askama templates
with layout composition; htmx for in-page swaps with
out-of-band fragments; the multiple-click submit guard;
CSRF tokens in forms with the header contract for
multipart uploads; per-field validation errors rendered
under their fields; centralised messages; per-surface
structured logging with request IDs; session cookies
scoped per surface; IP allowlist on admin; login
throttling; Argon2id password hashing with a dummy-hash
timing guard; append-only audit logs on both surfaces.

Restaurant: REUSE — all of it already runs here
(Sessions 0-1 + the bring-in pass), with three recorded
incidents that define the standing rules:
(a) the CSRF middleware never token-parses multipart
bodies — uploads go through fetch with the x-csrf-token
header (the EC admin CSV-import contract), proven when
the item-image upload was fixed;
(b) row structs and SELECT lists are one contract —
the register_pay_at incident (this evening) happened
because a struct gained fields its queries never
selected; the rule is one shared COLUMNS constant per
table and a field-for-field check whenever a struct
changes;
(c) test suites and curl are blind to browser-only
failures (CSP, JS, dialogs) — live flows are verified
in a real browser or with full session scripting, and
suite baselines that fail on stale fixtures are treated
as fixture problems, not product defects.

## 16. Testing

EC state: VERIFIED. cargo test for units, plus 49 shell
suites under scripts/test_*.sh driving the live app over
HTTP (account, admin, admin roles, cart, checkout,
coupons, CMS x4, CSRF, delivery slots, favourites,
payments with a KOMOJU stub, agent flows, ...), with
stub servers for KOMOJU / LLM / SNS so suites run
offline.

Restaurant: PARTIAL — the unit gate (check.sh: fmt,
clippy -D warnings, cargo test, doc, audit) runs on
every phase, and every session/phase so far was proven
with scripted live HTTP flows (19/19 Session 1, 28/28
Session 2, 46/46 Phases 2-7, plus per-phase spot
checks). What the restaurant does NOT have is EC's
persistent suite library: the live proofs were one-off
scripts, not committed suites, so a later phase can
regress an earlier flow without anything noticing (the
register_pay_at defect is precisely such a regression,
caught by Basnet's eye, not by a suite). Disposition:
ADAPT as a roadmap item — convert the per-phase live
proofs into a small committed suite set (staff CRUD,
dine-in round trip, takeout round trip, billing incl.
the KOMOJU-stubbed capture) before Session 6 hardening.
This audit flags it as the highest-value testing
investment available; it is not smuggled into Phases
B-E, whose briefs carry their own live proofs.

## 17. Conflicts — resolved by the usability criterion

Per Basnet's 19:47 ruling, conflicts are resolved by
"easiest to use" and documented here so he can reverse
any of them. Hard bars untouched: no functionality is
deleted by any resolution below.

C1. EC member accounts vs phone-only ordering.
Resolution: phone-only stands. A diner reaches the menu
in one scan; an account wall at a restaurant table is
the single worst first step this product could have.
Account capabilities live on the phone session (§3, §9).

C2. EC product stock vs kitchen reality.
Resolution: no dish stock counts; the manual sold-out
flag stands (one tap, matches how a kitchen actually
runs out). EC's ledger pattern is reserved for the
future ingredient-stock domain, approval-gated (§8).

C3. EC variant combinations vs Basnet's modifier
registry (Phase D). Resolution: the registry, as he
specified. EC combinations price whole units and carry
stock; restaurant modifiers are priced extras on a
dish. EC's model stays the reference for any future
absolute-price size variants (§7).

C4. EC single-store settings vs a possible branch
domain. Resolution: single-restaurant shape stands
(the server lives in one shop's LAN; a branch is a
second server, not a second row — see the architecture
doc). Branch enters only as a roadmap domain; nothing
in the current schema pretends to be multi-branch (no
branch_id columns are being smuggled in).

C5. EC markdown/HTML content vs restaurant plain text
(Phase B). Resolution: plain text. Staff write a notice
in seconds, nothing needs sanitising, nothing can break
the page. If a future page genuinely needs links or
headings, that is a new decision, not an upgrade path
built in advance.

C6. EC tax classes vs the restaurant's bare 8/10 rate.
Resolution: the bare rate stands while the menu only
sells food and drink at the two statutory rates; the
class model (dated rates, exempt classes) is the
reference the day a rate changes by law or non-food
merchandise appears. The per-class tax MATH is already
EC's, so adopting classes later is a data change, not
a rewrite.

C7. EC admin permission areas vs Phase E's single role.
Resolution: Phase E builds registration + active flag
on the existing staff shape (EC's own first step —
roles arrived in EC's migration 00003, after plain
admins shipped). The area-permission matrix is the
documented next step if a real shop needs a
hall-of-fame split (e.g. floor staff who must not touch
billing); Basnet decides when.

C8. EC date-windowed notices vs publish flag (Phase B).
Resolution: the flag. A restaurant notice ("sold out
of the lunch set") is an on/off fact, not a campaign;
staff should not have to reason about date windows at
the pass. EC's window stays available if scheduled
notices are ever requested.

## 18. Reconciliation with BRING_IN_INVENTORY.md

The inventory (Session 0 + bring-in pass, 2026-11-14)
remains the record of WHAT was copied and when. This
audit is the record of what EC HAS and what the
restaurant does about it. Where they overlap, this
audit governs; specifically:
- The inventory's "staff theme frozen" ruling was
  superseded by Basnet himself later the same day
  (Phase 5 shell port, then Phase A page parity and the
  Phase B CMS in the current run). The freeze is over;
  the inventory text is history, not instruction.
- The inventory's PROPOSED staff items are re-grounded:
  combobox selectors -> Phase D builds the pattern into
  the options attach UI (and it remains the pattern for
  any long list); orders pagination, dashboard
  composition, paged audit view -> roadmap Phase R1;
  CSV import/export -> roadmap Phase R2.
- The inventory's settings question (A config / B DB
  page) is resolved in hybrid form in §14.
- The inventory's PROPOSED customer items: dish ratings,
  AI assistant, email receipt, home delivery ->
  roadmap (ratings R3 candidate; the rest stay
  proposals). Discount codes -> §10, approval-gated.
- Nothing in the inventory's IMPLEMENTED list is
  contradicted by this audit; the two documents differ
  in stance, not in facts.
