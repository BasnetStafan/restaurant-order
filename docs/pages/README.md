# TIMuRu — Page Specification (general)

| | |
|---|---|
| **Document status** | Normative. The page-level expression of `RESTAURANT_ORDER_SPEC.md` rev 2.0 |
| **Revision** | 1.0 · 2026-12-05 |
| **Authority** | Below the product spec. A page spec may add detail but never contradict the product spec; a conflict is raised with the owner |
| **Scope** | Every screen in the **target** product: pages being removed by DV-18 are omitted, and pages planned by the spec-alignment workbook are included and marked 🔵 |

This file is the **general spec**: the catalogue of every
page, the rules all pages share, and the navigation map.
Each page's **detail spec** lives in the area file named in
the catalogue.

---

## Contents

1. [Shared rules for every page](#1-shared-rules-for-every-page)
2. [Detail spec template](#2-detail-spec-template)
3. [Page catalogue — customer](#3-page-catalogue--customer)
4. [Page catalogue — staff](#4-page-catalogue--staff)
5. [Navigation maps](#5-navigation-maps)
6. [Area files](#6-area-files)
7. [Page deviations index](#7-page-deviations-index)

---

## 1. Shared rules for every page

### 1.1 Layout and breakpoints

| Width | Customer pages | Staff pages |
|---|---|---|
| **390** (phone) | Single column. Sticky header (shop, table or "Takeout", language toggle). Sticky bottom cart bar while ordering | Single column. Top bar with a menu button back to **Home tiles**. No sidebar |
| **768** (tablet) | Single column, wider cards (2-up menu grid) | As 390, with 2-column forms and tile grids. No sidebar |
| **1440** (desktop) | Centred column (max ≈ 720px) | **Dark sidebar** grouped as Register · Sales · Products · Settings, with content to the right. Sidebar only above 1180px |

Design language: Marigold & Maroon tokens
(`docs/themes/theme-marigold.css`). Pages improve within it
and never replace it.

### 1.2 Behaviour every page must have

| ID | Rule |
|---|---|
| P1 | **Every string** comes from the EN/JA catalogues. Every page is verified in both languages at 390, 768 and 1440 |
| P2 | **Every submit button disables in flight** and shows its working state; a double tap never submits twice (CSRF/form ticket refuses a repeat) |
| P3 | **Prices** are tax-inclusive with the ¥ sign and thousands separators (`¥1,100`); totals show the tax per rate beneath |
| P4 | **Long selects** (more than ~10 options) use the combobox pattern: a search input above the list |
| P5 | **Errors** appear next to the field (forms) or as a flash at the top (actions), in the page language; no raw codes or English in JA mode |
| P6 | **Confirmations** for destructive or money actions use `hx-confirm` (or a confirm sheet), never inline `onsubmit` |
| P7 | **Empty states** say what is missing and offer the next action (e.g. "No orders yet — Back to menu") |
| P8 | **Live pages** (orders, bill, KDS, board) refresh in the background without losing what the user is typing; the refresh pauses while a form field has focus |
| P9 | **Permissions**: a staff page or action the user lacks is not shown; a direct URL returns the forbidden page (§4, S-41) |
| P10 | **Accessibility**: one `h1` per page; buttons are real buttons; touch targets ≥ 44px; steppers have labelled ± buttons; colour is never the only signal |
| P11 | **Dates and times** are JST, formatted per language (EN `5 Dec 2026 18:30`, JA `2026年12月5日 18:30`) |

### 1.3 Page states

Every page spec defines, where they apply:

| State | Meaning |
|---|---|
| Default | Normal content |
| Empty | No data yet |
| Loading | Partial update in flight (htmx): the affected area dims; buttons disabled |
| Error | Validation or action failure |
| Refused | The rule forbids the action (sold out, bill frozen, closed date, no permission) |
| Offline | The request failed to reach the server: the connection-error toast, and nothing changes |

---

## 2. Detail spec template

Every page in the area files follows this order:

| Part | Content |
|---|---|
| **Header** | ID · name · path · template · access |
| **Purpose** | One or two sentences: who uses it, for what |
| **Entry / exit** | Where users come from and where actions lead |
| **Wireframes** | ASCII at 390 (phone) and 1440 (desktop) |
| **Content** | Each block, in order, with its data source |
| **Fields** | Each input: type, required, limits, validation message |
| **Actions** | Each button: permission, effect, success result, refusal |
| **States** | Empty, error, refused, live refresh |
| **Copy** | Key labels in EN / JA |
| **Acceptance** | Checks, by ID (`<page>-A<n>`), mapped to suites where they exist |
| **Deviations** | Where today's build differs: a product-level DV id, or a page-level PD id (§7) |

---

## 3. Page catalogue — customer

| ID | Page | Path | Access | Purpose | Main actions | Detail |
|---|---|---|---|---|---|---|
| C-01 | Home | `/` | Public | Shop landing: name, hero, notices, info, link to takeout | Start takeout · open info pages | customer-info.md |
| C-02 | Info page | `/info/{slug}` | Public | A published content page (access, allergens, etc.) | — | customer-info.md |
| C-03 | Table entry | `/t/{token}` | Token | Binds the phone to the table's live session, then redirects to the menu | — (redirect) | customer-dine-in.md |
| C-04 | Table unavailable | (rendered by C-03) | Public | Explains that the QR is invalid, the table inactive or the branch closed | Back to top · Takeout | customer-dine-in.md |
| C-05 | Menu (dine-in) | `/menu` | Table session | Browse, search, add to the shared cart, call staff | Add · choose options · call staff | customer-dine-in.md |
| C-06 | Item (dine-in) | `/item/{id}` (also as a sheet) | Table session | Options, quantity, note for one item | Add to cart | customer-dine-in.md |
| C-07 | Cart (dine-in) | `/cart` | Table session | The table's shared cart; place the round | Change quantity · place order | customer-dine-in.md |
| C-08 | Orders | `/orders` | Table session | Every round and its status; reorder | Order again · call staff | customer-dine-in.md |
| C-09 | Bill | `/bill` | Table session | Request the bill; frozen itemised bill; pay-at-register | Request bill · pay at register | customer-dine-in.md |
| C-10 | Takeout menu | `/takeout`, `/takeout/b/{code}` 🔵 | Public | Browse and add for takeout; last order shortcut | Add · reorder last | customer-takeout.md |
| C-11 | Takeout item | `/takeout/item/{id}` | Public | Options, quantity, note | Add to cart | customer-takeout.md |
| C-12 | Takeout cart & checkout | `/takeout/cart` | Public | Cart plus name and phone; place the order (pay at pickup) | Change quantity · place order | customer-takeout.md |
| C-13 | Takeout done | `/takeout/done` | Phone session | Pickup number and what happens next | Check status | customer-takeout.md |
| C-14 | Takeout status | `/takeout/status` | Pickup no. + phone | Status of an order; today's orders for that phone | Look up · reorder | customer-takeout.md |

---

## 4. Page catalogue — staff

| ID | Page | Path | Key | Purpose | Detail |
|---|---|---|---|---|---|
| S-01 | Sign in | `/admin` (signed out) | Public (IP allowlist) | Email + password sign-in; language choice | staff-shell.md |
| S-02 | Home | `/admin` (signed in) | Any | Tiles to every area the user may open (navigation at ≤1180px) | staff-shell.md |
| S-03 | Change password | `/admin/account/password` | Any | Change own password | staff-shell.md |
| S-04 | Error / forbidden | (any) | Any | Error page; forbidden page naming who holds the permission | staff-shell.md |
| S-05 | Orders board | `/admin/orders` | orders / kitchen / service | Every order today: filter, advance, cancel, reprint, calls, printing problems | staff-orders.md |
| S-06 | Kitchen display | `/admin/kitchen` | kitchen | Full-screen KDS: Placed / Cooking / Ready | staff-orders.md |
| S-07 | Service view | `/admin/service` | service | Pickup hand-over, serving, calls | staff-orders.md |
| S-08 | Counter entry | `/admin/counter-entry` | order_update | Register: key in dine-in or takeout orders | staff-counter.md |
| S-09 | Counter item sheet | `/admin/counter-entry/item/{id}` | order_update | Options and quantity for one item at the register | staff-counter.md |
| S-10 | Held receipts | `/admin/counter-entry/drafts` | order_update | Recall or discard held takeout drafts | staff-counter.md |
| S-11 | Billing floor | `/admin/billing` | billing | Table tiles (or list) with state and balance | staff-billing.md |
| S-12 | Bill detail | `/admin/billing/{id}` | billing | One bill: lines, discounts, tax, payments; take payment | staff-billing.md |
| S-13 | Receipt | `/admin/billing/{id}/receipt` | billing | Receipt preview; reprint | staff-billing.md |
| S-14 | Cash | `/admin/register/cash` | register_admin | Float, cash in/out, open drawer, expected drawer | staff-register.md |
| S-15 | Closing | `/admin/register/closing` | register_admin | X-check, Z-close, closing history, print | staff-register.md |
| S-16 | Categories | `/admin/categories` | menu | List, reorder, bulk save, export | staff-menu.md |
| S-17 | Category edit | `/admin/categories/new`, `/{id}/edit` | menu | Create or edit a category | staff-menu.md |
| S-18 | Items | `/admin/items` | menu | Search, filter, sold-out toggle, quick register | staff-menu.md |
| S-19 | Item edit | `/admin/items/new`, `/{id}/edit` | menu | Full item form, image, stock, window | staff-menu.md |
| S-20 | Item options | `/admin/items/{id}/options` | menu | Attach, order, require option groups | staff-menu.md |
| S-21 | Option registry | `/admin/options` | menu | Option groups list | staff-menu.md |
| S-22 | Option edit | `/admin/options/new`, `/{id}/edit` | menu | Group settings and values | staff-menu.md |
| S-23 | Bulk edit | `/admin/items/bulk` | menu | Edit many items, preview, apply | staff-menu.md |
| S-24 | CSV import | `/admin/items/import` (+ preview) | menu | Upload → validate → preview → confirm | staff-menu.md |
| S-25 | Tables | `/admin/tables` | tables | Create, rename, regenerate token, activate | staff-tables.md |
| S-26 | QR sheet | `/admin/tables/qr` | tables | Printable QR stands | staff-tables.md |
| S-27 | Shop profile | `/admin/content/shop` | content | Branch name, contact, hours, invoice no., day start | staff-content.md |
| S-28 | Notices | `/admin/content/notices` (+ new/edit) | content | Customer notices | staff-content.md |
| S-29 | Info pages | `/admin/content/pages` (+ new/edit) | content | Customer info pages | staff-content.md |
| S-30 | Dashboard | `/admin/dashboard` | reports | Today at a glance: sales, statuses, alerts, charts | staff-reports.md |
| S-31 | Day report | `/admin/reports` | reports | One business date: sales, discounts, tax, methods | staff-reports.md |
| S-32 | Item report | `/admin/reports/items` | reports | Sales by item | staff-reports.md |
| S-33 | Category report | `/admin/reports/categories` | reports | Sales by category | staff-reports.md |
| S-34 | Range report | `/admin/reports/range` | reports | Sales over a date range | staff-reports.md |
| S-35 | Audit log | `/admin/audit` | reports | Staff actions, filter, export | staff-reports.md |
| S-36 | Staff accounts | `/admin/staff` | settings | List, filter, paginate | staff-settings.md |
| S-37 | Staff edit | `/admin/staff/new`, `/{id}/edit` | settings | Role, keys, branches, language, active | staff-settings.md |
| S-38 | Active sessions | `/admin/staff/sessions` | settings | See and revoke sign-ins | staff-settings.md |
| S-39 | Branches | `/admin/branches` (+ new/edit) | settings | Branch list and form | staff-settings.md |
| S-40 | Printers | `/admin/printers` | settings | Station channel and connection settings | staff-settings.md |

Shell parts shared by every staff page (specified in
`staff-shell.md`): sidebar, top bar, branch switcher,
language switch, sign-out, flash area.

---

## 5. Navigation maps

### 5.1 Dine-in guest

```
 QR scan ──► C-03 ──► C-05 Menu ◄──────────────┐
                 │      │  ▲                   │
          (invalid)     ▼  │                   │
                 │    C-06 Item ──add──► (cart bar)
                 ▼      │                      │
               C-04     ▼                      │
                      C-07 Cart ──place──► C-08 Orders
                                              │
                      C-09 Bill ◄─────────────┘
                        │ request bill → frozen
                        ▼
                   Pay at register → staff (S-12) → "Paid" on C-09
```
Header links on every dine-in page: Menu · Orders · Bill ·
Cart · language.

### 5.2 Takeout guest

```
 C-01 Home ──► C-10 Menu ──► C-11 Item ──► C-12 Cart & checkout
                                               │ place
                                               ▼
                                     C-13 Done (pickup no.)
                                               │
                                               ▼
                                     C-14 Status ──(ready)──► counter
```

### 5.3 Staff

```
 S-01 Sign in ──► S-02 Home (tiles)
                    ├─ Register ─ S-05 Board · S-06 KDS · S-07 Service · S-08 Counter · S-10 Held
                    │             S-11 Billing ─► S-12 Bill ─► S-13 Receipt
                    │             S-14 Cash · S-15 Closing
                    ├─ Sales ──── S-30 Dashboard · S-31…S-34 Reports
                    ├─ Products ─ S-16/17 Categories · S-18/19/20 Items · S-21/22 Options · S-23 Bulk · S-24 Import
                    └─ Settings ─ S-39 Branches · S-25/26 Tables · S-36/37 Staff · S-38 Sessions
                                  S-40 Printers · S-27 Shop · S-28 Notices · S-29 Pages · S-35 Audit
```

---

## 6. Area files

| File | Pages |
|---|---|
| [customer-dine-in.md](customer-dine-in.md) | C-03 … C-09 |
| [customer-takeout.md](customer-takeout.md) | C-10 … C-14 |
| [customer-info.md](customer-info.md) | C-01, C-02 |
| [staff-shell.md](staff-shell.md) | Shell, S-01 … S-04 |
| [staff-orders.md](staff-orders.md) | S-05 … S-07 |
| [staff-counter.md](staff-counter.md) | S-08 … S-10 |
| [staff-billing.md](staff-billing.md) | S-11 … S-13 |
| [staff-register.md](staff-register.md) | S-14, S-15 |
| [staff-menu.md](staff-menu.md) | S-16 … S-24 |
| [staff-tables.md](staff-tables.md) | S-25, S-26 |
| [staff-content.md](staff-content.md) | S-27 … S-29 |
| [staff-reports.md](staff-reports.md) | S-30 … S-35 |
| [staff-settings.md](staff-settings.md) | S-36 … S-40 |

---

## 7. Page deviations index

Page-level gaps between the build and these page specs.
Items covered by a product deviation are fixed with it; the
**new** items (no DV) are scheduled in
`docs/workbooks/WORKBOOK_SPEC_ALIGNMENT.md` §10 (Phase 7).

### 7.1 New page-level gaps (no DV)

| ID | Page | Gap |
|---|---|---|
| PD-1 | C-05 Menu | No frozen-bill banner; add buttons stay visible while the bill is frozen |
| PD-5 | S-02 Home | No explanation for an account with no permissions |
| PD-8 | S-08 Counter entry | The takeout button says "Proceed to payment" but places the order unpaid (fixed by DV-19) |
| PD-11 | S-10 Held receipts | No Delete action |
| PD-14 | S-11 Billing floor | Tiles do not show "Paying at register" |
| PD-16 | S-15 Closing | The Z confirm is an inline `onclick` |
| PD-23 | S-26 QR sheet | Guest guidance is English only |
| PD-24 | S-25 Tables | Table labels unique across all branches instead of per branch |
| PD-26 | S-27 Shop profile | No warning beside the business-day changeover field |
| PD-27 | S-29 Info pages | Slug rule (1–50) contradicts its message (3–60) |
| PD-31 | S-32 Item report | No bill-discount total row |
| PD-33 | S-37 Staff edit | No language field |

### 7.2 Covered by a product deviation

| DV | PDs |
|---|---|
| DV-1 Discounts in reports | PD-30 |
| DV-2 Tax class | PD-10, PD-20 |
| DV-6 Day end | PD-18 |
| DV-7 Status words | PD-7 |
| DV-12 Natural sort | PD-22 |
| DV-16 Hard-coded English | PD-2, PD-3, PD-6, PD-9, PD-12, PD-15, PD-17, PD-19, PD-21, PD-25, PD-28, PD-29, PD-32 |
| DV-18 Remove online payment | PD-13 |
| DV-19 Counter takeout Pay now | PD-8 |

PD-4 was withdrawn after checking: a password change
already signs the account's other sessions out.
