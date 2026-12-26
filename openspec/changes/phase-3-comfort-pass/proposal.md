# Proposal: Phase 3 comfort pass

## Why

The release audit of 2026-12-25 (§4, §5) found that the app works but is not comfortable on the devices a shop actually uses. On an iPhone or a portrait iPad, the thing a person came for is one to three screens down on most task screens: Home tiles sit below a 528 px setup checklist, the first order on the board is at y=1701, the bill's "Start billing" is 2.5 screens down behind a refund form that cannot succeed, and the counter's cart is below the whole menu with a 162 px bar over the grid. Every admin field zooms the page on iOS. Guests on a phone see 36–45 % fixed chrome, the first dish 440–567 px down, a 398 KB logo shown at 36 px, an "Add to cart" button below the fold of the item sheet, and Back throws them out of the menu. Phase 3 fixes these inside Marigold & Maroon, with no money-rule change, verified at 390/768/1440 in EN and JA.

## What Changes

**Admin (staff) screens**
- Home: at ≤1180 px the setup checklist becomes one line with its progress, below the tiles (desktop keeps the card). UX-1
- Touch screens: admin inputs, selects and textareas are 16 px at ≤1180 px on coarse pointers, so iOS no longer zooms. UX-5
- Top bar: the logo gets a size rule and sits inline; the bar is at most 56 px. UX-6
- The account menu (language, password) is a 44 × 44 px target on phone. UX-7
- Intro paragraphs on task and list screens move behind a closed "About this page" disclosure. UX-8
- Bill: the state's action block (start billing and discount when open; payment when billing; reprint and formal receipt when closed) sits directly under the totals. Items, payments and refunds follow. The return and void forms appear only when the bill has payments, inside a closed "Returns and voids" disclosure, and the return submit is a secondary danger button. The "Go to payment" link renders only when its target exists. UX-3, BUG-2, BUG-3
- Orders board on phone: the filters collapse into one "Filters" disclosure (open by default at ≥768 px or when a filter is set), the print-failure list collapses under its one-line banner (Reprint all stays visible), and the status chips become one scrolling row. Disclosure state survives the 30 s poll. UX-2
- Counter entry at ≤900 px: the action bar is one fixed row with a "{n} items · ￥total" button that opens the order slip as a bottom sheet; the duplicate heading row and the "Open register" button (JS auto-submits) are hidden on narrow screens; the item sheet's add row is sticky. UX-4
- Dashboard and closing figures on phone: two-column key-value grids; figures never wrap. UX-11
- Billing floor: free tables render compact; tables with money due keep the full tile. UX-12
- Kitchen display light mode takes its colours from the tokens. UX-13
- Small links on primary paths and the counter gear reach 44 px on touch. UX-14
- Sticky bars pad for the iOS home indicator (safe-area inset). Audit (c)
- Printer errors on staff screens show a catalogue sentence by error class; the raw text stays behind a disclosure. BUG-4
- The print tab reads "Orders with print problems (n)". BUG-5
- Table labels are not doubled ("Table Table-2"). BUG-6
- Contrast: staff placeholders and the shared error banner meet 4.5:1; the staff error page uses the admin theme. I18N-6, I18N-19, I18N-20

**Guest pages**
- Logo: a small variant (96 px and 192 px) with `srcset`, width and height, on every guest page. GUX-2
- Menu photos: a 320 px thumbnail variant made at upload (and backfilled for existing photos), served with `srcset`/`sizes`; the home hero gets a phone-size variant. GUX-17
- Phone space: the dine-in header stays on one row; the cart bar and the bottom nav's Cart tab merge into one control; the category chips stay 44 px. GUX-3
- First dish higher: the page title is visually hidden on phone, the shop notice is a one-line strip, and "Call staff" moves into the header. GUX-4
- Item sheet: the add row is sticky at the bottom and the photo is capped. GUX-5
- Cards state the tax once; the sheet keeps the full line. GUX-6 (wording, decision D16)
- The item sheet keeps focus inside while open; Back closes it instead of leaving the menu. GUX-7, GBUG-5
- Error text contrast 4.5:1 or better. GUX-8
- Add buttons name the dish; the duplicate photo link leaves the tab order. GUX-9
- Homepage: full-width ￥ with the tax label, the display fonts, no sold-out dish under Popular, and "Visit" hidden when there is nothing to show. GUX-10
- Full-width ￥ in the sheet's add button. GUX-11
- Dish names get three lines and Japanese line breaking. GUX-12
- The homepage marquee pauses on hover/focus and has a pause button. GUX-13
- Quantity fields 16 px at every width; back links and the toast close button reach the 24 px target. GUX-15, GUX-16
- "10% items" with a space in the English cart. GBUG-6

**Not in this change** (decision D15): compact list rows (UX-9), service-view empty states (UX-10), table-picker state (UX-15), English item names on staff screens (BUG-7, needs the owner), live announcements (GUX-14).

## Capabilities

### New Capabilities
- `ui-comfort`: layout, target-size, contrast and weight rules for the staff and guest screens on phone and tablet.

### Modified Capabilities
- None (no money, permission or data rule changes).

## Impact

- Templates under `views/staff/` and `views/customer/`, `views/assets/css/admin.css`, `design.css`, `style.css`, `admin.js`, `menu.js`.
- `app/src/staff_text.rs` and `customer_text.rs` (new strings in EN and JA).
- The image pipeline (a new 320 px variant) and a backfill for existing uploads; a small logo asset.
- Suites that read bill or board markup (billing, register, reconcile, tamper, printing, dashboard, counter_entry) are rerun; the reskin and ux_wave suites guard the design language.
