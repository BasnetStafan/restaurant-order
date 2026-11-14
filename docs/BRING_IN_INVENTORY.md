# Bring-in inventory - what came from agentic-commerce

Session 0, 2026-11-14. Source: ~/projects/agentic-commerce on
sagar (copied file-by-file on sagar itself - no mirror sync, no
.git, no target/, no .env, no user uploads, no logs).

## Copied verbatim

- Workspace shape: root Cargo.toml + Cargo.lock, rust-toolchain
  (1.99.1), .gitignore, scripts/check.sh.
- configuration crate (Cargo.toml, lib.rs, config.rs) - the typed
  config.toml loader, AppRole, duration parsing, Database struct.
- server crate helpers: background.rs (supervise / drain / log
  retention).
- app infra modules: db.rs (pool, migrations at boot, runtime-role
  grants - adapted, see below), asset_fingerprint.rs,
  auth_throttle.rs, error.rs, hmac_util.rs, image_paths.rs,
  json_for_script.rs, like_pattern.rs, pagination.rs, pricing.rs,
  rate_limit_knobs.rs, validation.rs; models: jst.rs, tax.rs.
- app/Cargo.toml (full EC dependency set, pinned by Cargo.lock)
  and app/askama.toml.
- Design system: views/assets/css (design.css, style.css,
  admin.css), views/assets/js (htmx.min.js, app.js, admin.js -
  including the multiple-click guard), favicon and no-image.svg.

## Adapted while copying

- config.toml: new file - port 3200, database restaurant_order,
  tax_rounding, image derivative sizes, staff session TTLs.
- docker-compose.yml: container/volume names restaurant-*,
  POSTGRES_DB restaurant_order, POSTGRES_USER restaurant.
- run.sh / stop.sh: port 3200, restaurant names, Ollama block and
  EC-only required env keys removed.
- db.rs: the EC PII backfill call removed; APPEND_ONLY_TABLES now
  names this project's ledger (staff_audit_logs); the EC webhook
  column-grant block removed.
- pricing.rs: one intra-doc link to an EC model replaced with
  plain text.
- server/src/main.rs, app/src/lib.rs, routes.rs, controllers,
  views: written fresh in the EC patterns (render helper copied
  from the EC controllers) - landing page + /healthz + assets.
- migrations/20261114000001_foundation.sql: the shared
  set_updated_at() trigger function, extracted from the EC audit
  migration; tables arrive with their features.

## Deliberately NOT brought in

- All EC domain code: products/variants/stock, cart, checkout,
  orders, coupons, reviews, members, mail campaigns, KOMOJU and
  SNS integrations, the AI agent, CSV import, CMS. None of it is
  restaurant-shaped; the patterns return per feature if a session
  needs them. Exception decided 2026-11-14: the KOMOJU hosted-page
  machinery (client, payment service, webhook, return re-check)
  is brought in at Session 5, because takeout offers prepay as
  one of its two payment systems and dine-in bills are paid at
  the table by phone.
- EC-specific JS: breadcrumbs.js, postal-autofill.js,
  packing_slips.js, recently-viewed.js, receipt.js.
- EC docs, test suites, seed data, uploads (his data stays in the
  EC project).

## Brought in at Session 1 (2026-11-14)

The Session 0 deferral, resolved: the layers arrived with staff
auth, following the same design (separate staff session, CSRF
middleware inside the session layer, per-surface log files).

- session.rs: re-derived staff-only (one identity, the EC
  member+admin pair collapsed; credential fingerprint over the
  staff row; CurrentStaff extractor redirecting to /admin;
  SESSION_LANG key reserved for the Session 2 dine-in toggle).
- session_store.rs: the staff layer (cookie `staff_session`,
  path /admin, TTL from config) plus the expired-session
  cleanup, supervised from main.
- csrf.rs / logging.rs / log_routing.rs: adapted copies -
  surfaces are Customer / Staff / Webhook, log files
  customer_app.log / staff_app.log / webhook_app.log.
- staff_ip_guard.rs: the EC admin IP guard, renamed (config
  field staff_allowed_ips, loopback by default), outermost on
  the staff router.
- services/password.rs: hash/verify/dummy-hash; the EC member
  composition rule was dropped (staff passwords use the
  bootstrap's length-only floor instead).
- auth_throttle.rs: the EC admin bucket renamed to staff_*.
- .cargo/audit.toml: missed in Session 0, brought in at
  Session 1 - it ignores RUSTSEC-2023-0071 (rsa) and
  RUSTSEC-2026-0459 (libsqlite3-sys), both lock-record-only
  (cargo tree shows neither in the resolved tree; re-verified
  here 2026-11-14).

## Session 1 verification (2026-11-14, on sagar)

- scripts/check.sh: ALL CHECKS PASSED (fmt, clippy -D
  warnings, 36 tests, doc, audit).
- Live run (server started directly with .env sourced - see
  the dev note below): bootstrap created staff #1, 19/19 flow
  checks passed over HTTP (signed-out redirect, CSRF 403,
  failed login, login, dashboard, category/item create with
  PRG + validation re-render, sold-out toggle, table create
  with the one-time token URL shown exactly once, duplicate
  label refused, logout). Database proven afterwards: audit
  rows for every action, updated_by = 1 on all three edited
  tables, the trigger bumped updated_at on the toggled item,
  token stored as a 64-char hash only.

## Verification (2026-11-14, on sagar)

- cargo check / clippy -D warnings / fmt: clean.
- cargo test: 19 passed, 0 failed. cargo doc -D warnings: clean.
- Live boot against a real database (restaurant_order created in
  the local PostgreSQL instance): GET / 200 (Japanese title),
  /healthz 200, /assets/css/style.css 200. Migration proven:
  set_updated_at exists in the new database.
- Dev note: the app is served on 3200 (EC store 3000, chat 3100).
  Dev database note: restaurant_order currently lives in the same
  local PostgreSQL container as the EC store; the project compose
  file targets a standalone machine (the restaurant PC), where
  POSTGRES_USER=restaurant is the superuser. Consequence for
  local dev: run.sh's compose step cannot bind 5432 while the
  EC container holds it, so locally the server is started
  directly with .env sourced (the app's migrations and role
  setup run the same either way). When booting against
  a database owned by another superuser, the owner role needs
  CREATEROLE plus ADMIN OPTION on restaurant_app - already
  granted in the local instance.

## Session 2 additions (2026-11-14)

Written fresh against the Session 1 infra (no EC code copied —
the EC store has no table-session or print model):

| Area | Files |
|---|---|
| Migration | `20261114000003_dine_in.sql` (options, table_sessions, carts, orders, print_jobs) |
| Models/repos | `models/options.rs`, `models/ordering.rs`; `options_repository`, `table_session_repository`, `cart_repository` (owner = table session or phone key), `order_repository`, `print_job_repository`; `menu_repository::list_active_items` |
| Services | `ordering_service` (entry/cart/placement transaction with session-row lock + availability re-check), `options_admin`, `print_service` (reprint + cancellation job queueing; worker in Session 3) |
| Customer surface | `session_store::init_customer_session_layer`, `customer_text` (JA/EN), `controllers/customer/dine_in.rs`, `views/customer/*`, templates under `views/customer/` |
| Staff surface | `controllers/staff/orders.rs` (floor list, advance, cancel), `controllers/staff/options.rs`, matching views/templates |

## Session 3 additions (2026-11-14)

| Area | Files |
|---|---|
| Config | `shop_name`, `kitchen_printer_host`, `counter_printer_host`, `printer_port` typed fields + `printer_endpoint()` |
| Migrations | `20261114000004_print_retry.sql` (next_attempt_at), `20261114000005_order_item_target.sql` (routing snapshot) |
| Renderer | `app/src/escpos.rs` (Ticket builder, kitchen ticket, receipt renderer for Session 5) |
| Worker | `print_service::run_worker` / `process_next`, supervised in `server/src/main.rs`; `print_job_repository` claim/failure functions |

## Session 4 additions (2026-11-14)

| Area | Files |
|---|---|
| Migration | `20261114000006_takeout.sql` (pickup/customer/payment columns on orders) |
| Service | `ordering_service::place_takeout_order` (advisory-locked pickup sequence; prepay flag creates awaiting_payment without printing — Session 5's seam) |
| Customer | `controllers/customer/takeout.rs`, `views/customer/takeout.rs`, templates under `views/customer/pages/takeout_*` + `layouts/takeout.html` |
| Config | KOMOJU key fields (env-sourced, `komoju_configured()`) landed early — Session 5 uses them |

## Session 5 additions (2026-11-14)

KOMOJU machinery adapted from agentic-commerce (the sanctioned
bring-in): `komoju_client.rs` -> `app/src/komoju.rs` (hosted
session create/fetch, payment-object translation at the
boundary, tax: 0 on tax-inclusive totals, capture keyed off
the payment object), `api/komoju_webhook.rs` -> 
`controllers/webhook.rs` (raw-body HMAC first, 404 when
unconfigured, event-id ledger), the payment-service capture
discipline -> `services/billing_service.rs` (idempotent
apply, amount integrity, close-at-coverage). EC's gateway
trait and order machinery were NOT carried over — the
restaurant's payments hang off table sessions and takeout
orders instead.

| Area | Files |
|---|---|
| Migration | `20261114000007_payments.sql` (payments, webhook_events) |
| Config | KOMOJU env-sourced keys (landed in Session 4), `komoju_api_base_url`, `public_base_url` |
| Customer | `controllers/customer/billing.rs` (/bill, request, pay, return), takeout pay pages in `controllers/customer/takeout.rs` |
| Staff | `controllers/staff/billing.rs` + templates (list, detail, counter pay, unlock, start) |
| Worker | prepay sweeper supervised in `server/src/main.rs` |

## Full bring-in + adaptation pass (2026-11-14, Basnet's directive)

Basnet's ruling: a derivative project brings in ALL elements
from agentic-commerce first, then makes the modifications the
new system requires. Sessions 2-5 had cherry-picked infra and
written fresh plain pages; this pass inventories every
significant EC element and closes the gap, adaptation-first:
nearly every element gets a restaurant form. Status key:
IMPLEMENTED-ADAPTED = built in this pass, in restaurant form;
PROPOSED = concrete adaptation written up, Basnet's pick;
GENUINELY-OUT = would break a fixed point (named).

Fixed points every adaptation respects: phone-only ordering
with no account wall; the in-store LAN server model;
Sessions 2-5 print / KOMOJU / billing behaviour; no silent
changes to financial rules.

Two later rulings shape this record: the staff surface keeps
its current theme exactly (Basnet, 2026-11-14) - staff visual
changes are frozen and unbuilt staff functional parity is
PROPOSED, not built; and the customer theme is Theme A
"Standard grid" (Basnet's pick from four mockups): light
grey ground, white cards, black/white base, amber #E8A13A
highlight.

### Design and storefront shell

- Design system (tokens, design.css / style.css / admin.css,
  app.js / admin.js incl. the multiple-click guard and the
  toast machinery) - IMPLEMENTED, Session 0 verbatim; the
  restyle + this pass style the customer templates with the
  EC shell classes (.site-header, .site-nav, .nav-link,
  .cart-badge) and one delimited restaurant section in
  style.css. Theme A is applied as token VALUES (paper
  #F4F4F2, ink #1C1C1A, accent family to deep amber, amber
  #E8A13A, tint #F0F0EC, line #E6E6E0, amber focus ring)
  plus a delimited Theme A component block: solid white
  header, black table chip, amber primary buttons with
  dark text, black active tab, dark bottom cart bar with
  amber call-to-action. No parallel system.
- Storefront header / nav shell - IMPLEMENTED-ADAPTED:
  sticky EC header; restaurant pieces are the table chip
  (black pill in Theme A) and the JA/EN toggle (segmented
  pill), styled from the same tokens.
- Product-card grid - IMPLEMENTED-ADAPTED to Theme A:
  borderless white cards on the grey ground, two-up grid,
  wide (2:1) photos, highlight badge on the photo,
  sold-out dark overlay on the photo, name, price + tax
  note, round black add button.
- Card images with derivatives (image_paths thumb/medium,
  config image sizes, no-image.svg fallback) -
  IMPLEMENTED: cards serve the thumbnail derivative, the
  item page the medium one, no-image.svg when unset.
- Category navigation - IMPLEMENTED-ADAPTED: a restaurant
  menu is one board, so category nav is sticky tab chips
  over the board's sections with scroll-spy (menu.js
  measures the header height for the sticky offset).
  EC's separate category pages/showcase have no board
  counterpart; the home showcase is GENUINELY-OUT (the
  restaurant has no catalogue home; the menu IS the home).
- Search - IMPLEMENTED-ADAPTED: EC's server search +
  suggestions serve a multi-page catalogue; the board is
  one page, so search is a live client-side filter over
  the rendered cards (JS-first rule), EC search-box form.
- Quick-add - IMPLEMENTED-ADAPTED: items with options go
  to the item page (EC's "choose options" pattern); plain
  items add from the card's round button via htmx, answered
  with the EC out-of-band toast + cart badge + bottom bar.
  Quantity steppers live on the item page (Theme A's card
  face carries the single round add, per the mockup).
- Cart toast - IMPLEMENTED: toast region in both customer
  layouts, EC markup/CSS, fed by the quick-add answer.
- Favourites - REMOVED 2026-11-14 at Basnet's direction:
  no use case in restaurant ordering (account-less,
  one-sitting sessions - a favourite list that dies with
  the table session serves nobody). Was IMPLEMENTED-ADAPTED
  (heart toggle, list held in the phone session); excised
  from routes, controllers, services, views, templates
  and CSS the same day.
- Recently viewed - IMPLEMENTED-ADAPTED as recently
  ORDERED: the menu rail is fed by the sitting's own
  orders (dine-in) and the phone's last order with an
  order-again action (takeout) - order history is what a
  returning diner acts on; EC's localStorage viewed-strip
  has no ordering value at a table.
- Reorder from history - IMPLEMENTED-ADAPTED (the member
  account feature's restaurant form): dine-in history
  rounds reorder into the shared cart; takeout orders
  reorder from the status page / menu rail, verified by
  the phone number given at checkout. Snapshot options
  resolve against current option groups by name; lines
  that no longer resolve are skipped and reported.
- Breadcrumbs - IMPLEMENTED-ADAPTED: EC's rule is a
  frontend-owned breadcrumbs.js reading page data; the
  restaurant item page holds its category server-side, so
  the crumb trail is server-rendered in the EC breadcrumb
  pattern, anchored to the board's category sections.
  Divergence from the EC rule is deliberate, recorded here.
- Price and tax notes (Basnet's tax-display rule) -
  IMPLEMENTED: cards and item pages show the tax-inclusive
  price with its tax-class note and, on the item page, the
  tax included; both carts carry the per-class tax summary
  EC shows on its cart; the bill already carried the
  per-rate breakdown (Session 5).
- Sold-out and badges - IMPLEMENTED-ADAPTED: Theme A
  sold-out overlay on the photo + disabled add; popularity
  badges from a small schema addition (migration 000008:
  menu_items.highlight in '', 'popular', 'recommended',
  staff-set on the item form) shown as the amber on-photo
  badge. Sale/NEW badges are PROPOSED with coupons below
  (a menu has no promotions concept until discounts exist).
- Call-staff (no EC counterpart; QR-ordering standard) -
  IMPLEMENTED: table-side call button (menu + item pages),
  one open call per table session (migration 000009), the
  floor screen lists open calls in its existing alert
  pattern with a resolve action - existing admin classes
  only, no staff restyling.
- Announcement band - IMPLEMENTED-ADAPTED: EC's coupon
  band becomes a one-line shop notice (config
  customer_notice) on the menu pages.
- Storefront pagination - GENUINELY-OUT for the menu (one
  board, category tabs instead); staff-side below.

### Staff / back office (theme frozen by Basnet's ruling)

- Image upload flow (magic-byte type check, SVG refused,
  first-5-letters + UUID filename, best-effort derivatives,
  audit row) - IMPLEMENTED this pass (built before the
  freeze), adapted from EC's multi-image gallery to the
  item's single image_path. One correctness fix after the
  freeze, no visual change: the CSRF middleware's upload
  contract is the x-csrf-token header (multipart bodies
  are never token-parsed and the form cap is 64 KB), so
  the upload form submits via fetch with the header - the
  same pattern as EC's admin.js image upload - through a
  delimited admin.js block; the plain form could only
  ever 403/413 in a browser.
- Highlight flag on the item form - IMPLEMENTED (feeds
  the customer card badges above).
- Searchable combobox selectors - PROPOSED (frozen): the
  EC data-combobox machinery already sits unused in
  admin.js / admin.css from Session 0; wiring it into the
  orders table-session filter and the items category
  filter is markup-only per page (the select keeps name
  and values). Effort: small. Awaiting Basnet's go-ahead
  under the staff freeze.
- CSV import / export for menu items - PROPOSED (frozen):
  port EC's csv_transfer core (UTF-8 / BOM / Shift_JIS
  decode, BOM export) as a one-step validate-and-apply
  import (per-line errors, created/updated counts);
  EC's batch + preview flow needs import-batch tables
  (a schema change) and stays a further option. Effort:
  medium. Risk: low (validate-then-apply in one
  transaction).
- Orders pagination - PROPOSED (frozen): EC-standard
  paging (staff_per_page, pagination.rs) on the staff
  orders list, which currently returns the whole day.
  Effort: small.
- Dashboard composition - PROPOSED (frozen): EC's
  stat-card row at restaurant scale (today's orders,
  today's sales, open table sessions, failed print jobs,
  sold-out items, open calls) + recent orders, above the
  counts and audit entries it already shows. Effort:
  small-medium.
- Audit-log page - PROPOSED (frozen): a paged /admin/audit
  list (the dashboard shows only the latest ten entries).
  Needs one paged repository query. Effort: small.
- Centralised messages (messages.rs) - IMPLEMENTED by
  design: staff strings joined messages.rs as features
  landed; customer strings live in customer_text.rs
  because they resolve JA/EN per phone. Not a parity gap.
- Settings / config surface - PROPOSED: (A) keep the
  typed config.toml (current); (B) a DB-backed staff
  settings page for shop_name, printer hosts, tax
  rounding (new settings table). EC is DB-backed; the
  Session-1 design chose config.toml. Basnet's pick.

### Adaptations proposed, not built (customer side)

- Dish feedback / ratings (EC reviews) - PROPOSED: a
  small feedback table (one migration), collected without
  an account from the bill page / takeout status page
  (1-5 stars + optional comment), shown as a simple
  aggregate on menu cards and the item page. Effort:
  medium. Risk: low (no money, no identity). Basnet's
  pick whether menus should carry ratings at all.
- Discount codes (EC coupons) - PROPOSED, propose-only
  by the money rule: a code table + redemption at cart /
  billing. Effect on the math, for Basnet's decision
  before any build: the discount must land inside the
  tax-inclusive totals BEFORE the per-class tax split,
  or the 内消費税 figures stop reconciling with the
  receipt; KOMOJU amounts are the discounted totals;
  the bill freeze must snapshot the discount so an
  unlock cannot change a frozen bill. Effort: medium-
  large. Do not build without his ruling on those points.
- AI ordering assistant (EC agent shopping / ACP-UCP) -
  PROPOSED as a later option: a menu-page assistant that
  builds a cart from natural language (the EC agent's
  restaurant form), reusing the cart service; the in-store
  Ollama-vs-cloud question rides along. Effort: large.
  Not built in this pass, per the mandate.
- Email receipt for takeout prepay - PROPOSED: optional
  email field at prepay checkout, receipt mailed on
  capture (the EC mail machinery's restaurant form).
  Effort: small-medium (mail worker exists in EC form;
  this project has no mail surface yet).
- Home delivery (EC shipping / address) - PROPOSED as a
  spec expansion: outside the dine-in + takeout scope;
  needs address capture, delivery fee and area rules
  (money rules - his call first).

### Genuinely out (would break a fixed point)

- Member accounts / signup / login walls - the account
  itself: every capability it carried in EC is adapted
  above (favourites, reorder, regulars by phone); the
  wall itself breaks the phone-only fixed point.
- SNS login - same fixed point; no identity to attach to.
- Mail campaigns / segments - no customer list exists by
  design; takeout phone numbers were given for pickup
  contact, and using them for campaigns would break the
  purpose they were collected for.
