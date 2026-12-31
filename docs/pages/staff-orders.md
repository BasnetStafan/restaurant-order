# Staff pages — Orders, Kitchen, Service (S-05 … S-07)

Part of the [page specification](README.md). Product rules:
spec §6.2, §6.3, §7.3–7.5, §9.

Every status label on these pages uses the **staff set**
(spec §6.2): Placed / Cooking / Ready / Served / Picked up
/ Cancelled / Voided (注文済 / 調理中 / 受取可 / 提供済 /
受取済 / 取消 / 無効).

---

## S-05 Orders board — `/admin/orders`

Template `orders.html` + `parts/orders_board.html`.
Permission: `orders`, `kitchen` or `service`. It refreshes
every 30 s (paused while a field has focus).

**Purpose.** The complete list of today's orders for the
working branch, and the place to fix printing problems and
answer calls.

```
1440
┌────────┬───────────────────────────────────────────────────────────────────┐
│sidebar │ Today's orders                                                    │
│        │ [Status ▾][Kind ▾][Table 🔍▾][ Search no./phone/id ]  [Filter]    │
│        │ All 42 · In flight 9 · Printing 1                ← tab counts     │
│        │ ┌ Printing problems (1) ───────────────────────────────────────┐  │
│        │ │ #311 kitchen  order 1042  8 attempts  "connect refused" [Reprint] [Dismiss…] │
│        │ └──────────────────────────────────────────────────────────────┘  │
│        │ ┌ Staff calls (2) ─────────────────────────────────────────────┐  │
│        │ │ Table 5 · 18:42                               [On my way]    │  │
│        │ └──────────────────────────────────────────────────────────────┘  │
│        │ Time  Order Kind    Place   Status          Total  Payment Print Advance   Cancel │
│        │ 18:40 1042 Dine-in Table 5 Cooking Urgent  ¥3,000  —       ✓    [Served]  [Cancel…]│
│        │ 18:31 T-015 Takeout Sato   Ready  Prep 9m ¥2,500 at pickup ✓   [Picked up…]      │
│        │ …                                               ‹ Prev  1/3  Next ›│
└────────┴───────────────────────────────────────────────────────────────────┘
390: filters stack; each order becomes a card (Time · Order · Place on one
line; status badges; total; action buttons full width).
```

**Content**

| Block | Rule |
|---|---|
| Filters | Status (all / each status) · Kind (all / dine-in / takeout) · Table/session (combobox) · Search `q`: pickup number (partial), phone number (last digits), or exact order id. Pagination keeps the filters |
| Tab counts | All · In flight (placed + cooking + ready) · Printing (orders with an unprinted job), counted over the **whole** filtered set (DV-8) |
| Printing problems | Unresolved failed jobs, today's first, then older (DV-9): job, station, kind, order, attempts, last error, **Reprint**, **Dismiss**. From Wave 1: split into a red **today** banner and a collapsed **Earlier** list (UX-K7, below) |
| In-flight print jobs | Pending or claimed jobs, oldest first (up to 20): paper that has not printed yet |
| Blocked attempts 🔒 | (Built 2026-12-26, spec §15.4 TA-5: "Blocked attempts today" above the cards, repeats of one kind at one table folded into one line with a count ("×2" / "2回"); each card's head also names its phone, "Phone n" / "Staff entry".) Refused adds, orders and joins from phones without a right, today: table, time, what was refused. Informational; cleared at the day rollover |
| Staff calls | Open calls: table, time, **reason** 🟤 (UX-G3: Water / Cutlery / Question / Other in the staff member's language, as a chip with an icon; a pre-Wave 5 call shows "Call" / 「呼び出し」), **On my way** (resolve) |
| Order rows | Time (JST) · order no. (or pickup no.) · kind · place (table label or customer name) · status badge + Urgent + "Prep {n} min" + "Staff entry" · total · payment (takeout: "At pickup" / paid method) · print state · advance · cancel |

**Actions**

| Action | Permission | Result | Refusal |
|---|---|---|---|
| Advance (next status) | The area that owns the move (spec §6.2) | Status moves; event written | Not the owner's area; illegal move; stale (already moved) |
| Picked up (pay-at-pickup takeout) | service / orders | A sheet asks for the method (cash / card) and, for cash, the amount tendered with the change shown; then the payment is recorded and the order moves to picked up, in one transaction. The receipt prints, and cash also opens the drawer (CF-D6). A cash hand-over then shows the change card (UX-C2, README §1.4) 🔵 | Tendered less than due |
| Cancel | orders / kitchen / service | Placed or cooking only; the Cancel button beside a dish cancels that dish or some of its portions (confirm window, reason optional); Cancel under Details cancels the whole order, reason required ("A cancellation needs a reason."). Stock restored; a キャンセル ticket prints if a ticket had printed | Served or ready: no Cancel button (DV-3, use a comp on S-12); has a payment |
| Mark urgent / Clear urgent | Any board key | Priority toggled; audited | — |
| Reprint | Any board key | A new job stamped 【再印刷】 | — |
| Dismiss print problem | Any board key | Reason required; the job leaves the panel; audited (DV-9) | No reason |
| Reprint all 🔵 | Any board key | Reprints every unresolved failed job from **today** in one request: each becomes a normal reprint (new job stamped 【再印刷】, linked to the original, audited like a single Reprint). Flash: "{n} reprints queued" / "{n}件を再印刷に回しました" (UX-K7) | No unresolved failed job today: the button is not rendered; a crafted post → flash "No failed print jobs today." / "本日の印刷失敗はありません。" |
| On my way | Any board key | Call resolved | Already resolved |
| Void / refund links | register_admin | Go to the bill (S-12) | — |

**States.** Empty: "No orders match." Error loading: a flash
with a Retry link. The payment-alerts panel is removed
(DV-18).

**Printing problems, today first 🔵 (UX-K7, Wave 1).** "Today"
is the JST calendar day, the same split DV-9 built for the
list order.

```
┌ ⚠ 2 print jobs failed today                 [Reprint all] ┐ ← --danger-tint, --danger-ink
│ #311 kitchen  order 1042  8 attempts  "connect refused"    │
│                                       [Reprint] [Dismiss…] │
│ #312 counter  receipt     8 attempts  "timeout"   …        │
└────────────────────────────────────────────────────────────┘
▸ Earlier (3)                                ← collapsed <details>, no red
```

| Element | EN | JA |
|---|---|---|
| Banner title (n ≥ 2) | ⚠ {n} print jobs failed today | ⚠ 本日の印刷失敗 {n}件 |
| Banner title (n = 1) | ⚠ 1 print job failed today | ⚠ 本日の印刷失敗 1件 |
| Button | Reprint all | すべて再印刷 |
| Earlier summary | Earlier ({n}) | 以前の分（{n}件） |
| Column labels | Job · Station · Kind · Order · Attempts · Last error | 印刷番号・ステーション・種類・注文・試行回数・最後のエラー |
| Per-row buttons | Reprint · Dismiss… (existing) | 再印刷・解除… |

| Rule | Detail |
|---|---|
| Banner | Shown at the top of the board, above the tab counts, only while today has ≥ 1 unresolved failed job. Red (`--danger-tint` fill, `--danger-ink` text, ⚠ icon): colour, icon and text together (D4) |
| Earlier | Older unresolved failures sit under a closed `details` "Earlier (n)" below the banner (or alone, without any red, when today has none). Opening it shows the same rows and buttons |
| Reprint all | Today's jobs only; older ones are reprinted one by one. No confirm sheet: a reprint changes no money and is the common action (D5). Disables in flight (P2) |
| Live refresh | The 30 s board refresh keeps the banner current. It does not run while the Earlier list is open (the existing `details` rule) |
| Tap count | Home → **Orders** tile → **Reprint all**: 2 taps (proposal §12) |

**Status chips 🔵 (UX-K8, Wave 1).** The status badge on every
row uses the fixed status colours (README §1.4 Status chips).
The words are already the staff set (DV-7, done).

**Acceptance**

| ID | Check |
|---|---|
| S05-A1 | With 25 orders and 20 per page, All shows 25 (DV-8) |
| S05-A2 | A served order shows no Cancel button; a crafted cancel post → refused (DV-3, SA-3-01) |
| S05-A3 | Pay-at-pickup with cash tendered ¥3,000 on ¥2,500 shows change ¥500 and records one cash payment |
| S05-A4 | A failed job disappears after a successful reprint (SA-9-01) |
| S05-A5 | Search "015" finds T-015; search "5678" finds the order with phone …5678 |
| S05-A6 | All headings, column labels and buttons switch to JA (DV-16) |
| S05-A7 🔵 | A failed job from today shows the red banner with its count; a job from yesterday only appears under Earlier (n), with no banner (UW1-34, UW1-35) |
| S05-A8 🔵 | Reprint all queues one reprint per job from today, each linked to its original and audited, and leaves older failures untouched (UW1-36, UW1-37) |
| S05-A9 🔵 | Every status badge carries its status colour class (UW1-40) |

**Board presets by role 🟢 (UX-K6, Wave 2).**

```
View: [ All ] [ Kitchen ] [ Service ]          ← segmented control, aria-pressed
```

| Preset | Shows | EN | JA |
|---|---|---|---|
| All | Every row and section (today's board) | All | すべて |
| Kitchen | Orders in **Placed** and **Cooking** with at least one kitchen line; the staff-calls section hidden | Kitchen | キッチン |
| Service | Orders in **Ready**, dine-in **Cooking** (to serve), and orders with nothing for the kitchen from the moment they are placed (CF-D5); and the staff-calls section | Service | サービス |

| Rule | Detail |
|---|---|
| Default | The first time on a device, from the account's role (UQ2-3): Kitchen role → Kitchen; Service role → Service; every other role and Custom → All |
| Remembered | The last preset chosen is kept **per device** (the `board_preset` cookie, so the first render already applies it); it never follows the account |
| Applied by the server | The preset and the tab choose the orders in the query, together with the Kind / Status / Table / Search filter, so a matching order never hides on a later page (CF-KITCHEN-B5). Both are in the address (`preset`, `tab`) |
| Kept | The filters, search, preset, tab and page survive the 30 s refresh and every action, done or refused (CF-KITCHEN-B9) |
| Printing problems | The print panel and its banner show under **every** preset: a failure is everyone's problem (UX-K7) |
| Counts | The tab counts and the pager cover every order the filters and the preset match, across pages (DV-8). The status chips do not follow the preset |
| Empty | A preset with nothing to show: "Nothing for {preset} right now." with a link "Show all" |

| ID | Check |
|---|---|
| S05-A10 🟢 | A Kitchen account opening the board for the first time sees the Kitchen preset: placed and cooking rows only, no staff calls; choosing All, then reloading, keeps All on that device; another device starts from the role again |
| S05-A11 🟢 | Under the Service preset an open staff call and a ready takeout show; a placed order does not; the printing banner shows under every preset |

**One tap, one step, and refusals (CF-KITCHEN-B1…B3, CF-TAKEOUT-B8; S-05, S-06 and S-07).**

| Rule | Detail |
|---|---|
| The button names its status | Every advance form posts the status it was drawn for. If the order has left it, nothing is written: "Table 5 (#123) is already Ready. Nothing was changed." |
| Double tap | A tap is dropped while that order's move is being sent, and for 0.8 s after the board was redrawn when another card (or the same order's next step) has come under the finger. The server also refuses a second step by the same person within 0.7 s. Quick taps on other cards that did not move work |
| Where a refusal shows | On S-05 and S-07 at the order itself, brought into view, with what was typed still in the form; the refresh waits 15 s. On S-06, and when the order is no longer listed, in a red box that stays on screen until dismissed or the next action |
| Payment | A takeout order with a captured payment reads "Paid"; "Pay at pickup" until then |

**Deviations**

| ID | Today |
|---|---|
| PD-6 | Headings, column labels, buttons and the cash/card sheet are hard-coded English (DV-16) |
| PD-7 | Status badges say Pending / Preparing (DV-7) |

---

**Wave 4 🟠 (UX-K3, W4-R1).** Under the All and Kitchen presets the cards are led by the all-day strip: today's Placed + Cooking kitchen lines per item, most first, in the account's language. Hidden under Service. Workbook W4-06.

## S-06 Kitchen display — `/admin/kitchen`

Template `kitchen.html` + `parts/kds_board.html` +
`parts/kds_card.html`. Permission: `kitchen`. Full screen,
with no sidebar. It refreshes every 10 s (the build polls
every 5 s; either meets this spec).

```
1440 (landscape tablet or wall screen)
┌──────────────────────────────────────────────────────────────────────────┐
│ Kitchen display · Main · Sato                    ← Back to admin  Log out│
├────────────────────────┬────────────────────────┬────────────────────────┤
│ PLACED (3)             │ COOKING (2)            │ READY (1)              │
│ ┌────────────────────┐ │ ┌────────────────────┐ │ ┌────────────────────┐ │
│ │URGENT Table 5  7m  │ │ │Takeout T-015 Sato  │ │ │Takeout T-012       │ │
│ │ 2 Butter chicken   │ │ │ 1 Biryani          │ │ │ Ready for pickup   │ │
│ │   Medium           │ │ │ 12m (red)          │ │ └────────────────────┘ │
│ │   ⚠ no nuts        │ │ │ [Mark ready]       │ │                        │
│ │ [Start cooking]    │ │ │ [Urgent] [Reject…] │ │                        │
│ │ [Urgent] [Reject…] │ │ └────────────────────┘ │                        │
│ └────────────────────┘ │                        │                        │
├────────────────────────┴────────────────────────┴────────────────────────┤
│ Leftovers from earlier days — still open (2)                              │
└──────────────────────────────────────────────────────────────────────────┘
≤ 900px: the three columns stack in one column (Placed, then Cooking, then Ready).
```

**Card content.** Kind badge (Dine-in + table, or Takeout +
pickup no. + name) · Urgent badge · age in minutes (amber
at ≥ 5, red at ≥ 10) · **kitchen-station lines only**:
quantity, name, options, and the note highlighted with ⚠ ·
prep time once cooking.

| Column | Shows | Action |
|---|---|---|
| Placed | Orders `placed` with ≥ 1 kitchen line | **Start cooking** → cooking |
| Cooking | Orders `cooking`, dine-in and takeout | **Mark ready** → ready (optional for dine-in: service can also serve from cooking) |
| Ready | Orders `ready` | No button; "Ready for pickup" chip on takeout, "With service" chip on dine-in (serving belongs to service) |
| Leftovers strip | Open orders from earlier business dates ("Leftovers from earlier days — still open" / 前日以前の未完了分) | The same actions, plus **Mark served** on every dine-in card (placed, cooking or ready; any account that can open the board): no other screen shows these orders. The strip stays open across refreshes. Up to 100 shown, then "+{n} more" |

On every card: **Urgent / Clear urgent** · **Reject…**
(placed and cooking only; reason required; it cancels the whole order). Beside each dish: **Cancel**, for that dish alone (reason optional).
Sort: urgent first, then oldest first. Orders whose lines
are all counter-station never appear.

#### Wave 1 additions 🔵 (UX-K1, K2, K4, K8)

```
1440, dark theme on
┌──────────────────────────────────────────────── 🔔 Sound on · ◐ Dark ┐
│ Kitchen · Main · Sato                         ← Back to admin  Log out│
├──────────────────────┬──────────────────────┬────────────────────────┤
│▌PLACED (3)           │▌COOKING (2)          │▌READY (1)              │ ← column bars in chip colours
│┏━━━━━━━━━━━━━━━━━━━━┓│                      │                        │
│┃ TABLE 5  7m ▶ Start cooking ┃ ← the whole header is the button (≥ 64px)
│┣━━━━━━━━━━━━━━━━━━━━┫│                      │                        │
│┃ 2× Butter chicken    ┃│ ← +20% text, bold quantity first            │
│┃    Medium            ┃│                      │                        │
│┃ ┏⚠ no nuts━━━━━━━━━┓ ┃│ ← boxed note row                             │
│┃ ┗━━━━━━━━━━━━━━━━━━┛ ┃│                      │                        │
│┃                  ⋯  ┃│ ← More: Mark urgent · Reject…               │
│┗━━━━━━━━━━━━━━━━━━━━┛│                      │                        │
└──────────────────────┴──────────────────────┴────────────────────────┘
```

**Alert sound and flash (UX-K1).** The product rule is in spec
§7.4.

| Element | Rule | EN | JA |
|---|---|---|---|
| Sound toggle (top bar) | A button with `aria-pressed`. **Off by default on every device**; the choice is saved on the device, not the account | 🔕 Sound off / 🔔 Sound on | 🔕 音オフ / 🔔 音オン |
| Turning it on | Plays the alert once, as a test (this tap also unlocks audio in the browser) | | |
| Audio blocked after a reload | The button turns amber and asks for a tap; one tap restores sound | Tap to allow sound | タップして音を有効に |
| What triggers it | An order id appears in the **Placed** column that this screen has not shown since it was opened. The first render after opening is the baseline and never alerts. Leftovers never alert | | |
| Sound | A short two-tone chime (about 0.6 s) made in the browser; no audio file. Several new tickets in one refresh → one chime | | |
| Flash | Each new card pulses its border in marigold 3 times over 1.5 s, then keeps a marigold outline and a **New** / **新規** tag for 10 s. With `prefers-reduced-motion`, no pulse: the outline and tag only. Whether the flash follows the sound toggle is owner question **UQ-5** (recommended: the flash is always on; the toggle is for sound only) | New | 新規 |

**Kitchen printer warning (CF-KDS-PRINT).** While a kitchen slip of today has failed and awaits a reprint, or a slip waits for the printer (after a failed try, or for over a minute), a red strip above the columns says how many, in both themes. It goes when the slips have printed or were dismissed on S-05.

**Kitchen display legibility (UX-K2).**

| Element | Rule | EN | JA |
|---|---|---|---|
| Dark theme toggle (top bar) | `aria-pressed`, **off by default**, saved on the device. Dark: near-black page, warm dark cards, cream text, marigold accents. The token values are owner question **UQ-2** | ◐ Dark | ◐ ダーク |
| Line text | 20% larger in both themes: name 19 → 23px, options and note 15 → 18px | | |
| Quantity | Bold, before the name, as `2×` (already built) | | |
| Notes | Every line note (the guest's free text, where allergies are written) sits in its own boxed row under the line: ⚠ icon, 2px border (`--danger` in light, `--gold` in dark), bold text, full card width | | |
| Age colours | Amber at 5 min, red at 10 min, in both themes; each with its text (`7m`), never colour alone | | |

**Bigger bump targets (UX-K4).**

| Card | Header | ⋯ More menu |
|---|---|---|
| Placed (any kind) | The whole header is one button, ≥ 64px high: kind and place, age, and "▶ Start cooking" / "▶ 調理開始" at the right | Mark urgent or Clear urgent · Reject… (reason form, as today) |
| Cooking (any kind) | The whole header is the button: "✓ Mark ready" / "✓ 提供準備完了" | Same |
| Ready | Plain header with the "Ready for pickup" chip (takeout) or the "With service" chip (dine-in) | Mark urgent or Clear urgent only (Reject is placed/cooking only) |

| Element | EN | JA |
|---|---|---|
| More button (≥ 44px; a disclosure whose panel is `role="group"` with the same name: its contents are forms and buttons, not menu items, so it does not claim `aria-haspopup="menu"`) | More actions (accessible name; shows ⋯) | その他の操作 |

The Urgent badge stays in the header when set. The header
button disables in flight (P2); a stale tap (already moved)
is refused as today. Whether Mark urgent also moves into ⋯
(as the proposal's sketch shows) or stays visible on the
card (the proposal's table moves only Reject) is owner
question **UQ-6**: recommended, into ⋯ as sketched.

**Status colours (UX-K8).** The three column headings carry
a bar in their status chip colour (README §1.4).

**Acceptance**

| ID | Check |
|---|---|
| S06-A1 | An order with only drinks (counter station) never shows |
| S06-A2 | A card turns amber at 5 min and red at 10 min |
| S06-A3 | Reject without a reason is refused; with a reason, the card leaves and stock is restored |
| S06-A4 | Orders before the business-day start appear in Leftovers, not in the columns |
| S06-A11 | A dine-in leftover can be marked served from the strip and then leaves it; a takeout leftover cannot (UW1-73…UW1-77) |
| S06-A5 | A Kitchen-only account can use the whole page and nothing else |
| S06-A6 🔵 | Sound is off on first visit; after turning it on, a new order placed by a guest chimes and flashes within 10 s; the first render and leftovers never chime (UW1-20…UW1-23) |
| S06-A7 🔵 | The dark-theme and sound choices survive a reload on the same device and do not follow the account to another device (UW1-24, UW1-28) |
| S06-A8 🔵 | Line text is 20% larger; a note renders as a boxed ⚠ row (UW1-26, UW1-27) |
| S06-A9 🔵 | The Placed header is one ≥ 64px button that starts cooking; Reject is reached through ⋯ (UW1-30…UW1-33) |

**Wave 5 🟤 (UX-G2, UQ5-2).** Each kitchen line whose item carries allergen
tags shows a boxed ⚠ row "Allergens: Egg, Wheat" in the
note style above, in English like the rest of the screen,
read from the line's snapshot (never the live item).

| ID | Check |
|---|---|
| S06-A10 🟤 | A line whose item had egg and wheat at placement shows the boxed ⚠ "Allergens: Egg, Wheat" row in light and dark themes; a line without allergens shows none |

---

**Wave 4 🟠 (UX-K3, W4-R1, UQ4-5).** Above the columns, the all-day strip: "Butter chicken ×7 · Naan ×12", today's Placed + Cooking kitchen lines summed per menu item (options rolled in), most first, rebuilt on every 5-second poll; leftovers and Ready lines are not counted; no strip when nothing is counted. Workbook W4-01…05.

## S-07 Service view — `/admin/service`

Template `service.html` + `parts/service_board.html`.
Permission: `service`. It refreshes every 30 s.

```
390
┌─────────────────────────────┐
│ ☰ Home   Service            │
│ Ready for pickup (1)        │
│ ┌─────────────────────────┐ │
│ │ T-015 · Sato · 4m ready │ │
│ │ ¥2,500 · Pay at pickup  │ │
│ │ (•) Cash  ( ) Card      │ │
│ │ Tendered [ 3,000 ]      │ │
│ │ Change ¥500             │ │
│ │ [     Picked up       ] │ │
│ └─────────────────────────┘ │
│ To serve (2)                │
│ │ Table 5 · URGENT · 11m  │ │
│ │ [     Mark served     ] │ │
│ Just served                 │
│  Table 3 18:20 · prep 14m   │
│ Open calls (1)              │
│  Table 7 · 18:44 [On my way]│
└─────────────────────────────┘
1440: the four sections as two columns (Pickup + To serve | Just served + Calls).
```

| Section | Content | Action |
|---|---|---|
| Ready for pickup | Takeout orders `ready`, and those with nothing for the kitchen from placement ("From the counter", action **Mark ready**; CF-D5), urgent first, then oldest: pickup no., name, time since ready, total, payment state | **Picked up**. For pay-at-pickup, the method and tendered fields are inline, with the change computed live |
| To serve | Dine-in orders `cooking` or `ready`, and those with nothing for the kitchen from placement ("From the counter" / 「カウンター提供」; CF-D5): table, age, urgent; a ready one carries the "Ready to serve" / 「提供準備完了」 chip | **Mark served** |
| Leftovers from earlier days | Open dine-in orders of earlier days with nothing for the kitchen (the kitchen display lists the others) | **Mark served** |
| Just served | The 10 dine-in orders last served today, by the time they were served: table, dishes in the account's language, that time, prep duration | — |
| Open calls | Unresolved calls: table, time, reason 🟤 (UX-G3, as on S-05) | **On my way** |

Empty sections show "Nothing here right now."

**Wave 1 additions 🔵**

| Item | Rule |
|---|---|
| Alert sound and flash (UX-K1) | The same sound toggle as S-06, in the top bar of this page, off by default and saved on the device (a separate choice from the KDS). It alerts on a **new open call** a **new order in Ready for pickup** a **dine-in order the kitchen has just marked ready** or a **new order with nothing for the kitchen** that this screen has not shown since it was opened; the first render is the baseline. The new call row or pickup card flashes as on S-06. Refresh is 30 s, so the alert comes within 30 s |
| Change card (UX-C2) | A cash **Picked up** for a pay-at-pickup order shows the change card (README §1.4) |
| Status colours (UX-K8) | Section headings for Ready for pickup and To serve carry a bar in the Ready and Cooking chip colours |

| ID | Check |
|---|---|
| S07-A1 | Picked up for a pay-at-pickup order records the payment and the status in one step; a tendered amount below the total is refused |
| S07-A2 | A Service-only account can serve and hand over, but sees no Start cooking control |
| S07-A3 | Yesterday's calls are gone after rollover (DV-6, SA-6-05) |
| S07-A4 🔵 | With sound on, a new staff call or an order marked ready (takeout or dine-in) alerts within 30 s; with sound off, it does not chime (UW1-25, UW1-79) |
| S07-A5 🔵 | A cash Picked up with tendered ¥3,000 on ¥2,500 shows the change card with ¥500 (UW1-47) |
| S07-A6 🟤 | A call made with "Question" reads "Question" on an EN account and 「質問」 on a JA account, on S-07 and S-05 |
| S07-A7 🟤 | A second reason added to an open call (UQ5-5) shows both reasons and alerts like a new call when the sound is on |

**Wave 4 🟠 (UX-K5, W4-R2, UQ4-6).** Open calls and To serve become one card per table, ordered by the table's oldest unhandled event: heading "Table 5 · Serve 2 · Call: water", then the calls (reason chips, On my way) and the orders (items, age, Mark served). A new call joins its table's card and still alerts once. Ready for pickup and Just served are unchanged. Workbook W4-07…10.
