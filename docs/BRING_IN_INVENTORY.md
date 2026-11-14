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
  staff row; CurrentStaff extractor redirecting to /staff/login;
  SESSION_LANG key reserved for the Session 2 dine-in toggle).
- session_store.rs: the staff layer (cookie `staff_session`,
  path /staff, TTL from config) plus the expired-session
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
