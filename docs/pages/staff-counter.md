# Staff pages — Counter entry (S-08 … S-10)

Part of the [page specification](README.md). Product rules:
spec §5.4, §7.6, §8.2, §8.3.

> **First release (owner, 2026-12-26): takeout is switched off.** While the
> branch's takeout switch is off (S-27), the Takeout mode button is hidden.
> `?mode=takeout`, every post with `mode=takeout`, the receipts page, hold
> and draft delete show (or redirect to) "Takeout is switched off for this
> branch", with links to dine-in counter entry and shop settings. Dine-in
> counter entry is unchanged.

The register uses the **same ordering pipeline as the
phone**: the same carts, availability, stock, placement
transaction and tickets. Permission for all three pages:
`order_update`.

---

## S-08 Counter entry — `/admin/counter-entry?mode=dine_in|takeout`

Template `counter_entry.html` + `parts/slip.html` +
`parts/pos_actionbar.html` + `parts/held_strip.html`.

**Purpose.** A cashier keys in an order for a guest who
orders in person or by phone.

```
1440
┌────────┬─────────────────────────────────────────────┬──────────────────────────┐
│sidebar │ ‹ Home  Order entry  [Dine-in|Takeout]       │ Slip  [Order list|Info]  │
│        │ Table [ 🔍 Table 5        ▾] [Open register] │ Table 5 · In charge Sato │
│        │ Session: open                                │ ☐ Butter chicken  Medium │
│        │ [Tile|List]  [ 🔍 Search ]                   │    ¥1,250  [–] 2 [+]     │
│        │ Curries · Naan · Drinks · …                  │    Discount ▸ Eat-in|Takeout
│        │ ┌──────┐┌──────┐┌──────┐┌──────┐             │ ☐ Beer          ¥660 ×1  │
│        │ │Butter││Keema ││Dal   ││Sold  │             │ ─────────────────────── │
│        │ │¥1,200││¥1,100││¥950  ││out   │             │ 10%  ¥3,160 (tax ¥287)   │
│        │ └──────┘└──────┘└──────┘└──────┘             │ Total          ¥3,160    │
│        │ [+ Custom item]                              │ [Delete selected]        │
│        │                                              │ [Delete slip] [Place order]│
│        │   (takeout: [Hold] [Pay at pickup] [Pay now ▸]) │                          │
└────────┴─────────────────────────────────────────────┴──────────────────────────┘
390: product grid on top; the slip is a bottom sheet with the total and the
primary button always visible ("2 lines · ¥3,160 ▲").
```

### Modes

| Mode | Setup | The cart is | Place order does |
|---|---|---|---|
| Dine-in | Choose a table (combobox) → **Open register** | The table session's shared cart (the same one the guests' phones use) | Places a round on the table session → tickets print → "Order #{id} placed." The slip clears and stays on the table |
| Dine-in 🔒 | (KR-1 decision, spec §15.4.) Unchanged: counter entry opens the table session when none is open and needs no phone right. Counter rounds show "Staff entry", never a phone number | — | — |
| Takeout | Starts at once with a new draft receipt | A register draft | Asks for the name and phone, then **Pay at pickup** (placed unpaid) or **Pay now** (tender panel → payment and placement in one step, receipt prints) (DV-19) → "Takeout order #{id} placed — pickup number T-0nn." A new empty draft starts |

### Product area

| Element | Rule |
|---|---|
| Tile / List toggle | Tiles (default, colour per category) or a compact list. Remembered per device 🔵 (today it resets to Tile on every load) |
| Names | Categories, dishes, option groups and values read in the staff account's language; a name with no English form shows its Japanese one. Display only: the stored order and every printed slip are unchanged. Custom items stay as typed |
| Search | Filters by Japanese or English name, code or barcode as you type, in either language (a barcode scanner typing into this box works) |
| Category chips | Japanese account: short name, or the name if none is set. English account: the English name |
| Item tile | Name, price. Sold out or inactive: greyed, "Unavailable now". Out of window: greyed |
| Tap an item | No options → adds 1. Has options → the item sheet (S-09) |
| + Custom item | Name (required, ≤ 50), price incl. tax (≥ 0), tax class (Standard / Reduced-eligible) → adds a custom line |

### Slip (right panel / bottom sheet)

| Element | Rule |
|---|---|
| Header | Table label or draft label · "In charge: {staff}" · tabs **Order list** / **Receipt info** |
| Line | Checkbox (for Delete selected) · name, options, note · unit price · stepper (1–20) · line total |
| Line discount | Yen or % with **Set discount** / **No discount**; the line shows "−¥{n}" (spec §8.2). `1,000`, `10%` and full-width digits are read; anything unreadable is refused under the field, which keeps what was typed |
| Line mode | **Eat-in / Takeout** toggle per line; the rate shown follows spec §5.4. New lines take the default for the mode: a table → Eat-in, takeout → Takeout (DV-2). The "As registered" choice is removed |
| Bill discount (takeout) | Yen off / % off + label · **No bill discount** (spec §8.3). While it is typed, "After the discount" and To collect follow it, worked out by the server as the order will be recorded |
| Totals | Tax per rate after discounts · Total |
| Receipt info tab | Mode, table/session or draft, opened time, staff in charge, line count |

### Actions

| Action | Result | Refusal |
|---|---|---|
| – / + / Remove | Line updated (partial update) | — |
| Delete selected | Removes the ticked lines (confirm sheet, UX-X2) | Nothing ticked |
| Delete slip | Discards the whole cart or draft (confirm sheet, UX-X2) | — |
| Hold (takeout) | Saves the draft with an optional label → a new empty draft | **Empty draft: refused** (DV-10). From Wave 1 the button is shown **disabled** on an empty takeout slip, with the reason beside it (UX-C7, below) |
| Place order (dine-in) | See Modes | Bill frozen: "Ordering is closed while the bill is frozen. Unlock the bill on the Billing screen to enter more orders."; unavailable item; out of stock |
| Pay at pickup (takeout) | Name (≤ 50) and phone (10–11 digits) required → placed unpaid | Validation errors keep everything typed and mark the field to correct |
| Pay now (takeout) 🔵 | Same fields → tender panel: Cash (tendered, change; quick keys add) or Card → **Record payment & place**: the placement and the full payment in one transaction; tickets, receipt and (cash) drawer kick | Tendered below the total; an unavailable item; a To collect that is no longer the amount to be recorded, naming the new one (no order and no payment) |
| Billing link (dine-in) | → S-12 for this table's session | — |

**Button wording and Hold 🔵 (UX-C7, Wave 1).** The wording
half is done: the takeout pair reads **Pay at pickup** /
**Pay now** (DV-19) and the action-bar button reads **Place
order** (Phase 7). What remains:

| State | Hold button | Reason text (under the action bar, linked by `aria-describedby`) |
|---|---|---|
| Takeout, empty slip | Shown, `disabled` | EN "Add an item to hold this receipt." / JA 「商品を追加すると保留できます。」 |
| Takeout, ≥ 1 line | Enabled (as today) | — |
| Dine-in | Not shown (as today: Hold is takeout only) | — |

Delete slip stays hidden on an empty slip (there is nothing
to delete). The server refusal (DV-10) stays as the backstop.

**Change card 🔵 (UX-C2, Wave 1).** A cash **Pay now** shows the
change card (README §1.4) after the placement and payment
succeed. The inline notice "Paid {} · change {}" stays
below it.

**Held strip.** On takeout, a strip lists held receipts
(label, lines, age) with **Recall**; the current one is
highlighted. "Receipts ({n})" links to S-10.

**Acceptance**

| ID | Check |
|---|---|
| S08-A1 | An item added for Table 5 appears in the cart on a guest phone at Table 5 |
| S08-A2 | With the Table 5 bill frozen, Place order is refused with the frozen message |
| S08-A3 | A reduced item on a table line is 10%; toggled to Takeout, 8% (SA-2-05) |
| S08-A4 | A custom item with class Reduced on a takeout draft is 8% (SA-2-07) |
| S08-A5 | Hold on an empty draft is refused (SA-10-01) |
| S08-A6 | The order is stamped with the staff member and shows "Staff entry" on S-05 |
| S08-A7 | A Cashier without `order_update` gets the forbidden page |
| S08-A8 | Pay now with cash ¥3,000 on ¥2,500 records one payment, shows change ¥500 and prints the receipt (SA-19-01) |
| S08-A9 | Pay now when an item sold out in between records no order and no payment (SA-19-03) |
| S08-A10 🔵 | On an empty takeout slip, Hold is rendered disabled with the reason, in EN and JA; with a line it is enabled (UW1-49, UW1-50) |
| S08-A11 🔵 | Pay now with cash ¥3,000 on ¥2,500 shows the change card with ¥500 (UW1-46) |
| S08-A12 🔵 | Delete slip and Delete selected ask through the confirm sheet; Go back changes nothing (UW1-62) |

**Wave 2 additions 🟢 (UX-C1, UX-C6, UX-X4)**

| Item | Rule | EN | JA |
|---|---|---|---|
| Pay now panel (UX-C1) | Choosing **Pay now** opens the payment panel (README §1.5) in the slip, To collect = the slip total less the bill discount. On a phone or tablet the main button stays in the bar while the slip is open; with Pay now chosen it reads **Record payment & place** and waits for enough cash. The panel's Record button is the existing **Record payment & place** submit; the change card follows a cash payment as today | | |
| Popular today (UX-C6) | A row of up to **8 large tiles** above the category chips: the items sold most today at this branch (quantity, business date, all channels, cancelled and voided orders excluded), most first, ties by name. Only items the register could add now appear (active, not sold out, in their availability window). The row is hidden when nothing has sold today, and while the search box has text. A tile behaves exactly like the item's own tile (options → S-09) | Popular today | 本日の人気 |
| Number fields (UX-X4) | The stepper's ± are ≥ 44px with names; the discount value, tendered and custom-item price fields are numeric text fields | Increase quantity / Decrease quantity | 数量を増やす / 数量を減らす |
| Empty slip (UX-X7) | "No items yet — tap a product to add it" | No items yet — tap a product to add it | まだ商品がありません — 商品をタップして追加 |

| ID | Check |
|---|---|
| S08-A13 🟢 | After two Butter chicken and one Beer are sold today, Popular today shows Butter chicken first, then Beer; a sold-out item never shows; the row is hidden on a branch with no sales today |
| S08-A14 🟢 | Pay now opens the panel with To collect = the slip total; Cash 3000 on ¥2,500 → change ¥500 → Record payment & place records the payment as before (SA-19-01 kept) |

**Deviations**

| ID | Today |
|---|---|
| PD-8 | The takeout button says "Proceed to payment", but it places the order unpaid and returns to the register. Replaced by the Pay at pickup / Pay now pair (DV-19) |
| PD-9 | Every label on the page is hard-coded English (DV-16) |
| PD-10 | The tax control offers "As registered" and custom items take a bare 8/10 rate (DV-2). **Fixed 2026-12-06 with DV-2, awaiting review**: the reset reads "Order default" (注文の既定) and custom items take a tax class |
| PD-11 | Held receipts has no Delete action; staff must recall a draft and use Delete slip |

---

**Wave 4 🟠.**
- **Undo (UX-C8, W4-R3, UQ4-9).** Remove and Delete selected act at once and show "Removed n lines · Undo" for 5 s; Undo restores the exact lines; the server refuses it after the window or once the cart is placed or closed. Workbook W4-11…16.
- **Keys and scanner (UX-C5, W4-R4, UQ4-8).** `/` search, ↓/↑ highlight, Enter acts as a tap, a scanned barcode acts on its tile; unknown → "No item with barcode {code}", stays in search; sold-out → never added; F9 presses the slip's main button. Counter entry only. Workbook W4-17…22.

## S-09 Counter item sheet — `/admin/counter-entry/item/{id}`

Template `parts/item_sheet.html` (sheet) or
`counter_entry_item.html` (full page fallback).

Same fields and rules as the customer item page **C-06**
(option groups, quantity 1–20, note ≤ 200), plus:

| Element | Rule |
|---|---|
| Labels | "Required" / "Optional" on each group |
| Already on slip | "{n} already on the slip" when the same item is in the cart |
| Add | Adds to the current slip and closes the sheet; the slip updates |
| Unavailable | Greyed with "Unavailable now (sold out or inactive)"; no Add |

| ID | Check |
|---|---|
| S09-A1 | Required groups are enforced exactly as on C-06 |
| S09-A2 | Adding the same item with the same options twice merges the lines |

---

## S-10 Held receipts — `/admin/counter-entry/drafts`

Template `drafts.html`.

```
┌──────────────── 1440 ───────────────────────────────┐
│ Held receipts                                        │
│ Receipt      Lines  Total    Created by  Age         │
│ Window seat    3   ¥2,860   Sato        12 min [Recall] [Delete] │
│ Phone order    1   ¥1,200   Ito          3 min [Recall] [Delete] │
└──────────────────────────────────────────────────────┘
390: one card per receipt.
```

| Action | Result |
|---|---|
| Recall | Opens S-08 in takeout mode on that draft. Any `order_update` holder may recall any draft |
| Delete 🔵 | Discards the draft (confirm). Today a draft can only be discarded after recalling it (PD-11) |

Empty: "No held receipts." Drafts older than the business
date and empty drafts are removed at rollover (DV-6).

| ID | Check |
|---|---|
| S10-A1 | A draft held by Sato can be recalled by Ito |
| S10-A2 | No empty drafts are listed (DV-10) |
