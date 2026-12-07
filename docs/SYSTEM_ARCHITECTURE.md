# TIMuRu — System Architecture

| | |
|---|---|
| **Document status** | Describes the system **as built**, and the target where it differs |
| **Revision** | 2.0 · 2026-12-05 |
| **Baseline** | Code at `6123489`, migrations 0001–0044, live database `restaurant_order` |
| **Authority** | Ranks below `RESTAURANT_ORDER_SPEC.md`. Where this document and the spec disagree, the spec wins |

---

## Contents

1. [Deployment](#1-deployment)
2. [Code layout](#2-code-layout)
3. [Request pipeline](#3-request-pipeline)
4. [Surfaces and routes](#4-surfaces-and-routes)
5. [Background workers](#5-background-workers)
6. [Data](#6-data)
7. [Core invariants and where they live](#7-core-invariants-and-where-they-live)
8. [Printing subsystem](#8-printing-subsystem)
9. [Internationalisation](#9-internationalisation)
10. [Configuration](#10-configuration)
11. [Quality gates](#11-quality-gates)
12. [Planned changes](#12-planned-changes)

---

## 1. Deployment

```
 ┌───────────────────────── Shop LAN ─────────────────────────┐
 │                                                            │
 │  Guest phones ──Wi-Fi──┐                                   │
 │  Staff tablets / PCs ──┼──► TIMuRu server (:3200) ──► PostgreSQL
 │                        │        │        ▲                 │
 │                        │        │ TCP    │ HTTPS poll      │
 │                        │        ▼ 9100   │ (CloudPRNT)     │
 │                        │   ESC/POS     Star CloudPRNT      │
 │                        │   printers    printers            │
 └────────────────────────┴───────────────────────────────────┘
```

| Aspect | Decision |
|---|---|
| Unit | One Rust binary + one PostgreSQL database per installation. A multi-branch shop runs branches as rows in one installation (§6.3). |
| Location | A PC in the shop LAN. This is required: TCP printers are reachable only on the LAN. |
| Port | 3200. In development the binary binds `127.0.0.1`. |
| Payments | None online. All payments are taken in the shop and recorded by staff (spec §10). |
| Dev previews | A temporary tunnel may expose the dev server for previews; it is never the production path. |

---

## 2. Code layout

### 2.1 Workspace

| Crate | Role |
|---|---|
| `server` | The binary: boots config, the pool and migrations, builds the router, supervises background workers, shuts down gracefully |
| `app` | The web application: routes, controllers, services, repositories, models, views, middleware |
| `configuration` | Typed `config.toml`; secrets only from the environment |

### 2.2 Layers inside `app`

Dependencies point one way only:

```
routes ──► controllers ──► services ──► repositories ──► models
               │
               └──► views (Askama templates under views/)
```

| Layer | Location | Responsibility |
|---|---|---|
| Routes | `routes.rs` | Route table, middleware stacks per surface, body limits |
| Controllers | `controllers/{customer,staff}/…` | Parse the request, check the permission, call a service, render or redirect |
| Services | `services/*.rs` | Business rules and transactions (ordering, billing, refunds, register, menu, staff, printing) |
| Repositories | `repositories/*.rs` | SQL only (sqlx). No business decisions |
| Models | `models/*.rs` | Domain types, the order status machine (`ordering.rs`), tax math (`tax.rs`), business date (`jst.rs`) |
| Views | `views/…` + `views/{customer,staff}/{layouts,pages,parts}` | View structs and Askama templates |
| Text | `customer_text.rs`, `staff_text.rs` | EN/JA catalogues: the only source of user-facing strings |

### 2.3 Front end

| Item | Choice |
|---|---|
| Rendering | Server-rendered HTML (Askama) |
| Interactivity | htmx 2 for partial updates, plus plain JS (`app.js`, `admin.js`, `menu.js`) |
| Styling | `design.css` (Marigold & Maroon tokens, from `docs/themes/theme-marigold.css`), `style.css` (customer), `admin.css` (staff) |
| Fonts | Inter and Fraunces, self-hosted |
| Assets | Served from `views/assets`, fingerprinted for caching |
| Images | Uploaded to `views/assets/images/uploads` with thumbnail (480px) and medium (1024px) copies |

---

## 3. Request pipeline

Every request passes the global layers. Each surface then
adds its own stack, outermost first.

| Order | Global layer |
|---|---|
| 1 | Compression |
| 2 | Default cache control |
| 3 | Security headers |
| 4 | Request logging |

| Surface | Stack (outermost → handler) |
|---|---|
| Customer | Customer session (`12h`) → CSRF / form ticket → error backstop → handler |
| Staff (`/admin`) | Staff IP allowlist → staff session (`8h`, path `/admin`) → CSRF / form ticket → error backstop → handler → **permission check inside the handler**, every request |
| CloudPRNT | Body limit 64 KiB → credential and MAC check → handler |
| Health | `/healthz`, no session |

**Branch resolution.** Every staff handler resolves the
working branch with `session::working_branch`, which checks
it against the database on each request. Customer handlers
take the branch from the table (dine-in) or the default
branch (takeout).

---

## 4. Surfaces and routes

| Surface | Main routes |
|---|---|
| Customer: home and info | `/`, `/info/{slug}` |
| Customer: dine-in | `/t/{token}`, `/menu`, `/item/{id}`, `/cart`, `/order`, `/orders`, `/call-staff`, `/bill`, `/bill/request`, `/bill/pay-at-register`, `/lang` |
| Customer: takeout | `/takeout`, `/takeout/item/{id}`, `/takeout/cart`, `/takeout/checkout`, `/takeout/done`, `/takeout/status`, `/takeout/reorder/{id}` |
| Staff: operations | `/admin/orders`, `/admin/kitchen`, `/admin/service`, `/admin/counter-entry/*`, `/admin/billing/*`, `/admin/calls/*`, `/admin/print-jobs/*` |
| Staff: register | `/admin/register/cash/*`, `/admin/register/closing/*` |
| Staff: master data | `/admin/categories/*`, `/admin/items/*`, `/admin/options/*`, `/admin/tables/*` |
| Staff: content and reports | `/admin/content/*`, `/admin/dashboard`, `/admin/reports/*`, `/admin/audit/*` |
| Staff: settings | `/admin/staff/*`, `/admin/branches/*`, `/admin/branch`, `/admin/printers`, `/admin/account/password` |
| Device | `/cloudprnt` |

> **Being removed (DV-18):** `/bill/pay`, `/bill/return`,
> `/takeout/pay/{id}[/return]`, `/webhooks/komoju` and
> `/admin/orders/payment-alerts/{id}/resolve`. They are
> still in the code until Phase 1 of
> `WORKBOOK_SPEC_ALIGNMENT.md` lands.

---

## 5. Background workers

All workers are started and restarted by the supervisor in
`server/src/main.rs`, and stop on shutdown.

| Worker | What it does | Cadence |
|---|---|---|
| Print worker | Claims pending TCP jobs one at a time per station, renders and sends them, retries with backoff, and marks a job failed after 8 attempts | Continuous |
| Session cleanup | Deletes expired `tower_sessions` rows | 20 min |
| Log retention | Deletes log files older than 30 days | Daily |
| Prepay sweeper | Cancels stale `awaiting_payment` takeout orders | 5 min (**removed by DV-18**) |
| Day rollover | Expires old staff calls, closes empty stale sessions, purges old carts | 5 min (**planned, DV-6**) |

CloudPRNT printers are not a worker: they poll `/cloudprnt`
and claim their own branch's jobs.

---

## 6. Data

### 6.1 Conventions

| Rule | Detail |
|---|---|
| Money | `BIGINT` integer yen everywhere |
| Time | `TIMESTAMPTZ`. Business dates are `DATE`, computed from the branch's `business_day_start` (JST) |
| Audit columns | Every mutable table has `created_at`/`updated_at` (shared trigger); tables edited by staff also have `updated_by` |
| Ledgers | Append-only: `staff_audit_logs`, `order_status_events`, `stock_movements`, `cash_movements`, `refunds`, `refund_items`, `register_closings`, `print_jobs` (state changes only) |
| Branch stamping | Money and transactional rows take `branch_id` from their owning row in SQL, never from a caller |
| Migrations | Embedded at compile time and applied at boot. After adding one, `touch app/src/lib.rs` before `cargo run`. Applied migrations are never edited (checksums) |
| Roles | The app connects as the restricted app user. Migrations run as the privileged role |

### 6.2 Tables (33)

| Group | Tables |
|---|---|
| Organisation | `branches`, `shop_profile`, `printer_settings` |
| Staff | `staff`, `staff_audit_logs`, `tower_sessions` |
| Menu | `menu_categories`, `menu_items`, `option_groups`, `option_values`, `item_option_attachments`, `menu_import_batches`, `stock_movements` |
| Floor | `dining_tables`, `table_sessions`, `staff_calls` |
| Ordering | `cart_lines`, `cart_line_options`, `register_drafts`, `orders`, `order_items`, `order_item_options`, `order_status_events` |
| Money | `payments`, `refunds`, `refund_items`, `cash_movements`, `register_closings` |
| Printing | `print_jobs` |
| Content | `notices`, `content_pages` |
| Historical (online payment) | `payment_alerts`, `webhook_events`: kept readable, no new rows after DV-18 |

### 6.3 Branch model

| Scope | Data |
|---|---|
| Per branch | Tables and sessions, categories and items, orders, payments, refunds, cash, closings, print jobs, stock movements, register drafts, shop profile, printer settings |
| Global | Staff accounts (each with a home branch), option registry, notices, content pages, audit log |
| Default | Branch 1 "Main", created by migration 0031 |

### 6.4 Main state fields

| Entity | Field | Values |
|---|---|---|
| Table session | `status` | `open`, `bill_requested`, `closed` (+ `voided_at`) |
| Order | `status` | `placed`, `cooking`, `served`, `ready`, `picked_up`, `cancelled`, `voided` (`awaiting_payment` historical) |
| Order | `priority` | `normal`, `urgent` |
| Payment | `method` / `status` | `cash`, `card_external` (`komoju` historical) / `captured` (others historical) |
| Print job | `kind` / `status` | `kitchen`, `receipt`, `reprint`, `refund`, `drawer`, `report` / `pending`, `claimed`, `printed`, `failed` |
| Refund | `kind` | `void`, `return` |
| Cash movement | `kind` | `float`, `in`, `out` |
| Closing | `kind` | `check`, `close` |
| Stock movement | `kind` | `sale`, `adjust`, `waste`, `restore` |

---

## 7. Core invariants and where they live

| Invariant (spec §3) | Implementation |
|---|---|
| O1 Placement is one transaction | `ordering_service::place_dine_in_order`, `place_takeout_order_for_owner`: session row lock or advisory lock → availability re-check → stock decrement (ascending item id) → snapshot lines → one print job per station → cart cleared |
| O4 One status machine | `models::ordering::next_status` / `is_valid_transition`; every move writes `order_status_events` in the same transaction |
| M2 Tax once per class | `models::tax` + `billing_service::compute_bill`; rounding from `tax_rounding = "floor"` |
| M6 Bill freeze | `billing_service::request_bill` writes `frozen_total_yen` / `frozen_tax_json`; `unlock` clears them |
| M4 Append-only money | Refunds, cash movements and closings are insert-only; corrections are opposite entries |
| Closed-date guard | `register_service` refuses money writes to a Z-closed date (per branch) |
| A2 Token hashing | `tables_admin`: raw token shown once; only the SHA-256 hex is stored |
| A3 Permission per request | `StaffIdentity::has_permission` read from the database on each request; roles in `models::staff::ALL_ROLES` only fill the keys |
| Stock | Conditional `UPDATE … WHERE stock_quantity >= qty`; restore guarded by status change, at most once |

---

## 8. Printing subsystem

```
 placement / payment / refund / closing
          │  (same transaction)
          ▼
     print_jobs (pending)
          │
   ┌──────┴────────┐
   ▼               ▼
 Print worker    CloudPRNT poll
 (TCP 9100)      (/cloudprnt)
   │               │
   ▼               ▼
 ESC/POS bytes   Star-format bytes
 (escpos.rs)     (starprnt.rs)
```

| Aspect | Detail |
|---|---|
| Stations | `kitchen`, `counter`. A line's station is snapshotted at placement |
| Settings | Per branch in `printer_settings`. Values saved on the page win; unset values fall back to `config.toml`. Read when each job runs, so a change needs no restart |
| Claiming | At most one claimed job per (branch, station), enforced by a unique index |
| Retry | 10 / 20 / 40 / 80 / 120 s; failed after 8 attempts |
| Encoding | Shift_JIS with kanji mode; cut; drawer kick for cash |

Hardware notes: `docs/HARDWARE.md`, `docs/CLOUDPRNT.md`.

---

## 9. Internationalisation

| Surface | Mechanism |
|---|---|
| Customer | `customer_text.rs`; the language is a phone-session key shared by dine-in and takeout; JA default |
| Staff | `staff_text.rs`; the language is stored on the account (`staff.lang`) and resolved on each request; EN default |
| Menu data | Optional `name_en` / `description_en` on items, categories, options, notices and pages |
| Print | Receipts and refund slips are Japanese; kitchen tickets show names as registered |

---

## 10. Configuration

| Source | Holds |
|---|---|
| `config.toml` | Environment, port, bind host, cookie security, page sizes, session TTLs, image sizes, printer defaults per station, tax rounding, staff IP allowlist, database host and users |
| Environment | `DB_PASSWORD`, bootstrap `STAFF_EMAIL` / `STAFF_PASSWORD` / `STAFF_DISPLAY_NAME`, `CLOUDPRNT_USERNAME` / `CLOUDPRNT_PASSWORD` (a value saved on the printers page overrides them) |
| Database | Shop profile (per branch), printer settings (per branch) |

The online-payment settings are being removed (DV-18).

---

## 11. Quality gates

| Gate | Content |
|---|---|
| `scripts/check.sh` | Template lint (`scripts/lint_templates.py`), `cargo fmt --check`, `cargo clippy -D warnings`, `cargo test`, `cargo doc -D warnings`, `cargo audit` |
| Live suites | `scripts/test_*.sh`, run one at a time against the running app (counts in spec §14) |
| Browser | Playwright at 390 / 768 / 1440 px in EN and JA |
| After suites | `scripts/cleanup_fixtures.sh` and a check of the showcase data |

---

## 12. Planned changes

Tracked in `docs/workbooks/WORKBOOK_SPEC_ALIGNMENT.md`.

| Phase | Architectural effect |
|---|---|
| 1 — DV-18 | Removes the online-payment client, webhook controller, prepay sweeper, payment-alert repository and its config |
| 2 — DV-2 | `menu_items.tax_class` (and `cart_lines.custom_tax_class`) replace the use of `tax_rate`; one `models::tax::effective_rate(class, mode)` function; the cart query resolves each line's mode (table cart → eat-in, takeout cart or draft → takeout) |
| 3 — DV-1 | New `order_discount_shares` table; reports and closing read the saved shares instead of re-splitting |
| 5 — DV-4/5 | New `staff_branches` table; `branches.public_code`; branch-scoped takeout entry |
| 6 — DV-6 | Day-rollover worker takes the sweeper's place |
