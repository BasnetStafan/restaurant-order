# TIMuRu — Product Specification

| | |
|---|---|
| **Product** | TIMuRu — restaurant QR ordering, kitchen and register platform |
| **Document status** | Normative: the source of truth for product behaviour |
| **Revision** | 2.0 · 2026-12-05 |
| **Baseline** | Code at `6123489`, migrations 0001–0044, feature workbooks |
| **Owner** | Restaurant owner (approves every money, tax and permission rule) |

---

## Contents

1. [About this document](#1-about-this-document)
2. [Product overview](#2-product-overview)
3. [Core principles](#3-core-principles)
4. [Daily operating workflow](#4-daily-operating-workflow)
5. [Customer ordering](#5-customer-ordering)
6. [Order lifecycle and state machines](#6-order-lifecycle-and-state-machines)
7. [Staff and admin flows](#7-staff-and-admin-flows)
8. [Money and tax rules](#8-money-and-tax-rules)
9. [Printing](#9-printing)
10. [Payment model](#10-payment-model)
11. [Branches](#11-branches)
12. [Security](#12-security)
13. [Data model reference](#13-data-model-reference)
14. [Acceptance criteria](#14-acceptance-criteria)
15. [Known deviations](#15-known-deviations)
16. [Out of scope](#16-out-of-scope)
17. [Decision log](#17-decision-log)

---

## 1. About this document

### 1.1 Purpose

This document defines **how TIMuRu must behave**. Design,
build and testing all start from it.

### 1.2 Authority

| Rank | Source | Role |
|---|---|---|
| 1 | **This specification** | What the product must do |
| 2 | `docs/pages/` | Page specifications: what every screen shows and does |
| 3 | `docs/workbooks/WORKBOOK_*.md` | Detailed expected results and test IDs per feature |
| 4 | `docs/SYSTEM_ARCHITECTURE.md` | Technical shape |
| 5 | Code | The implementation, held against ranks 1–4 |

> **Rule.** Where the build disagrees with this
> specification, the build is wrong. Each known case is
> listed in [§15 Known deviations](#15-known-deviations).
> It is either fixed or formally overruled by the owner.

### 1.3 Change process

1. Change this specification first.
2. If the change affects money, tax or permissions,
   record the owner's approval in [§17](#17-decision-log).
3. Write the expected results in the feature workbook.
4. Build, verify, and present the change for review
   before committing.

### 1.4 Conventions

| Term | Meaning |
|---|---|
| **must** | Required behaviour, covered by a test |
| **should** | The default; a departure needs a recorded reason |
| **Future** | Not built; needs the owner's approval first |
| **DV-n** | A known gap between the build and this spec (§15) |
| **Business date** | The trading day, set by the branch cutoff (§4.1) |

---

## 2. Product overview

### 2.1 What TIMuRu is

TIMuRu runs a restaurant's ordering, kitchen and register
from **one server inside the shop**, for one or more
branches. Guests order from their own phones: they install
nothing and need no account. Staff run the kitchen, floor,
register and back office from a browser.

### 2.2 Users

| User | Device | Main tasks |
|---|---|---|
| Dine-in guest | Own phone | Scan the table QR, order in rounds with the table, request the bill, pay |
| Takeout guest | Own phone | Order, follow the pickup number, pay at pickup |
| Walk-in / phone guest | — | Order taken by a cashier (Counter entry) |
| Kitchen staff | KDS screen + printer | Start cooking, mark takeout ready |
| Service staff | Phone / tablet | Serve, hand over takeout, answer staff calls |
| Cashier | Register terminal | Counter entry, bills, discounts, payments, receipts |
| Manager / owner | Any | Menu, tables, staff, branches, printers, cash, closing, reports |

### 2.3 Surfaces

| Surface | Entry | Language |
|---|---|---|
| Dine-in ordering | `/t/{token}` (table QR) | Follows the phone's language on the first visit, JA/EN toggle (L4, UX-G10) |
| Takeout ordering | `/takeout` | Follows the phone's language on the first visit, JA/EN toggle (L4, UX-G10) |
| Shop information | `/`, `/info/{slug}` | Follows the phone's language on the first visit, JA/EN toggle (L4, UX-G10) |
| Staff admin | `/admin` | English or Japanese, per account |
| Kitchen display | `/admin/kitchen` | English for every account (owner decision 2026-12-12) |
| Printer polling | `/cloudprnt` | — |

### 2.4 The core loop

```
 Order placed ──► Snapshot + print jobs + stock reserved   (one transaction)
      │
      ▼
 Kitchen / floor work the status machine
      │
      ▼
 Payment settles the bill ──► receipt printed
      │
      ▼
 Day reconciled at the register close
```

### 2.5 Deployment

One installation serves one shop (decision 2026-12-26,
D2). The server is a hosted Linux machine (VPS) behind a
TLS reverse proxy, listening on 127.0.0.1:3200 (decision
2026-12-26, D1). Printers reach it over CloudPRNT: each
printer polls the server over HTTPS, so no printer needs
to be reachable from outside the shop. A server on a PC
in the shop's LAN remains supported and may also push to
printers directly (raw TCP 9100). Phones never print.
Install, deploy, backup and restore are in
docs/OPERATIONS.md.

---

## 3. Core principles

These invariants apply to every feature. A design that
breaks one of them is rejected.

### 3.1 Money

| ID | Rule |
|---|---|
| M1 | All money is **integer yen** (`BIGINT` / `i64`) from end to end. There are no floats and no decimal yen. |
| M2 | Every price is **tax-inclusive** (税込). Tax is extracted once per tax class per bill, cart or day, rounding down (floor). Rounding per line is forbidden. |
| M3 | Order lines are **snapshots**: name, unit price, options, tax rate, tax kind, discount and printer target are copied at placement. Later menu edits never change a placed order. |
| M4 | Every movement of money or stock has an **append-only** record. A mistake is corrected with an opposite entry, never by an edit or a delete. |
| M5 | **Reports reconcile.** For any branch and business date, the issued receipts, the Day report and the register closing show the same totals and the same tax per rate. |
| M6 | Once a bill is requested, its **total is frozen**. Only an explicit staff action (unlock, discount, void, refund) can change it. |
| M7 | **All payments are taken in the shop by staff** (cash or an external card/QR terminal) and recorded in TIMuRu. Guests never pay through TIMuRu, and no card or wallet data ever reaches the server. |

### 3.2 Orders and printing

| ID | Rule |
|---|---|
| O1 | Placing an order is **one transaction**. It locks the session (dine-in) or takes an advisory lock (takeout), re-checks availability, decrements stock, writes the snapshot lines and one print job per printer, and clears the cart. If any part fails, the whole order fails. |
| O2 | Printing is **data, not a side effect**. A request never prints directly, and a printer outage never blocks ordering. |
| O3 | A reprint is a new job linked to its original. Customer paper and reports are stamped 【再印刷】 (a formal receipt copy also （再発行）); a kitchen copy keeps "** REPRINT **" (English kitchen tickets, 2026-12-12). A reprint never opens the drawer, and a drawer opening cannot be reprinted. Reprinting customer paper needs `billing`, reports `register_admin` (2026-12-25). A cancellation after printing queues a キャンセル ticket. |
| O4 | Every status change goes through the **single status machine** (§6.2) and writes a status event in the same transaction. |

### 3.3 Access and identity

| ID | Rule |
|---|---|
| A1 | Guests never need an account. |
| A2 | Table links carry a random token and **only its SHA-256 hash is stored**. The raw link is shown once. These links must never be made guessable. |
| A3 | Staff permissions **deny by default** and are checked on the server on **every request**. A revocation takes effect on the next request. A role is a preset that fills the permissions; it is never a second check. |
| A4 | The working branch is resolved on the server. A branch id sent by the client is never trusted. Money rows take their branch from the row that owns them, inside SQL. |
| A5 | Every staff change is written to the append-only audit log. |
| A6 | Every form is protected by CSRF and double-submit guards. Every submit button disables itself while its request is in flight. |

### 3.4 Language and content

| ID | Rule |
|---|---|
| L1 | Every user-facing string is in both English and Japanese, held in the text catalogues. Hard-coded UI text is a defect. From Wave 3 the template lint (G7) fails the build on it, and wording follows `docs/COPY_GUIDE.md` (UX-X1, X8) |
| L2 | Printed customer documents (receipts, refund slips) are in Japanese. The order (kitchen) slip prints in English: each item by its English name, the registered name when none is set, with English labels (owner decision 2026-12-12). Option names and customer notes print as stored. |
| L3 | Copy, code comments and file names must not name outside products or reference sources. |
| L4 | **Guest language 🟤** (UX-G10, Wave 5; owner decision 2026-12-06, Q5). On a guest's first visit the language follows the phone: Japanese when the browser's first preferred language is Japanese (`ja`, `ja-JP`, …), English for any other first preference, and Japanese when the browser sends none. The JA/EN toggle always wins and is remembered on that phone for 1 year in a separate preference cookie `guest_lang` holding only `en` or `ja` (UQ5-3), shared by dine-in, takeout and the information pages. A remembered choice is never overridden by the browser again. Staff screens are untouched: they follow the account's language (the KDS stays English). Replaces the 2026-11-14 "guests JA-first" rule for guests only |

---

## 4. Daily operating workflow

### 4.1 Business date

Each branch sets a **business-day start** (for example
04:00) on its shop profile. Every "today" in the product
means the business date:

- KDS
- dashboard and reports
- pickup numbers
- cash and closing

> An order placed at 01:30, with a 04:00 cutoff, belongs to
> the previous business date.

**A bill counts on the date it is paid (MONEY-5, owner
decision 2026-12-26).** Sales and tax are dated by the bill's
settlement: the session's closing for dine-in, the payment
for takeout. A dinner whose orders straddle the cutoff counts
once, wholly, on the business date it was paid, together with
its payments. That date is used by the Day report, the X/Z
summary and closing, the item, category and range reports, and
the tax rows. An unpaid bill counts on no date until it is
paid. Bills paid before the change keep their placement
dating. The kitchen, service and board views ("today's
tickets") stay on placement time
(`WORKBOOK_BILL_BUSINESS_DATE.md`).

### 4.2 The day at a glance

| Phase | Who | Steps |
|---|---|---|
| **Open** | Manager | 1. Sign in. 2. Set the opening float (Register › Cash). 3. Check the printers panel for failed jobs. 4. Mark sold-out items and check stock. |
| **Service** | Everyone | Guests order (§5). The kitchen and floor work orders (§7.3–7.5). Cashiers take counter orders, bills and payments (§7.6–7.7). Cash in and out is recorded with a reason. |
| **Close** | Manager | 1. Settle open bills. 2. Run an X-check (repeatable). 3. Count the drawer. 4. Run the Z-close (once). 5. Print the closing report. |

### 4.3 Closing in detail

1. **Open sessions.** The closing screen lists every
   unsettled table session with its balance. The Z-close
   needs explicit confirmation while any are open.
2. **X-check (repeatable).** The screen calculates the
   expected drawer:

   ```
   expected = float + cash sales + cash in − cash out − cash refunds
   ```

   Staff enter the counted amount, either as a total or by
   denomination. The difference is recorded.
3. **Z-close (once per branch and business date).** It
   freezes the day's figures and prints the closing report.
   From then on, the date refuses every payment, refund and
   cash movement. A bill left open at the close is not paid
   into the closed date: its counter payment is refused
   until the next business date opens (AR-1). A bill that is
   **partly paid** refuses the Z-close, naming the table:
   collect the rest, or refund the part paid, first (MONEY-5,
   OD-3). A bill counting on a Z-closed date takes no void,
   comp or bill discount; an item return, dated today, is the
   correction. The close and
   every business-day money write share one per-branch
   register lock, so a write either lands before the close
   (and is in its figures) or waits and is then refused.
4. **Rollover.** Unresolved staff calls and abandoned carts
   expire at the change of business date.

---

## 5. Customer ordering

### 5.1 Common behaviour

**Menu.**
- Categories, with at most two levels.
- Photos and highlight badges (人気 / おすすめ).
- Tax-inclusive prices.
- Option groups.
- Allergen and dietary tags 🟤 (below).

**Allergen and dietary tags 🟤** (UX-G2, Wave 5; owner
decision 2026-12-06, Q2).

| Rule | Detail |
|---|---|
| Fixed set | The 8 allergens — egg (卵), milk (乳), wheat (小麦), buckwheat (そば), peanut (落花生), shrimp (えび), crab (かに), walnut (くるみ) — plus **vegetarian** (ベジタリアン) and **spicy** (辛い). No other tags; staff cannot add free tags |
| Where set | Per item, by staff with `menu` (§7.9). Item level only: option values carry no tags in Wave 5 (UQ5-8) |
| Guest cards | An icon per tag on the menu card, each with an accessible name; never colour alone |
| Filter | A chip row on the menu: **Vegetarian** (only vegetarian items) plus one **No {allergen}** chip for each allergen present on the menu; chips combine with AND, and with the search; no spicy chip (UQ5-7) |
| Legend | Every icon is explained in a legend reachable from the menu and shown on the item page |
| Note | Every surface that shows tags (menu, item page, takeout menu and item) carries the note "Allergen information is a guide. Please confirm with staff." / 「アレルギー情報は目安です。必ずスタッフにご確認ください。」 |
| Untagged items | An item carries an **allergens checked** state, set by staff on the item form. Until it is checked the guest sees "Allergens: ask staff" and **every allergen filter hides the item**; it never reads as allergen-free (UQ5-6) |
| Language | Labels, legend and note come from the customer catalogue in EN and JA; never hard-coded (L1) |
| Responsibility | The shop keeps the tags accurate; TIMuRu displays what staff enter |

**Options.**

| Property | Values |
|---|---|
| Selection | `single` or `multi`, with optional minimum and maximum picks |
| Requirement | Required or optional, set per item |
| Price delta | Positive or negative; a line's unit price never falls below ¥0 |

**Availability**, evaluated in one place, in this order:

| Order | State | Guest sees |
|---|---|---|
| 1 | Inactive (item, category or parent) | Item hidden |
| 2 | Sold out (manual flag, or tracked stock = 0) | Greyed, "Sold out" |
| 3 | Outside its window (dates, weekdays, hours; JST; overnight allowed) | Schedule badge; cannot be ordered |
| 4 | Orderable | Normal |

> Guests never see stock counts. Adding to the cart
> re-checks availability and stock, and placement checks
> them again inside the transaction. If any line fails,
> the whole order is refused with a message naming the
> item.

**Other features.**
- Line notes for allergies. They are highlighted on the
  ticket.
- JA/EN toggle. The choice is kept per phone and shared by
  dine-in and takeout. English names show where they are
  registered. The first visit follows the phone's language
  (L4, UX-G10 🟤).
- History and reorder. Reorder skips deleted items and
  custom register lines, and re-checks every line. A dish
  whose optional choice was left open is kept; whatever is
  left out is named, and "nothing was added" is said.

### 5.2 Dine-in

| Step | Guest action | System behaviour |
|---|---|---|
| 1 | Scan the table QR | The token hash finds the table and the phone joins its single live session (or opens one). Inactive tables and branches refuse. **Built 🔒 (§15.4, approved 2026-12-12, built 2026-12-26):** each phone gets a right to the visit it joined; when the bill closes every right ends. A paid table's QR stops; to order again the guest scans the new QR staff make (changed 2026-12-31). |
| 2 | Build the order | Every phone at the table edits one **shared cart**. Each phone sees another phone's change within 15 s (UX-G5, Wave 1 🔵). |
| 3 | Place the order | The guest reviews the cart in a summary sheet first (UX-G4, Wave 1 🔵). The O1 transaction runs and tickets print: table label (large), time, order id, lines, options, notes. More rounds can follow. A cart or a total that changed after the summary was shown places nothing: the guest sees the new total and confirms again, so nobody is charged another amount than the one confirmed (CF-D3, 2026-12-29, `WORKBOOK_CAMPAIGN_FIXES.md`; takeout checkout alike). |
| 4 | See what was ordered | The orders page and the bill list every round with its lines and total. They show **no** kitchen progress (Received / Cooking / Served): staff are too busy to keep it current for guests (owner decision, 2026-12-29). Only a cancelled round says so. The staff screens keep every status |
| 5 | Call staff | The guest picks a reason from the fixed list **Water · Cutlery · Question · Other** (お水 · カトラリー · 質問 · その他) (UX-G3, Wave 5 🟤; owner decision 2026-12-06, Q3). The reason is stored on the call as a code (no free text) and shown, in the staff member's language, on the service view and the board until a staff member resolves it; the guest's own notice then clears by itself within about 15 s. A second reason while a call is open is **added to that call** (the call keeps its first time) and staff are alerted again (UQ5-5). Each new call, and each new reason on an open call, also prints a slip at the counter (2026-12-28, §9). |
| 6 | Request the bill | The session freezes (M6). New orders are refused from phones **and** the register. The itemised bill shows tax per rate. Phones stop offering add controls and say why (UX-G1, Wave 1 🔵). |
| 7 | Pay | **At the register.** The guest taps "Pay at register"; the intent and the balance at that moment are shown to staff. Staff take the payment (§7.7). |
| 8 | Session closes | When recorded payments equal the frozen total, the session closes, the receipt queues, and a drawer kick queues if cash was paid. |

**Split payment.** Staff may record several payments
against one bill (for example part cash, part card, or one
payment per guest). The bill shows the remaining balance
after each one, and no payment may exceed it.

### 5.3 Takeout

| Step | Behaviour |
|---|---|
| 1 | The guest opens the **branch's** takeout page (DV-5), builds a cart, and gives a name and phone number (stored as digits only). |
| 2 | **Pay at pickup.** The order is placed and prints at once. Staff take the payment at hand-over (§7.5). There is no online prepayment. |
| 3 | **Pickup number** `T-001`, `T-002`, … per branch per business date, assigned inside the placement transaction. |
| 4 | **Status page**, opened with the pickup number and the phone number: Preparing → Ready (受取可) → Picked up (受取済). A wrong phone number is refused. |
| 5 | **Typical wait 🟤** (UX-G9, Wave 5; owner decision 2026-12-06, Q4). While the order is not yet ready, the done page and the status page say "Usually ready in about N min" / 「通常 約N分でご用意できます」. N is computed per branch from the takeout orders completed in the last 7 days (prep time = the order's placement to its first move to Ready; cancelled and voided orders excluded). It is wording, never a promised clock time, and is **hidden until enough history exists**. It shows once **≥ 10** takeout orders were completed at the branch in the last 7 days; N is the **median** prep time rounded to the **nearest 5 min**, never below 5. Every takeout order counts, drink-only and counter-entered ones included (UQ5-1) |

### 5.4 Consumption tax

The tax rate follows **where the food is consumed**, not a
fixed number on the item.

| Item tax class | Eaten in | Taken out |
|---|---|---|
| Standard (alcohol, non-food) | 10% | 10% |
| Reduced-eligible (food, non-alcoholic drink) | **10%** | **8%** |

- An item registers its **tax class**, not a bare rate.
- The effective rate is set when the order is placed and
  saved on the order line:

| Order source | Effective rate is set by |
|---|---|
| Dine-in phone order | Always eat-in |
| Takeout order | Always takeout |
| Register line | The cashier's eat-in / takeout choice for that line |

- **The tax-inclusive menu price is the same for eat-in
  and takeout** (decided 2026-12-05). Only the tax
  contained in it changes: ¥1,100 eaten in contains ¥100
  tax; taken out, ¥81.

> ⚠ The current build differs. See **DV-2**.

---

## 6. Order lifecycle and state machines

### 6.1 Table session

```
            scan QR / staff opens          request bill (guest or staff)
 (none) ─────────────────────────► open ───────────────────────────► bill_requested
                                    ▲                                       │
                                    └──────────── staff unlock ─────────────┤
                                                                            │ payments = frozen total
                                                                            ▼
                                                                         closed
```

| Rule | Detail |
|---|---|
| Freeze | In `bill_requested`, no cart changes or placements are accepted from any source. |
| Phone rights 🔒 | Approved 2026-12-12, built 2026-12-26 (§15.4): a phone may change the session only while it holds a phone right for it (TA-2); `closed` ends every right of the session, and a phone whose visit to the table ended today can open a new session there or join one its own party opened, never another party's (TA-4). |
| Unlock | Needs `register_admin` and a reason (kept in the audit, 2026-12-25). Allowed only while no payment exists. Clears the frozen total and the bill discount (CF-D1, 2026-12-29, `WORKBOOK_CAMPAIGN_FIXES.md`). |
| Bill discount | Allowed on an open or frozen bill while no payment exists. Re-freezes a frozen total. Unlock removes it. |
| Void | Only on a `closed` (settled) bill, checked under the session's row lock (2026-12-25): an open or bill-requested bill is cancelled or comped instead. Stamps the session voided, voids its orders, and refunds its payments (§8.5). A voided session takes no orders, payments, formal receipt or receipt reprint. |

### 6.2 Order status machine

```
 dine-in   placed ──► cooking ──► (ready) ──► served
 takeout   placed ──► cooking ──► ready ──► picked_up
 any       ──cancel──► cancelled          ──void──► voided
```

| Transition | Area | Permission |
|---|---|---|
| placed → cooking | Kitchen | `kitchen` or `orders` |
| cooking → ready (optional for dine-in) | Kitchen | `kitchen` or `orders` |
| dine-in cooking or ready → served | Service | `service` or `orders` |
| dine-in left open from before the business day: placed, cooking or ready → served (KDS leftovers strip only) | Kitchen or Service | `kitchen`, `service` or `orders` |
| takeout ready → picked_up (with payment if due) | Service | `service` or `orders` |
| Cancel from placed / cooking: the whole order (reason required), or one dish or some of its portions from the button beside it (reason optional; 2026-12-31, WORKBOOK_LINE_CANCEL). The dish moves to a linked order (`orders.split_from`) that is cancelled; the rest carries on, the bill drops by the dish and a slip with only that dish prints | Board, KDS | `orders`, `kitchen` or `service` |
| Remove a served / ready order from an unpaid bill (comp) | Billing | **`register_admin`** (DV-3) |
| Cancel an order that has a recorded payment | — | **Refused**: use a refund or void |
| Void the whole bill | Billing | `register_admin` |

**Status vocabulary.** There are two fixed sets: one for
staff screens and one for customer pages. Each status has
exactly one word per audience and language, used on every
page of that audience (DV-7; decided 2026-12-05).

| Status | Staff EN | Staff JA | Customer EN | Customer JA |
|---|---|---|---|---|
| `placed` | Placed | 注文済 | Received | 注文受付 |
| `cooking` | Cooking | 調理中 | Cooking | 調理中 |
| `ready` | Ready | 受取可 | Ready for pickup | できあがりました |
| `served` | Served | 提供済 | Served | 提供済み |
| `picked_up` | Picked up | 受取済 | Picked up | 受取済み |
| `cancelled` | Cancelled | 取消 | Cancelled | キャンセル |
| `voided` | Voided | 無効 | Cancelled | キャンセル |

A table's own pages show none of these but "Cancelled"
(owner decision, 2026-12-29, §5.2 step 4); the other customer
words are for takeout.

`awaiting_payment` belonged to online prepayment. New
orders never enter it. Existing historical rows keep
displaying as 支払待ち / Awaiting payment.

**Priority.** Staff can flag an order `urgent`. The flag is
audited. The KDS and the service view sort urgent orders
first, then oldest first.

### 6.3 Stock (tracked items only)

| Event | Stock effect |
|---|---|
| Placement | Decrement inside the transaction, refused if short. Stock never goes negative. |
| Cancel / void from placed or cooking | Restore, once per order |
| Cancel / void after served or ready | No restore (the food was made) |
| Item return (refund) | Never restore |
| Manual adjust / waste | Reason required; written to the stock ledger |

Items with no tracked count (NULL) are never blocked by
stock and never decremented. Items under their low-stock
threshold are highlighted in the item list and on the
dashboard.

---

## 7. Staff and admin flows

### 7.1 Sign-in, permissions and roles

**Sign-in.** `/admin` shows the login form when signed out
and Home when signed in. Each request passes these checks
in order:

1. IP allowlist
2. Session
3. CSRF
4. Permission

**Permission keys.**

| Key | Grants |
|---|---|
| `order_update` | Counter entry, item and bill discounts |
| `billing` | Billing floor, bill detail, start bill, record payment, receipts |
| `orders` | Orders board and its working actions |
| `kitchen` | Kitchen display |
| `service` | Service view |
| `menu` | Categories, items, options, stock, CSV |
| `tables` | Tables and QR sheet |
| `content` | Shop profile, notices, pages |
| `reports` | Dashboard figures, reports, audit |
| `register_admin` | Cash, closing, unlock, void, refund, comp |
| `settings` | Staff accounts, branches, printers |
| `qr_reset` 🟤 | Regenerate and print every table QR of a branch (§7.10). Held only by the Super Administrator and Restaurant Owner presets; never offered as a tick on another role or Custom (UX-M7, UQ5-9, 2026-12-12) |

**Roles.** A role is a preset bundle of keys.

| Role | Keys | Branch access |
|---|---|---|
| Super Administrator | All | All branches |
| Restaurant Owner | All | All branches |
| Administrator | All except `settings` and `qr_reset` | Home + assigned branches (DV-4) |
| Branch Manager | All except `settings` and `qr_reset` | Home branch only |
| Cashier | `order_update`, `billing` | Home branch (DV-4) |
| Kitchen Staff | `kitchen` | Home branch (DV-4) |
| Service Staff | `service`, `orders` | Home branch (DV-4) |
| Custom | Chosen by hand | Home branch (DV-4) |

**Guards.**
- The system refuses any change that would leave no active
  account, or no active `settings` holder.
- No one can deactivate their own account.
- Role changes are audited.
- Every staff member can change their own password and
  choose EN or JA.

**Navigation.**

| Screen width | Layout |
|---|---|
| Up to 1180px | No sidebar; the **Home tiles** are the navigation |
| Desktop | A dark sidebar |

Staff see only the links their permissions allow. Hiding
a link is never the security check: the server refuses the
request anyway.

### 7.2 Screen map

| Screen | Path | Key |
|---|---|---|
| Home / dashboard | `/admin`, `/admin/dashboard` | any / `reports` |

**Home 🟢** (UX-M1, Wave 2). The Home tiles are grouped under
the sidebar's four headings: Register, Sales, Products and
Settings. Live count badges sit on Orders (in flight),
Kitchen (placed), Billing (waiting), Printers (problems) and Service (open calls, ready to hand over; UQ2-4 (b)).
Each badge uses the same query as the screen it opens.

| Orders board | `/admin/orders` | `orders`, `kitchen`, `service` |
| Kitchen display | `/admin/kitchen` | `kitchen` |
| Service view | `/admin/service` | `service` |
| Counter entry | `/admin/counter-entry` | `order_update` |
| Billing | `/admin/billing` | `billing` |
| Register cash / closing | `/admin/register/*` | `register_admin` |
| Menu (categories, items, options, bulk, CSV) | `/admin/categories`, `/admin/items`, `/admin/options` | `menu` |
| Tables and QR | `/admin/tables` | `tables` |
| Content | `/admin/content/*` | `content` |
| Reports | `/admin/reports/*` | `reports` |
| Audit | `/admin/audit` | `reports` |
| Staff accounts | `/admin/staff` | `settings` |
| Branches | `/admin/branches` | `settings` |
| Printers | `/admin/printers` | `settings` |

### 7.3 Orders board

- **Scope:** the working branch's orders on the current
  business date (the shop profile's day start, not the
  calendar day; 2026-12-25). The kitchen display, service
  view, billing list and printing problems use the same
  date.
- **Filters:**
  - status
  - kind
  - table/session (search box)
  - free search: pickup number, end of phone number, or
    order id
- **Tab counts:** cover the whole filtered set, not only
  the visible page (DV-8).
- **Row actions:**
  - advance
  - cancel (reason required)
  - urgent flag
  - reprint
  - resolve staff call
  - void and refund (shown to `register_admin` only): on a
    paid takeout order, a "Return items" form (lines and
    quantities, reason) and a "Void order" form (confirm,
    reason). A table order is voided with its bill (§6.1),
    never from the board
- **Printing problems:** shows unresolved failed jobs from
  any day, today's first. A job leaves the list after a
  successful reprint, or when staff dismiss it with a
  reason (DV-9).
- **Call reasons 🟤** (UX-G3, Wave 5): each open call
  shows its reason (Water / Cutlery / Question / Other) in
  the staff member's language beside the table and time.
  A call made before Wave 5 has no reason and shows only
  "Call".
- **Role presets 🟢** (UX-K6, Wave 2): All / Kitchen
  (placed + cooking with a kitchen line, no calls) /
  Service (ready, dine-in cooking, orders with nothing for
  the kitchen from placement, calls). The first default comes from the
  account's role (Kitchen → Kitchen, Service → Service,
  every other role → All). After that the last choice is
  kept per device. A preset is applied by the server, so tab counts
  and pages follow it; the printing problems always show (`docs/pages/staff-orders.md`
  S-05).

### 7.4 Kitchen display (KDS)

| Aspect | Behaviour |
|---|---|
| Layout | Full screen, three columns: **Placed / Cooking / Ready**, refreshed every 10 s |
| Content | Kitchen lines only. Orders with only counter lines never appear. |
| Language | English for every account (owner decision 2026-12-12): labels, and each line by its English name (the registered name when none is set). Actions sent from the screen answer in English too |
| Age | Normal under 5 min, amber at 5 min, red at 10 min |
| Sort | Urgent first, then oldest first |
| Second taps | A second tap never moves another order, nor the same order a further step: each button carries the status it was drawn for, and the server refuses a mismatch |
| Printer warning | A strip shows while a kitchen slip has failed or is waiting for the printer |
| Actions | Start cooking · Mark ready · Urgent · Reject (placed/cooking, reason required) · Mark served on a dine-in leftover from an earlier business day |
| Alerts 🔵 | A sound and a flash when a new ticket reaches Placed (UX-K1, Wave 1). The sound is **off by default on every device** and is switched on or muted from the KDS top bar. The flash rule is pending owner question UQ-5 |
| Allergens 🟤 | Each line whose snapshot carries allergen tags shows a boxed ⚠ row "Allergens: Egg, Wheat" in the line-note style (UX-G2, UQ5-2) |
| Display 🔵 | An optional **dark kitchen theme** (UX-K2, Wave 1), off by default, chosen per device from the top bar. In both themes line text is 20% larger, the quantity is bold before the name, and every line note sits in a boxed ⚠ row |
| Device-level choices | The sound and theme choices belong to the **device** (the screen on the wall), not to the staff account: they are stored in that browser only, survive a reload and a sign-out, and never change another device. They are not money, permission or audit data |

### 7.5 Service view

| Section | Content and action |
|---|---|
| Ready for pickup | Takeout orders that are ready, and those with nothing for the kitchen from placement. Hand over, taking payment if due: the receipt prints, and cash opens the drawer. |
| To serve | Dine-in orders cooking or ready, and those with nothing for the kitchen from placement (CF-D5); a ready one is marked "Ready to serve". Mark served. |
| Leftovers from earlier days | Unserved dine-in orders with nothing for the kitchen. Mark served. |
| Just served | The last 10 dine-in orders served today, by the time served, with prep time |
| Open calls | Staff calls. Resolve. Each call shows its reason 🟤 (UX-G3, Wave 5), as on the board |
| Alerts 🔵 | A sound and a flash for a new open call, a new order ready for pickup, a dine-in order marked ready or a new order with nothing for the kitchen (UX-K1, Wave 1). Off by default on every device; switched from this page's top bar; a separate device choice from the KDS |

### 7.6 Counter entry (register)

The register uses **the same ordering pipeline as the
phone**; there is no separate one.

| Mode | Behaviour |
|---|---|
| Dine-in | Pick a table. Lines go into the table's shared cart and live session. A frozen bill refuses new lines. |
| Takeout | A draft receipt. It can be **held** and **recalled** by any cashier. Hold refuses an empty draft (DV-10). Placing it records the name and phone, and the cashier chooses per order: **Pay at pickup** (placed unpaid; paid at hand-over) or **Pay now** (cash or card taken at the register; the payment is recorded in the same transaction as the placement, the receipt prints, and the drawer opens for cash) (DV-19). "To collect" is the total less the bill discount, worked out by the server; a payment for any other amount is refused and nothing is placed. |

**Line tools.**
- Quantity
- Delete selected lines
- Line discount (yen or %)
- Eat-in / takeout per line (§5.4)
- **Custom items**: name, tax-inclusive price and tax
  class. Custom lines never merge and cannot be reordered.

**Tendered amount.** The ¥1,000, ¥5,000 and ¥10,000 quick
keys **add** to the amount tendered. "Exact" sets the
amount due. "Clear" resets it (DV-11). From Wave 2 🟢 the
register's Pay now and the bill's Record payment share one
**payment panel** (UX-C1, `docs/pages/README.md` §1.5).

**Popular today 🟢** (UX-C6, Wave 2). Above the categories,
up to 8 large tiles show the items sold most today at the
branch (by quantity, this business date, cancelled and
voided orders excluded). Only items the register could add
now are shown. The row is hidden when nothing has sold
today.

**Language.** Categories, dishes, options and messages follow
the staff account's language; a name with no English form
shows its Japanese one. This is display only: stored lines
and printed slips do not change. Search finds either name.

**Audit.** Counter orders store the staff member who
entered them and show a "Staff entry" label.

### 7.7 Billing

**Floor.**
- One tile per table, in a floor order that staff arrange
  with a long press. The order is shared by every device.
- Tables sort naturally: Table-2 comes before Table-10
  (DV-12).
- Tables only. A takeout order is paid at hand-over on
  the service view or the board (§7.3, §7.5), and voided
  or refunded from the board.
- **Take payment 🟢** (UX-C3, Wave 2): a tile in Bill
  requested, Bill started or Paying at register carries a
  button that opens the bill at its payment panel.

**Tile states.**

| State | Meaning |
|---|---|
| Open | Ordering in progress |
| Bill requested | The guest asked for the bill |
| Bill started | Staff froze the bill (DV-13) |
| Paying at register | The guest chose counter payment |
| Balance | Amount still to pay |

**Bill detail.** Shows:
- the lines
- item discounts
- the bill discount
- tax per rate
- payments already recorded
- the remaining balance

**Actions.**

| Action | Permission | Rule |
|---|---|---|
| Start bill | `billing` | Same freeze as a guest request, labelled as started by staff |
| Bill discount | `order_update` | Yen or %, with an optional label; only before any payment exists. `1,000`, `10%` and full-width digits are accepted. A payment waits for a typed discount that is not applied yet |
| Record payment | `billing` | Cash (tendered and change) or external card (record only); repeat until covered |
| Receipt view / reprint | `billing` | Not on a voided bill. A reprint is stamped 【再印刷】 and never opens the drawer |
| Unlock, void, return, comp | `register_admin` | Reason required; see §8.5. Void only on a closed bill (§6.1) |

When payments cover the bill exactly, the session closes
and the receipt prints, plus a drawer kick if cash was
paid.

**Split evenly 🟤** (UX-C4, Wave 5; owner decision
2026-12-06, Q6). A **display aid only**: on the bill's
payment panel, "Split ÷ N" (N = 2 to 20) divides the
remaining balance into N parts of `floor(remaining ÷ N)`
yen, the **last part absorbing the remainder yen** (¥1,000
÷ 3 → ¥333, ¥333, ¥334). Choosing a part fills the panel's
amount; staff then record it as a **normal payment** under
the existing split-payment rules (§5.2, §8.4, DV-20): any
method per part, never more than the remaining balance,
the bill closes on the last part. Nothing about the split
is stored or sent to the server; the server sees ordinary
payments. **No money rule changes.** After a part is paid the
device keeps N for that bill (browser storage, nothing sent
to the server); each next part is `floor(remaining ÷ parts
left)` and the last the remaining balance, so a part paid
as a round number re-spreads the rest (UQ5-4).

### 7.8 Register cash and closing

| Screen | Functions |
|---|---|
| Cash | Set float · Cash in / out (reason required) · Open drawer (audited) · Live expected drawer |
| Closing | The business date being closed, large and with its weekday, named again in the close question; between midnight and the day start a line says which day it still is · Sales by payment method · Tax per rate (after discounts, net of refunds) · Order counts (dine-in / takeout / counter) · Open sessions · X-check · Z-close · Print |

A Z-closed date is read-only.

### 7.9 Menu management

| Area | Functions |
|---|---|
| Categories | Create, edit, bulk save (order, active, colour), CSV export. A subcategory's parent must be a top-level category. **Delete** moves the items to the branch's "Uncategorised" category (which cannot be deleted) and lifts subcategories to top level; it marks the row and takes effect with "Save all". Saving a row that someone else changed meanwhile is refused, naming the row. |
| Items | Search by name, code or barcode; filter by category; paginated. Create, quick register, edit, image upload and remove, sold-out toggle, stock adjust, availability window, option attachments. Items are deactivated, never deleted. A refusal is shown at the dish and keeps what was typed. A photo may be up to 20 MB and 64 megapixels. **Sold-outs list 🟢** (UX-M6, Wave 2): one checklist of every active item sets the sold-out flags in one save, each change audited like the single toggle. It is a bulk editor of the existing flag; flags do not reset by themselves (UQ2-5 (a)). |
| Options | Global registry: groups (single or multi, minimum and maximum picks) and values (JA/EN, signed price delta, on offer). A value's name, price and "on offer" can be edited; a cart holding it is priced as at sending. |
| Bulk / CSV | Bulk edit. A price change is refused, and the preview shown again, when a price moved after the preview. CSV import runs upload → validate → preview → confirm; a batch applies at most once, to the branch it was uploaded in. CSV export. |

Every long selection list has a search box.

**Allergen and dietary tags 🟤** (UX-G2, Wave 5): the item
form has a tags section with one tick per tag of the fixed
set (§5.1). A change is audited (`menu_item.tags`). The form also
has the **allergens checked** tick (UQ5-6). The items CSV
export and import carry `tags` (codes joined with `;`) and
`allergens_checked` (`1` / `0`) (UQ5-8).

### 7.10 Tables and QR

| Function | Rule |
|---|---|
| Create | The QR link is shown once |
| Rename | — |
| Print QR | One click makes a new QR and sends its slip to the counter printer; the old QR stops working immediately and the new link is shown once. Free tables only: with guests at the table the button is disabled. Also on every free tile of the Billing floor |
| Activate / deactivate | Inactive tables refuse new sessions. The question names an open visit and its unpaid amount; Billing keeps the table until that visit is closed |
| Delete | **Inactive tables only** (owner, 2026-12-31; replaces "never deleted"). Refused while the table's visit has live orders or a payment in progress. The table leaves every list, its QR stops for good and its label can be used again; the row is kept (`deleted_at`) so past orders, payments and reports are unchanged. No undo. Audited as `table.delete` |
| QR sheet | Table label, plus the branch name when there is more than one branch |
| One QR per party | **A table's QR stops when its bill is fully paid** (owner, 2026-12-31, replacing "printed once and kept" of 2026-12-12). Everyone of a party scans the same code and joins the table's live session (§5.2 step 1, §6.1). The payment that closes the bill also marks the visit's waiting orders served, resolves its staff calls and stops the QR. Staff make the next party's QR with one tap, on the table's Billing tile or here, and print it (`WORKBOOK_QR_PER_PARTY.md`). A visit closed without a payment keeps the QR |
| Regenerate and print all 🟤 | (UX-M7, Wave 5; owner decision 2026-12-06, Q7.) A rare tool, for the first print of a new setup or replacing every sticker (for example after a link was leaked): one action regenerates the token of every table of the working branch in **one transaction** and opens a print sheet of all of them (one table per A4 page). **Owner only**: it needs `tables` **and** the permission `qr_reset` (§7.1), held only by the Owner and Super Administrator presets (UQ5-9). Behind a warning ("Every printed QR code for this branch stops working, now") and a **typed confirmation of the branch name**, checked on the server as well as in the page. The one-time rule (A2) is unchanged: only the hashes are stored, the readable links exist once, on that sheet, and opening it uses them up. Audited as `tables.regenerate_all` with the table count. It covers **every table of the branch, active and inactive** (not deleted ones), and is allowed while guests are seated: the warning shows how many tables have an open session, whose phones must scan the new code (UQ5-10) |

### 7.11 Content

- **Shop profile, per branch:** name, phone, address,
  hours, invoice registration number (T + 13 digits) and
  business-day start.
- **Notices** and **information pages** (JA/EN, publish
  flag). They are shared by all branches.

### 7.12 Dashboard and reports

| Screen | Content |
|---|---|
| Dashboard | Today's sales and order counts, status counts, open sessions, failed print jobs, open calls, low stock, recent audit entries |
| Reports | Day, items, categories, date range. Every figure is after discounts and net of refunds, and must match receipts and the closing (M5, DV-1). Each headline figure has an ⓘ with its definition; a Z-closed date shows ✓ "Matches the closing" or ⚠ with each figure that changed after the close (UX-M9, Wave 3, UQ3-6 (a)) |
| Audit | Paged log and CSV export. The date filter is the business date of the working branch. Each row reads as one sentence in the account's language (who, what, which table or order, amount, reason), with the action code on a second line (UX-M8, Wave 3, UQ3-5 (a)) |

### 7.13 Settings

| Area | Functions |
|---|---|
| Staff accounts | Paginated list (DV-14). Create and edit: role or custom keys, home branch (starts at the working branch), allowed branches, language. Activate, deactivate, active sessions, revoke. |
| Branches | Create, edit, activate, deactivate. At least one branch must stay active. A new branch gets its own "Uncategorised" category, shop profile and printer settings. |
| Printers | Per station (kitchen, counter): channel (TCP or CloudPRNT), host and port or MAC, format. Values saved here override `config.toml`; empty fields fall back to it. A change applies to the next job, with no restart. The CloudPRNT credential is write-only. |

---

## 8. Money and tax rules

### 8.1 Bill calculation

```
line gross      = max(0, unit price + Σ option deltas) × quantity
line net        = line gross − item discount
group subtotal  S_r = Σ line net at rate r
bill discount   D   → distributed into D_r (§8.3)
taxable base    B_r = S_r − D_r
tax             T_r = floor(B_r × r ÷ (100 + r))
bill total          = Σ B_r
```

Until a line is placed, its unit price and its option
deltas are read live from the menu, so a price or delta
changed while the line sits in a cart applies when it is
placed (AR-2). The placed line keeps a snapshot of both.

### 8.2 Item discount

- Yen or percent, set at entry.
- Stored both as entered and as the resolved yen amount.
- Never more than the line's gross.

### 8.3 Bill discount

| Kind | Distribution across tax rates |
|---|---|
| Percent | Each rate group is rounded down on its own: `D_r = floor(S_r × p ÷ 100)`, with p at most 100 |
| Fixed yen | Capped at the bill subtotal and apportioned by **largest remainder**. Leftover yen go to the largest fractions; on a tie, the higher rate wins. |

> **Persistence.** When a bill freezes, each order's share
> of the bill discount (per rate) **must** be saved,
> using the same largest-remainder rule. Reports, closing
> and tax totals read these saved shares (DV-1).

### 8.4 Payments

| Method | Rule |
|---|---|
| Cash | Tendered ≥ amount due; change = tendered − due. From Wave 2 🟢 the payment panel shows a short tender before the tap and disables Record payment. The server rule is unchanged and stays the backstop (UX-C1) |
| External card / QR terminal | Recorded only. No card or wallet data ever reaches the server. |

A bill closes when **recorded payments − refunds = frozen
total**. A payment can never exceed the remaining balance.
The bill's sales and tax count on the business date of that
closing (§4.1, MONEY-5).

### 8.5 Refunds, voids and comps

All require `register_admin` and a reason.

| Action | Rule |
|---|---|
| **Return** | The line amount is the line's **discounted share** (2026-12-25): its total after its item discount, minus its part of any order or bill discount (the §8.3 allocation, largest remainder within each tax rate). Returning q of a line's Q units refunds `floor(discounted amount × q ÷ Q)`. Returning all the remaining units refunds the exact remainder. The refund is taken from one chosen payment, up to what remains refundable on it. Stock is never restored. |
| **Void** | Only on a closed bill (§6.1). Every refundable payment is refunded in full. The bill and its orders become `voided`; stock follows §6.3. The refund slip lists each remaining line at its discounted share; a void split over several payments prints one 会計取消（この支払い分） line per slip, apportioned over the tax rates. A return earlier on a bill that is later voided is counted once, as part of the void, in reports and the closing. |
| **Comp** | Removes a served or ready order from an **unpaid** bill (DV-3). |
| **Card refund** | The money goes back on the external terminal; TIMuRu records the refund row (record-only). |

- A refund slip prints at the counter. A cash refund opens
  the drawer; its reprint does not.
- A cash refund counts against the drawer on its own
  business date.
- A Z-closed date accepts no refunds.

### 8.6 Receipt contents (Japanese)

| Section | Content |
|---|---|
| Header | Branch shop name, address, phone, invoice registration number |
| Body | Date, lines, with ※ marking 8% lines and a footnote (※は軽減税率対象です). An item row is drawn by the app and sent as a picture (2026-12-29, `WORKBOOK_PRINTING.md` RW): the name in smaller letters, at most 10 full-width characters to a line, a longer name continuing underneath; the quantity and the amount on the first line. An amount never splits across lines |
| Totals | Discounts, total, and per rate the taxable amount and the tax it contains (内消費税) |
| Payment | Payment methods, amount tendered, change |

- The formal receipt's rate rows are net of returns and add
  up to its amount (CF-D2, 2026-12-29, `WORKBOOK_CAMPAIGN_FIXES.md`).
- The receipt screen shows the same data as the printed
  receipt, with the payment date. A voided bill's screen is
  marked 取消済み and cannot be printed (CF-D7).

---

## 9. Printing

| Aspect | Behaviour |
|---|---|
| Stations | `kitchen` and `counter`. Each line's station is copied from its item at placement. One printer may serve both. |
| Channels | **TCP**: the server pushes ESC/POS (Shift_JIS, cut, drawer kick) to port 9100. **CloudPRNT**: the printer polls the server and takes only its own branch's jobs. |
| Worker | One job at a time per station. Connect timeout 5 s, write timeout 10 s. Retries after 10, 20, 40, 80 and 120 s. A job fails after 8 attempts and is shown to staff. |
| Kitchen ticket allergens 🟤 | (UX-G2, Wave 5; UQ5-2.) Each kitchen line whose item carried allergen tags **at placement** (snapshotted on the order line, M3) prints a boxed row under the line: a rule of `*`, bold `ALLERGENS: EGG, WHEAT`, a rule of `*`. Vegetarian and spicy are not printed. The kitchen display shows the same boxed ⚠ row (§7.4) |
| Kitchen ticket | English (2026-12-12): "Table 5" or "TAKEOUT  Pickup n"; "Order #id" and time; lines by English name with ×n written "xn", bold at 1.8x, long names wrapped and the quantity always beside the name's last word; options; "Note:" lines at 1.3x, wrapped (dish and note lines are drawn by the app and sent as pictures, 2026-12-28); "** REPRINT **" / "CANCELLED" / "VOID (SERVED)" marks. Laid out to the station's paper (config `*_printer_paper_mm`: 80mm = 48 columns, the default; 58mm = 32) |
| Staff call slip | (2026-12-28, `WORKBOOK_CALL_SLIP.md`.) A guest's call prints at the **counter**, queued in the transaction that saves the call: the table at 3x (the largest text), the reason at 2x in Japanese and English, the time. A new reason on an open call prints one follow-up slip (the added reason large, the earlier ones below); a repeated reason prints nothing, so an open call prints at most 4 slips. Retries, failure and reprint are those of every job; a counter with no printer queues nothing |
| Other jobs | Receipt, refund slip, drawer kick, closing report (queued by the Z-close itself; a later print is marked 【再印刷】) |
| Test print 🔵 | (UX-M3, Wave 1; UQ-4 answered (a) 2026-12-07; built in 944907c.) A staff member with `settings` can print a test slip to a station of the working branch from the Printers page. Rule: a job kind `test`, one attempt only (no retry schedule), shown inline on the Printers page and **never** counted as a printing problem (board, dashboard alert, Printing tab). Audited as `print.test`. One migration widened the job-kind check (54). A repeat tap while a test is pending, or claimed for under 60 s, reuses that job; a test unanswered after 60 s fails with "no answer" |

---

## 10. Payment model

TIMuRu has **no online payment provider**. Every payment
is taken in the shop by staff and recorded in TIMuRu.

| Order type | When it is paid | Where it is recorded |
|---|---|---|
| Dine-in | After the bill is requested or started | Billing (§7.7) |
| Takeout (phone) | At hand-over | Service view or orders board, on the move to picked up (§7.5) |
| Takeout (counter) | At hand-over, or at the register when the order is placed ("Pay now") | Hand-over as above; or counter entry (§7.6) |

| Method | How |
|---|---|
| Cash | Staff enter the amount tendered; change is shown and the drawer opens |
| Card, e-money, QR | Taken on a separate payment terminal; staff record the method and amount in TIMuRu |

**History.** Online payment (an external provider) was removed on
2026-12-05. Payments, refunds and alerts recorded before
then stay readable in reports, bill history and the audit
log. No new online payments, webhook events or payment
alerts are created. Removing the code is tracked as DV-18.

---

## 11. Branches

| Topic | Rule |
|---|---|
| Ownership | Every master and transactional row belongs to a branch. Dine-in rows take their branch from table → session → order → payment. |
| Working branch | The branch selected in the session, if active and allowed for the staff member; otherwise their home branch; otherwise the default branch |
| Per branch | Menu, tables, printers, shop profile, pickup numbers, business-day start, cash, closing, reports, takeout page |
| Shared | Notices, information pages, option registry, audit log |
| Isolation | A request for another branch's record returns 404. |

---

## 12. Security

| Area | Controls |
|---|---|
| Staff | IP allowlist · Argon2 password hashes · login throttle (5 failures per 15 min per email and IP) · cookies limited to `/admin` · CSRF · permission check on every request · session revoke |
| Guests | Phone session cookie · CSRF · table links stored as hashes only · takeout status needs the phone number |
| Secrets | From the environment only. The CloudPRNT credential is never displayed or logged. |
| Uploads | Images only; resized copies are generated |

---

## 13. Data model reference

| Entity | Table(s) | Key fields and rules |
|---|---|---|
| Branch | `branches` | Branch 1 "Main" is created at setup. One shop profile and one printer settings row per branch. |
| Category | `menu_categories` | JA/EN name, short name, code, colour, parent (max 2 levels), availability window, active, system flag |
| Item | `menu_items` | Tax-incl. price, tax class, printer station, sold out, highlight, image, JA/EN, window, code, barcode, cost price (staff only, never used in money calculations), stock and low-stock threshold (empty = not tracked), allergen and dietary tags from the fixed set 🟤 (UX-G2) |
| Staff call | `staff_calls` | One open call per table session; resolved by staff; the reason code(s) from the fixed list 🟤 (UX-G3; empty on calls made before Wave 5) |
| Options | `option_groups`, `option_values`, `item_option_attachments` | Global registry; per-item order and required flag |
| Table / session | `dining_tables`, `table_sessions` | Floor order; session states as in §6.1 |
| Cart | `cart_lines` | Owned by exactly one of: table session, takeout phone, register draft |
| Register draft | `register_drafts` | Held takeout receipts |
| Order | `orders`, `order_items`, `order_item_options` | Kind dine-in / takeout; lines are snapshots, totals net of item discounts |
| Status history | `order_status_events` | Append-only, with the acting staff member |
| Print job | `print_jobs` | Kinds: kitchen, receipt, reprint, refund, drawer, report, staff_call. States: pending, claimed, printed, failed |
| Payment | `payments` | New payments: cash or external card, recorded as captured. Online-payment rows (`komoju`) and the pending / failed / cancelled states exist only in history (§10) |
| Payment alert | `payment_alerts` | Historical only; no new alerts are created |
| Refund | `refunds`, `refund_items` | Void or return; append-only; dated to the business date |
| Cash | `cash_movements` | Float (latest wins), in, out |
| Closing | `register_closings` | Check (repeatable) or close (one per branch and date) |
| Stock ledger | `stock_movements` | Sale, adjust, waste, restore |
| Staff | `staff`, `staff_audit_logs` | Permissions, role, home branch, language |
| Content | `notices`, `content_pages` | JA/EN, publish flag |

---

## 14. Acceptance criteria

A feature is **done** only when all of the following hold.

| # | Criterion |
|---|---|
| 1 | Expected results are written in the workbook before the build and recorded after it. |
| 2 | `scripts/check.sh` passes: template lint, fmt, clippy, tests, docs. |
| 3 | The live suite for the area passes (table below). |
| 4 | UI is checked in a real browser at 390, 768 and 1440px, in English and Japanese. |
| 5 | Money changes include a reconciliation proof. Receipts, Day report and closing must agree for a test day that includes item and bill discounts, a split cash + card payment, a return, a void and a comp. |
| 6 | Every deviation fix adds a test to its area's suite. |

| Area | Suite | Checks |
|---|---|---|
| Dine-in | `test_dine_in.sh` | 57 |
| Takeout | `test_takeout.sh` | 37 |
| Billing | `test_billing.sh` | 42 |
| Kitchen | `test_kitchen.sh` | 22 |
| Register | `test_register.sh` | 23 |
| Dashboard | `test_dashboard.sh` | 52 |
| Permissions | `test_rbac.sh` | 136 |
| Tampering | `test_tamper.sh` | 101 |
| Branches | `test_branches.sh` | 37 |
| Languages | `test_i18n.sh` | 11 |
| Visual | `test_reskin.sh` | 45 |
| Stock | `test_stock.sh` | 31 |
| Menu | `test_menu.sh` | 34 of 37 (3 known failures) |

---

## 15. Known deviations

These are places where the current build does not match
this specification. The correct behaviour is already
written in the sections referenced.

> **Approved 2026-12-05.** The owner approved every rule in
> this specification (§17). Items marked 💴 change money,
> tax or permission behaviour: each fix is still presented
> for review before commit, with the reconciliation proof
> in §14.

### 15.1 High priority

| ID | Area | Specification | Current build |
|---|---|---|---|
| DV-1 💴 | Reports | Bill discounts on table bills are saved per order and appear in reports, closing and tax (§8.3) | **Built 2026-12-06, awaiting owner review** (workbook §12.1): shares saved per order (`order_discount_shares`); the reports, the closing and the dashboard read them, and tax is the sum of the receipts. Z-closed dates keep their certified figures. Before: a ¥1,190 bill with 10% off collected ¥1,071, but the report showed ¥1,190 and tax ¥88, while the receipt said ¥79 |
| DV-2 💴 | Tax | Items have a tax class; dine-in is always 10% (§5.4) | **Built 2026-12-06, awaiting owner review** (workbook Phase 2): items carry a tax class and every line is taxed by where it is consumed. Placed orders keep their rates |
| DV-3 💴 | Orders | Removing a served or ready order from a bill needs `register_admin` (§6.2) | **Built 2026-12-06, awaiting owner review** (workbook §12.1): a served or ready order is removed only through "Remove from bill" (comp), which needs `register_admin` and a reason; plain cancel of those orders answers 403 |
| DV-18 💴 | Payments | No online payment (§10). Dine-in is paid at the register, takeout at pickup | **Removed 2026-12-06, awaiting owner review** (workbook Phase 1): pay-by-phone, takeout prepay, the sweeper, the webhook, payment alerts and the online-payment settings are gone. Past records still display. |
| DV-20 💴 | Payments | Staff may record several payments against one bill, each up to the remaining balance (§5.2 "Split payment") | **Built 2026-12-06, awaiting owner review** (workbook §12.1): the pay form has an amount (default: the remaining balance); each part is 1 to the remaining; the bill closes on the last part; a cash part opens the drawer (DQ-4-1); unlock is refused once a part exists |
| DV-21 | Tables | Scanning the table QR opens the table's menu (§5.2 step 1) | The QR code and the printed link hold only `/t/{token}`, without the shop's address, so a phone camera cannot open it. The configured `public_base_url` must prefix it |
| DV-22 💴 | Reports | A void lowers net sales by the amount paid, once | Found 2026-12-06: the voided orders left sales **and** the void refund was subtracted, so a same-day void lowered net sales by twice the amount paid. Owner decision 2026-12-06: a void is a cancellation; net sales subtract returns only; voids show on their own Voids line. Built 2026-12-06, awaiting owner review (workbook SPEC_ALIGNMENT §12.2) |

### 15.2 Medium priority

| ID | Area | Specification | Current build |
|---|---|---|---|
| DV-4 💴 | Permissions | Only Owner and Super Administrator switch freely between branches (§7.1) | **Built 2026-12-07, awaiting owner review** (workbook SPEC_ALIGNMENT §12.3): Owner and Super Admin reach every branch; an Administrator reaches its home branch plus the branches ticked on its account; every other account is limited to its home branch. A switch outside the reach is refused (403) and audited |
| DV-5 | Takeout | Each branch has its own takeout page (§5.3) | **Built 2026-12-07, awaiting owner review** (workbook SPEC_ALIGNMENT §12.3): each branch has a takeout code; `/takeout/b/{code}` opens that branch's menu, cart, status lookup and history; `/takeout` alone keeps the default branch. Table labels are unique per branch |
| DV-6 | Day end | The Z-close lists open sessions and asks for confirmation; calls expire at the change of business date (§4.3) | **Built 2026-12-07, awaiting owner review** (workbook SPEC_ALIGNMENT §12.4): a day rollover every 5 minutes closes empty sessions from before the day start, expires older calls, and removes stale takeout carts and held drafts; the Z-close lists open bills with balances and needs "I have checked the open bills" while any exist |
| DV-16 | Language | No hard-coded text (L1) | **Swept 2026-12-07, awaiting owner review** (workbook SPEC_ALIGNMENT §12.5): the usage hunt's D-8 strings (counter entry, billing, board, confirms, keypad, payment methods, sold out) now come from the catalogue. Other English remains on pages outside D-8 (report and closing labels, account form help, service-layer messages). Count on 2026-12-12: about 880 strings in 83 staff templates and about 160 handler messages. UX-X1 (Wave 3) sweeps the rest and adds lint G7 |

### 15.3 Low priority

| ID | Area | Specification | Current build |
|---|---|---|---|
| DV-7 | Wording | Two fixed status sets, staff and customer (§6.2) | **Built 2026-12-07, awaiting owner review** (§12.5): one staff set (Placed / Cooking / Ready / Served / Picked up / Cancelled / Voided) everywhere; a voided order reads Cancelled / キャンセル to guests |
| DV-8 | Board | Tab counts cover all results | **Built 2026-12-07, awaiting owner review** (§12.5): counted by query over the whole filtered day |
| DV-9 | Printing | Failed jobs are resolved by reprint or dismissal | **Built 2026-12-07, awaiting owner review** (§12.5): a printed reprint resolves its original; Dismiss needs a reason and is audited; today's failures first |
| DV-10 | Register | Hold refuses an empty draft | **Built 2026-12-07, awaiting owner review** (§12.5) |
| DV-11 | Register | Quick-cash keys add to the tendered amount | **Built 2026-12-07, awaiting owner review** (§12.5): +¥1,000 / +¥5,000 / +¥10,000 add; Exact and Clear keys |
| DV-12 | Billing | Natural table order | **Built 2026-12-07, awaiting owner review** (§12.5): ICU collation `natural_sort` on table labels |
| DV-13 | Billing | "Bill started" for staff-started bills | **Built 2026-12-07, awaiting owner review** (§12.5) |
| DV-14 | Staff | Paginated staff list | **Built 2026-12-07, awaiting owner review** (§12.5) |
| DV-19 💴 | Register | Counter takeout offers Pay now or Pay at pickup per order (§7.6) | **Built 2026-12-06, awaiting owner review** (workbook §12.1): the slip offers Pay at pickup (default) or Pay now (cash or card); Pay now records the payment in the same transaction as the order |
| DV-17 | Source hygiene | No outside product names (L3) | **Done 2026-12-07, awaiting owner review** (§12.5) in code, views, scripts and the main docs; migrations cannot be edited. Older workbooks still record the removed online-payment provider by name (history) |

**Known risks (accepted, not a spec gap).**

| ID | Risk | Status |
|---|---|---|
| KR-1 | **Stale table link** (UQ5-11, 2026-12-12). Table QR codes are permanent, so a table's link stays in every past guest's browser history. Reopening it later joins whatever party is seated at that table and can add to their cart and orders. No money is at risk (nothing is paid by phone, M7), but fake orders and a confused bill are possible. How far it reaches depends on whether the server is reachable from outside the shop LAN (§2.5) | Recorded as a known risk by the owner; no fix in Wave 5. **Fix approved 2026-12-12 (§15.4 below, "the visit ends at payment"); built 2026-12-26** (`WORKBOOK_TABLE_ACCESS.md` §9 records the outcomes); the residual risk in §15.4 ended for paid tables on 2026-12-31, when a table's QR began to stop with its bill |

### 15.4 KR-1 decision: the visit ends at payment 🔒 (approved 2026-12-12)

> **Status: approved by the owner 2026-12-12** (TQ-1…TQ-4 as
> recommended; TQ-1 replaced 2026-12-28, see the rule below; "New
> phone" after 15 minutes; "Phone n" on the board, the bill and the
> guest's orders page, not the slip; phones already seated at go-live
> keep working). Normative; **built 2026-12-26** (migration 70,
> `WORKBOOK_TABLE_ACCESS.md` §9). Not a money or tax
> rule. Stored table tokens stay hash-only and permanent (A2): the
> fix lives in the session layer.
>
> **Owner requirements (2026-12-12):** everyone at the table scans
> and orders straight away; **no staff step at all** in the guest
> flow (no seating tap, no approvals, no codes). An earlier draft
> with a staff "Seat" step, a join window and invites was dropped.

**The rule in one sentence.** Scanning a table's QR joins the
table's current visit (opening one if the table is free) and lets
that phone order until the bill is paid; **after payment, that
phone must scan again, which starts a new visit with its own
bill, and it never lands in another party's visit** (changed by
the owner 2026-12-28; until then it was refused at a free table
too).

| # | Rule |
|---|---|
| TA-1 | **Scan and order.** As today: the first scan at a free table opens its session; every phone that scans while it is open joins as **Phone 1, 2, 3…** and orders at once. Shared cart (UX-G5) unchanged. No staff step |
| TA-2 | **Phone right.** Joining records a row for the phone against the session; the phone's customer session holds that row's id. Every dine-in action that changes something (add, change a line, place, reorder, call staff, request the bill, pay at register, the cart poll) checks the right on the server first. Reading the menu does not need it |
| TA-3 | **Rights end with the visit.** When the session is **closed** (paid, voided, or closed by the day rollover) every phone right of it ends at once. A phone bound to a closed session can change nothing (today it can already change nothing while frozen; this makes "closed" final for its phones too) |
| TA-4 | **The finished visit is remembered on the phone.** At close, each phone of the session keeps a note in its customer session: "visit to Table 5 ended, business date D". D is the business date the visit was billed or voided on, under the branch cutoff, also when it opened before the day start (corrected 2026-12-28). An empty visit the day rollover closed keeps the date it opened on, so it blocks nothing on the new date. For the rest of D, that phone opening Table 5's link **opens a new visit if the table is free**, **joins one its own party started again** (`returned_from` on the phone row names the visit it came from; a visit that a new phone also joined does not link the parties before and after it), and **never joins another party's**: there it sees "Your visit to this table has ended. Thank you!". A visit only returning phones joined, unused for 15 minutes, closes when another party scans, so a link opened from elsewhere does not put a past guest in the next party's visit. The check, the open and the join are one step per table, so simultaneous scans cannot mix parties. Scanning another table changes none of this: the phone keeps every visit it joined until that visit closes, and then keeps its note (TA-19). A phone staff removed stays out of the table for the rest of D |
| TA-5 | **Refused, never silent.** An add or an order from a phone without a right is refused **before** the order transaction: no line, no order, no print job. The guest sees the TA-4 page or the closed banner; a phone that lost its table (phones reset, a new QR code, a deactivated table) gets the "scan again" page. The attempt is recorded (append-only) and shows on the orders board and the table's tile as "Blocked attempt · Table 5 · 19:05" for the rest of the business date |
| TA-6 | **Visible to staff, without asking anything of them.** Every phone round shows "Phone n" on the board and the bill. A phone joining more than 15 minutes after the session opened shows on the tile as "New phone · 19:40" (a notice only). Staff *may* **Remove phone n** or **Reset phones** (tools for a dispute, never a required step); `service` or `billing`, branch-scoped, audited. Built on the bill page (S-12, "Phones at this table"): the S-11 tile is a link that refreshes every 30 s, so it carries the notices but not the tools |

**What the billed-out guest's phone can do.**

| They reopen the link… | Result |
|---|---|
| on the same phone, the same business date, after paying | Refused: the paid QR has stopped. A new QR from staff opens a new visit (TA-4) |
| on the same phone, the same business date, another party ordering | Refused (TA-4) |
| on the same phone, after the business date (or after the customer session ended: 12 h without use) | Treated as a new phone (below) |
| on another device, a cleared browser, from a photo or a forwarded link | The server cannot tell them from a guest at the table: they join the current visit, or open one at a free table |

**Residual risk, stated plainly.** With no staff step, a person
holding the link on a device the server has not seen at this table
today can still order: into a seated party's visit, or by opening
a visit at an empty table. A billed-out guest's phone can do the
latter too (the server cannot tell a saved link from a fresh
scan). Nothing in the guest flow can tell them
from a guest who just sat down. The design makes it **visible**
(Phone n on every round, the late "New phone" notice, a visit
opened at a table staff know is empty) and **reversible** (Remove
phone; cancel or comp under the existing rules), and it keeps
the billed-out guest's own phone out of the next party's bill.
Preventing the rest needs a step only people at the table can take
(staff seating, a code, an invite), which the owner ruled out.

**Directions weighed.**

| Direction | Verdict | Why |
|---|---|---|
| (a) Staff "seated" step | **Rejected by the owner** | It would close empty tables and closed bills to every link, at one tap per party; the owner wants no staff step |
| (b) Per-session phone right, remembered on the phone | **Chosen** (TA-2…TA-4) | Ends a phone's rights at payment and keeps the billed-out phone out of other parties' visits, with no staff and no guest friction |
| (c) Time-boxed ordering window | **Rejected** | A window after each scan stops no one (a rescan restarts it); a window after opening would lock out late arrivals |
| (d) Network checks (shop Wi-Fi, IP, geolocation) | **Rejected** | Guests on mobile data would be refused unless made to join Wi-Fi; the tunnel and proxies hide real IPs; geolocation asks a permission scared guests decline, is unreliable indoors and is spoofable. Every failure falls on a genuine guest |

**Failure cases.**

| Case | What happens | Staff cost |
|---|---|---|
| A guest arrives late, or a party changes phones mid-meal | Scans and orders (TA-1); after 15 minutes shows as "New phone" on the tile | None |
| A guest's browser clears cookies mid-meal | Scans again and joins as a new Phone n | None |
| The billed-out guest reopens the link, on any phone | Refused until staff make the table a new QR, and the old link never opens the new one's visit | None for a paid table |
| A same-day returning guest sits at the same table again | Staff hand them the table's new QR | Nothing beyond the new QR every party gets |
| A stranger with the link on another device | Orders like a guest; visible as Phone n / "New phone" or as a visit at an empty table; staff may remove the phone and cancel or comp | Only when noticed |
| Ordering after the bill closes | Every right of that visit is gone (TA-3) | None |

**Also tracked (not a spec gap).** A dependency security
audit flags the `cookie` and `url` crates. They need a
separate upgrade.

---

## 16. Out of scope

| Item | Status |
|---|---|
| Delivery | Out of scope |
| Customer accounts, loyalty, email campaigns | Out of scope |
| Native app | Out of scope; the browser is the app |
| Ingredient / recipe stock | Future, needs approval (only item counts today) |
| Fixed-price size variants | Future; sizes are option values with a price delta |
| Multi-tenant hosting (many shops in one installation) | Out of scope; one installation per shop (2026-12-26, D2) |
| Online payment (pay by phone, takeout prepay) | Removed 2026-12-05. All payments are taken in the shop (§10) |

---

## 17. Decision log

| Date | Decision | Status |
|---|---|---|
| 2026-12-31 | **One QR per party** (`WORKBOOK_QR_PER_PARTY.md`, migration 77). A fully paid bill marks the visit's waiting orders served, resolves its calls and stops the table's QR; the table stays, and staff make a fresh QR for the next party. Replaces "a table's QR is printed once and kept" (2026-12-12) and "a guest may order again by scanning again" (2026-12-28), and closes KR-1 for paid tables. Voiding such a bill still returns the stock of dishes that were never served | Asked for by the owner; awaiting review |
| 2026-12-31 | **Takeout at the counter is always open.** The takeout switch of 2026-12-26 now covers the guests' own takeout pages only; staff enter a takeout order at counter entry without a table, whatever the switch says | Asked for by the owner; awaiting review |
| 2026-12-31 | **Table QR slip headed like the receipt**: the emblem at half its former size with the shop name beside it, at the left | Asked for by the owner; awaiting review |
| 2026-12-31 | **Print QR in one click** on Tables and on free Billing tiles (`WORKBOOK_QR_PER_PARTY.md` §4). Replaces "Regenerate token" and its question; disabled while guests are at the table | Asked for by the owner; awaiting review |
| 2026-12-28 | **Staff calls print at the counter** (`WORKBOOK_CALL_SLIP.md`, migration 75). Staff missed calls because the on-screen alert is brief; the call itself stays until staff resolve it, and that is unchanged. A new call prints a slip; a new reason on an open call prints a follow-up; a repeat prints nothing (at most 4 slips per open call). Dine-in only | Built 2026-12-28 |
| 2026-12-26 | **MONEY-5, owner decisions OD-1…OD-3** (`openspec/changes/money-5-bill-business-date/`, `WORKBOOK_BILL_BUSINESS_DATE.md`). OD-1: a bill counts on the business date it is paid; bills paid before the change keep their dating. OD-2: the Z-report and the sales and tax reports read that same date. OD-3: a partly-paid bill refuses the Z-close. With it: a bill counting on a Z-closed date takes no void, comp or bill discount (item return instead). Money rule change, owner-approved. Migration 69 (`orders.sales_at`) | Approved by owner; built 2026-12-26 |
| 2026-12-26 | **Overnight decisions taken on the owner's behalf** (`docs/AUTONOMOUS_DECISIONS_2026-12-26.md`, for the owner's morning review): D1 hosted server (VPS) with CloudPRNT printers, LAN install still supported (§2.5); D2 one installation per shop (§16); D3 TIMuRu is the product name, the shop name is shop-profile data; D4 release with Square off; D5 audit log needs `reports`, scoped to the branch. Phase 2: production never migrates at boot (`server --provision` after a proven backup), release bundle, service units, nightly proven backups, restore runbook (docs/OPERATIONS.md) | Built, awaiting owner review |
| 2026-12-25 | **Phase 1 safety fixes, owner rulings** (`openspec/changes/phase-1-safety-fixes/`, `WORKBOOK_SAFETY_FIXES.md`, release audit `docs/RELEASE_AUDIT_2026-12-25.md`). **Money rules:** a return refunds the line's discounted share (§8.5); a void is refused on an open or bill-requested bill (§6.1); a return followed by a void is counted once. **Reprints:** customer paper needs `billing`, reports `register_admin`; no reprint opens the drawer; drawer openings cannot be reprinted; customer paper and reports are stamped 【再印刷】, kitchen copies keep "** REPRINT **" (O3). Also: unlock needs a reason; no formal receipt or receipt reprint on a voided or fully refunded bill; every branch has a printer settings row; the floor screens use the business date; counter entry writes nothing on a page view; `CF-Connecting-IP` is trusted only with `TRUST_CF_CONNECTING_IP=1` and a named proxy; the production gate refuses allowlist ranges wider than /8 (IPv4) or /32 (IPv6), and Square without `SQUARE_PAYMENTS_APPROVED` or with `SQUARE_API_BASE` | Approved by owner; built, uncommitted, for owner review |
| 2026-12-13 | **App review fixes, owner answers AR-1…AR-4** (`WORKBOOK_APP_REVIEW_FIXES.md`, review `docs/APP_REVIEW_2026-12-13.md`). AR-1: after the Z-close a bill left open is refused at the counter (no payment into a closed date); the close and every money write share a per-branch register lock. AR-2: option price deltas are read live until placement, as item prices are. AR-3: the refactors land as first slices (payment status and method enums; catalogue moves). AR-4: `reqwest` kept until its removal is confirmed. No other money rule changes | Approved by owner; built, uncommitted, for owner review |
| 2026-12-12 | **UX Wave 4 owner answers UQ4-1…UQ4-10** (`WORKBOOK_UX_WAVE4.md` §1). M2: the setup checklist shows on Home to anyone who can fix an open step, links each fix, vanishes when complete, reopens from Settings; a printer is done only after a test print that printed; every step can be marked not applicable. M4: the guided day-end wraps the existing closing endpoints and DV-6 rules (no second implementation), steps in any order with Z last; **closing rule added: a Z needs a drawer count unless a reason is recorded** (kept in the closing's note and the audit); open bills keep the DV-6 warning. M5: the item preview shows the guest card in JA and EN side by side; quick register unchanged. K3: all-day counts = Placed + Cooking per item, options rolled in, on the kitchen display and the Kitchen and All presets. K5: one card per table, ordered by the oldest unhandled event. **X6 hard rule: only reads and polls are retried; a write is never re-sent, its outcome is checked with the server.** C5: keyboard and scanner on counter entry only; unknown barcode shows not-found and stays in search; a sold-out item is never added by scan. C8: undo covers draft and counter lines only (5 s, exact lines restored); placed-order removals keep their audited path. G8: takeout name and phone stored on the device (browser storage), prefilled with a visible clear control, never auto-submitted — correcting the proposal's "session only" wording. Build order K3 → K5 → C8 → G8 → C5 → M5 → M2 → X6 → M4, after the Wave 5 commit, on the main tree | Approved by owner |
| 2026-12-12 | UX Wave 4 (UX-M2, M4, M5, K3, K5, X6, C5, C8, G8) written into `docs/pages/` (README §1.8 rules W4-R1…R9 and the area files, marked 🟠) and `docs/workbooks/WORKBOOK_UX_WAVE4.md` (W4-01…45). No money calculation changes; one closing rule added (above): the server already refused a Z with no count (typing 0 was the only way past); now a recorded reason is the other way, the close records ¥0 counted as a typed 0 does, and the reason goes into the closing's note and its own audit entry (`register.close_uncounted`). One migration (59, the per-branch "not applicable" marks of M2) | Built 2026-12-13 on spec-alignment-phase-2, uncommitted, for owner review |
| 2026-12-12 | KR-1 fix designed: **the visit ends at payment** (§15.4, `WORKBOOK_TABLE_ACCESS.md`, TQ-1…TQ-4). Owner requirements: everyone at the table scans and orders at once, and no staff step at all. Each phone gets a right to its visit; all rights end when the bill closes; the billed-out phone is refused at that table (replaced 2026-12-28); refused actions never reach the kitchen and are shown to staff. Staff seating, join windows, invites and network checks rejected; residual risk (a link on another device) stated in §15.4. TQ-1…TQ-4 answered as recommended | Approved by owner; build after Wave 5 |
| 2026-12-28 | KR-1 rule **changed by the owner**, replacing TQ-1 (a): a guest may order again the same day after paying, by scanning again (a new visit, a new bill). A paid phone still never joins another party's visit. The owner was told that a saved link cannot be told from a fresh scan, so a guest who has left can open a visit at an empty table. Migration 74 (`table_session_phones.returned_from`) lets the same party rejoin and lets an unused returned visit make way for the next party (TA-13…TA-18). A phone that scans a second table keeps its first visit, so the same rules apply to it there (TA-19, TA-20) |
| 2026-12-26 | KR-1 **built** per `WORKBOOK_TABLE_ACCESS.md` (migration 70: `table_session_phones`, `table_access_events`, `orders.phone_id`). Three build clarifications: the "visit ended" note dates to the business date the visit opened on (a rollover-closed visit blocks nothing); the Remove / Reset tools sit on S-12, the tile keeping the notices; the board's blocked list folds repeats of one kind at one table into one line with a count. The owner's 2026-12-26 build note named "seat / join window / invite" and "TQ-1…TQ-6"; the workbook holds TQ-1…TQ-4 and records that draft as dropped (2026-12-12), so the build follows the workbook | Built; owner to confirm the three clarifications |
| 2026-12-26 | **First-release scope** (`WORKBOOK_RELEASE_SCOPE.md`, change `release-scope-first-release`, migration 71). (1) **Takeout off for this release**: a per-branch switch in shop settings (`shop_profile.takeout_enabled`, default off; branch 1 off). Off shows guests a not-available page on every takeout URL and gates counter entry's takeout mode and receipts; takeout links and the service pickup table hide; no takeout code or data is removed. REL-16 (privacy) and REL-17 (特定商取引法) are parked while takeout is off and reopen if it is switched on (a note sits next to the switch). (2) **Invoice details from admin**: issuer name (new), address, phone and registration number per branch; a number that is not T + 13 digits saves with a warning (it was refused before); the formal receipt and the refund/return slip print each when set, nothing when empty. (3) **Square deferred** until after the first release: dormant, with no Square UI or route reachable without credentials | Approved by owner |
| 2026-12-12 | **UX Wave 5 owner answers UQ5-1…UQ5-11, all as recommended.** Takeout wait: ≥ 10 completed in 7 days, median, nearest 5 min, floor 5, drink-only orders count. Allergens print on the kitchen slip as a boxed ALLERGENS row from the tags snapshotted at placement, and show the same boxed row on the kitchen display. Guest language choice kept 1 year in a `guest_lang` cookie (`en`/`ja` only). Split evenly remembers N per bill on the device; next part = remaining ÷ parts left. A second call reason is appended to the open call and alerts again. An `allergens checked` tick; unchecked items show "ask staff" and are hidden by every allergen filter; the showcase starts unchecked. Chips: Vegetarian plus "No X" for allergens present, AND, no spicy chip. Items CSV gains `tags` and `allergens_checked`; no option tags. **Permission rule:** new key `qr_reset` gates M7, held only by the Owner and Super Administrator presets (§7.1). M7 covers every table, active and inactive, allowed with guests seated. The stale table link is a known risk (§15 KR-1), no fix this wave | Approved by owner |
| 2026-12-12 | UX Wave 5 (UX-G10, C4, G3, G9, G2, M7) written into this spec (L4, §2.3, §5.1, §5.2, §5.3, §7.3, §7.5, §7.7, §7.9, §7.10, §9, §13), `docs/pages/` (README §1.7 and the area files, marked 🟤) and `docs/workbooks/WORKBOOK_UX_WAVE5.md`. The WHAT of each item was approved by the owner on 2026-12-06 (proposal §13: G10 = Q5, C4 = Q6, G3 = Q3, G9 = Q4, G2 = Q2, M7 = Q7) and is written as rules: guest language follows the browser on the first visit, the toggle wins and is remembered, staff untouched; split evenly is a display aid (÷N, last part absorbs the remainder yen), each part a normal payment, **no money-rule change**; four fixed call reasons stored on the call and shown on the service view and board; the takeout wait worded "usually about N min" from the last 7 days and hidden until enough history; the fixed tag set (8 allergens + vegetarian + spicy) with icons, chips, legend and the confirm-with-staff note; regenerate-and-print-all QR owner only, typed branch-name confirmation, tokens stay hash-only (A2 not weakened). Open HOW questions UQ5-1…UQ5-11 go to the owner before the build. Build order G10 → C4 → G3 → G9 → G2 → M7 | Spec written; answered below |
| 2026-12-12 | The order (kitchen) slip prints in English, superseding the 2026-12-02 "printed receipts stay Japanese" ruling for the order slip only: items by `name_en` (the registered name when blank), English labels. The customer receipt and refund slip stay Japanese. The slip is laid out to the station's paper width (80mm = 48 columns by default; 58mm = 32), replacing the fixed 42-column slip layout. The kitchen display is English for every account | Approved by owner; built |
| 2026-12-12 | UX Wave 3 (UX-X1, X5, X8, M8, M9) written into this spec, `docs/pages/README.md` §1.6, `staff-reports.md` (S-31, S-35) and `docs/COPY_GUIDE.md`; workbook `docs/workbooks/WORKBOOK_UX_WAVE3.md` with owner questions UQ3-1…UQ3-7. Owner answered all as recommended (2026-12-12) and asked for one build pass with testing at the end. Wave 2 complete (5068838, ea00fcf) | Built; testing |
| 2026-12-12 | UX Improvement Proposal Waves 2–4 approved for build ("complete them"), each wave written into this spec and `docs/pages/` and given a workbook before it is built; open questions go to the owner first. Wave 2: UX-C1, C3, C6, K6, M1, M6, X3, X4, X7. Wave 3: UX-X1, X5, X8, M8, M9. Wave 4: UX-M2, M4, M5, K3, K5, X6, C5, C8, G8. Wave 1 completed (7f5ebf9, 3e90f16, 944907c, 94291b0) | Approved by owner |
| 2026-12-06 | UX Improvement Proposal Q1–Q7 approved as recommended. Q1: Wave 1 (UX-G1, G4, G5, G6, G7, K1, K2, K4, K7, K8, C2, C7, M3, X2) to be built after spec-alignment Phase 7. Wave 1 is written into this spec and `docs/pages/` (2026-12-07), with `WORKBOOK_UX_WAVE1.md`. No Wave 1 item changes a money, tax or permission rule | Approved by owner |
| 2026-12-06 | Counter split payment tracked as DV-20 and built in Phase 4 with DV-19; until then a bill is paid in one counter payment | Approved by owner |
| 2026-12-05 | Counter takeout: the cashier chooses Pay now or Pay at pickup per order (DV-19) | Approved by owner |
| 2026-12-05 | Status wording: two fixed sets, staff and customer (§6.2) | Approved by owner |
| 2026-12-05 | Workbook questions answered: same tax-inclusive price for eat-in and takeout (WQ-1); 8% items → reduced, 10% → standard (WQ-2); Z-closed days not recalculated (WQ-3); takeout link `/takeout/b/{code}` (WQ-4); open bills with orders never auto-closed (WQ-5) | Approved by owner |
| 2026-12-05 | **Online payment dropped.** No online payment: dine-in pays at the register, takeout pays at pickup. Code removal tracked as DV-18; DV-15 (online-payment refunds) withdrawn | Approved by owner |
| 2026-12-05 | Specification rewritten as the normative source of truth. All rules approved, including DV-1 (bill discounts in reports), DV-2 (tax class; dine-in always 10%), DV-3 (comps need `register_admin`), DV-4 (branch access by role), quick-cash keys add (DV-11) and day-end expiry (DV-6) | Approved by owner |
| 2026-12-03 | Product and category registration fields; system "Uncategorised" category; category delete moves items | Built |
| 2026-12-02 | Register: per-line eat-in / takeout, custom items | Built |
| 2026-11 | Branches; 11-key permissions with roles; staff language EN/JA; subcategories; option rules; availability windows; CSV import; item stock; KDS, service view, status history, priority | Built |
| 2026-11 | Held drafts; item and bill discounts; refunds and voids; cash ledger; X-check / Z-close; business-day start | Built |
| 2026-11-21 | Printer settings page (database overrides config, no restart needed, write-only credential) | Built |
| 2026-11-20 | Counter order entry allowed, behind `order_update` (reverses the phone-only rule) | Built |
| 2026-11-14 | Server in the shop LAN; takeout pay at pickup or prepay; dine-in phone payment with counter fallback (online parts superseded 2026-12-05); split payments; bill freeze; guests JA-first with EN; Epson TM-m30III-H printer; favourites removed; tax rounded down once per class | Built |

Detailed build history is kept in git and in the feature
workbooks.
