# TIMuRu — UX/UI Improvement Proposal

| | |
|---|---|
| **Document status** | **Q1–Q7 approved 2026-12-06** (all as recommended). **Wave 1 in specification**: written into `RESTAURANT_ORDER_SPEC.md` and `docs/pages/`, build workbook `docs/workbooks/WORKBOOK_UX_WAVE1.md` (2026-12-07). Nothing here is a requirement until it is written into the spec or page specs |
| **Revision** | 1.0 · 2026-12-05 |
| **Based on** | `RESTAURANT_ORDER_SPEC.md` rev 2.0, `docs/pages/` (54 page specs and 33 page deviations), the 2026-12-05 admin usage hunt |
| **Design language** | Marigold & Maroon (`docs/themes/theme-marigold.css`). Every proposal works **within** it. No proposal adds a sidebar at ≤ 1180px |

---

## Contents

1. [Summary](#1-summary)
2. [How to read the proposals](#2-how-to-read-the-proposals)
3. [Who we design for](#3-who-we-design-for)
4. [What gets in the way today](#4-what-gets-in-the-way-today)
5. [Design principles](#5-design-principles)
6. [Proposals — guests](#6-proposals--guests)
7. [Proposals — kitchen and floor](#7-proposals--kitchen-and-floor)
8. [Proposals — cashier](#8-proposals--cashier)
9. [Proposals — manager and owner](#9-proposals--manager-and-owner)
10. [Proposals — everywhere](#10-proposals--everywhere)
11. [Roadmap](#11-roadmap)
12. [How we measure success](#12-how-we-measure-success)
13. [Decisions requested](#13-decisions-requested)

---

## 1. Summary

TIMuRu's flows are complete and its rules are sound. What
slows people down is **friction at the edges**:

1. **Japanese staff meet English.** Most admin screens
   still have hard-coded English (DV-16). For a Japanese
   kitchen and floor team, this is the single largest
   barrier to ease of use.
2. **Busy screens make you look for things.** The kitchen
   display has no sound, the board needs manual scanning,
   and the cashier must work out the change on a long
   page.
3. **Guests aren't told what will happen next.** For
   example, the menu still offers "Add" after the bill is
   frozen, there is no allergen information, and "Call
   staff" carries no reason.
4. **Setting up and closing take expertise.** There is no
   test print, no setup checklist, and no guided day-end.

This document proposes **43 improvements** in 5 groups.
The **14 quick wins** need no new data and no money
changes (§11). Proposals that touch money, data or a spec
rule are marked and need approval (§13).

---

## 2. How to read the proposals

Each proposal has an ID (`UX-G`, `UX-K`, `UX-C`, `UX-M`,
`UX-X` + number) and these ratings:

| Field | Values |
|---|---|
| **Impact** | ●●● high · ●● medium · ● low: how much time or error it saves, for how many people, how often |
| **Effort** | S (≤ 1 day) · M (2–4 days) · L (≥ 1 week), including tests and EN/JA browser checks |
| **Approval** | — none (a pure UI change inside the spec) · 📄 spec change · 🗄 new data (migration) · 💴 money rule |
| **Links** | The DV / PD / usage-hunt items it resolves |

---

## 3. Who we design for

| Person | Device and context | What "easy" means for them |
|---|---|---|
| **Dine-in guest** | Own phone, one hand, shop Wi-Fi, often first visit, JA or EN | Order in under a minute without help; always know the state of the order and the bill |
| **Takeout guest** | Own phone, maybe outside the shop | Order quickly; know when to come; nothing to re-type next time |
| **Kitchen staff** | Wall or counter tablet, wet or gloved hands, noise, 2–3 m viewing distance | See new work without looking; bump with one large tap; never miss an allergy |
| **Service staff** | Phone in a pocket, moving | Know what to serve and who called, in one glance |
| **Cashier** | Register PC or tablet, a queue waiting | Take payment in 3 taps; never miscount change; recover from mistakes safely |
| **Manager / owner** | Desktop in the back office, or a phone after hours | Set up without help; close the day with confidence; trust the numbers |

---

## 4. What gets in the way today

Evidence from the page specs and the usage hunt:

| # | Friction | Who | Evidence |
|---|---|---|---|
| F1 | English on Japanese admin screens (board, billing, register, menu, settings) | All staff | DV-16; PD-2, 3, 6, 9, 12, 15, 17, 19, 21, 25, 28, 29, 32 |
| F2 | Different words for the same status | Staff | DV-7, PD-7 |
| F3 | Add buttons visible after the bill is frozen; the refusal comes only after the tap | Guests | PD-1 |
| F4 | No allergen or dietary information; only a free-text note | Guests | Spec §5.1 |
| F5 | "Call staff" doesn't say why, so a trip is needed to find out | Guests, service | Spec §5.2 |
| F6 | New orders and calls arrive silently | Kitchen, service | No alert sound today |
| F7 | The cashier reads change from a long bill page; quick-cash keys replace the amount instead of adding | Cashier | DV-11, D-3 |
| F8 | "Proceed to payment" does not take payment | Cashier | PD-8, DV-19 |
| F9 | Browser `confirm()` boxes are English-only and look foreign | All staff | PD-16 |
| F10 | No way to test a printer from the app | Manager | S-40 |
| F11 | Closing is a long page with no guided order | Manager | S-15, PD-18 |
| F12 | The item form shows every field at once (25 + fields) | Manager | S-19 |
| F13 | Old failed print jobs bury today's problems | Staff | DV-9, D-7 |
| F14 | Home tiles are an ungrouped grid of up to 22 | All staff | S-02 |

---

## 5. Design principles

Every proposal follows these, and they apply to future
work too.

| # | Principle | In practice |
|---|---|---|
| D1 | **Say it in the user's language** | Every string from the catalogues, EN and JA, including confirms, toasts and errors |
| D2 | **Show the next step** | Every state names the action that moves it forward ("Bill requested → Take payment") |
| D3 | **Prevent, don't refuse** | Hide or disable what the rules forbid before the tap, and explain why |
| D4 | **Glanceable at distance** | Kitchen and floor screens: large type, colour + text + icon, never colour alone |
| D5 | **One tap for the common case** | The most frequent action is the primary button; rare and dangerous actions sit behind a confirm |
| D6 | **Safe to undo** | Mistakes are corrected by a visible opposite action (unlock, restore, void), never by silent edits |
| D7 | **Same thing, same place** | Status chips, money summaries and action bars look and sit alike on every page |
| D8 | **Within Marigold & Maroon** | Improve the tokens' use; do not replace them |

---

## 6. Proposals — guests

| ID | Proposal | Impact | Effort | Approval | Links |
|---|---|---|---|---|---|
| UX-G1 | **Frozen-bill state on the menu**: a banner "You've asked for the bill. Ask staff if you'd like to add more", and no add buttons | ●●● | S | — | PD-1, F3 |
| UX-G2 | **Allergen and dietary tags** per item (the 8 required allergens: egg, milk, wheat, buckwheat, peanut, shrimp, crab, walnut; plus vegetarian / spicy). Icons on cards, a filter chip, a legend on the item page | ●●● | M | 🗄 📄 | F4 |
| UX-G3 | **Call staff with a reason**: a small sheet with Water · Cutlery · Question · Other. The reason shows on the service view and board | ●● | M | 🗄 📄 | F5 |
| UX-G4 | **Review before sending**: Place order opens a summary sheet ("Send 3 items to the kitchen?") with the total. It prevents accidental rounds on a shared cart | ●● | S | — | C-07 |
| UX-G5 | **Shared-cart awareness**: when another phone at the table changes the cart, a toast "Your table updated the cart" and the cart bar refreshes | ●● | S | — | C-07 |
| UX-G6 | **Bill page hand-off**: after "Pay at the register", show a large card with the table label and the amount, to show to the cashier | ●● | S | — | C-09 |
| UX-G7 | **Takeout "ready" signal**: while the status page is open, a status change to Ready plays a short vibration (where supported) and turns the page marigold with a large "Ready for pickup" | ●● | S | — | C-14 |
| UX-G8 | **Remember name and phone** for takeout on this phone (kept in the browser's storage on that phone only, never sent anywhere else; written after a successful order; a visible "Saved on this phone · Clear" control; never auto-submitted — owner UQ4-10, 2026-12-12, replacing the earlier "session only" wording), prefilled at checkout | ● | S | — | C-12 |
| UX-G9 | **Typical wait** on takeout done/status: "Usually ready in about 15 min", from the last 7 days' prep times (order status events) | ●● | M | 📄 | C-13, C-14 |
| UX-G10 | **Language by browser on the first visit**: EN when the phone's language isn't Japanese; the toggle still wins | ● | S | 📄 (JA-default rule) | C-05 |

**Sketch — UX-G1 and UX-G2 on the menu card**

```
┌──────────── 390 ────────────┐
│ ┌─ You've asked for the bill ─┐│ ← UX-G1 banner (maroon text on cream)
│ │ Ask staff to add more.     ││
│ └────────────────────────────┘│
│ [All] [🌱 Veg] [No wheat] …  │ ← UX-G2 filter chips
│ ┌──────┐ Butter chicken     │
│ │ img  │ ¥1,200   🥛 🌶      │ ← allergen/diet icons
│ └──────┘ (no Add while frozen)
└─────────────────────────────┘
```

---

## 7. Proposals — kitchen and floor

| ID | Proposal | Impact | Effort | Approval | Links |
|---|---|---|---|---|---|
| UX-K1 | **Alert sound and flash** on the KDS for a new ticket, and on the service view for a new call or ready order. Off by default per device; a mute toggle in the top bar | ●●● | S | — | F6 |
| UX-K2 | **Kitchen display legibility**: an optional dark kitchen theme (Marigold accents on near-black), 20% larger line text, allergy notes in a boxed ⚠ row, quantity in bold before the name | ●●● | S | — | S-06 |
| UX-K3 | **All-day counts**: a strip at the top of the KDS "Butter chicken ×7 · Naan ×12 …" across Placed + Cooking, so the kitchen can batch | ●● | M | — | S-06 |
| UX-K4 | **Bigger bump targets**: the whole card header is the Start/Ready button (≥ 64px); Reject moves into a ⋯ menu | ●● | S | — | S-06 |
| UX-K5 | **Service view by table**: calls and to-serve orders for the same table grouped into one card ("Table 5: serve 2 · call: water") | ●● | M | — | S-07, UX-G3 |
| UX-K6 | **Board presets by role**: Kitchen opens with Placed + Cooking, Service with Ready + calls, Cashier with all; the last filter is remembered per device | ●● | S | — | S-05 |
| UX-K7 | **Printing problems first, today only**: a red banner when today's jobs fail; older ones collapse under "Earlier (n)"; one-tap Reprint all | ●● | S | — | DV-9, F13 |
| UX-K8 | **One status vocabulary** with fixed colours: Placed = marigold, Cooking = amber, Ready = green, Served = grey, Cancelled = maroon outline | ●● | S | — | DV-7, F2 |

**Sketch — UX-K2, K3, K4 on the kitchen display**

```
┌──────────────────────────── KDS (dark) ─────────────────────────── 🔔 ┐
│ ALL DAY  Butter chicken 7 · Garlic naan 12 · Biryani 3 · Momo 4       │
├──────────────────────┬──────────────────────┬────────────────────────┤
│ PLACED               │ COOKING              │ READY                  │
│┏━━━━━━━━━━━━━━━━━━━━┓│                      │                        │
│┃ TABLE 5   7m  ▶ START┃│ ← whole header is the button                │
│┣━━━━━━━━━━━━━━━━━━━━┫│                      │                        │
│┃ 2 Butter chicken     ┃│                      │                        │
│┃   Medium             ┃│                      │                        │
│┃ ┌⚠ NO NUTS─────────┐ ┃│                      │                        │
│┃ └──────────────────┘ ┃│                      │                        │
│┃                 ⋯    ┃│ ← Urgent / Reject                            │
│┗━━━━━━━━━━━━━━━━━━━━┛│                      │                        │
└──────────────────────┴──────────────────────┴────────────────────────┘
```

---

## 8. Proposals — cashier

| ID | Proposal | Impact | Effort | Approval | Links |
|---|---|---|---|---|---|
| UX-C1 | **Payment panel**: one fixed panel on S-12 and on counter Pay now. Remaining in large type; Cash / Card as two big toggles; keypad with quick keys that **add**; Exact; Clear; the change in a large green box | ●●● | M | — | DV-11, DV-19, F7 |
| UX-C2 | **Change screen**: after a cash payment, a full-width card "Change ¥500" for 5 s (or until tapped) so it can be read out and counted | ●● | S | — | F7 |
| UX-C3 | **Floor tile → payment in one tap**: a "Take payment" button directly on Bill requested and Paying-at-register tiles | ●● | S | — | S-11, PD-14 |
| UX-C4 | **Split evenly helper**: "Split ÷ N" shows N equal amounts (the last one absorbs the remainder yen); each is recorded as a normal payment | ●● | M | 💴 (display aid only; confirm no rule change) | S-12 |
| UX-C5 | **Keyboard and scanner on desktop**: `/` focuses search, Enter adds the highlighted item, a scanned barcode adds the item directly, `F9` Place / Pay | ●● | M | — | S-08 |
| UX-C6 | **Recent and popular row** on the register: the 8 most-sold items today as large tiles above the categories | ●● | S | — | S-08 |
| UX-C7 | **Clear button wording**: Pay at pickup / Pay now (DV-19); Hold disabled on an empty draft with the reason shown | ●● | S | — | PD-8, DV-10 |
| UX-C8 | **Undo-safe line removal**: deleting lines shows "Removed 2 lines · Undo" for 5 s instead of a confirm box | ● | S | — | S-08 |

**Sketch — UX-C1 payment panel**

```
┌──────── Payment ────────┐
│ Remaining               │
│        ¥2,754           │  ← 32px
│ [  Cash  ] [  Card  ]   │
│ Tendered    ¥3,000      │
│ [+1,000][+5,000][+10,000]│ ← add
│ [ 7 ][ 8 ][ 9 ]         │
│ [ 4 ][ 5 ][ 6 ]  [Exact]│
│ [ 1 ][ 2 ][ 3 ]  [Clear]│
│ [ 0 ][00 ][000]         │
│ ┌ Change  ¥246 ────────┐│  ← green, large
│ └──────────────────────┘│
│ [   Record payment    ] │
└─────────────────────────┘
```

---

## 9. Proposals — manager and owner

| ID | Proposal | Impact | Effort | Approval | Links |
|---|---|---|---|---|---|
| UX-M1 | **Grouped Home with live badges**: tiles under the sidebar's four headings (Register · Sales · Products · Settings); badges on tiles (Orders: 9 in flight · Kitchen: 3 placed · Billing: 2 waiting · Printers: 1 problem) | ●●● | M | — | S-02, F14, PD-5 |
| UX-M2 | **Setup checklist** for owners until complete: shop profile ✓, invoice number, business-day time, printers (test print), menu (≥ 1 item), tables and QR, staff accounts | ●● | M | — | F10 |
| UX-M3 | **Test print** per station on the printers page: a small ticket with the station, time and branch; the result is shown inline | ●●● | S | — | S-40, F10 |
| UX-M4 | **Guided day-end**: closing as 4 steps with progress: ① Settle open bills (list with links) → ② X-check → ③ Count (denominations) → ④ Close (Z) and print. Each step shows done or blocked | ●●● | M | — | S-15, DV-6, PD-18, F11 |
| UX-M5 | **Item form in two levels**: Basics (name, category, price, tax class, photo, active) open; Advanced (codes, cost, stock, availability, display, printer station) collapsed; a live preview of the customer card beside the form on desktop | ●● | M | — | S-19, F12 |
| UX-M6 | **Today's sold-outs**: a quick checklist on the Items page and the Home "Open" step: tick what's out today; one Save | ●● | S | — | S-18 |
| UX-M7 | **Print all QR for a new setup**: a deliberate "Regenerate and print all" for a branch, with a strong warning (every printed QR stops working). The one-time rule stays: the sheet can be printed only right after regeneration | ● | M | 📄 (A2 wording) | S-25 |
| UX-M8 | **Readable audit**: plain-language lines ("Sato voided Table 5's bill — ¥2,754 — reason: wrong table") with filters by person and area | ● | S | — | S-35 |
| UX-M9 | **Report tiles that explain themselves**: an ⓘ beside each figure with its definition ("Net sales = sales after discounts − refunds") and a ✓ when the Day report matches the closing | ●● | S | — | S-31, M5 |

**Sketch — UX-M4 guided day-end**

```
┌──────────────── Day closing · 2026-12-05 ─────────────────┐
│ ① Settle bills ✓   ② X-check ✓   ③ Count ●   ④ Close ○     │
│ ─────────────────────────────────────────────────────────  │
│ ③ Count the drawer                                         │
│ ¥10,000 [4] ¥5,000 [3] ¥1,000 [12] ¥500 [6] …              │
│ Counted ¥68,850  Expected ¥68,900  Difference −¥50 (amber) │
│ Note [ change given twice at 19:10? ]                      │
│                                   [Back]  [Next: Close ▸]  │
└────────────────────────────────────────────────────────────┘
```

---

## 10. Proposals — everywhere

| ID | Proposal | Impact | Effort | Approval | Links |
|---|---|---|---|---|---|
| UX-X1 | **Finish Japanese on every admin screen** (catalogue every remaining string; a lint that fails on hard-coded text in templates) | ●●● | L | — | DV-16, F1 |
| UX-X2 | **One confirm sheet**: a styled, bilingual confirm (title, consequence, the destructive button in maroon) replacing every browser `confirm()` | ●● | S | — | PD-16, F9 |
| UX-X3 | **One feedback system**: success toasts (3 s) at the bottom on phones and the top on desktop; errors stay until dismissed; buttons show a spinner while working | ●● | S | — | P2, P5 |
| UX-X4 | **Numbers made for thumbs**: `inputmode="numeric"` on every yen and quantity field; thousands separators while typing; steppers ≥ 44px | ●● | S | — | P10 |
| UX-X5 | **Accessibility pass**: contrast check of marigold on cream and on maroon (WCAG AA), visible focus rings, `aria-live` on totals and change | ●● | M | — | P10 |
| UX-X6 | **Weak Wi-Fi resilience**: a slim "Reconnecting…" bar instead of silent failure; actions retried once; the cart never lost | ●● | M | — | P-states (Offline) |
| UX-X7 | **Empty states that lead**: every empty list says what is missing and offers the next action ("No tables yet — Add table") | ● | S | — | P7 |
| UX-X8 | **Copy guide**: a short EN/JA voice guide (polite です/ます to guests, short labels to staff, no codes or jargon) applied to all new strings | ● | S | — | L1 |

---

## 11. Roadmap

Suggested order. It fits around the spec-alignment phases
and **never mixes with money work in the same change**.

| Wave | When | Proposals | Why first |
|---|---|---|---|
| **1 — Quick wins** | With or right after Phase 7 | UX-G1, G4, G5, G6, G7, K1, K2, K4, K7, K8, C2, C7, M3, X2 | No new data, no money rules, high daily value |
| **2 — Daily flow** | After Phase 4 (DV-19) | UX-C1, C3, C6, K6, M1, M6, X3, X4, X7 | The payment panel builds on DV-11 and DV-19 |
| **3 — Japanese and accessibility** | Alongside DV-16 | UX-X1, X5, X8, M8, M9 | The biggest staff barrier; one sweep |
| **4 — Guided setup and close** | After Phase 6 (DV-6) | UX-M2, M4, M5, K3, K5, X6, C5, C8, G8 | Builds on the day-end rules |
| **5 — Needs approval** | When approved | UX-G2, G3, G9, G10, C4, M7 | New data or a spec change |

---

## 12. How we measure success

Each wave is verified the project's usual way (EN and JA,
at 390, 768 and 1440, in a real browser). In addition, these
task measures are recorded before and after, with a
stopwatch and a tap count on the showcase data:

| Task | Who | Today (to measure) | Target |
|---|---|---|---|
| First order from QR scan to "Order received" (2 items, 1 option) | New guest | — | ≤ 60 s, ≤ 10 taps |
| Take a cash payment for a requested bill | Cashier | — | ≤ 3 taps after opening the tile |
| Notice a new kitchen ticket | Kitchen | Visual only | ≤ 10 s, by sound |
| Find today's failed print and reprint it | Any staff | — | ≤ 2 taps from Home |
| Close the day (X, count, Z) | Manager | — | ≤ 3 min, no help |
| Set up a printer and confirm it works | Owner | Not possible in the app | ≤ 2 min with test print |
| Japanese-only staff member completes their role's main task | Kitchen / service / cashier | Blocked by English | No English encountered |

A proposal is "done" when its measure meets the target, or
the gap is recorded with a reason.

---

## 13. Decisions requested

| # | Decision | Recommended |
|---|---|---|
| Q1 | Approve **Wave 1** (quick wins) for build after the spec-alignment Phase 7 | Yes |
| Q2 | **Allergen and dietary tags** (UX-G2): adds a data field and a legal-information responsibility (the shop must keep tags accurate) | Yes, with a "please confirm with staff" note on every item page |
| Q3 | **Call reasons** (UX-G3) | Yes: four fixed reasons |
| Q4 | **Typical wait** for takeout (UX-G9): a promise guests may hold the shop to | Show only as "usually about n min", never a fixed time |
| Q5 | **Language by browser** (UX-G10): changes the "Japanese by default" rule | Yes for guests; the toggle still wins and is remembered |
| Q6 | **Split evenly helper** (UX-C4): display aid only; each part is still a normal payment | Yes |
| Q7 | **Regenerate and print all QR** (UX-M7) | Yes, owner role only, with a typed confirmation of the branch name |

Approved items are written into the product spec and the
page specs first, then a workbook, and only then built
(spec §1.3).
