# Visual QA checks — Playwright (sagar, 2026-11-14)

- Harness: Node v22.14.0 (~/node-local/bin, pre-existing local install), npm 10.9.2, Playwright 1.65.1, Chromium headless shell (playwright chromium-1255, browser version reported 159.0.8154.6).
- System libs: no passwordless sudo on sagar, so `playwright install-deps` failed ("sudo: A terminal is required to authenticate"). Workaround used: `apt download libnspr4 libnss3 libasound2t64` + `dpkg -x` into tools/qa/libs, run node with LD_LIBRARY_PATH pointing there. Chromium then launched cleanly.
- Base: http://127.0.0.1:3200 on sagar itself. Dine-in via the dev table token for PhoneTest3. Exactly ONE correct staff login (admin@example.com; password read from the project .env inside the script, never printed); the session was reused across viewports via Playwright storage state. Zero failed logins, zero JS page errors across all captures.
- Captures: 79 PNGs (13 pages x 6 viewports + EN menu), all HTTP 200, full-page. Machine-readable detail: visual-checks.json.

## Horizontal overflow by page (scrollWidth > innerWidth)

| Page | 320x568 | 375x812 | 430x932 | 768x1024 | 1366x768 | 1920x1080 |
|---|---|---|---|---|---|---|
| menu | ok | ok | ok | ok | ok | ok |
| item-1 | ok | ok | ok | ok | ok | ok |
| cart | ok | ok | ok | ok | ok | ok |
| bill | ok | ok | ok | ok | ok | ok |
| takeout | ok | ok | ok | ok | ok | ok |
| takeout-status | ok | ok | ok | ok | ok | ok |
| admin-login | ok | ok | ok | ok | ok | ok |
| admin-dashboard | OVERFLOW | OVERFLOW | OVERFLOW | ok | ok | ok |
| admin-orders | OVERFLOW | OVERFLOW | OVERFLOW | OVERFLOW | ok | ok |
| admin-billing | OVERFLOW | OVERFLOW | OVERFLOW | ok | ok | ok |
| admin-items | OVERFLOW | OVERFLOW | OVERFLOW | ok | ok | ok |
| admin-options | OVERFLOW | OVERFLOW | OVERFLOW | ok | ok | ok |
| admin-staff | OVERFLOW | OVERFLOW | OVERFLOW | ok | ok | ok |
| menu-en (375 only) | — | ok | — | — | — | — |

Overflow cause (every admin case): `.admin-table` elements are wider than the viewport and page-level horizontal scrolling results. Worst: admin-orders scrollWidth 966 at 430 inner (table 583px wide at 320 viewport); admin-billing table 683px, admin-items 705px, admin-dashboard audit table 550px, admin-options 500px, admin-staff 497px (all measured at 320x568). Customer surface: no overflow at any viewport.

## State notes

- /bill (PhoneTest3 session): HAS orders — #21 Shoyu ramen x1 JPY 900 (size: normal / spiciness: sweet), #22 Shoyu ramen x1 JPY 1,050 (size: large / spiciness: extra hot); 10% class JPY 1,950 (incl. tax JPY 178); total JPY 1,950; bill NOT yet requested (the amber "request bill" button is present).
- /cart: empty state renders correctly ("cart is empty").
- /item/1: Shoyu ramen detail page, 200, JA.
- menu-en-375x812.png: EN toggle works via the real form button — html lang=en, title "Menu", all chrome strings in English.
- /info pages: NONE published/linked — no /info/ links found in the menu or home footers (info-pages.json = []). No info capture was possible.
- Admin orders page shows a "Printing problems" panel: job #6, counter/kitchen for order #3, 8 attempts, "connect failed: Connection refused (os error 111)" — expected on dev with no printer attached.

## Visual observations (from inspecting captures)

- Customer menu (375, JA and EN): clean Theme A 2-column card grid; dev menu currently has only 2 items (Shoyu ramen JPY 900, Cola JPY 300) in one category (Food), and both cards show the no-image placeholder — no real food photos yet.
- Dine-in header on narrow phones wraps: JA 375 renders table pill, language toggle, and nav on separate rows (3 rows); EN 375 fits pill+toggle on one row, nav on the second.
- EN menu: the price line "JPY 900 (incl. tax)" wraps mid-phrase on the card ("tax)" drops to its own line).
- Admin at 375: the sidebar renders as a full-width expanded menu stack ("Close menu") occupying the whole first screen; content begins only after it. Combined with the wide tables, phone-width admin use is scroll-heavy in both axes.
- Admin login at 375: very bare — plain native inputs/buttons on white, no card styling visible; field labels literally read "Email Required" and "Password Required" before any submit attempt.
- Bill page at 375: clean cards, per-order subtotals, per-class tax line and total all legible; no overflow.

## Housekeeping flags

- tools/qa/ and docs/qa/ are NOT in .gitignore — `git status` shows `?? tools/` and `?? docs/qa/` as untracked. No app files were edited.
- tools/qa/admin-state.json contains the live staff session cookie (storage state) — delete it or gitignore tools/qa before any commit.
- Harness left in place for reruns: tools/qa/capture.mjs (+ capture.log), tools/qa/libs (extracted .deb libraries), tools/qa/debs.
