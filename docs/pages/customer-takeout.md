# Customer pages — Takeout (C-10 … C-14)

Part of the [page specification](README.md). Product rules:
spec §5.1, §5.3, §5.4.

> **First release (owner, 2026-12-26): takeout is switched off.** Every
> page below sits behind the branch's takeout switch (Settings → Shop →
> Takeout; S-27). While it is off, each takeout URL shows **"Takeout is not
> available" / 「テイクアウトは現在ご利用いただけません」** with the shop
> name, the language toggle and a "Back to top" button; posts are sent to it
> and create nothing. The homepage, C-04c and C-07 show no takeout link.
> The pages below return unchanged when the switch is turned on.

**Shared takeout chrome** (layout `customer/layouts/takeout.html`)

| Part | Content |
|---|---|
| Header | Shop name · "Takeout" (テイクアウト) · JA/EN toggle. First visit: the phone's language (README §1.7, UX-G10 🟤) |
| Tabs | Menu (メニュー) · Cart (カート) · Order status (注文状況) |
| Cart bar | Sticky at the bottom while the cart has lines, as on dine-in |
| Footer | Shop phone, address, hours, info links |
| Branch | The takeout branch: the default branch via `/takeout`, or the branch named by `/takeout/b/{code}` 🔵 (DV-5). It is kept in the phone session for every takeout page |

The **takeout tax rate** applies to every line: reduced
items at 8%, standard items at 10% (spec §5.4).

---

## C-10 Takeout menu — `/takeout` · `/takeout/b/{code}` 🔵

Template `takeout_menu.html`.

```
┌──────────── 390 ────────────┐
│ TIMuRu  Takeout   [JA|EN]   │
│ Menu  Cart  Order status    │
│ ┌ Your last order ────────┐ │ ← only if this phone ordered before
│ │ Pickup No. T-014 ¥2,300 │ │
│ │ [ Order again ]         │ │
│ └─────────────────────────┘ │
│ [ 🔍 Search the menu     ]  │
│ Curries · Naan · Drinks ▸   │
│ ── Curries ───────────────  │
│ ┌──────┐ Butter chicken     │
│ │ img  │ ¥1,200 ※           │ ← ※ = reduced rate (8%) when taken out
│ └──────┘        [ + Add ]   │
│▓ 2 items · ¥2,400 View cart ▓│
└─────────────────────────────┘
```

| Block | Rule |
|---|---|
| Notices | As on dine-in |
| Your last order | This phone's most recent takeout order today: its pickup number, total, and **Order again** |
| Search, chips, sections, cards | Same rules as C-05 (sold out, out of window, Choose options) |
| No "Call staff" | Takeout has no table |

| Action | Result | Refusal |
|---|---|---|
| + Add | Adds 1 to the phone's takeout cart. A line holds 20 at most: the toast says when fewer were added than asked | Unavailable: toast naming the item. Already 20 in the cart: says so, nothing added |
| Order again | Re-adds the last order's lines (re-checked), a cancelled order's too → C-12, which names the dishes left out | Nothing could be added: C-12 says so |

**States.** Empty menu: "The menu is being prepared."
Inactive branch code 🔵: a "Takeout is not available at
this shop right now" page with a link to C-01.

**Acceptance**

| ID | Check |
|---|---|
| C10-A1 | `/takeout/b/{code}` shows only that branch's menu (SA-5-01) |
| C10-A2 | `/takeout` shows the default branch (SA-5-03) |
| C10-A3 | The takeout cart is separate from any table cart on the same phone |
| C10-A4 🟤 | The tag icons, chip row, legend link and note behave as on C-05 (UX-G2, C05-A11…A13) |

---

## C-11 Takeout item — `/takeout/item/{id}`

Template `takeout_item.html`. Same as **C-06**: the same
fields, limits, errors and price rules. The only
difference is that the price note uses the takeout rate.

| ID | Check |
|---|---|
| C11-A1 | All C-06 checks pass on the takeout item page, including the Wave 5 tags and note (C06-A6 🟤) |

---

## C-12 Takeout cart & checkout — `/takeout/cart`

Template `takeout_cart.html` + `parts/takeout_cart_lines.html`.

```
┌──────────── 390 ────────────┐
│ Cart                        │
│ Butter chicken              │
│  Medium                     │
│  Unit price ¥1,250 [–] 2 [+] ¥2,500
│ ─────────────────────────── │
│ 8% items ¥2,500 (tax ¥185)  │
│ Total              ¥2,500   │
│ ── Checkout ─────────────── │
│ Name        [____________]  │
│ Phone number[____________]  │
│ Payment: at pickup          │
│ (cash or card at the counter)│
│ [      Place order       ]  │
└─────────────────────────────┘
```

**Fields**

| Field | Type | Rule | Error |
|---|---|---|---|
| Name | Text, ≤ 50 | Required, trimmed | "Please enter your name." |
| Phone number | Tel | 10 or 11 digits starting with 0, after removing hyphens, spaces, dots and brackets; full-width digits accepted; stored as half-width digits | "Please enter a phone number of 10 or 11 digits that starts with 0 (e.g. 090-1234-5678)." |

**Payment.** There is no choice: the page states that
payment is made at pickup, by cash or card at the counter.
The payment-method radio is removed (DV-18).

**Actions**

| Action | Result | Refusal |
|---|---|---|
| – / + | As C-07 | — |
| Place order | Placement transaction: pickup number assigned, tickets print → C-13 | Validation errors (the typed values are kept); unavailable or out-of-stock item (the whole order is refused, naming the item); empty cart; the total is no longer the one the page showed (CF-D3: nothing is placed, the new total is shown, the next press places it) |

**States.** Empty cart: "Your cart is empty." + View the
menu. The checkout block is hidden.

**Acceptance**

| ID | Check |
|---|---|
| C12-A1 | Phone `090-1234-5678` is stored as `09012345678`; `12345` is refused |
| C12-A2 | Double-tapping Place order creates one order and one pickup number |
| C12-A3 | No payment-method control is rendered; a crafted `payment_method=komoju` never creates an `awaiting_payment` order (SA-18-04) |
| C12-A4 | Tax rows show 8% for reduced items and 10% for standard items |

---

**Wave 4 🟠 (UX-G8, W4-R5, UQ4-10).** Name and phone are prefilled from this phone's storage, written only after a successful order (C-13), with a visible "Saved on this phone · Clear" control; never auto-submitted; nothing stored on the server. This replaces the earlier "session only" wording. Workbook W4-23…27.

## C-13 Takeout done — `/takeout/done`

Template `takeout_done.html`.

```
┌──────────── 390 ────────────┐
│ Order received              │
│ ┌─────────────────────────┐ │
│ │   Pickup No.            │ │
│ │      T-015              │ │ ← very large
│ └─────────────────────────┘ │
│ We'll call this number when │
│ your order is ready. Please │
│ give the number at pickup.  │
│ Butter chicken ×2   ¥2,500  │
│ Total               ¥2,500  │
│ Pay at the counter on pickup│
│ You can check progress on   │
│ the Order status page.      │
└─────────────────────────────┘
```

| Rule | Detail |
|---|---|
| Content | The order this phone just placed: pickup number, lines, total, and, while it is unpaid, a pay-at-pickup reminder (cash or card) |
| Reload | Shows the same order (it is kept in the phone session) |
| Language switch | The same page with the same number |
| No order in session | Redirect to C-10 |

| ID | Check |
|---|---|
| C13-A1 | The pickup number matches the ticket and the board |
| C13-A2 | The link goes to C-14 with the pickup number prefilled |

**Typical wait 🟤 (UX-G9, Wave 5).** Under the pickup
number, while the order is not ready:

| Element | EN | JA |
|---|---|---|
| Wait line | Usually ready in about {n} min | 通常 約{n}分でご用意できます |
| Small print | This is a guide based on recent orders. | 最近のご注文からの目安です。 |

| Rule | Detail |
|---|---|
| N | Per branch, from the last 7 days' completed takeout orders: placement → first Ready. Cancelled and voided orders excluded. Shown once ≥ 10 orders completed; the median, rounded to the nearest 5 min, minimum 5; drink-only orders count (UQ5-1) |
| Hidden | Below the threshold, and once the order is Ready, Picked up or Cancelled. Never a clock time ("by 18:40") |
| Freshness | Worked out at most once every 5 minutes per branch (cached); a page shows the value current when it rendered |

| ID | Check |
|---|---|
| C13-A3 🟤 | With 10 completed takeout orders in the last 7 days whose prep times have a median of 13 min, the page reads "Usually ready in about 15 min" |
| C13-A4 🟤 | With 9, no wait line is shown, and no gap is left |

---

## C-14 Takeout status — `/takeout/status`

Template `takeout_status.html` + `parts/status_result.html`.
Refreshes every 30 s after a successful lookup.

```
┌──────────── 390 ────────────┐
│ Order status                │
│ Pickup No.  [ T-015      ]  │
│ Phone number[ 090…       ]  │
│ [      Check status      ]  │
│ ─────────────────────────── │
│ Pickup No. T-015            │
│ Status   Ready for pickup   │
│ Total    ¥2,500             │
│ [ Order again ]             │
│ Today's orders (same phone) │
│  T-009  Picked up  ¥1,100   │
└─────────────────────────────┘
```

**Fields.** Pickup number (text, required). Phone number
(tel, same rule as C-12).

**Typical wait 🟤 (UX-G9).** The result block shows the
C-13 wait line while the looked-up order is Received or
Cooking; it disappears when the order becomes Ready (the
G7 card replaces it).

**Status words** (customer set, spec §6.2): Received
(注文受付) · Cooking (調理中) · Ready for pickup
(できあがりました) · Picked up (受取済み) · Cancelled
(キャンセル).

| Action | Result | Refusal |
|---|---|---|
| Check status | Shows the order, and today's other orders for the phone | A wrong phone number or an unknown number gives the same message: "No order found. Please check your pickup number and phone number." Nothing reveals whether the number exists. A phone number that cannot be one is refused with the rule of C-12, without counting as a try |
| Order again | Re-adds the lines, a cancelled order's too → C-12, which names the dishes left out | Nothing could be added: C-12 says so |
| Language switch | The same result in the other language, without a second lookup. Any other visit starts with an empty result | — |

**Ready state 🔵 (UX-G7, Wave 1).** When the order shown is
`ready`, the result block becomes a marigold card so the
guest can see it from across the room:

```
┌──────────── 390 ────────────┐
│┏━━━━━━━━━━━━━━━━━━━━━━━━━━━┓│ ← --gold background, --ink text
│┃  Ready for pickup         ┃│ ← ≥ 32px
│┃  T-015                    ┃│ ← ≥ 40px
│┃  Please show this pickup  ┃│
│┃  number at the counter.   ┃│
│┃  Total ¥2,500             ┃│
│┗━━━━━━━━━━━━━━━━━━━━━━━━━━━┛│
│ [ Order again ]             │
└─────────────────────────────┘
```

| Element | EN | JA |
|---|---|---|
| Status (existing customer word) | Ready for pickup | できあがりました |
| Pickup number | T-015 | (same) |
| Guidance | Please show this pickup number at the counter. | カウンターでこの受け取り番号をお見せください。 |

| Rule | Detail |
|---|---|
| When the card shows | Whenever the looked-up order is `ready`, on the first lookup or after a refresh |
| Vibration | Only on the **change** to ready while the page is open: a refresh shows `ready` after an earlier view of the same order showed another status. Pattern 200 ms on, 100 ms off, 200 ms on, once per order (remembered for the browser session). Where the browser has no vibration (e.g. iPhone Safari), the card alone signals |
| Not ready | Received / Cooking keep today's plain result block |
| Picked up / Cancelled | Plain block; no vibration |
| Contrast | `--ink` on `--gold` (about 8:1) |

| ID | Check |
|---|---|
| C14-A1 | The right number with the wrong phone gives the not-found message |
| C14-A2 | Ready appears within 30 s of staff marking it ready |
| C14-A3 | Lookups are limited to the takeout branch and the current business date (SA-5-04) |
| C14-A4 🔵 | A ready order shows the marigold card with the pickup number and guidance in EN and JA (UW1-16, UW1-17) |
| C14-A5 🔵 | Cooking → Ready while the page is open: the card appears within 30 s and one vibration is requested; a reload of a ready order requests none (UW1-18, UW1-19) |
