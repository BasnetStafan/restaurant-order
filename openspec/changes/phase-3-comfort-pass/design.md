# Design: Phase 3 comfort pass

## Context

Findings and measurements are in `~/backups/restaurant-order/audit-2026-12-25/admin-ux/FINDINGS.md` and `guest-ux/FINDINGS.md`. The design language is Marigold & Maroon (`DESIGN.md`, `docs/themes/theme-marigold.css`); this change improves inside it and adds no new colours. No sidebar at ≤1180 px on admin (Home tiles navigate); desktop keeps the sidebar. Every submit disables in flight. All copy goes through the EN and JA catalogues.

## Goals / Non-Goals

**Goals:** the measured blockers from audit §4 (top 10) and §5, with before and after numbers from the same browser rig.

**Non-Goals:** list-row redesign (UX-9), the service view (UX-10), new features, money rules, permission rules.

## Decisions

1. **Breakpoints stay the existing ones.** 1180 (sidebar), 900 (counter single column, already in `admin.css`), 767 (phone stack). No new breakpoint.
2. **Home setup line.** The page renders the full card above the tiles (shown at ≥1181 px) and a one-line link with its progress bar after the tiles (shown at ≤1180 px). Both come from the same `SetupCardView`; nothing new is queried.
3. **Page help.** A shared `<details class="page-help">` with a catalogue summary ("About this page" / 「このページについて」) wraps the existing intro paragraph on task screens: orders, billing, tables, items, printers, closing, staff, reports, options, shop, cash, drafts, audit, dashboard. Warning and error notes stay visible. Closed by default (no per-device memory; the text is short and read once).
4. **Wide-open disclosures.** `data-open-wide` on a `<details>` opens it at ≥768 px. `data-remember-open="<key>"` keeps a user's open or closed choice in `sessionStorage` across htmx swaps (the board polls every 30 s). Both are applied on load and after every htmx swap in `admin.js`. Without JS the disclosures stay closed and still work.
5. **Bill order.** Summary → state actions → items → comp → payments → refunds. The open-state "Actions" section and the closed-state reprint and formal-receipt section move up unchanged (same forms, same routes, same ids). The refunds section renders when there are refunds or payments. The return and void forms move into `<details class="bill-more">` and render only when `refund_payments` is not empty. The return submit becomes `secondary-button danger`; the void submit is already danger. No handler changes: the refund and void routes keep their own guards.
6. **Board on phone.** The filter form keeps its fields and URL parameters; the kind, status and table fields move into a `<details data-open-wide data-remember-open="board-filters">`, rendered open when any filter is set. The print panel's job table moves into a `<details data-open-wide data-remember-open="board-print">` under the banner; "Reprint all" stays in the always-visible head. Status chips become one row with horizontal scroll at ≤767 px.
7. **Counter bottom sheet.** `PosActionbarTemplate` gains `item_count` and `total_text` (both already on the page and slip templates). A `.pos-slip-toggle` button (shown only at ≤900 px) carries `aria-controls="current-order"` and `aria-expanded`; `admin.js` toggles `pos-slip-open` on `<body>`, so the state survives the slip's htmx swap. At ≤900 px the action bar is fixed to the bottom in one row (no wrap, safe-area padding) and the slip is a fixed sheet above it, hidden unless `pos-slip-open`. Escape and a tap on the backdrop close it. The "Open register" button gets `data-js-hide` (hidden by `admin.js`; the form auto-submits); the no-JS fallback keeps it. The `pos-header` title and back link are hidden at ≤900 px (the top bar's brand already links Home).
8. **Printer error classes.** A pure function maps `last_error` to a class: connection refused or timed out → unreachable; DNS or no route → address; paper or cover → paper; "retired" or "cancelled" → retired; anything else → other. Each class has an EN and a JA catalogue sentence. The row shows the sentence; the raw text goes in a `<details>` with the summary "Details". Unit test on the mapping.
9. **Table label.** Where a label is shown with the "Table" prefix, the prefix is skipped when the label already starts with the catalogue's table word, case-insensitive (EN "Table", JA 「テーブル」). Implemented once in the staff text helper used by the picker and the bill title.
10. **Guest logo.** `views/assets/images/logo-96.png` and `logo-192.png` (made once from `logo.png`, committed) with `srcset`, `width` and `height` on guest pages; the 512 px original stays for print and the admin favicon.
11. **Photo variant.** The upload pipeline already writes `_thumb` (480 px) and `_medium` (1024 px) JPEGs. It also writes `_s320.jpg` (320 px wide JPEG; the `image` crate's WebP encoder is lossless only, so WebP would be larger). A backfill runs in `server --provision` and in dev boot for any stored image without the variant, idempotent and logged. Cards use `srcset="…_s320.jpg 320w, …_thumb.jpg 480w"` with `sizes`; the template falls back to `_thumb` when the variant does not exist yet (checked at view-build time with the same path logic as the existing thumb).
12. **Guest phone chrome.** The bottom nav's Cart tab becomes the cart control when the cart has lines (shows the total), and the separate cart bar is hidden at ≤767 px when the bottom nav is present. The dine-in table chip and language toggle share one row. Category chips `align-items: center`.
13. **Guest item sheet.** `.add-row` is `position: sticky; bottom: 0` with the surface background and safe-area padding; photo `max-height: 28vh`. While the sheet is open, `header, main, footer, nav` get `inert`; the sheet pushes a history entry on open and closes on `popstate`; closing by button or Escape calls `history.back()` only when the entry is the sheet's own.
14. **Tax wording (D16).** One card line from a new catalogue entry; the sheet keeps the existing full line. Same amounts and class.

## Risks / Trade-offs

- [Suites that match bill markup by order or text] → rerun billing, register, reconcile, tamper, printing, counter_entry, dashboard, reskin, ux_wave2/3 standalone; adjust only selectors that depended on position, never on meaning.
- [Fixed counter bar overlapping content] → page bottom padding equals the bar height at ≤900 px; checked at 390 and 768 in EN and JA.
- [Backfill on a large upload directory] → resizes only missing variants, one at a time, logged; it runs at provision and dev boot, not on a request path.
- [History entry for the sheet on dine-in QR pages] → only pushed when the sheet opens; tested Back from a fresh QR landing.
