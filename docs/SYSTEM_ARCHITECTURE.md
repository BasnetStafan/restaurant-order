# Restaurant Order — system architecture

Written 2026-11-14 alongside
docs/AGENTIC_COMMERCE_REFERENCE_AUDIT.md. Part 1 is the
architecture as it stands (verified against the tree and
the live database). Part 2 is the target domain shape:
the names Basnet's directive mandates, where each domain
object lives today, and what is deliberately future.

## Part 1 — As built

### Deployment shape

One Rust binary on one PC inside the restaurant LAN
(port 3200). The LAN is a hard requirement: kitchen
printers (ESC/POS over TCP :9100) are only reachable
from inside, and customer phone browsers cannot print —
the server prints. A Cloudflare quick tunnel is used
only for development previews, never as the production
path.

### Workspace and layering

Cargo workspace: server (binary, worker supervision),
app (the web layer), configuration (typed config.toml;
secrets only from the environment). Inside app, a
one-way flow shared with agentic-commerce:
routes -> controllers -> services -> repositories ->
models. Askama templates under views/ (customer, staff),
plain CSS/JS assets served from disk. PostgreSQL via
sqlx; migrations embedded at compile time (sqlx
migrate!) and applied at boot; money is BIGINT integer
yen everywhere; every mutable table carries
created_at/updated_at (shared set_updated_at() trigger)
and staff-edited tables carry updated_by; the audit log
is append-only.

### Surfaces

- Customer (cookie: customer session, own store table
  rows): the dine-in front (QR token entry /t/{token},
  menu, item, cart, orders, bill) and the takeout front
  (/takeout ...). Bilingual JA default / EN toggle, one
  session language key shared by both fronts. CSRF
  protected; no accounts anywhere on this surface.
- Staff (cookie: staff_session, path /admin): /admin
  single entry (login form signed-out, dashboard
  signed-in), floor orders, billing, menu master data,
  tables, content (Phase B). English. IP allowlist
  outermost, then session, then CSRF, then handler.
- Webhook: /webhooks/komoju — no session, no CSRF;
  HMAC over the raw body, event-id ledger.

### Background workers (supervised from server/main)

- Print worker: claims pending print_jobs, renders
  ESC/POS (Shift_JIS, cut, drawer kick for cash
  receipts), retries with backoff, fails a job after 8
  attempts and surfaces it on the floor board.
- Prepay sweeper: expires stale awaiting_payment
  takeout orders on a 5-minute cadence.
- Session cleanup: expired tower-sessions rows.

### Money and state invariants

- Order placement is one transaction: snapshot lines
  (name, price, tax rate, printer target, option
  name/delta) + one print_jobs row per printer target +
  cart cleared. Orders never re-read live menu data.
- Tax is extracted from tax-inclusive totals once per
  tax class per bill/cart (EC tax model, configured
  floor rounding); receipts show the per-class 内消費税
  breakdown.
- A dine-in bill freezes at bill request (staff can
  unlock); payments (KOMOJU / cash / external card)
  accumulate against the table session; the session
  closes at exact coverage; KOMOJU captures apply
  idempotently and amount mismatches are refused.
- Table tokens are stored as SHA-256 hashes only; the
  raw token is displayed exactly once at creation /
  regeneration.
- Print intent is data (print_jobs), never a side
  effect of a request: reprints are new jobs stamped
  【再印刷】; cancellation of a placed order queues a
  cancel ticket.

### Data today (19 tables)

staff, staff_audit_logs, menu_categories, menu_items,
item_options, item_option_values, dining_tables,
table_sessions, cart_lines, cart_line_options, orders,
order_items, order_item_options, payments,
webhook_events, print_jobs, staff_calls, tower_sessions
(+ shop_profile, notices, content_pages landing with
Phase B's migration 20261114000011).

## Part 2 — Target domain shape

Basnet's domain list, mapped to what exists and what is
future. "Current" names the table/module that plays the
role today; "Target" states the intended end shape and
its gate.

| Domain object | Current | Target |
|---|---|---|
| Restaurant | The deployment itself (one server = one shop); shop_profile (Phase B) carries its public identity | Stays the deployment unit. No restaurant table: a second restaurant is a second install, not a row |
| Branch | Absent | FUTURE, approval-gated. If ever: a branch is a second server in the second shop's LAN (printers are LAN-bound); any cross-branch reporting is an export problem, not a shared-database problem. No branch_id columns until Basnet approves the domain |
| Menu | The board: menu_categories + menu_items rendered as one page | Unchanged; "menu" stays the aggregate customers see, categories its sections |
| MenuCategory | menu_categories (JA/EN names, display order, active) | Unchanged |
| MenuItem | menu_items (price, tax rate, printer target, sold-out, highlight, image, EN fields) | Unchanged; gains ModifierGroup attachments in Phase D |
| MenuVariant | Absent as a concept; sizes are modifier values with deltas | FUTURE, approval-gated: EC's axis/combination model (audit §7) is the reference IF absolute-price variants are ever needed. Not a rename of modifiers |
| ModifierGroup | item_options (per-item single-select groups) | Phase D: registry table option_groups (JA/EN name), attached to items; the group's values are ModifierOptions |
| ModifierOption | item_option_values (JA/EN name, signed price delta, active) | Phase D: option_values under the registry group; cart/order snapshots unchanged |
| Ingredient | Absent | FUTURE, approval-gated: ingredients + units, purchased stock in its own unit |
| Recipe | Absent | FUTURE: menu_item -> ingredient quantities; the bridge that would let an order consume stock |
| StockMovement | Absent (cf. EC stock_adjustments) | FUTURE: append-only movement ledger (purchase / consumption / waste / correction) written in the placement transaction, EC ledger discipline (audit §8) |
| RestaurantOrder | orders + order_items + order_item_options | Unchanged; the name in prose is "order" |
| OrderItem | order_items (snapshot line) | Unchanged |
| OrderModifier | order_item_options (snapshot of chosen modifier) | Unchanged — already the right shape |
| DiningTable | dining_tables + table_sessions | Unchanged |
| DeliveryConfiguration | Absent (no delivery) | FUTURE, approval-gated, and a money-rules decision first (fees/areas enter totals before the tax split — audit §10) |
| PickupConfiguration | Implicit in takeout (pickup numbers, counter pickup, prepay choice) | Near-term candidate for explicit settings (pickup readiness lead time, prepay on/off) IF the shop asks; today the behaviour is fixed by the flow, not config |
| StaffRole | Absent (staff table has no role) | Phase E ships single-role staff; EC's role + area model is the documented target if needed (audit C7) |
| Permission | Absent as data; the IP allowlist + login are the only gates | FUTURE with StaffRole: EC's area keys translated (sales->orders/billing, products->menu, content->content, store->tables, settings->staff/profile) |

### Target-shape rules

1. New domains arrive as their own phases with
   migrations, in the EC layering, and are named from
   the table above in code (option_groups, not
   modifier_groups — the code keeps the shorter existing
   stem; the domain name is the prose name).
2. Anything that moves money or stock is written in
   the same transaction as the order event that causes
   it, with an append-only record.
3. The customer surface never gains an account wall,
   whatever domains arrive (audit C1).
