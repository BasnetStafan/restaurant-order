# Visual QA Report — Restaurant Order

- **Date:** 2026-11-14 (JST). Dev app on sagar, port 3200.
- **Method:** real Chromium via Playwright 1.65.1 (Node v22.14.0 from the
  pre-existing `~/node-local` install; project-local under `tools/qa/`).
  `playwright install-deps` could not run (no passwordless sudo on sagar);
  the three required system libraries were fetched with `apt download` and
  extracted under `tools/qa/libs`, loaded via `LD_LIBRARY_PATH` — Chromium
  then ran cleanly. No visual result in this report comes from anything
  other than the real browser.
- **Coverage:** 13 pages × Basnet's six viewports (320×568, 375×812,
  430×932, 768×1024, 1366×768, 1920×1080) + an EN menu capture = **79
  screenshots per run**, all HTTP 200, saved under `docs/qa/evidence/`
  (final run's files). Programmatic checks per capture: horizontal
  overflow (scrollWidth > innerWidth) and JS page errors — machine detail
  in `docs/qa/evidence/visual-checks.json`.
- **Staff login discipline:** exactly one correct login per run, session
  reused via storage state; zero failed logins across all runs. (The
  storage-state file from run 1, which held a live session cookie, was
  deleted during cleanup.)

## Run 1 — as found (before QA fixes)

- **Customer surface: no overflow at any viewport.** Theme A grid, sticky
  cart bar, bill cards and takeout pages all render cleanly.
- **Admin: page-level horizontal overflow on phone/tablet widths** —
  `.admin-table` elements are wider than the viewport: orders at
  320/375/430/768 (table 966px at a 430 viewport), dashboard, billing,
  items, options and staff at 320/375/430.
- **Admin "looks primitive" (Basnet):** see DEFECT V-1 below — the admin
  was rendering with its base design layer missing entirely.
- Observations (not defects): the JA dine-in header wraps to three rows
  at 375 (EN fits two); the EN card price line "JPY 900 (incl. tax)" wraps
  mid-phrase; the admin sidebar opens as a full-width stack at 375 (the
  EC admin pattern); login labels carry the EC "Required" badge — a
  deliberate EC admin pattern, not stray text. `/info` pages: none were
  linked from the footer in run 1 because no shop content pages were
  published at that moment (the CMS itself is verified in the functional
  report).

## DEFECT V-1 (P1, visual) — Admin missing its base CSS layer — FIXED

**Root cause:** EC admin loads **`style.css` then `admin.css`**.
`style.css` holds the `:root` design tokens every `var(--…)` in admin.css
resolves against (design.css's own header states this). The restaurant
staff layout and login loaded **`design.css` then `admin.css`** instead —
design.css is EC's *customer* layer, and style.css was never loaded on the
staff surface at all. Every token-driven colour, surface and spacing in
the admin therefore fell back to unset/initial values: the "primitive"
look, and a login page visibly out of family with the EC login card.

**Fix:** staff base layout + staff login page now load `style.css` →
`admin.css` in EC's order; `design.css` is gone from the staff surface
(it remains the customer surface's second layer, as designed). The same
edit removed `app.js` from the staff surface — see the functional
report's P1 (the dead Log out button), which had the same "wrong asset
set on the staff surface" shape. Customer rules in style.css's Theme A
block do not leak into the admin: the final run's admin captures render
with the EC base look (warm stone paper, teal accent) and unchanged
layout geometry, and all 79 captures carry zero JS errors.

## DEFECT V-2 (P2, visual) — Admin tables overflow small viewports — FIXED

**Fix (within the existing design system):** at ≤860px the table itself
becomes the sideways scroller
(`.admin-table { display:block; overflow-x:auto }` in admin.css, appended
as a commented media block). Columns and desktop rendering are untouched;
the page no longer scrolls sideways. Verified in run 3: orders at 768 —
the worst case — is clean.

## Run 2 — after the security fixes + table fix (intermediate)

Admin overflow: **gone everywhere**. Two new overflows appeared on the
customer menu and takeout menu at 320×568 only (348px) — traced to this
programme's own XSS test fixture: an item named
`QA<script>alert(1)</script>` renders (correctly escaped) as one long
unbreakable string that stretches its card. The fixture was deleted in
cleanup; run 3 confirms the menus are clean. Recorded here so the run-2
numbers are never mistaken for an app regression.

## Run 3 — FINAL (after all fixes + favourites removal)

- **79/79 captures HTTP 200, 0 horizontal overflow on every page at every
  viewport, 0 JS console/page errors.**
- Menus and item pages show **no heart toggle** anywhere (favourites
  removed at Basnet's direction — see the functional report); card layout
  is undisturbed where the toggle sat.
- Admin pages render on the EC base layer; login matches the EC login
  family; the Log out button works (functional report).

## Accessibility spot checks (programmatic, 5/5 pass)

All images carry `alt`; exactly one `<h1>` per page; `lang` set correctly
(ja/en); visible inputs are labelled (admin and note inputs are wrapped in
`<label>` elements). Full manual accessibility audit was out of scope;
contrast was not machine-verified and is not claimed.

## Housekeeping flags
- `tools/qa/` and `docs/qa/` are untracked (not in .gitignore) — they will
  appear in Basnet's commit review; recommend gitignoring `tools/qa/`
  (it contains node_modules and the browser libraries).
