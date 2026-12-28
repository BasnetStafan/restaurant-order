# TIMuRu — Restaurant Order System

Rust/Axum restaurant management + QR ordering platform (dine-in table QR, takeout,
kitchen KDS, register/billing, RBAC, bilingual EN+JA). Brand name: **TIMuRu**.

## Layout
- Workspace crates: `server`, `app`, `configuration`. Askama templates under
  `views/` (customer/, staff/), assets in `views/assets/`.
- PostgreSQL via sqlx; DB `restaurant_order` in docker container `agentic-db`
  (app user `restaurant`, privileged role `agentic`). Migrations are embedded at
  compile time — after adding one, `touch app/src/lib.rs` before `cargo run`.
- App serves 127.0.0.1:3200 only. Sibling dev apps share this machine:
  EC store :3000, hiroba :3100 — never disturb them.

## Commands
- Build/check: `. ~/.cargo/env` first, then `scripts/check.sh`.
- Restart the app ONLY via `scripts/lib.sh` `restart_app` (port-scoped kill on
  3200). Never broad `pkill` patterns — they kill the sibling apps.
- Test suites: `scripts/test_*.sh` (counts as of 2026-12-12, all passing:
  dine_in 83, takeout 42, billing 57, kitchen 37, printing 33, register 36,
  counter_entry 31, dashboard 61, rbac 148, tamper 105, branches 51,
  i18n 24, reskin 45, stock 29, menu 40, options 19, cms 23, staff 36,
  locking 14, tax 7, reconcile 24, printer_settings 21, ux_wave2 45, ux_wave3 18).
  Run suites standalone, not back-to-back. After any test battery run
  `scripts/cleanup_fixtures.sh` and verify the showcase data (branch 1:
  43 items, 8 menu categories plus the system "Uncategorised" row (9 rows),
  18 tables, shop name Timmur; TIMuRu is the product).
- Login throttles are in-memory and shared from 127.0.0.1 (5 fails / 15 min per
  email+IP). Never hand-probe login endpoints around suite runs; log in once
  and reuse the session (`scripts/lib.sh` helpers take a cookie-jar path).

## Non-negotiable rules
- **Review before commit**: implement and verify, present the changes, commit
  ONLY after the owner's approval. Never push unless told.
- **No silent money-rule changes.** Money is BIGINT yen end-to-end (i64);
  tax display shows the tax inside a tax-included price and its class.
- Before ANY database-touching rebuild/reset: full `pg_dump` of
  `restaurant_order` to `~/backups/restaurant-order/` (outside the repo),
  proven by a scratch restore.
- No deleting existing functionality without approval.
- Workbook first for new features: expected results in
  `docs/workbooks/WORKBOOK_*.md` before building; record outcomes there.
- UI work is not done until verified in a real browser at 390/768/1440 in EN
  and JA (Playwright rig: `~/tools/vp-venv`, `LD_LIBRARY_PATH=~/tools/chromelibs`).
  After any code change, do a self-review pass over the final diff before
  presenting it.
- Design language: Marigold & Maroon (tokens in `docs/themes/theme-marigold.css`);
  improve within it, never replace it unasked. No sidebar at <=1180px on admin
  (Home tiles are the navigation); desktop keeps the sidebar.
- Long admin selects pair with a search input (combobox pattern). Every submit
  button disables in flight. Per-table dine-in links are hash-only tokens —
  never weaken that.
- No comments, file names, or copy may attribute or mention external reference
  sources. Spec/design docs may be English; all user-facing UI is EN+JA via the
  text catalogues (no hard-coded strings).

## OpenSpec (spec-driven changes)
- CLI: `~/.local/bin/openspec` (standalone binary, no Node). Run with
  `OPENSPEC_TELEMETRY=0`. Project rules for artifacts live in `openspec/config.yaml`.
- Workflow skills: `openspec-explore` → `openspec-propose` → (owner reviews plan)
  → `openspec-apply-change` → owner approval → `openspec-archive-change`.
  Changes in `openspec/changes/<name>/`; merged specs in `openspec/specs/`.
- OpenSpec plans the change; the workbook stays the verification record, so the
  workbook-first rule still applies.

## Impeccable (design skill)
- Skill in `.claude/skills/impeccable` (+ agents in `.claude/agents/impeccable-*`);
  hooks in `.claude/settings.local.json` check UI files after Edit/Write and on Stop.
  Telemetry is off on this machine.
- Context: `PRODUCT.md` (product truth for design) and `DESIGN.md` + sidecar
  `.impeccable/design.json` (Marigold & Maroon, documented from the shipped CSS).
  After a token change, update `docs/themes/theme-marigold.css`, both stylesheets
  and `DESIGN.md`, then run `impeccable design-sidecar stamp`.
- Detector ignores live in `.impeccable/config.json` (brand fonts + paper, owner-confirmed).
  Low-contrast and other real findings are defects, not ignores.

## Pointers
- `docs/RESTAURANT_ORDER_SPEC.md`, `docs/SYSTEM_ARCHITECTURE.md`,
  `docs/RESTAURANT_FEATURE_MATRIX.md` — product truth.
- Programme workspace (audits, plans, reports): `~/workspace/restaurant-platform-programme/`
  on the agent VM; workbooks in-repo under `docs/workbooks/`.
