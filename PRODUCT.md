# Product

<!-- impeccable:product-schema 1 -->

## Platform

web

## Users

TIMuRu is a product installed for many restaurants. Every shop sets its own name;
the showcase shop is called Timmur. Shop name, homepage words and story photo are
shop data (Settings → Shop, Homepage words); staff surfaces name the product. Users, from `docs/RESTAURANT_ORDER_SPEC.md` §2.2:

- **Dine-in guest**, on their own phone: scans the table QR, orders in rounds with the
  table, requests the bill. Many guests are foreign visitors or don't speak Japanese.
- **Takeout guest**, on their own phone: orders, follows the pickup number, pays at pickup.
- **Kitchen staff**, at a KDS screen and printer: starts cooking, marks takeout ready.
- **Service staff**, on a phone or tablet: serves, hands over takeout, answers staff calls.
- **Cashier**, at a register terminal: counter entry, bills, discounts, payments, receipts.
- **Manager / owner**, on any device: menu, tables, staff, branches, printers, cash,
  closing and reports.

## Product Purpose

TIMuRu runs a restaurant's ordering, kitchen, floor, register and back office for one
or more branches. Guests order from their own phones. Success means every order reaches
the kitchen and the bill, and every business day reconciles: receipts, the Day report and
the register closing show the same totals and the same tax per rate.

## Positioning

- **Guests need nothing.** No app and no account: scan, order, done (spec A1).
- **Built for Japanese operations.** Prices are tax-included integer yen (税込), receipts
  are in Japanese, and the business date and day closing are part of how the shop runs.
- **Foreign visitors are first-class.** Guest screens follow the phone's language, with a
  JA/EN toggle that is always visible (spec L4).

## Operating Context

- Each day runs on a business date: open, service, then closing with cash reconciliation
  (spec §4).
- Thermal printers (ESC/POS on the LAN, Star CloudPRNT by polling) print kitchen tickets,
  bills and receipts. Printing is queued as data and never blocks ordering.
- Staff screens run on register terminals, kitchen screens, and staff phones and tablets.
  The kitchen display is English for every account; other staff screens follow the
  account's language.
- **Open decision:** the owner says TIMuRu runs on a VPS (2026-12-25). Spec §2.5 still
  requires a server inside the shop's LAN, and §16 lists cloud hosting as out of scope.
  The spec needs updating before design work relies on either.

## Capabilities and Constraints

- Product truth: `docs/RESTAURANT_ORDER_SPEC.md` (normative), `docs/pages/`,
  `docs/workbooks/`, `docs/RESTAURANT_FEATURE_MATRIX.md`.
- Money is integer yen end to end, tax-included and extracted once per tax class. An
  order line is a snapshot. A bill is frozen once requested. Money rule changes need the
  owner's approval.
- Every user-facing string exists in EN and JA in the text catalogues; nothing is
  hard-coded. Wording follows `docs/COPY_GUIDE.md`, including its glossary.
- Table links are random tokens, and only their hash is stored. Staff permissions deny by
  default. Every submit button disables while its request is in flight.
- The admin hides the sidebar at widths up to 1180px, where Home tiles are the
  navigation. Desktop keeps the sidebar.
- Out of scope: delivery, customer accounts and loyalty, and a native app (the browser
  is the app).

## Brand Commitments

- Product name **TIMuRu**, spelled exactly that way.
- The **Marigold & Maroon** design language (`docs/themes/theme-marigold.css`) is the
  incumbent identity. Improve within it; never replace it unless the owner asks.
- Voice (`docs/COPY_GUIDE.md`): guests get polite, warm full sentences (Japanese in
  です/ます form). Staff task screens get short labels and verbs. Messages say what
  happened and what to do next.
- No copy, comment or file name names an outside product or reference source.

## Evidence on Hand

- Showcase data on branch 1: 43 menu items, 9 categories, 18 tables, shop name TIMuRu.
- Homepage mockups in `docs/homepage-mockups-2026-12-16/`.
- No real testimonials, customer logos or usage figures exist. Don't invent any.

## Product Principles

1. The guest's first order takes no setup: no install, no account, no language barrier.
2. Staff screens serve speed under pressure: a word where a sentence would slow them down.
3. Money is exact and auditable. The screen never hides how a total or its tax was reached.
4. A printer or network fault never stops the shop from taking orders.
5. Japanese and English are equal citizens. Neither is a translation afterthought.

## Accessibility & Inclusion

Target: WCAG 2.2 AA on guest and staff screens, including contrast, focus visibility,
target size and reduced motion. Bilingual EN/JA throughout. Known gaps flagged by the
detector, such as low-contrast error text on the login page, are defects to fix.
