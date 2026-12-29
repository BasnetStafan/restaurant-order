# Staff pages — Billing (S-11 … S-13)

Part of the [page specification](README.md). Product rules:
spec §5.2, §6.1, §7.7, §8.

Billing covers **dine-in table sessions** only. Takeout is
paid at hand-over (S-05, S-07) and voided or refunded from
the board.

---

## S-11 Billing floor — `/admin/billing`

Template `billing.html` + `parts/billing_tiles.html` /
`parts/billing_rows.html`. Permission: `billing`.

```
1440 (Tiles view)
┌────────┬──────────────────────────────────────────────────────────────┐
│sidebar │ Billing                                       [Tiles | List] │
│        │ Open balance ¥18,400 · Remaining across 4 open sessions      │
│        │ Unsettled bills: 1 bill requested · Settled today: 12 bills  │
│        │ ┌──────────┐┌──────────┐┌──────────┐┌──────────┐┌──────────┐ │
│        │ │ Table 1  ││ Table 2  ││ Table 3  ││ Table 4  ││ Table 5  │ │
│        │ │ Free     ││ Occupied ││ BILL     ││ Free     ││ Paying at│ │
│        │ │          ││ ¥3,160   ││ REQUESTED││          ││ register │ │
│        │ │          ││ 42 min   ││ ¥5,400   ││          ││ ¥2,700   │ │
│        │ └──────────┘└──────────┘└──────────┘└──────────┘└──────────┘ │
│        │ Long-press a tile to rearrange the floor                     │
└────────┴──────────────────────────────────────────────────────────────┘
390: tiles 2 per row; 768: 4 per row. The List view is a table of open sessions.
```

**Summary line**

| Figure | Meaning |
|---|---|
| Open balance (未精算残高) | Σ remaining across open sessions |
| Unsettled bills (未精算の伝票) | Count with Bill requested / Bill started |
| Settled today (本日精算済み) | Sessions closed this business date |

**Tile states** (colour plus text, never colour alone)

| State | EN / JA | Shows |
|---|---|---|
| Free | Free / 空席 | Label only |
| Occupied | Occupied / 利用中 | Running total, time since opened |
| Bill requested | Bill requested / お会計依頼 | Frozen total, waiting time |
| Bill started 🔵 | Bill started / 会計開始 | As above, for a staff start (DV-13) |
| Paying at register 🔵 | Paying at register / レジ支払い | Remaining balance (the guest pressed "Pay at the register"). Today this shows only in the List view and on S-12, in English (PD-14) |

Tiles follow the branch's floor order. Without a stored
order, tables sort naturally: Table 2 before Table 10
(DV-12).

**Actions**

| Action | Result |
|---|---|
| Tap a tile with a session | → S-12 |
| Tap a free tile | Nothing (no session) |
| A table deactivated while its visit has orders | Its tile stays, marked Inactive, until the visit is closed; it is left out of rearranging |
| Long-press → drag → Done | Saves the floor order for the branch, shared by every device ("Floor order saved" / failure message) |
| Tiles / List | Switches the view (List: Table, Session, State, Total, Paid, Remaining, with a "Show settled (closed today)" toggle and pagination) |

**Built 🔒 (KR-1 decision, spec §15.4; approved 2026-12-12, built 2026-12-26).** As built, the Remove / Reset tools live on S-12 ("Phones at this table", below the items) instead of a ⋯ menu on the tile: the tile is a link that refreshes every 30 s, so a menu on it would close under the guest's finger. The tile keeps the notices.

| Item | Rule | EN | JA |
|---|---|---|---|
| Occupied tile | Shows "{n} phones"; a phone that joined more than 15 minutes after the session opened adds "New phone · 19:40" (TA-8, a notice only). A ⋯ menu: **Remove phone…** (lists Phone 1…n with join time), **Reset phones** (confirm sheet: every phone must scan again to rejoin; a removed phone sees C-04c) | {n} phones / New phone · {time} | スマホ{n}台 / 新しいスマホ · {time} |
| Blocked attempts | A tile with a refused attempt today shows "Blocked attempt · 19:05" (TA-7) | Blocked attempt · {time} | ブロックされた操作 · {time} |
| Permission | Remove phone and Reset phones need `service` or `billing`; audited. They are optional tools, never a step guests wait on | | |
| S-12 Phones panel (built) | One row per phone of the open visit: "Phone n", "Joined 19:40", and **Remove** (confirm sheet) or its state ("Removed" / "Reset"); **Reset phones** below (confirm sheet). Each round's lines read "#id · Phone n ·" or "#id · Staff entry ·" | Phones at this table / Remove / Reset phones | このテーブルのスマホ / 外す / スマホをリセット |

**Acceptance**

| ID | Check |
|---|---|
| S11-A1 | A guest pressing "Request the bill" turns the tile to Bill requested within 30 s |
| S11-A2 | A rearrangement on one tablet appears on another after a refresh |
| S11-A3 | A staff-started bill shows "Bill started" (SA-13-01) |
| S11-A4 | Table 10 sorts after Table 2 in the List view (SA-12-01) |

**Wave 2 additions 🟢 (UX-C3, UX-X7)**

| Item | Rule | EN | JA |
|---|---|---|---|
| Take payment (UX-C3) | Tiles in **Bill requested**, **Bill started** and **Paying at register** carry a full-width button at their foot, ≥ 44px, that opens S-12 at the payment panel (`#bill-pay`). The rest of the tile still opens S-12 at the top. Occupied and free tiles have none: a bill must be requested or started first | Take payment | 会計する |
| Tile structure | The tile becomes a card holding two links (the tile body and Take payment), never a link inside a link | | |
| Empty floor (UX-X7) | No active tables in the branch: "No tables yet — Add tables" with a link to S-25 when the user has `tables`; otherwise "No tables yet." | No tables yet — Add tables | テーブルがまだありません — テーブルを追加 |

| ID | Check |
|---|---|
| S11-A5 🟢 | A Bill requested tile shows Take payment; it opens S-12 with the payment panel in view; an Occupied tile has none (UW2 cashier batch) |
| S11-A6 🟢 | Measure: a cash payment for a requested bill in ≤ 3 taps after opening the tile's Take payment (proposal §12) |

---

## S-12 Bill detail — `/admin/billing/{session_id}`

Template `billing_detail.html` + `parts/bill_body.html` +
`parts/bill_discount_form.html`. Permission: `billing`
(each action has its own key, below). A session from
another branch → 404.

```
1440
┌────────┬─────────────────────────────────────────────┬────────────────────────────┐
│sidebar │ Table 5 · session #812 · Bill requested     │ Counter payment             │
│        │ Items                                        │ Remaining        ¥2,700     │
│        │ 18:40 Butter chicken ×2 Medium      ¥2,500   │ (•) Cash  ( ) Card          │
│        │ 18:52 Beer ×1                         ¥660   │ Tendered [ 3,000 ] [1000][5000][10000][Exact][C]
│        │       Line discount              −¥100       │ Change            ¥300      │
│        │ ─────────────────────────────────────────── │ [ Record payment ]          │
│        │ Bill discount  Lunch 10%         −¥306       │                             │
│        │ 10%  ¥2,754 (tax ¥250)                       │ Bill discount               │
│        │ Total                            ¥2,754      │ ( ) None (•) % off ( ) ¥ off│
│        │ Payments                                     │ [ 10 ] Label [ Lunch ]      │
│        │ 19:10 Cash ¥1,000  captured                  │ [ Set discount ]            │
│        │ Refunds  — none                              │                             │
│        │ Actions: [Unlock] [Void bill…] [Item return…] [Remove order…] [Receipt] │
└────────┴─────────────────────────────────────────────┴────────────────────────────┘
390: one column: summary → Go to payment ↓ → items → payment → discount → actions.
```

**Content**

| Block | Rule |
|---|---|
| Header | Table label, session id, state (Open / Bill requested / Bill started / Closed / Voided) |
| Items | Every live order's lines with time, options, note, line discount; cancelled orders excluded |
| Summary | Bill discount (label, value) · tax per rate after discounts · total (frozen when frozen) · paid · remaining |
| Payments | Time, method (Cash / Card), amount, status |
| Refunds | Kind (void / return), amount, reason, time |

**Actions**

| Action | Key | When | Result | Refusal |
|---|---|---|---|---|
| Start billing (freeze ordering) | billing | `open` with orders | Freezes the bill; state Bill started | — |
| Bill discount | order_update | Open or frozen, and no payment yet; also while the discount has brought the bill to ¥0 | Applied 1.8 s after the last key: re-freezes with the discount; discount shares saved (spec §8.3). `1,000`, `10%` and full-width digits are read. Start billing, Record payment and Close session wait for a discount still being typed, and then ask with the new amount | A value that cannot be read or is out of range: the message is beside the field, which keeps it. A payment exists: correct with a return or a void |
| Record payment | billing | Frozen, remaining > 0 | Cash: tendered ≥ amount and change shown; quick keys **add** (DV-11). Card: the amount is recorded. The post carries the balance the screen showed: if the bill has another one, or a typed discount is not applied, nothing is recorded. A payment equal to the remaining balance closes the session and prints the receipt (+ drawer kick for cash). After a cash payment, the **change card** (UX-C2, README §1.4) | Amount > remaining; tendered < amount; an amount received that is not whole yen or has more than 9 digits; the bill changed; the business day is closed |
| Close session (nothing to pay) | billing | Total ¥0 | Closes the session | — |
| Unlock (back to ordering) | register_admin | Frozen and no payment | Back to `open`; the freeze, the bill discount and its shares are cleared (the audit log records the discount as removed). The discount is given again on the next bill | A payment exists |
| Remove order from bill (comp) 🔵 | register_admin | A served or ready order, no payment | Reason required; order → cancelled; re-freeze (DV-3) | A payment exists |
| Item return | register_admin | A closed or part-paid bill with a refundable payment | Pick the payment, lines and quantities, and a reason; confirm (the sheet says how many items) → refund row, refund slip prints (spec §8.5) | Over the refundable amount; closed date; any quantity that cannot be read refuses the whole return, and the form keeps what was typed |
| Void bill | register_admin | Any non-voided bill | Reason required; confirm; refunds every payment in full, voids the session and orders | Closed date |
| Reprint receipt | billing | Closed | A new receipt job stamped 【再印刷】 | — |
| Receipt | billing | Any | → S-13 | — |

**Acceptance**

| ID | Check |
|---|---|
| S12-A1 | Split: ¥1,300 bill, cash ¥500 then card ¥800 → closed with one receipt (SA-18-07; needs DV-20) |
| S12-A2 | Cash tendered ¥3,000 on ¥2,754 shows change ¥246 |
| S12-A3 | Changing the discount after a payment is refused |
| S12-A4 | A Cashier sees no Unlock, Void, Return or Remove buttons, and crafted posts → 403 |
| S12-A5 | Quick keys ¥1,000 ×2 then ¥5,000 → tendered ¥7,000 (SA-11-01) |
| S12-A6 | The summary equals the receipt and the customer bill (C-09) to the yen |
| S12-A7 🔵 | A cash payment with tendered ¥3,000 on ¥2,754 shows the change card with ¥246 for 5 s, or until tapped; a card payment shows none (UW1-44, UW1-45) |
| S12-A8 🔵 | Void bill and Remove order ask through the confirm sheet in the page language (UW1-60) |

**Wave 2 additions 🟢 (UX-C1)**

| Item | Rule |
|---|---|
| Payment panel | The Counter payment section becomes the **payment panel** (README §1.5): To collect in large type, Cash / Card toggles, the keypad, the change box and Record payment. "Pay part of the bill" opens the amount field (DV-20 split payments unchanged). The panel stays in the single centred column at every width (owner decision 2026-12-04); "Go to payment ↓" scrolls to it |
| Bill discount | Stays above the panel, collapsed under "Bill discount" when no discount is set |
| Short tender | With Cash and a tendered amount below To collect, the change box reads "Short by ¥n" and Record payment is **disabled** with the box as its reason (`aria-describedby`), the UX-C7 pattern. An empty tendered field also disables it ("Enter the amount received" / 「お預かり金額を入力してください」), since cash needs a tendered amount (spec §8.4); Exact fills it in one tap. The server's refusal stays as the backstop (UQ2-1 (a)) |

| ID | Check |
|---|---|
| S12-A9 🟢 | Cash, keypad 3 0 0 0 on ¥2,754 → change box ¥246; Record → the change card; Card hides the tendered row and keypad |
| S12-A10 🟢 | Quick keys still add: +¥1,000 twice then +¥5,000 → tendered ¥7,000 (SA-11-01 kept) |
| S12-A11 🟢 | Pay part: amount ¥1,000 by card on ¥2,754 → remaining ¥1,754, the session stays open (DV-20 kept) |

**Wave 5 additions 🟤 (UX-C4 Split evenly)**

```
┌──────── Payment ────────────┐
│ To collect          ¥333    │
│ Split evenly  [–] 3 [+]     │ ← stepper, N = 2…20
│ ┌ Part 1 ┐┌ Part 2 ┐┌ Part 3 ┐
│ │ ¥333 ✓ ││ ¥333 • ││ ¥334   │ ← ✓ paid · • selected
│ └────────┘└────────┘└────────┘
│ [   Cash   ] [   Card   ]   │
│ …keypad, change box…        │
│ [      Record payment     ] │
└─────────────────────────────┘
```

| Element | Rule | EN | JA |
|---|---|---|---|
| Entry | A link beside "Pay part of the bill", shown when the remaining balance is ≥ ¥2 | Split evenly | 均等に分ける |
| Stepper | N from 2 to 20 (and never more than the remaining yen), ± buttons ≥ 44px (UX-X4) | Number of people | 人数 |
| Parts | N buttons: `floor(remaining ÷ N)` each, the **last** part `remaining − (N − 1) × floor(remaining ÷ N)`. Choosing one fills the amount (the DV-20 field) and To collect; nothing else changes | Part {i} · {amount} | {i}人目 · {amount} |
| Record | The existing Record payment, confirm (UX-X2) and change card (UX-C2). Each part is an ordinary payment: own method, cash tender and change; ≤ the remaining balance | Record payment | 支払いを記録 |
| After a part | UQ5-4: the device remembers N for this bill; paid parts show ✓; each next part is `floor(remaining ÷ parts left)`, the last one the remaining balance, so a guest who pays a different amount re-spreads the rest | Part {i} paid | {i}人目 支払済み |
| Leave | "Cancel split" returns to the normal panel; the remaining balance is untouched | Cancel split | 分割をやめる |

| Rule | Detail |
|---|---|
| Money | **Display aid only. No money rule changes.** No column, no form field and no server path is added; the server sees ordinary payments and validates them exactly as today (spec §8.4, DV-20) |
| Where | S-12 only; not on S-08 Pay now (a counter takeout is one guest) |
| Without JavaScript | The helper is not shown; Pay part works as today |

| ID | Check |
|---|---|
| S12-TA 🔒 | (Approved.) Each round in Items shows "Phone n" or "Staff entry" (TA-8) |
| S12-A12 🟤 | ¥1,000 ÷ 3 shows ¥333, ¥333, ¥334; the three parts recorded (cash, card, cash) close the bill with one receipt and the parts sum to ¥1,000 |
| S12-A13 🟤 | ¥2,754 ÷ 4 shows ¥688 × 3 and ¥690 |
| S12-A14 🟤 | The requests the helper sends are identical in shape to a manual Pay part (no new field); a crafted amount above the remaining is refused as today |

**Deviations**

| ID | Today |
|---|---|
| PD-12 | Section headings, buttons and column labels on the bill body are hard-coded English (DV-16) |
| PD-13 | The online-payment "pending" note is still rendered (DV-18) |
| PD-14 | The tiles do not show the Paying-at-register state; the List view and S-12 show it in hard-coded English |

---

## S-13 Receipt — `/admin/billing/{session_id}/receipt`

Template `bill_receipt.html`. Permission: `billing`.

```
┌──── 80mm preview ────┐
│      TIMuRu Main     │
│  Tokyo …  03-xxxx    │
│  登録番号 T1234567890123│
│  2026/12/05 19:12    │
│  Table 5             │
│ ───────────────────  │
│ バターチキン ×2 ¥2,500│
│ ビール ×1        ¥660 │
│ 割引 Lunch 10%  −¥306 │
│ ───────────────────  │
│ 合計          ¥2,754 │
│ 10%対象 ¥2,754 内税¥250│
│ 現金          ¥3,000 │
│ お釣り          ¥246 │
└──────────────────────┘
[80mm] [A4]  [Print]  ← Back
```

| Rule | Detail |
|---|---|
| Content | As spec §8.6, in Japanese: the branch shop name, address, phone, invoice number, date and time, table, lines with ※ on 8% lines, discounts, total, tax per rate, payments, tendered and change |
| Formats | 80mm (default) or A4, for the browser's print dialog. The thermal printer copy is printed by the print job, not by this page |
| Date | When the bill was paid (the newest payment), not when the page is opened |
| Unpaid | Headed お会計票; shows "Remaining ¥{n}" instead of change |
| Voided | Marked 取消済み, with no thank-you line and no Print or format buttons |

| ID | Check |
|---|---|
| S13-A1 | The preview equals the decoded thermal receipt job |
| S13-A2 | An empty invoice number omits the line rather than showing a blank |
