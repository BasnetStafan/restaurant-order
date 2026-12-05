# Customer pages — Dine-in (C-03 … C-09)

Part of the [page specification](README.md). Product rules:
spec §5.1, §5.2, §5.4, §6.1.

**Shared dine-in chrome** (layout `customer/layouts/dinein.html`)

| Part | Content |
|---|---|
| Header | Shop name · "Table {label}" (テーブル {label}) · JA/EN toggle |
| Tabs | Menu (メニュー) · Orders (注文履歴) · Bill (お会計) |
| Cart bar | Sticky at the bottom while the cart has lines: "{n} items · ¥{total} · View cart". Hidden at 0 |
| Footer | Shop phone, address, hours, info-page links (each only if set) |
| Call staff | A button on Menu, Item and Orders. Once pressed, it shows "Staff has been called" (呼び出し中) until a staff member resolves the call |

---

## C-03 Table entry — `/t/{token}`

| | |
|---|---|
| Access | Anyone holding the QR link |
| Template | none (redirect), or C-04 |

**Behaviour**

| Case | Result |
|---|---|
| Token hash matches an active table in an active branch | Phone session bound to the table's live session (opened if none) → redirect to `/menu` |
| Unknown token, regenerated token, inactive table or inactive branch | Render C-04. No session is created and the reason is not revealed |
| Phone already bound to another table | Rebound to the new table (the last scan wins) |
| Token regenerated while a phone is bound | The phone is evicted at its next request and shown C-04 |

**Acceptance**

| ID | Check |
|---|---|
| C03-A1 | Two phones scanning one table join the same session and see the same cart |
| C03-A2 | After a token is regenerated, the old link shows C-04 |
| C03-A3 | The raw token never appears in logs or HTML after the redirect |

---

## C-04 Table unavailable

Template `table_error.html`.

```
┌──────────── 390 ────────────┐
│ TIMuRu                      │
│                             │
│  Notice / ご案内            │
│  This table's QR code can't │
│  be used right now. Please  │
│  ask our staff.             │
│                             │
│  [ Order takeout ]          │
│  Back to top                │
└─────────────────────────────┘
```

| Action | Result |
|---|---|
| Order takeout | C-10 |
| Back to top | C-01 |

---

## C-05 Menu — `/menu`

Template `menu.html` with `parts/menu_card.html`.

**Purpose.** Guests browse the menu and add items to the
table's shared cart.

```
┌──────────── 390 ────────────┐      ┌──────────────── 1440 ────────────────┐
│ TIMuRu  Table 5    [JA|EN]  │      │        TIMuRu · Table 5     [JA|EN]  │
│ Menu  Orders  Bill          │      │        Menu   Orders   Bill          │
│ ┌ Notice ────────────────┐  │      │  ┌───────── max 720 ──────────┐      │
│ │ Lunch sets until 15:00 │  │      │  │ (same column as phone,     │      │
│ └────────────────────────┘  │      │  │  2-up cards)               │      │
│ [ 🔍 Search the menu     ]  │      │  └────────────────────────────┘      │
│ Curries · Naan · Tandoori ▸ │ ← category chips (scroll)
│ Recently ordered  ▸ ▸ ▸     │
│ Popular now       ▸ ▸ ▸     │
│ ── Curries ───────────────  │
│ ┌──────┐ Butter chicken     │
│ │ img  │ ¥1,200  人気       │
│ └──────┘        [ + Add ]   │
│ ┌──────┐ Keema     Sold out │
│ └──────┘   (greyed)         │
│ ...                         │
│ [ Call staff ]              │
│▓ 3 items · ¥3,400  View cart▓│
└─────────────────────────────┘
```

**Content (in order)**

| Block | Source / rule |
|---|---|
| Flash | The result of the last action (e.g. "Added to cart") |
| Notices | Published notices (JA/EN), newest first |
| Search | Filters cards on the page by name (JA and EN), with no request to the server; "No matching items" when nothing matches |
| Category chips | One per top-level category; tapping scrolls to its section |
| Recently ordered | Shown only if this session has ordered: items from earlier rounds, linked to C-06 |
| Popular now | Shown only when at least 2 highlight-flagged items exist: popular items first, then recommended |
| Sections | Category → its items → subcategory headings with their items |
| Call staff | The call block |

**Menu card**

| Element | Rule |
|---|---|
| Image | Thumbnail, or the no-image placeholder |
| Name | In the session language, falling back to Japanese |
| Price | `¥1,200` tax-inclusive |
| Badge | 人気 / おすすめ (EN: Popular / Recommended) |
| Button | **+ Add** (adds 1) when the item has no required options; **Choose options** (opens C-06) when it has |
| Sold out | Greyed, with a "Sold out" (売り切れ) label and no button |
| Out of window | Greyed, with a "Not available now" (時間外) label and no button. Sold out outranks this |

**Actions**

| Action | Result | Refusal |
|---|---|---|
| + Add | One unit is added to the shared cart. The cart bar updates (partial update) and a toast shows "Added" | Sold out, out of window or out of stock: toast "「name」 is not available now", and nothing is added |
| Add while the bill is frozen | — | Toast: the bill has been requested and staff can reopen it |
| Call staff | A staff call is created and the button changes to "Staff has been called" | A call already open: no duplicate |

**States**

| State | Display |
|---|---|
| Empty menu | "The menu is being prepared." |
| Bill frozen | A banner at the top: "You have requested the bill. Please ask staff to add more." Add buttons are hidden |

**Acceptance**

| ID | Check |
|---|---|
| C05-A1 | A sold-out item shows the label and cannot be added (S-04 in `test_stock`) |
| C05-A2 | An item outside its window shows "Not available now" |
| C05-A3 | An item with required options shows "Choose options" instead of "+ Add" |
| C05-A4 | In EN mode, an item with no English name shows its Japanese name |
| C05-A5 | Search "naan" in EN and "ナン" in JA both find Garlic naan |
| C05-A6 | With the bill frozen, no add control is shown, and a crafted add post is refused |

**Deviations**

| ID | Today |
|---|---|
| PD-1 | The menu shows no frozen banner and keeps its add buttons while the bill is frozen; the add is refused only after the tap. The cart page already handles the frozen state |

---

## C-06 Item — `/item/{id}`

Template `item.html`. It opens as a bottom sheet from the
menu (phone) or a centred modal (desktop), and also works
as a full page.

```
┌──────────── 390 ────────────┐
│ ← Back to menu              │
│ ┌─────────────────────────┐ │
│ │        photo            │ │
│ └─────────────────────────┘ │
│ Butter chicken      人気    │
│ ¥1,200 (tax incl.)          │
│ Rich tomato and butter …    │
│ ── Spice level (required) ─ │
│ ( ) Mild  (•) Medium  ( ) Hot +¥50
│ ── Extras (up to 2) ──────  │
│ [ ] Extra naan +¥300        │
│ [ ] Cheese     +¥150        │
│ Quantity   [ – ]  1  [ + ]  │
│ Note (allergies, etc.)      │
│ [______________________]    │
│ [     Add to cart ¥1,250  ] │
└─────────────────────────────┘
```

**Fields**

| Field | Type | Rule | Error |
|---|---|---|---|
| Single group | Radio | Required → exactly one; optional → a "None" choice is offered | "Please choose {group}." |
| Multi group | Checkboxes | Between min and max picks; the hint shows "Choose up to 2" or "Choose 1–3" | "Choose up to {max} for {group}." |
| Quantity | Stepper, 1–20 | – is disabled at 1, + at 20 | "Quantity must be between 1 and 20." |
| Note | Text, ≤ 200 characters | Optional | "Please keep the note within 200 characters." |

**Price rules.** Option deltas are shown as `+¥50` or
`−¥100`. The button total = (price + deltas, floored at
¥0) × quantity, and updates live.

**Actions**

| Action | Result | Refusal |
|---|---|---|
| Add to cart | The line is added (lines with identical options and note merge) → back to the menu with a toast | Unavailable or out of stock → the error shown in place, with the choices kept |

**Acceptance**

| ID | Check |
|---|---|
| C06-A1 | Submitting without a required choice keeps the page open with the error |
| C06-A2 | A multi group refuses more than max picks |
| C06-A3 | A negative delta never takes the unit price below ¥0 |
| C06-A4 | The total on the button equals the cart line total after adding |

---

## C-07 Cart — `/cart`

Template `cart.html` + `parts/cart_lines.html`.

```
┌──────────── 390 ────────────┐
│ Cart                        │
│ Butter chicken              │
│  Medium · Note: no nuts     │
│  ¥1,250 each  [–] 2 [+]  ¥2,500
│ Mango lassi                 │
│  ¥500 each    [–] 1 [+]    ¥500
│ ─────────────────────────── │
│ 10% items ¥3,000 (tax ¥272) │
│ Total              ¥3,000   │
│ [       Place order       ] │
│ Back to menu                │
└─────────────────────────────┘
```

**Content.** Lines (name, options, note, unit price,
stepper, line total) · the tax rows per rate (spec §5.4:
dine-in lines are all 10% after DV-2) · total · Place order.

**Actions**

| Action | Result | Refusal |
|---|---|---|
| – / + | Quantity changes (partial update); at 0 the line is removed | + at 20 is disabled |
| Place order | Runs the O1 transaction → C-08 with an "Order received" banner showing the order number. Tickets print | Bill frozen; an item became unavailable (the whole order is refused, naming the item); out of stock; empty cart |

The cart is **shared**: a change made on one phone shows on
the others at their next refresh or action. Placing the
order clears the cart for everyone at the table.

**States**

| State | Display |
|---|---|
| Empty | "Your cart is empty." (カートは空です。) + Back to menu |
| Frozen | Lines are read-only; no Place order button; the frozen banner is shown |

**Acceptance**

| ID | Check |
|---|---|
| C07-A1 | Double-tapping Place order creates exactly one order |
| C07-A2 | When an item sells out between cart and placement, no order is created and the error names it |
| C07-A3 | Tax rows match the C-09 bill for the same lines |

---

## C-08 Orders — `/orders`

Template `orders.html` + `parts/orders_rounds.html`. It
refreshes every 30 s.

```
┌──────────── 390 ────────────┐
│ ✓ Order received · No. 1042 │ ← only after placing
│ Your orders                 │
│ Order No. 1042              │
│  ● Received ─ ● Cooking ─ ○ Served
│  Butter chicken ×2  ¥2,500  │
│  Mango lassi ×1       ¥500  │
│  Total              ¥3,000  │
│  [ Order again ]            │
│ Order No. 1038 … Served     │
│ [ Call staff ]              │
└─────────────────────────────┘
```

| Block | Rule |
|---|---|
| Placed banner | Shown once, after a placement: "Order received" (ご注文を受け付けました) + the number |
| Rounds | Newest first. Each shows the order number, a status timeline Received → Cooking → Served (注文受付 → 調理中 → 提供済み), the lines and the total. A cancelled or voided round shows "Cancelled" (キャンセル) and no timeline |
| Order again | Re-adds the round's lines to the cart (re-checked). Unavailable lines are skipped, with the notice "Some items can't be ordered right now." Hidden for rounds containing only custom lines |

Empty state: "No orders yet." + Back to menu.

**Acceptance**

| ID | Check |
|---|---|
| C08-A1 | A status change by staff appears within 30 s without a reload |
| C08-A2 | Order again skips a sold-out item and shows the notice |
| C08-A3 | Status words match the customer set in spec §6.2 (DV-7) |

---

## C-09 Bill — `/bill`

Template `bill.html` + `parts/bill_body.html`. It refreshes
every 30 s.

**States of the page**

| Session state | What the guest sees |
|---|---|
| `open`, no orders | "No orders yet." |
| `open` | Running itemised bill, the freeze note, and **Request the bill** |
| `bill_requested` | The frozen bill and a **Pay at the register** button; after tapping it, "Please pay at the register" with the amount |
| Payments recorded | Each payment listed (method, amount) and the **Remaining** amount |
| Fully paid / closed | "Thank you — your bill is fully paid." |

```
┌──────────── 390 ────────────┐      after Request the bill:
│ Bill                        │      ┌────────────────────────────┐
│ Order No. 1038 (Served)     │      │ Bill  (frozen)             │
│  Butter chicken ×2  ¥2,500  │      │ … lines …                  │
│ Order No. 1042 (Cooking)    │      │ Bill discount (10%) −¥300  │
│  Lassi ×1             ¥500  │      │ 10% items ¥2,700 (tax ¥245)│
│ ─────────────────────────── │      │ Total            ¥2,700    │
│ 10% items ¥3,000 (tax ¥272) │      │ Paid  Cash        ¥1,000   │
│ Total              ¥3,000   │      │ Remaining         ¥1,700   │
│ Once you request the bill,  │      │ [  Pay at the register  ]  │
│ no more items can be added. │      └────────────────────────────┘
│ [   Request the bill    ]   │
└─────────────────────────────┘
```

**Actions**

| Action | Permission / state | Result | Refusal |
|---|---|---|---|
| Request the bill | Session `open` with ≥ 1 order | Session frozen (M6); the page shows the frozen bill | No orders; already frozen (idempotent) |
| Pay at the register | `bill_requested` | The intent is recorded once, with the balance at that moment; staff see "Paying at register" (S-11). The page shows "Please pay at the register · ¥{remaining}" | Already recorded (idempotent) |

The bill shows item discounts per line, the bill discount
with its label, and the tax per rate after the discount
(spec §8.3). It is the same calculation as the receipt.

**Removed (DV-18).** The pay-by-phone amount box and button,
and the split note, are removed. The note on the register
intent no longer offers paying by phone.

**Acceptance**

| ID | Check |
|---|---|
| C09-A1 | After Request the bill, new adds from any phone and from the register are refused |
| C09-A2 | Staff unlock → the page returns to `open` within 30 s |
| C09-A3 | The bill total and tax rows equal the printed receipt to the yen |
| C09-A4 | No online payment control is rendered (SA-18-01) |
| C09-A5 | A payment recorded by staff appears with the remaining balance within 30 s; full payment shows the thank-you state |
