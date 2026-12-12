# Workbook — UX Wave 2 (cashier speed, floor and shared feedback)

| | |
|---|---|
| **Purpose** | Build the nine Wave 2 items of `docs/UX_IMPROVEMENT_PROPOSAL.md` (§11): UX-C1, C3, C6, K6, M1, M6, X3, X4, X7. Each is now written into the spec and the page specs |
| **Opened** | 2026-12-12 |
| **Baseline** | HEAD `94291b0` (UX Wave 1 complete, committed) |
| **Approval** | Waves 2–4 approved by the owner 2026-12-12 ("complete them"; spec §17). Each wave is written up and its owner questions are answered before it is built |
| **Specs** | `RESTAURANT_ORDER_SPEC.md` §7.2, §7.3, §7.6, §7.7, §7.9, §8.4 · `docs/pages/README.md` §1.5 · `staff-shell.md` S-02 · `staff-orders.md` S-05 · `staff-counter.md` S-08 · `staff-billing.md` S-11, S-12 · `staff-menu.md` S-18 |
| **Money** | **No Wave 2 item changes a money, tax or permission rule.** C1 shows and collects what the server already validates: cash needs a tendered amount of at least the amount, and DV-20 part payments are unchanged. If a build step seems to need a money change, it stops and goes to the owner |
| **Data** | No migration is expected. C6 and M1 read existing tables. M6 writes the existing `is_sold_out` flag |
| **Status** | Complete 2026-12-12. Owner answered UQ2-1…UQ2-6, all as recommended (§1.1). Built and committed as `5068838` (owner-approved); the browser proof, the diff self-review and this record follow in a second commit (§12) |

---

## Contents

1. [Owner questions](#1-owner-questions)
2. [How this workbook runs](#2-how-this-workbook-runs)
3. [Cross-check against the code](#3-cross-check-against-the-code)
4. [Pre-flight (every batch)](#4-pre-flight-every-batch)
5. [Batch A — shared feedback and fields](#5-batch-a--shared-feedback-and-fields)
6. [Batch B — the cashier](#6-batch-b--the-cashier)
7. [Batch C — the floor and the manager](#7-batch-c--the-floor-and-the-manager)
8. [Task measures (proposal §12)](#8-task-measures-proposal-12)
9. [Suite plan](#9-suite-plan)
10. [Browser proof](#10-browser-proof)
11. [Found during the cross-check](#11-found-during-the-cross-check)
12. [Outcome record](#12-outcome-record)

---

## 1. Owner questions

Each question has options and a recommendation. Where the
spec already needed an answer, it was written to the
recommendation and marked "pending UQ2-n". A different
answer is a small doc edit before the build.

| ID | Item | Question | Options | Recommendation |
|---|---|---|---|---|
| UQ2-1 | C1 | With Cash chosen, what does **Record payment** do when the tendered amount is below the amount to collect, or empty? Today it submits, and the server refuses with "Tendered … is short of the … due." / "Cash needs the tendered amount." | (a) The button is **disabled**. The change box gives the reason ("Short by ¥246" / 「¥246不足」, or "Enter the amount received" / 「お預かり金額を入力してください」), the UX-C7 pattern. The server refusal stays as the backstop. (b) The button stays enabled, the box warns, and the server refuses as today | (a): the mistake is prevented before the tap (D3), and Wave 1 already uses this pattern for Hold |
| UQ2-2 | C6 | Which items fill the register's top row? The proposal says "Recent and popular … the 8 most-sold items today". At opening nothing has sold yet, so the row would be empty | (a) **Popular today**: top 8 by quantity this business date at the branch. The row is hidden until the first sale. (b) The same, but before the first sale it falls back to the last 7 days, labelled "Popular this week" / 「今週の人気」. (c) Recent on this device: the last 8 items this register added | (a): one rule, honest label. (b) is a cheap later addition if the empty row bothers the morning shift |
| UQ2-3 | K6 | Where does the board's **first** preset come from on a new device? | (a) From the account's role: Kitchen → Kitchen, Service → Service, every other role and Custom → All. After that, the last choice is kept per device. (b) Always All the first time; then per device | (a): it is what the proposal describes, and a role-less (Custom) account loses nothing |
| UQ2-4 | M1 | Grouping Home under the sidebar's headings **reorders the tiles** (S-02 tile table). Tables & QR moves to Settings and Dashboard to Sales. Which badges? The proposal names four; the **Service** tile has none, though open calls are the most urgent thing on the floor | (a) The proposal's four: Orders, Kitchen, Billing, Printers. (b) The four plus **Service**: open staff calls plus orders ready to hand over ("2 calls · 1 ready" / 「呼出 2・提供待ち 1」) | (b): the Service role otherwise has no badge, and calls are what it must not miss |
| UQ2-5 | M6 | The proposal calls the list "**Today's** sold-outs". Should a flag set there clear by itself at the next business date? Today a sold-out flag stays until someone clears it | (a) No new rule. The list is a fast bulk editor of the existing flag. The title reads "Sold-outs" / 「品切れ」, the word "today" is dropped, and flags stay until cleared. An automatic reset, if wanted, comes with UX-M2 Open-the-day (Wave 4). (b) Flags set through this list clear automatically at the business-date change. This is a new product rule (§6.3 neighbour) and needs a column marking which flags were set "for today" (a migration) | (a): no silent rule change, no migration. (b) can be decided with M2, where the morning checklist lives |
| UQ2-6 | X3 | Which messages become **toasts**? | (a) **Action results** become toasts and leave the page: "Saved.", "Reprint queued", "Floor order saved", "{n} items updated", and the like. **State explanations and refusals** stay inline: stale form, refused action, field errors. A toast never carries an error. (b) Toasts are added beside the existing inline flashes, and nothing is removed | (a): one place to look for "it worked", and nothing important can vanish after 3 s |

**Recorded without a question (rule already settled).**
Every string X3, X7 and C1 touch is moved into the EN/JA
catalogues as it is touched (CLAUDE.md: no hard-coded
strings). That brings part of UX-X1 (Wave 3) forward:
about 30 empty-state texts and the "Saved." flash. The
rest of X1 stays in Wave 3.

### 1.1 Answers

| ID | Answer | Lands in |
|---|---|---|
| UQ2-1 | (a) Record payment disabled on a short or empty cash tender, the change box as the reason; server refusal kept as the backstop | Batch B (C1) |
| UQ2-2 | (a) Popular today: top 8 by quantity this business date; hidden until the first sale | Batch B (C6) |
| UQ2-3 | (a) First preset from the role (Kitchen → Kitchen, Service → Service, others → All); then per device | Batch C (K6) |
| UQ2-4 | (b) Four badges plus Service (open calls · ready to hand over) | Batch C (M1) |
| UQ2-5 | (a) No new rule: a bulk editor of the existing flag, titled "Sold-outs" / 「品切れ」; any reset is decided with UX-M2 | Batch C (M6) |
| UQ2-6 | (a) Action results become toasts; state explanations and refusals stay inline | Batch A (X3) |

---

## 2. How this workbook runs

| Step | Rule |
|---|---|
| 1 | The owner answers §1. The specs are adjusted where an answer differs from the recommendation |
| 2 | Three batches, A → B → C. Each batch is built, has its suite checks added, passes every suite, gets its browser proof (EN + JA at 390 / 768 / 1440) and a self-review of the final diff. It is then presented. Commit only after the owner's approval; never push |
| 3 | Batch A goes first because B and C use its toast, number-field and empty-state patterns |
| 4 | Each check below has an ID (UW2-nn). Its outcome is recorded in §12 with the evidence (suite line, screenshot, or measure) |
| 5 | A failure found in the browser proof is fixed in the same batch and recorded in §12 as a judgment call or review finding |

---

## 3. Cross-check against the code

State at `94291b0`, read 2026-12-12.

| Item | Today | Wave 2 work |
|---|---|---|
| C1 S-12 | Partly done. A JS keypad exists (digits, 00, ⌫, quick keys that **add**, Exact, Clear) under a method `select`, with a change readout and confirm sheets. The amount field for DV-20 is always visible | Panel layout: big To collect, Cash/Card toggles over the select, change box with Short by, Record disabled per UQ2-1, "Pay part of the bill" disclosure. The page stays one column (owner decision 2026-12-04, found in admin.css; the proposal sketch's right column is not built). The keypad is reused, not rewritten |
| C1 S-08 | Not done. Pay now has a plain method `select` and a tendered text field: no keypad, no live change | Same panel inside the slip; To collect = slip total |
| C3 | Not done. A tile is one `<a>` to S-12 | Tile becomes a card with two links; Take payment opens `#bill-pay` |
| C6 | Not done. No popular row | New repository query (top 8 by quantity, business date, branch, excluding cancelled orders and voided sessions); filter by the register's own availability rule |
| K6 | Not done. The board has client-side tabs (All / In flight / Printing problems). Rows carry `data-board-row` but not their status or kind | Rows gain `data-status` and `data-kind`; preset control; role default rendered by the server, choice kept in `localStorage` |
| M1 | Not done. 23 tiles in one flat `nav` (the S-02 table lists 22: Audit log is the 23rd). The dashboard (S-30) already has alert counters, but they are not on Home | Group by the four headings; a badge fragment refreshed every 30 s (`/admin/home/tiles`; review W2-F1) |
| M6 | Not done. One-item toggle per row (`menu_item.sold_out`, detail "sold out" / "back on sale"). Stock-out is derived from `stock_quantity = 0`, separate from the flag | Sheet + one bulk route in one transaction; stale check per item |
| X3 | Not done on staff pages. 33 files render an `admin-flash`. Staff pages have **no** connection-error handling (the customer `app.js` has one) | Toast host in the base layout, `HX-Trigger` toast events from the server for action results, a staff `htmx:sendError` toast, a spinner on in-flight submit buttons |
| X4 | Partly done. 29 fields are already numeric text; 15 are still `type="number"` (§11 F3). Steppers exist; their ± are not all ≥ 44px | Convert the 15; separators on yen fields, stripped on submit; stepper sizes and names |
| X7 | Partly done. 38 empty texts exist, mostly English literals, and few offer an action | Catalogue each, and add the next action where the user may take one (§5.3 table) |

---

## 4. Pre-flight (every batch)

| Step | Detail |
|---|---|
| 1 | `git status`: only this wave's files changed; the untracked `.claude/` folder is not staged |
| 2 | `. ~/.cargo/env`, `scripts/check.sh` green on the baseline |
| 3 | No migration is planned. If UQ2-5 is answered (b): `scripts/backup_db.sh` first, proven by a scratch restore, then `touch app/src/lib.rs` |
| 4 | Restart only with `scripts/lib.sh` `restart_app`; poll healthz. Never a broad kill; :3000 and :3100 are untouched |
| 5 | Log in once per suite through the lib helpers (cookie jar); never hand-probe login |
| 6 | After the battery: `scripts/cleanup_fixtures.sh`, then confirm branch 1 still has 43 items, 9 categories, 18 tables and shop name TIMuRu |

---

## 5. Batch A — shared feedback and fields

### 5.1 UX-X3 One feedback system (after UQ2-6)

| ID | Expected result |
|---|---|
| UW2-01 | Saving the shop profile shows a toast "Saved" / 「保存しました」 with `role="status"`. It is at the bottom centre at 390 and top right at 1440, and it closes after 3 s or on tap / Esc |
| UW2-02 | Two quick saves show one toast (the newer replaces the older), never a stack |
| UW2-03 | A stale or refused action still shows its inline message. That message stays until dismissed and is never a toast |
| UW2-04 | With the app stopped, a board action shows the connection toast "Couldn't reach the server. Nothing was changed." / 「サーバーに接続できませんでした。変更は行われていません。」, which stays until dismissed; the page is unchanged |
| UW2-05 | A submit button in flight shows a spinner before its label and keeps its width (no layout shift), and it is disabled (P2 unchanged) |
| UW2-06 | No-JS: a form posted without htmx still redirects with the message on the page (the PRG notice), now catalogued |

Toast list (UQ2-6 (a)): Saved (shop, notices, pages,
printers, staff, branch, category, item, option) · Reprint
queued · {n} reprints queued · Floor order saved · Call
resolved · {n} items updated (M6). Every other
`admin-flash` stays inline and is listed per file in
§12.1.

### 5.2 UX-X4 Number fields

| ID | Expected result |
|---|---|
| UW2-07 | No staff template has `type="number"`: the 15 in §11 F3 are numeric text fields with `inputmode="numeric"` and `autocomplete="off"` |
| UW2-08 | Typing 12500 in a yen field (tendered, price, discount value, cash in/out) shows `12,500`; the posted value is `12500` (checked on billing pay, which refuses commas server-side) |
| UW2-09 | Quantity fields show no separators |
| UW2-10 | Every ± stepper button measures ≥ 44 × 44 px at 390 and has the accessible name "Increase quantity" / 「数量を増やす」 and "Decrease quantity" / 「数量を減らす」 |
| UW2-11 | No server parser changes: the suites for billing, register, counter_entry and stock pass unchanged |

### 5.3 UX-X7 Empty states

| ID | Expected result |
|---|---|
| UW2-12 | Every empty text in the table below renders from the catalogue in EN and JA |
| UW2-13 | Where an action is listed, it is a link or button the user's permissions allow. Without the permission only the text shows (checked with a Cashier on Tables) |

| Page | EN | JA | Action (permission) |
|---|---|---|---|
| S-25 Tables | No tables yet | テーブルがまだありません | Add a table (`tables`) |
| S-11 Billing floor | No tables yet | テーブルがまだありません | Add tables → S-25 (`tables`) |
| S-11 List | No sessions to bill | 会計待ちのセッションはありません | — |
| S-08 Slip | No items yet — tap a product to add it | まだ商品がありません — 商品をタップして追加 | — |
| S-10 / held strip | No held receipts | 保留中の伝票はありません | — |
| S-05 Board | No orders match | 該当する注文はありません | Clear the filters (when filtered) |
| S-12 Payments / Refunds / Items | No payments yet · No refunds recorded · No items | 支払いはまだありません・返金の記録はありません・商品はありません | — |
| S-18 Items | (existing catalogue text) | 〃 | New item (`menu`) |
| S-21 Options / values | No option groups match · No values yet. A group with no values is not offered to customers. | 該当するオプションはありません・値がまだありません。値のないグループはお客様に表示されません。 | New option group (`menu`) |
| S-20 Item options | No option groups attached to this item yet | このアイテムにはオプションがまだありません | Attach a group (`menu`) |
| S-28 / S-29 Notices, Pages | No notices yet · No content pages yet | お知らせはまだありません・ページはまだありません | New notice / New page (`content`) |
| S-36 / S-38 Staff, Sessions | No staff accounts match · No active staff sessions | 該当するスタッフはいません・ログイン中のセッションはありません | — |
| S-39 Branches | No branches yet | 店舗がまだありません | — |
| S-14 Cash | No cash movements recorded today | 本日の入出金はありません | — |
| S-15 / S-31 Closing, reports | No check or close recorded for this date yet · No days / item sales / category sales in this period · No captured payments / taxable sales on this date | (catalogue) | — |
| S-35 Audit | No audit entries match | 該当する記録はありません | — |

---

## 6. Batch B — the cashier

### 6.1 UX-C1 Payment panel (after UQ2-1)

| ID | Expected result |
|---|---|
| UW2-14 | S-12 on a ¥2,754 requested bill: To collect ¥2,754 in large type (≥ 32px); Cash pressed by default; keypad 3 0 0 0 → tendered ¥3,000, change box ¥246 |
| UW2-15 | Quick keys still add: +¥1,000 twice then +¥5,000 → ¥7,000 (SA-11-01 kept) |
| UW2-16 | Tendered ¥2,000 → box "Short by ¥754" / 「¥754不足」 in danger colours; Record payment disabled with the box as its description; an empty tendered field disables it with "Enter the amount received" (UQ2-1 (a)) |
| UW2-17 | A crafted short-tender post is still refused by the server (backstop unchanged) |
| UW2-18 | Card hides the tendered row, keypad and change box; Record payment records a card payment; the posted `method` is `card_external` |
| UW2-19 | Pay part of the bill: ¥1,000 by card → remaining ¥1,754, the session stays open, To collect follows the typed part (DV-20 kept) |
| UW2-20 | Record → the confirm sheet (UX-X2) → the change card (UX-C2) as in Wave 1 (UW1-44 still passes) |
| UW2-21 | S-08 takeout Pay now: the panel shows To collect = slip total; cash 3000 on ¥2,500 → change ¥500 → Record payment & place records one payment and places the order (SA-19-01 kept) |
| UW2-22 | S-12 stays one centred column at every width (owner decision 2026-12-04); "Go to payment ↓" reaches the panel at 390, 768 and 1440 |
| UW2-23 | Without JS (htmx and admin.js blocked) the plain select and fields post and record as today |
| UW2-24 | Both panels after an htmx swap of `#bill-body` or `#current-order` are rebuilt once (no double keypad) |

### 6.2 UX-C3 Take payment on the tile

| ID | Expected result |
|---|---|
| UW2-25 | A Bill requested, a Bill started and a Paying at register tile each show Take payment / 会計する; Occupied and Free tiles do not |
| UW2-26 | Take payment opens `/admin/billing/{id}#bill-pay` with the panel in view at 390; the tile body still opens the page top |
| UW2-27 | The tile has no link inside a link (the validator in the rig checks for nested `a`). Long-press rearrange still works and does not follow either link |
| UW2-28 | The 30 s tile refresh keeps the button |

### 6.3 UX-C6 Popular today (after UQ2-2)

| ID | Expected result |
|---|---|
| UW2-29 | Fixture: today 3 × Butter chicken, 2 × Beer, 1 × Dal on branch 1 → the row shows Butter chicken, Beer, Dal in that order |
| UW2-30 | A cancelled order's lines and a voided session's lines do not count |
| UW2-31 | An item marked sold out, inactive, or outside its window does not appear even if it sold most |
| UW2-32 | Another branch's sales do not count; yesterday's sales (before the business-date cutoff) do not count |
| UW2-33 | No sales today → no row (no heading, no empty box) |
| UW2-34 | Typing in the search box hides the row; clearing it shows the row again |
| UW2-35 | A tile with options opens the item sheet (S-09); a tile without adds 1 line |
| UW2-36 | At most 8 tiles; ties are ordered by name |

---

## 7. Batch C — the floor and the manager

### 7.1 UX-K6 Board presets (after UQ2-3)

| ID | Expected result |
|---|---|
| UW2-37 | Each board row carries `data-status` and `data-kind` |
| UW2-38 | A Kitchen-role account on a clean device sees Kitchen pressed: placed and cooking rows only, no staff-calls section |
| UW2-39 | A Service-role account sees Service: ready rows, dine-in cooking rows and the calls section; placed rows are hidden |
| UW2-40 | A Cashier, an Owner and a Custom account see All |
| UW2-41 | Choosing All, then reloading, keeps All on that device (`localStorage` key `board-preset`); clearing storage returns to the role default |
| UW2-42 | The printing-problems banner shows under every preset |
| UW2-43 | The 30 s refresh keeps the preset. Tab counts stay DV-8 whole-set counts (a client-side view cannot recount other pages; see §12) |
| UW2-44 | An empty preset shows "Nothing for Kitchen right now." / 「キッチンの対象はありません。」 with Show all |

### 7.2 UX-M1 Grouped Home with badges (after UQ2-4)

| ID | Expected result |
|---|---|
| UW2-45 | Owner: four `h2` headings in sidebar order (Register, Sales, Products, Settings), with the tiles listed in S-02 under each |
| UW2-46 | Cashier: only Register, with tiles 1, 2, 7 and 9 (S02-A1 kept) |
| UW2-47 | Fixture of 2 placed + 1 cooking → Orders "3 in flight", Kitchen "2 new"; 1 requested bill → Billing "1 waiting"; 1 failed print today → Printers "1 problem" (danger); with UQ2-4 (b), 1 open call → Service "1 call" |
| UW2-48 | With nothing pending, no badge renders |
| UW2-49 | Each figure equals the one shown by the screen it opens (board count, KDS placed, billing summary, print panel) |
| UW2-50 | A new placed order makes the Kitchen badge change within 30 s, without a reload; the poll stops while the tab is hidden |
| UW2-51 | A test print job never adds to the Printers badge (UNRESOLVED_FAILED) |
| UW2-52 | The badge is part of the link name ("Orders, 3 in flight") |

### 7.3 UX-M6 Sold-outs list (after UQ2-5)

| ID | Expected result |
|---|---|
| UW2-53 | The sheet lists every active item of the branch by category, in menu order, with the current flag ticked |
| UW2-54 | Tick two items and untick one → Save (3 changes) → three `menu_item.sold_out` audit rows; the customer menu shows the two as sold out and the third on sale |
| UW2-55 | A tracked item at stock 0 is ticked, locked, and reads "Out of stock — adjust stock" |
| UW2-56 | Stale: item toggled on the Items page after the sheet opened → Save changes nothing and shows the stale message |
| UW2-57 | A crafted post for another branch's item → 404, and nothing changes |
| UW2-58 | A Cashier (no `menu`) does not see the button; a crafted post → 403 (rbac suite) |
| UW2-59 | Save shows the toast "Changes saved: {n}" (X3); Save is disabled at 0 changes |

---

## 8. Task measures (proposal §12)

Recorded with a stopwatch and a tap count on the showcase
data, before (at `94291b0`) and after.

| Task | Target | Before | After |
|---|---|---|---|
| Take a cash payment for a requested bill (from the floor tile to the change card) | ≤ 3 taps after opening the tile | — | — |
| Takeout Pay now, cash, 2 popular items | Fewer taps than before; recorded | — | — |
| Find today's failed print and reprint it | ≤ 2 taps from Home (kept from Wave 1; the badge now shows it) | — | — |
| Mark 3 items sold out at opening | Recorded (before: 3 rows × 1 tap + scroll; after: 1 sheet, 4 taps) | — | — |

---

## 9. Suite plan

| Suite | New checks |
|---|---|
| `test_reskin.sh` or a new `test_ux_wave2.sh` | X3 toast markup and `HX-Trigger` headers (UW2-01…06), X4 no `type="number"` (UW2-07), X7 catalogue rendering in JA (UW2-12, 13) |
| `test_billing.sh` | UW2-14…20, 25…28 (markup and server backstop) |
| `test_counter_entry.sh` | UW2-21, 29…36 |
| `test_dashboard.sh` | UW2-45…52 |
| `test_kitchen.sh` / board checks | UW2-37…44 (markup and role default) |
| `test_menu.sh` / `test_stock.sh` | UW2-53…57, 59 |
| `test_rbac.sh` | UW2-58, badge visibility per role |
| `test_i18n.sh` | Every new key has EN and JA; the catalogue lint (at most one `{}`) passes |

All 22 existing suites must stay green. Counts are
updated in CLAUDE.md after the wave.

---

## 10. Browser proof

Rig: `~/workspace/ux-wave2-2026-12-12/` (copied from the
Wave 1 batchC rig). For each batch, at 390, 768 and 1440,
in EN and JA:

| Batch | Screens |
|---|---|
| A | A toast on save (phone and desktop placement), the connection toast, a spinner mid-flight, three empty states |
| B | S-12 panel (cash with change, short, card, part pay), S-08 Pay now panel, floor tiles with Take payment, popular row |
| C | Board under each preset, Home grouped with badges, sold-outs sheet (locked row, stale message) |

JS-driven checks (keypad, preset memory, badge refresh,
toast timing) are scripted in the rig and timed.

---

## 11. Found during the cross-check

| ID | Finding | Handling |
|---|---|---|
| F1 | S-08 Pay now has no keypad and no live change, though the spec (§7.6) promised the same tendered behaviour as S-12 | Closed by C1 (Batch B) |
| F2 | Staff pages have no connection-error handling. README §1.3 "Offline" is unmet on staff pages | Closed by X3 (UW2-04) |
| F3 | 15 `type="number"` fields: printers_form (kitchen_port, counter_port), slip (quantity, discount_value, bill_discount_value), item_form (low_stock_threshold, initial_stock), bill_body (return qty), bill_discount_form (value), item_stock_block (quantity), item_sheet (quantity), counter_entry (price_yen, quantity), item_row (quantity), counter_entry_item (quantity) | Closed by X4. Ports are not yen: numeric text, no separators |
| F4 | Server yen parsers differ. Register `parse_amount` and counter-entry `parse_yen` accept commas; billing `empty_as_none_i64` and the board's `Option<i64>` do not | The client strips separators before posting (X4). The parsers are not changed (no server change in Wave 2) |
| F5 | About 30 empty texts and the "Saved." flash are English literals | Catalogued as touched (§1, recorded rule) |
| F6 | Home has 23 tiles; the S-02 table lists 22 (Audit log missing) | S-02 table corrected with M1 |
| F7 | The sidebar's Products group links "Menu" to `/admin` (Home) and has no Categories link, while Home has a Categories tile | Raised, not changed: a navigation change outside M1's scope. Owner to decide whether the sidebar gains Categories |
| F8 | Spec §9 still said test print was "pending UQ-4" | Corrected 2026-12-12 to the built rule |

---

## 12. Outcome record

**Commits.** `5068838`: all three batches (A: X3 X4 X7; B: C1
C3 C6; C: K6 M1 M6), the suite and the spec text. The owner
approved it before the browser proof and this record were
done; the commit message says so. This record, the browser
proof result and the suite counts follow in a second commit.

**Suites** (2026-12-12, each standalone after a restart):

| Suite | Result | Note |
|---|---|---|
| ux_wave2 (new) | 45 / 45 | Server and markup checks; six added after the first record (UW2-09, 11, 32, 33, 35, 51) |
| 20 existing suites | all pass | dine_in 83, takeout 42, billing 57, kitchen 36, counter_entry 31, dashboard 61, rbac 148, tamper 105, branches 51, i18n 24, reskin 45, stock 29, menu 40, options 19, cms 23, staff 36, locking 14, tax 7, reconcile 24, printer_settings 21 |
| register | 36 / 36 | In the battery, RG-02 and RG-07 failed: at 13:46 the owner gave the install account (admin 1) `register_admin`, and both checks assumed it lacked it. The owner kept the grant. The checks now use a cashier fixture that bills without `register_admin` (one new setup check), and RG-02 counts only floats its own run records. The ¥777,777 float the battery recorded under admin 1 (cash_movements 363) was deleted by the owner's decision, after a pg_dump (`restaurant_order_20261212_145826_pre_float363.dump`) |
| printing | 31 / 31 | In the battery, P-30 (and on one rerun P-28) failed: kitchen jobs left queued by the suite before were still retrying and printed on this suite's test printer, and the check read one of them. Not a Wave 2 fault. Run after `cleanup_fixtures.sh` on a quiet queue, the suite passes |

CLAUDE.md's register count is corrected to 36: it said 39
after Wave 1 Batch C, but that commit did not touch the suite,
which ran 35.

**Browser proof** (`~/workspace/ux-wave2-2026-12-12/`,
`proof.py`, screenshots in `after/`): **195 / 195** at 390,
768 and 1440 in EN and JA (168 in the first run, 27 added for
the checks below). Covered: toast placement (bottom
on phones, top right from 768) and the ~3 s close; the
connection toast staying until Esc; the spinner on the clicked
button with no width change; yen separators while typing;
empty board; Take payment on the requested tile (≥ 44 px);
the panel (keypad 3,000 on ¥2,754 → ¥246 change, short →
Record disabled, Card hides tendered); S-08 Pay now panel and
Popular today (hidden while searching); presets (Kitchen shows
placed and cooking only; a Kitchen-role account starts there;
the choice survives a reload); the four Home groups and a
Kitchen badge refreshing without a reload; the sold-outs
filter and the live save count; no horizontal scroll on any
of these pages.

**Coverage of UW2-01…59.** The first record claimed more than
was tested: 16 checks had no test. All 59 are now covered:

| Checks | How |
|---|---|
| UW2-09, 11, 32, 33, 35, 51 | Suite. 09: no quantity field carries the yen formatter (and in the browser, typing 1234 stays 1234). 11: `parse_amount`, `parse_yen` and `empty_as_none_i64` unchanged since `94291b0`. 32: a 60-unit sale moved two days back is absent while a 45-unit sale today is listed. 32/33: switched to a quiet active branch, the page shows no Popular row and no heading. 35: an item with options opens the item sheet from Popular. 51: a failed test print leaves the Printers badge unchanged |
| UW2-02, 15, 22, 24, 28, 42, 43, 44 | Browser. 02: two quick toasts leave one, the newer. 15: +￥1,000 twice, +￥5,000 → 7,000. 22: S-12 sections share one left edge and sit centred at 390, 768 and 1440. 24: after an htmx swap of `#bill-body`, one keypad and one toggle group. 28: the tile refresh keeps Take payment. 42: the print-problems section shows under All, Kitchen and Service. 43: a board refresh keeps Kitchen and its rows. 44: Service on a table with only placed orders says "Nothing for Service right now." / 「サービスの対象はありません。」, and Show all returns to All |
| UW2-06, 23 | Browser with JavaScript off. 06: the shop form posts plainly and the page shows 「保存しました。」 / "Saved." (the profile row was unchanged apart from its save time). 23: the plain select and fields record a ￥500 cash payment with 1,000 tendered |

A first version of the UW2-33 check passed falsely: the switch
to an inactive branch was refused and the page stayed on branch
1, which happened to have no sale at that moment. The check now
picks an active branch and confirms the page shows it.

**§8 measure.** Cash payment from the floor at 390 (JA): 3
taps after Take payment (Exact, Record, confirm), 0.4 s from
arrival to the change card.

**Fixed during the proof** (in `5068838`): jumping to
`#bill-pay` slid the panel's top under the sticky top bar
(69 px tall). `html { scroll-padding-top: 80px }` now clears
it on every anchor jump. UW2-26 now checks the panel sits
below the bar.

**Self-review** of the diff found no defect, and the added checks found none. Checked: the
sold-outs save (one transaction, rows locked, stale check
on the changed rows, branch-scoped, unknown or foreign item
→ 404); the Home badges reuse the board's counts and the
print-problems filter, which excludes test prints (UW2-51);
the S-08 Pay now button is the panel's own, so Pay at pickup
never blocks Place order; a request that re-enables the
panel's button is re-blocked on settle. A crafted post can set
`is_sold_out` on a stock-0 (locked) row. That matches the
existing single-item toggle, and the item stays sold out
either way.

**Judgment calls** (owner may revisit):

| Item | Call |
|---|---|
| K6 counts | The tab counts stay the DV-8 whole-set counts and do not follow the preset (UW2-43 reworded): a preset is a view over the rendered page and cannot recount other pages |
| M6 | Built as its own page, `/admin/items/sold-outs`, per UQ2-5 (a) |
| X3 inline notices kept | The placed-order text, the register cash and closing PRG notices (they mix refusals with successes), and the table one-time URL notice stay inline, not toasts |
| X1 deferred | The billing producers' English messages, and English labels still on S-08 (Order entry header, Tile/List/Search, Customer name, Receipt info, Hold label, bill discount fields) and the "Staff calls" heading, are Wave 3 X1 |
| Plurals | English badge and toast strings are count-neutral ("{n} failed", "Changes saved: {n}") |
| Keypad | Digits, 00 and ⌫ (no 000 key); the spec says so |

**Open for the owner.** F7 (the sidebar has no Categories
link). Held-receipt residue: the S-08 held list shows 9 empty
drafts left by the suites. `cleanup_fixtures.sh` removes only
drafts that hold fixture items, so empty ones stay.
