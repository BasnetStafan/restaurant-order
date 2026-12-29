# Customer pages — Dine-in (C-03 … C-09)

Part of the [page specification](README.md). Product rules:
spec §5.1, §5.2, §5.4, §6.1.

**Shared dine-in chrome** (layout `customer/layouts/dinein.html`)

| Part | Content |
|---|---|
| Header | Shop name · "Table {label}" (テーブル {label}) · JA/EN toggle. First visit: the phone's language (README §1.7 G-L1…G-L4, UX-G10 🟤) |
| Tabs | Menu (メニュー) · Orders (注文履歴) · Bill (お会計) |
| Cart bar | Sticky at the bottom while the cart has lines: "{n} items · ¥{total} · View cart". Hidden at 0 |
| Footer | Shop phone, address, hours, info-page links (each only if set) |
| Call staff | A button on Menu, Item and Orders. Once pressed, it shows "Staff has been called" (呼び出し中) until a staff member resolves the call; the page asks every 15 s (`GET /call-staff`, read-only), so the line and the used reasons clear by themselves. From Wave 5 🟤 the button opens the **reason sheet** (UX-G3, below) |

**Call staff with a reason 🟤 (UX-G3, Wave 5).**

```
┌──────────── 390 ────────────┐
│ ┌ What do you need? ──────┐ │ ← bottom sheet; centred modal ≥ 768
│ │ [ 💧 Water            ] │ │ ← four buttons, ≥ 56px, full width
│ │ [ 🍴 Cutlery          ] │ │
│ │ [ ? Question          ] │ │
│ │ [ … Other             ] │ │
│ │            [ Cancel ]   │ │
│ └─────────────────────────┘ │
└─────────────────────────────┘
```

| Element | Rule | EN | JA |
|---|---|---|---|
| Sheet title | `role="dialog"`, focus moves to the first button, Esc and Cancel close it | What do you need? | ご用件をお選びください |
| Reasons | Exactly four, fixed order; one tap sends the call with that reason (`reason` = `water`, `cutlery`, `question` or `other`). No free-text field | Water · Cutlery · Question · Other | お水 · カトラリー · 質問 · その他 |
| Sent | The block shows "Staff has been called" with the reason; the toast confirms | Staff has been called ({reason}) | スタッフを呼び出しました（{reason}） |
| Call already open | The sheet still opens; reasons already sent show as ticked; another reason is added to the open call and staff are alerted again (UQ5-5) | | |
| Without JavaScript | The four reasons are plain submit buttons in a form under the call button | | |
| Server | A reason outside the four codes → 400; a missing reason (an old cached page) is stored as `other` | | |

| ID | Check |
|---|---|
| CALL-A1 🟤 | Tap Call staff → Water: the service view and the board show the call with "Water" / 「お水」 in the staff member's language |
| CALL-A2 🟤 | A crafted `reason=beer` is refused (400) and creates no call |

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
| Phone already bound to another table | Rebound to the new table (the last scan wins). The phone still counts as one of its first visit's phones: back at the first table it keeps its number while that visit is open, and gets C-04c in another party's visit once it is paid (TA-19, TA-20) |
| Token regenerated, table deactivated or phones reset while a phone is bound | The phone is evicted at its next request and sent to C-04b "scan again" |

**Built 🔒 (KR-1 decision, spec §15.4; approved 2026-12-12, built 2026-12-26).** C-03 changes as follows:

| Case | Result |
|---|---|
| Table **free** (no open session) | As today: the scan opens the session and the phone joins as Phone 1 → `/menu` (TA-1) |
| Session open, phone **already joined** | → `/menu` as today |
| Session open, any **other** phone | Joins as Phone n at once → `/menu` (TA-1): no code, no staff |
| Phone whose **visit to this table was billed today**, table free | Opens a new visit with its own bill → `/menu` (TA-13, owner 2026-12-28) |
| The same, while its own party's new visit is open | Joins it → `/menu` (TA-14; not through a visit a new phone also joined, TA-18) |
| The same, while **another party** is ordering | Not joined → **C-04c "Your visit has ended"** (below), recorded as a refused join (TA-4) |
| Phone that staff removed from a visit today | → C-04c for the rest of the business date (TA-16) |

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

### C-04b Please scan the QR code again (`/scan-again`)

Shown to a phone without a table: it never scanned, or staff
reset the phones, made the QR code anew or took the table out
of use. Every action of such a phone lands here as a full page,
also when the page sent it in the background.

| Element | EN | JA |
|---|---|---|
| Title | Please scan the QR code again | QRコードをもう一度読み取ってください |
| Actions | Order takeout → C-10 (while takeout is on) · Back to top → C-01 | |

### C-04c Your visit has ended 🔒 (built 2026-12-26, spec §15.4 TA-4; `/visit-ended`)

Shown to a phone that acts from a page of its billed visit, that
scans while another party is ordering, or that staff removed. A guest who
has just sat down never sees it.

```
┌──────────── 390 ────────────┐
│ TIMuRu                      │
│ Your visit to this table    │
│ has ended. Thank you!       │
│ To order again, scan the QR │
│ code on your table, or ask  │
│ our staff.                  │
│ [ Order takeout ]           │
│ Back to top                 │
└─────────────────────────────┘
```

| Element | EN | JA |
|---|---|---|
| Title | Your visit to this table has ended. Thank you! | このテーブルでのご利用は終了しました。ありがとうございました。 |
| Guidance | To order again, scan the QR code on your table, or ask our staff. | 追加のご注文は、テーブルのQRコードをもう一度読み取るか、スタッフにお申し付けください。 |
| Actions | Order takeout → C-10 · Back to top → C-01 | |

The table's cart, orders and bill are **not** shown here. No
request is sent to staff (no staff step, owner 2026-12-12).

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
| Frozen banner 🔵 | Only while the session is not `open` (UX-G1). See **Frozen banner** below |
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
| + Add | One unit is added to the shared cart. The cart bar updates (partial update) and a toast shows "Added" | Sold out, out of window or out of stock: a toast names the dish in the guest's language, and nothing is added. A line holds at most 20: the toast says how many were added, or that none were |
| Add while the bill is frozen | — | No add control is rendered (UX-G1). A crafted add post is still refused with the frozen message |
| Call staff | A staff call is created and the button changes to "Staff has been called" | A call already open: no duplicate |

**States**

| State | Display |
|---|---|
| Empty menu | "The menu is being prepared." |
| Bill frozen | The frozen banner at the top; no add controls on any card (UX-G1) |

**Frozen banner 🔵 (UX-G1, Wave 1).** One shared banner,
used on C-05, C-06 and C-07. It sits under the page
navigation, above the notices. Maroon text (`--primary`) on
cream (`--surface`), a 4px marigold (`--gold`) rule on the
left, `role="status"`. It has a title, a line of guidance
and a link to the bill (D2: show the next step). The words
depend on who froze the bill (the session already records
it: `bill_started_by`, DV-13). **The wording is owner
question UQ-1** in `WORKBOOK_UX_WAVE1.md`; the strings below
are the recommended set.

| Session | Title (EN / JA) | Guidance (EN / JA) |
|---|---|---|
| `bill_requested` by the guest | You've asked for the bill / お会計をご依頼いただきました | Please ask staff if you'd like to add more. / 追加のご注文はスタッフにお声がけください。 |
| `bill_requested`, started by staff | Your bill is being prepared / お会計の準備を進めています | Please ask staff if you'd like to add more. / 追加のご注文はスタッフにお声がけください。 |
| `closed` | Your bill is complete / お会計が完了しました | Thank you. To order again, scan the QR code on your table, or ask our staff. / ありがとうございました。追加のご注文は、テーブルのQRコードをもう一度読み取るか、スタッフにお申し付けください。 |
| Voided by staff | This bill was cancelled / このお会計は取り消されました | Please ask our staff if you have any questions. / ご不明な点は、スタッフにお尋ねください。 |

Link: **View bill** / お会計を見る → C-09 (not shown on
C-09 itself).

**Shared-cart refresh 🔵 (UX-G5, Wave 1).** While C-05 or
C-07 is visible, the page asks every **15 s** for the
table's cart summary (`GET /cart/summary`, read-only: the
cart bar plus a signature made of the line count, the total
quantity, the highest line id and the newest line change
time; no new data). The phone remembers the signature it
last saw, including the one returned by its own adds and
changes. When the polled signature differs:

| Page | Effect |
|---|---|
| C-05 | The cart bar is replaced, and a toast says **Your table updated the cart** / **同じテーブルの方がカートを更新しました** (the same toast region, timing and Close button as "Added") |
| C-07 | The same toast, and the cart lines and totals re-render. Not while a quantity control has focus or the review sheet (UX-G4) is open: the refresh waits for the next tick |

The poll pauses while the page is hidden, and stops while
the bill is frozen (nothing can change). A failed poll is
silent; the next tick tries again. It never shows the
connection-error toast.

**Acceptance**

| ID | Check |
|---|---|
| C05-A1 | A sold-out item shows the label and cannot be added (S-04 in `test_stock`) |
| C05-A2 | An item outside its window shows "Not available now" |
| C05-A3 | An item with required options shows "Choose options" instead of "+ Add" |
| C05-A4 | In EN mode, an item with no English name shows its Japanese name |
| C05-A5 | Search "naan" in EN and "ナン" in JA both find Garlic naan |
| C05-A6 | With the bill frozen, no add control is shown, and a crafted add post is refused |
| C05-A7 🔵 | A guest-requested freeze shows "You've asked for the bill"; a staff-started one shows "Your bill is being prepared"; each links to C-09 (UW1-01, UW1-02) |
| C05-A8 🔵 | An add from a second phone at the table shows the toast and the new count on the first phone within 15 s; the first phone's own add shows no "updated" toast (UW1-12, UW1-13) |

**Built 🔒 (KR-1 decision, spec §15.4, 2026-12-26).** Each round on C-08
shows "Phone n" (TA-8). A change attempted after the phone's right
ended (removed, bill closed) answers with C-04c or the closed
banner, and with C-04b after a reset, never a silent failure.

**Wave 5 additions 🟤 (UX-G2, UX-G10)**

```
┌──────────── 390 ────────────┐
│ [ 🔍 Search the menu     ]  │
│ [🌿 Vegetarian][No egg][No wheat] ▸ │ ← chip row (scrolls), UQ5-7
│ Allergen guide ⓘ            │ ← opens the legend
│ Allergen information is a   │ ← the note, always visible
│ guide. Please confirm with  │
│ staff.                      │
│ ┌──────┐ Butter chicken     │
│ │ img  │ ¥1,200  人気       │
│ └──────┘ 🥛 🌾 🌶  [ + Add ]│ ← tag icons, ≤ 4 then "+n"
└─────────────────────────────┘
```

| Element | Rule |
|---|---|
| Tag icons | On every card (sections, Recently ordered, Popular now), per README §1.7 |
| Chip row | Under the search box, above the category chips. Toggle chips (`aria-pressed`), filtering the cards on the page with no request, like the search; search and chips combine. Which chips and how they combine: UQ5-7. Hidden when no item on the menu has any tag |
| No match | "No items match these filters." / 「条件に合う商品はありません。」 with **Clear filters** / **条件をクリア** |
| Legend link | "Allergen guide" / 「アレルギー表示について」 → the legend (README §1.7) |
| Note | Always shown under the chip row when the chip row is shown |
| Not entered | UQ5-6: a card whose allergens are not checked shows "Allergens: ask staff" / 「アレルギー：スタッフにお尋ねください」 in place of icons and is hidden by any allergen chip |
| Language | The page opens in the phone's language on the first visit (G-L1) |

| ID | Check |
|---|---|
| C05-A9 🟤 | A phone with `Accept-Language: en-US` scanning a QR for the first time sees the menu in English; `ja-JP` sees Japanese; no header sees Japanese |
| C05-A10 🟤 | After the guest toggles to Japanese on an English phone, every later page stays Japanese, including takeout and the information pages on the same phone |
| C05-A11 🟤 | An item tagged wheat and milk shows both icons with accessible names "Wheat" and "Milk" (EN) / 「小麦」「乳」 (JA) |
| C05-A12 🟤 | The "No wheat" chip hides every wheat-tagged item and every item whose allergens were not entered (UQ5-6) |
| C05-A13 🟤 | The note is visible at 390 without opening anything |

**Deviations**

| ID | Today |
|---|---|
| PD-1 | **Resolved 2026-12-07 (Phase 7, f7c7d20)**: the menu shows a frozen notice and no add buttons. What remains moves to UX-G1: the notice reads "The bill is being processed, so new orders can't be added." rather than the banner above (title, guidance, bill link, and wording by who froze it), and C-06 still renders its add form while frozen |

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
| Add to cart | The line is added (lines with identical options and note merge) → back to the menu with a toast | Unavailable or out of stock → the error shown in place, with the choices kept. Bill frozen → no form is rendered (below); a crafted post is refused with the frozen message |

**Bill frozen 🔵 (UX-G1, Wave 1).** The page shows the
frozen banner (C-05) above the photo. The photo, name,
price and description stay; the option groups, quantity,
note and **Add to cart** are not rendered.

**Acceptance**

| ID | Check |
|---|---|
| C06-A1 | Submitting without a required choice keeps the page open with the error |
| C06-A2 | A multi group refuses more than max picks |
| C06-A3 | A negative delta never takes the unit price below ¥0 |
| C06-A4 | The total on the button equals the cart line total after adding |
| C06-A5 🔵 | With the bill frozen, the item page shows the frozen banner and no add form (UW1-03) |

**Wave 5 additions 🟤 (UX-G2).** Under the price and
description: "Contains: Wheat · Milk" / 「含まれるアレルゲン：小麦・乳」
with the icons, then "Vegetarian" / "Spicy" when tagged,
then the note. An item with no entered allergens shows
"Allergen information not entered. Please ask staff." /
「アレルギー情報は未登録です。スタッフにお尋ねください。」
(UQ5-6). An item entered with no allergens shows "None of
the 8 listed allergens" / 「特定原材料8品目は含まれません」
**with** the note. The tags show while the bill is frozen
(they are information, not an add control).

| ID | Check |
|---|---|
| C06-A6 🟤 | The item page, and the sheet the menu opens, list the tags in words as well as icons, and always show the note |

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
| – / + | Quantity changes (partial update); at 0 the line is removed | + at 20 is disabled. The post carries the quantity the page showed: when another phone changed the line first, its quantity stays and a message says so |
| Place order | Opens the **review sheet** (UX-G4, below). Without JavaScript the form posts directly, as today | Empty cart: the button is not rendered |
| Send order (in the sheet) | Runs the O1 transaction → C-08 with an "Order received" banner showing the order number. Tickets print | Bill frozen; an item became unavailable (the whole order is refused, naming the item; the cart marks that line and offers Remove); out of stock; empty cart; the cart changed since the sheet opened (UQ-3, below); the total differs from the one shown (CF-D3, below). When the same cart was sent a moment before from another phone → C-08 with "This order has already been sent." |

The cart is **shared**: a change made on one phone shows on
the others within 15 s (UX-G5, see C-05) or at their next
action. Placing the order clears the cart for everyone at
the table.

**Review sheet 🔵 (UX-G4, Wave 1).** Place order opens a
sheet over the cart: a bottom sheet at 390, a centred
dialog (max 440px) at 768 and 1440. It shows exactly what
will be sent, so a guest does not send a round someone else
built by accident.

```
┌──────────── 390 ────────────┐
│ (cart, dimmed)              │
│┌───────────────────────────┐│
││ Send 3 items to the       ││
││ kitchen?                  ││
││ Butter chicken ×2  ¥2,500 ││
││   Medium · no nuts        ││
││ Mango lassi ×1       ¥500 ││
││ Total     ¥3,000 (tax incl.)│
││ Once sent, the order can't││
││ be changed from this phone.││
││ [ Back to cart ][Send order]││
│└───────────────────────────┘│
└─────────────────────────────┘
```

| Element | EN | JA |
|---|---|---|
| Title (n = total quantity, n ≥ 2) | Send {n} items to the kitchen? | {n}点を注文しますか？ |
| Title (n = 1) | Send 1 item to the kitchen? | 1点を注文しますか？ |
| Lines | name ×qty, line total; options and note in small text below | (same, in the session language) |
| Total | Total ¥3,000 + the existing tax-included suffix | 合計 ¥3,000 + the existing suffix |
| Note | Once sent, the order can't be changed from this phone. | 送信後は、このスマホから注文を変更できません。 |
| Safe button (focused first) | Back to cart | カートに戻る |
| Primary button | Send order | 注文を送信する |

Esc, the backdrop and Back to cart close the sheet and
change nothing. **Send order** disables in flight (P2); a
double tap still creates one order (C07-A1). The sheet
lists the cart as it was rendered; the total is the same
calculation as the cart total (display only, no money
rule).

**Changed while open (owner question UQ-3).** Recommended:
the sheet's form carries the cart signature (UX-G5). If the
cart changed since the sheet opened, nothing is placed; the
cart re-renders with the message "Your table changed the
cart. Please check it and send again." / 「同じテーブルの方が
カートを変更しました。内容をご確認のうえ、もう一度送信してください。」
Built as recommended (UW1-10).

**The total the guest confirmed (CF-D3).** Both forms post the
total they showed (`confirmed_total`). When the cart's total is
another one at that moment, higher or lower, nothing is placed:
"The total has changed, so your order was not sent. Please check
the new total and send it again." A post without a readable total
is answered the same way, asking the guest to check and send
again. Nobody is charged a total they did not see.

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
| C07-A4 🔵 | Place order opens the review sheet with the right count, lines and total; Back to cart places nothing; Send order places one order (UW1-07…UW1-09) |
| C07-A5 🔵 | A change from another phone while the sheet is open → nothing placed, the message shown (UW1-10) |

---

## C-08 Orders — `/orders`

Template `orders.html` + `parts/orders_rounds.html`. It
refreshes every 30 s.

```
┌──────────── 390 ────────────┐
│ ✓ Order received · No. 1042 │ ← only after placing
│ Your orders                 │
│ Order No. 1042              │
│  Butter chicken ×2  ¥2,500  │
│  Mango lassi ×1       ¥500  │
│  Total              ¥3,000  │
│  [ Order again ]            │
│ Order No. 1038 …            │
│ [ Call staff ]              │
└─────────────────────────────┘
```

| Block | Rule |
|---|---|
| Placed banner | Shown once, after a placement: "Order received" (ご注文を受け付けました) + the number |
| Rounds | Newest first. Each shows the order number, the lines (with their options and note) and the total. No kitchen progress is shown (owner decision, 2026-12-29); only a cancelled or voided round shows "Cancelled" (キャンセル) |
| Order again | Re-adds the round's lines to the cart (re-checked). An optional choice left open then stays open. Lines that cannot be ordered are left out and named in the notice, which also says when nothing was added; while the bill is being settled it says that instead. Hidden for rounds containing only custom lines |

Empty state: "No orders yet." + Back to menu.

**Acceptance**

| ID | Check |
|---|---|
| C08-A1 | A round sent from another phone, or cancelled by staff, appears within 30 s without a reload |
| C08-A2 | Order again skips a sold-out item and names it |
| C08-A3 | No Received / Cooking / Served on the orders page or the bill; a cancelled round reads "Cancelled" |

---

## C-09 Bill — `/bill`

Template `bill.html` + `parts/bill_body.html`. It refreshes
every 30 s.

**States of the page**

| Session state | What the guest sees |
|---|---|
| `open`, no orders | "No orders yet." |
| `open` | Running itemised bill, the freeze note, and **Request the bill** |
| `bill_requested` | The frozen bill and a **Pay at the register** button; after tapping it, the **hand-off card** (UX-G6, below) |
| Payments recorded | Each payment listed (method, amount) and the **Remaining** amount |
| Fully paid / closed | "Thank you — your bill is fully paid." |
| Voided by staff | "This bill was cancelled" (このお会計は取り消されました); its payments read cancelled; no paid or remaining amount |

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

**Hand-off card 🔵 (UX-G6, Wave 1).** Once the guest has
tapped Pay at the register, the top of the page is a large
card the guest can hold up to the cashier. It replaces the
current "Please pay at the register" block.

```
┌──────────── 390 ────────────┐
│┏━━━━━━━━━━━━━━━━━━━━━━━━━━━┓│
│┃ Show this screen to the   ┃│
│┃ cashier                   ┃│
│┃        Table 5            ┃│ ← ≥ 40px, maroon
│┃ Amount to pay             ┃│
│┃        ¥2,754             ┃│ ← ≥ 40px, tabular figures
│┃ Our staff will settle your┃│
│┃ bill at the register.     ┃│
│┗━━━━━━━━━━━━━━━━━━━━━━━━━━━┛│
│ (the itemised bill below)   │
└─────────────────────────────┘
```

| Element | EN | JA |
|---|---|---|
| Lead | Show this screen to the cashier | この画面をレジでお見せください |
| Table | the table label, as in the page header | (same) |
| Amount label | Amount to pay | お支払い金額 |
| Amount | the **Remaining** amount (the same figure the page shows today) | (same) |
| Note | Our staff will settle your bill at the register. | スタッフがレジでお会計を承ります。 |

Card: cream (`--surface`), a 2px maroon (`--primary`)
border, table and amount in `--primary-dark`, full width at
390, centred in the 720px column at 768 and 1440. The amount
follows the 30 s refresh: a part payment shows the new
remaining amount; full payment shows the thank-you state
instead. Display only: no money rule changes.

The new note drops the sentence "You can still pay by phone
instead if you prefer." / 「スマホでのお支払いに切り替えることも
できます。」 that the build still shows. It is a DV-18
leftover found in this cross-check (online payment no longer
exists).

**Acceptance**

| ID | Check |
|---|---|
| C09-A1 | After Request the bill, new adds from any phone and from the register are refused |
| C09-A2 | Staff unlock → the page returns to `open` within 30 s |
| C09-A3 | The bill total and tax rows equal the printed receipt to the yen |
| C09-A4 | No online payment control is rendered (SA-18-01) |
| C09-A5 | A payment recorded by staff appears with the remaining balance within 30 s; full payment shows the thank-you state |
| C09-A6 🔵 | After Pay at the register, the hand-off card shows the table label and the remaining amount, and no text offers paying by phone (UW1-14, UW1-15) |
