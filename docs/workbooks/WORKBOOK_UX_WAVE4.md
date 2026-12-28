# Workbook — UX Wave 4 (guided setup and close)

| | |
|---|---|
| **Purpose** | Build the nine Wave 4 items of `docs/UX_IMPROVEMENT_PROPOSAL.md` (§11): UX-M2, M4, M5, K3, K5, X6, C5, C8, G8 |
| **Opened** | 2026-12-12 (draft); moved to the main tree 2026-12-13 |
| **Baseline** | HEAD `4f010c0` (UX Wave 5 `149b6d3`, suite fix `cbcf282`, Rail order card `4f010c0`; all committed) |
| **Approval** | Waves 2–4 approved by the owner 2026-12-12 ("complete them"; spec §17). Questions settled 2026-12-12 (§1) |
| **Specs** | `RESTAURANT_ORDER_SPEC.md` §17 (2026-12-12 entry) · `docs/pages/staff-shell.md` (M2, X6) · `staff-register.md` (M4) · `staff-menu.md` (M5) · `staff-orders.md` (K3, K5) · `staff-counter.md` (C5, C8) · `customer-takeout.md` (G8) |
| **Money** | **No Wave 4 item changes how money is calculated.** One closing rule is added and was settled by the owner (UQ4-3): a Z needs a count or a recorded reason. C8 Undo puts back the same unplaced lines, at the same prices. X6 never re-sends a write. If a build step seems to need any other money change, it stops and goes to the owner |
| **Data** | One migration, **59** (M2): the per-branch "not applicable" marks. Before it is applied: a full `pg_dump` proven by a scratch restore. Nothing else is stored anew: C8's Undo snapshot lives in the staff session for its 5 seconds; G8 lives on the guest's phone |
| **Status** | Building on the main tree, in the owner's order: K3 → K5 → C8 → G8 → C5 → M5 → M2 → X6 → M4 |

---

## Contents

1. [Owner questions — settled](#1-owner-questions--settled)
2. [How this workbook runs](#2-how-this-workbook-runs)
3. [Cross-check against the code](#3-cross-check-against-the-code)
4. [Pre-flight](#4-pre-flight)
5. [Kitchen and floor (K3, K5)](#5-kitchen-and-floor-k3-k5)
6. [Counter entry (C8, C5)](#6-counter-entry-c8-c5)
7. [Guest takeout (G8)](#7-guest-takeout-g8)
8. [Setup and close (M5, M2, M4) and the connection (X6)](#8-setup-and-close-m5-m2-m4-and-the-connection-x6)
9. [Suite plan](#9-suite-plan)
10. [Browser proof](#10-browser-proof)
11. [Outcome record](#11-outcome-record)

---

## 1. Owner questions — settled

Answered by the owner on 2026-12-12, before this workbook existed;
all approved as recommended. Recorded here as settled. They supersede
the draft questions first written in this file.

| ID | Item | Settled answer |
|---|---|---|
| UQ4-1 | M2 | The **setup checklist** shows on Home to any staff member who can fix an incomplete item, with a link to each fix. It vanishes when complete and reopens from Settings. A printer is "done" only after a **successful test print** |
| UQ4-2 | M2 | Every checklist item can be marked **not applicable** |
| UQ4-3 | M4 | The guided day-end **wraps** the existing closing functions: same endpoints, same DV-6 rules, no second closing implementation. Steps go in any order, with Z last. The **count is required before Z** unless a reason is recorded. Open bills at close keep the DV-6 warning rule |
| UQ4-4 | M5 | The item form's live preview shows the guest card in **Japanese and English side by side**; quick register unchanged |
| UQ4-5 | K3 | All-day counts = **Placed + Cooking**, per item, options rolled in; shown on the **Kitchen and All** presets |
| UQ4-6 | K5 | Service view = **one card per table**, sorted by the **oldest unhandled event** at the table |
| UQ4-7 | X6 | **Hard rule:** reconnect retries apply to **reads and polls only**. Writes are never blindly re-posted: the outcome is verified with the server, with a checking state shown until it is known |
| UQ4-8 | C5 | Keyboard and scanner on **counter entry only**. An unknown barcode shows not-found and stays in search. A **sold-out item is never added by scan** |
| UQ4-9 | C8 | Undo line removal covers **draft and counter lines only** (5 s, the exact lines restored); placed-order removals keep their audited path |
| UQ4-10 | G8 | Takeout name and phone are stored **on the device only** (browser local storage), prefilled with a visible "saved on this phone — clear" control, never auto-submitted. This replaces the proposal's session-only wording; the proposal record and the spec are corrected to match |

**Build order (owner):** K3 → K5 → C8 → G8 → C5 → M5 → M2 → X6 → M4
(money-adjacent last, on a settled base).

**Timing (owner, 2026-12-12):** the spec, workbook and build start once
the Wave 5 build is committed, on the main tree; never two builds on one
tree. Wave 5 landed 2026-12-13 (`149b6d3`); this file moved from the
draft worktree the same day.

**Recorded without a question (rule already settled).**
- **Wording:** the Japanese wording is drafted during the build, and
  each batch is presented with an EN | JA table.
- **Tag placement:** Wave 5's diet and allergen tags go in M5's Basics
  section.

---

## 2. How this workbook runs

- **One tree, one database.** Built on the main tree, against `restaurant_order` and :3200, restarted only through `scripts/lib.sh restart_app`. The Wave 5 session has finished and released the window (2026-12-13).
- **Process.** Specs written from §1 → build in the owner's order → `scripts/check.sh` after each item → the suite and browser proof (§9, §10) → outcome record (§11) → presented. **No commit and no push** without the owner's approval.
- **Each item lands separately** in the shared files: `staff_text.rs`, `admin.js` and `admin.css` get one labelled block per item ("UX-K3", …).
- **Wording.** Every new string is EN+JA in the catalogues. Each batch's new wording is listed EN | JA in §11.

---

## 3. Cross-check against the code

State at `4f010c0`, read 2026-12-13.

| Item | Today | Change |
|---|---|---|
| K3 | Kitchen display (`kds_board.html`, polled 5 s, always English): Placed / Cooking / Ready columns of kitchen-target lines, plus a leftovers strip for open orders from before the business day. Orders board: presets All / Kitchen / Service (client-side) | A one-line "all day" strip built in the same poll: today's Placed + Cooking kitchen lines summed **per menu item** (options rolled in), most first. On the kitchen display, and on the orders board under the All and Kitchen presets (hidden under Service). Leftovers are not counted |
| K5 | `service_board.html`: separate panels for Open calls, Ready for pickup (takeout), To serve (dine-in Cooking), Just served. Calls carry Wave 5's reasons and `alert_key` | Open calls and To serve merge into one card per table, cards ordered by the table's oldest unhandled event (a call's time, or an order's placement time). Inside a card: the calls (with reasons and Resolve) and the orders (with Mark served). Ready for pickup and Just served stay as they are |
| C8 | Slip lines (unplaced cart lines of a draft or a table's counter cart): Remove posts quantity 0; Delete selected asks a confirm sheet | Remove and Delete selected act at once, without a confirm; the slip shows "Removed n lines · Undo" for 5 s. Undo puts the **same** lines back (item, quantity, options, note, discount, tax kind, custom fields, position). The server keeps the removed lines in the staff session for the window; after it Undo is refused. Placed-order lines are not on the slip and keep their audited path |
| G8 | `takeout_cart.html` checkout: `name`, `phone`, posted to `/takeout/checkout`; the done page follows a successful order | Prefilled from this phone's `localStorage`; stored only once the done page confirms the order; a visible "Saved on this phone · Clear" control; never auto-submitted; nothing on the server |
| C5 | Counter entry: a search box (`data-pos-search`) filters tiles; tiles post an add or open the option sheet; sold-out tiles are inert; `menu_items.barcode` exists but no page uses it | Desktop keys on counter entry only: `/` focuses search, ↓/↑ move a highlight over the visible tiles, Enter acts on it exactly as a tap; a scanner's keystrokes + Enter matching a tile's barcode act on that tile; an unknown code shows "No item with barcode …" and stays in search; a sold-out code shows the sold-out note and adds nothing; F9 presses the slip's main button |
| M5 | `item_form.html`: Basics (category, names, descriptions), Price and printing (price, cost, code, barcode, tax class, printer), Display (highlight, order, sold out, active), Wave 5's Allergens and dietary, Availability, Stock | **Basics** open: category, name, English name, descriptions, price, tax class, active, sold out, then Wave 5's tags. **Advanced** in a `<details>`: code, barcode, cost, printer station, highlight, display order, availability, stock; it opens itself when a field inside has an error. Beside the form at ≥ 1180px: the guest menu card in Japanese and English side by side, updated as you type. Quick register unchanged |
| M2 | Home (`dashboard.html`) has tiles and badges; nothing tracks setup | A setup checklist card at the top of Home (§8, W4-30…). Done-state is read from the data; only the "not applicable" marks are stored (migration 59). Reachable from Settings at any time |
| X6 | `admin.js connectionLost`: an error toast on `htmx:sendError`/`htmx:timeout` (polls ignored). Guest `app.js`: an error toast | A slim "Reconnecting…" bar while requests fail; reads and polls retry with back-off; a failed **write** is never re-sent: the page asks the server for the outcome and shows "Checking…" until it knows |
| M4 | `register_closing.html`: open-bills section, one count form (X-check `/closing/check`, Close `/closing/close` with a confirm), history. A Z with an empty count records counted ¥0 | The same form and posts, presented as four steps with a progress row: ① Open bills ② X-check ③ Count ④ Close (Z). Steps in any order; Close is last. **New rule (UQ4-3):** the server refuses a Z with no count unless a reason is given; the reason is kept in the closing's note and the audit. Open bills keep today's DV-6 acknowledgement |

---

## 4. Pre-flight

1. `. ~/.cargo/env`; `scripts/check.sh` green, apart from the known `cargo audit` advisories.
2. Showcase intact (branch 1: 43 items, 9 categories, 18 tables, shop name TIMuRu).
3. Before migration 59: a full `pg_dump` of `restaurant_order` to `~/backups/restaurant-order/`, proven by a scratch restore; then `touch app/src/lib.rs`.

---

## 5. Kitchen and floor (K3, K5)

| ID | Case | Expected |
|---|---|---|
| W4-01 | Three kitchen orders today: A = Butter chicken ×2 (mild), B = Butter chicken ×5 (hot) + Naan ×12, C = Naan ×1, all Placed or Cooking | The kitchen display strip reads "Butter chicken ×7 · Naan ×13" (most first; options rolled into the item) |
| W4-02 | Order B moves to Ready | Next poll: "Butter chicken ×2 · Naan ×1"; Ready lines are never counted |
| W4-03 | A counter-target line (a drink) in a Placed order | Not in the strip (the kitchen display counts kitchen lines only) |
| W4-04 | An open order from before today's business-day start | Shown in the leftovers strip as now, **not** counted |
| W4-05 | Nothing Placed or Cooking | No strip |
| W4-06 | Orders board, presets All and Kitchen | The same strip, in the account's language; under Service it is hidden |
| W4-07 | Table 5: a call (water) at 12:00, two dine-in orders Cooking placed 12:05 and 12:10; Table 2: one order placed 11:58 | Two cards: Table 2 first (11:58), then Table 5 ("Serve 2 · Call: water"); each order keeps Mark served, each call keeps Resolve |
| W4-08 | Resolve the call, then serve both orders | Same posts and permissions as today; the card shrinks, then disappears when nothing is left |
| W4-09 | A new call at a table that already has a card | Joins that card; the new-call alert still fires once (the call's `data-alert-id` is unchanged) |
| W4-10 | A takeout ready for pickup | Stays in the Ready for pickup panel |

## 6. Counter entry (C8, C5)

| ID | Case | Expected |
|---|---|---|
| W4-11 | Slip with Butter chicken ×2 (hot, note "no onion", ¥100 off, takeout tax) — Remove | The line goes at once, no confirm; "Removed 1 line · Undo" shows for 5 s |
| W4-12 | Undo within 5 s | The line is back exactly: item, quantity, option, note, discount, tax kind and its place in the list |
| W4-13 | Delete selected, 3 lines | No confirm sheet; "Removed 3 lines · Undo"; Undo brings all three back |
| W4-14 | Undo after the window (server check) | Refused, "Too late to undo"; nothing restored |
| W4-15 | Remove a line, then Place within 5 s | The order is placed without the line (the removal was already saved); Undo afterwards is refused |
| W4-16 | Undo posted twice (double tap) | The lines come back once |
| W4-17 | `/` on counter entry (desktop) | Search has focus; typing filters; ↓/↑ move a visible highlight; Enter acts on it as a tap (adds, or opens the option sheet) |
| W4-18 | A scanner types a known barcode + Enter | That item is added once (or its option sheet opens); search is cleared, ready for the next scan |
| W4-19 | Unknown barcode | "No item with barcode {code}"; nothing added; focus stays in search |
| W4-20 | Barcode of a sold-out item | "{name} is sold out"; nothing added |
| W4-21 | F9 | Presses the slip's main button as a tap would; nothing while a sheet is open or the slip is empty |
| W4-22 | Any other admin page | None of these keys do anything |

## 7. Guest takeout (G8)

| ID | Case | Expected |
|---|---|---|
| W4-23 | First checkout on a phone | Nothing prefilled; after the order is placed (done page), name and phone are stored on that phone |
| W4-24 | Checkout refused (e.g. bad phone) | Nothing stored |
| W4-25 | Next visit | Both fields prefilled, editable; "Saved on this phone · Clear" shows; the form is not submitted by itself |
| W4-26 | Clear | Both fields and the stored copy cleared; the control hides |
| W4-27 | Another phone, or a dine-in table | Nothing prefilled; nothing stored on the server |

## 8. Setup and close (M5, M2, M4) and the connection (X6)

| ID | Case | Expected |
|---|---|---|
| W4-28 | Item form, new item | Basics open with Wave 5's tags; Advanced closed; Save works with Basics only |
| W4-29 | Save with a bad barcode (inside Advanced) | The form comes back with Advanced open and the error on the field; every value kept |
| W4-30 | Item form at ≥ 1180px | Beside it, the guest card in Japanese and English side by side; name, English name, price, sold out and tags follow typing; at < 1180px no preview |
| W4-31 | Home, owner, a branch with no invoice number and no successful test print | The setup card: Shop details ✓, Invoice number (link), Business-day start, Printers (link: test print), Menu ✓, Tables and QR ✓, Staff ✓; "5 of 7 done" (EN and JA) |
| W4-32 | Step rules | Shop details: name, address and phone set. Invoice number: set. Business-day start: saved once on Shop settings. Printers: a test print that **printed**. Menu: ≥ 1 active item. Tables and QR: ≥ 1 table. Staff: ≥ 2 active accounts |
| W4-33 | "Not applicable" on Invoice number | Audited; the step counts as done; can be undone from the Settings checklist page |
| W4-34 | All steps done or not applicable | The card is gone from Home; Settings still opens the checklist |
| W4-35 | A staff member who cannot fix any open step | No card |
| W4-36 | A staff member who can fix some steps only | The card shows; only the steps they can fix are links |
| W4-37 | A test print that fails | Printers stays open |
| W4-38 | Day closing, today, two open bills | Progress row ① Open bills (2, links) ② X-check ③ Count ④ Close; the DV-6 acknowledgement as today |
| W4-39 | Run X-check, enter a count | ② and ③ show done; the live difference as today |
| W4-40 | Close with no count and no reason | Refused by the server, "Count the drawer, or give a reason"; nothing recorded |
| W4-41 | Close with no count and a reason | Recorded; the reason is in the closing's note and the audit; counted ¥0 as today |
| W4-42 | A closed date | The record as today, no steps |
| W4-43 | Connection lost while a board is open (requests blocked) | "Reconnecting…" within one poll; polls retry; the bar clears when one succeeds |
| W4-44 | A write (advance, pay, add) fails to send | Not re-sent. "Checking…" while the page asks the server; then the result is shown (done, or not done and the button live again); pressing again after reconnecting acts once |
| W4-45 | Guest pages | The same bar; the cart is never lost |
| W4-46 | Close with no count, a reason, and "carry forward" ticked (added 2026-12-28) | Refused by the server: count the drawer, or untick carry forward. No closing, no float for the next day, no audit row |
| W4-47 | The same with carry forward unticked | Closes as W4-41; the next business date has no float, so its "no float has been set" note shows |
| W4-48 | A drawer counted at ¥0 with carry forward ticked | Closes; the next business date's float is ¥0, because it was counted |
| W4-49 | Item sheet open on the menu, the visit ends (paid at the register), the guest taps Add to cart (2026-12-28) | The phone goes to "Your visit to this table has ended" (EN and JA); one blocked attempt is recorded, not one per tap |
| W4-50 | Item sheet: the add is answered with an error page or an empty answer | A message shows in the sheet, the button is live again, the sheet stays open with the guest's choices |

---

## 9. Suite plan

A new `scripts/test_ux_wave4.sh` for everything the server decides:
- K3: the strip counts and exclusions (W4-01…06);
- K5: the per-table grouping and order (W4-07…10);
- C8: removal, Undo, the window, double Undo (W4-11…16);
- C5: barcodes on the tiles, sold-out tiles inert (W4-18…20, markup);
- M5: the sections and the error reopening (W4-28, W4-29);
- M2: the step rules, N/A and the permissions (W4-31…37);
- M4: the steps' markup and the count rule (W4-38…42).

The keyboard, G8 and X6 are browser-side and proved in §10. The existing suites also run: kitchen, billing, counter_entry, dashboard, menu, takeout, i18n, then rbac and reskin.

## 10. Browser proof

At 390, 768 and 1440 in EN and JA:
- the kitchen strip and the orders-board strip;
- the service cards;
- Undo on the slip;
- counter entry keys and a simulated scanner (1440);
- the takeout prefill and Clear;
- the item form, with the preview at 1440;
- Home with the setup card, and the Settings checklist;
- day closing through the four steps;
- the Reconnecting bar and the Checking state, with requests blocked in the rig.

## 11. Outcome record

Built 2026-12-13 on `spec-alignment-phase-2` (main tree, after
Wave 5 landed), in the owner's order K3 → K5 → C8 → G8 → C5 →
M5 → M2 → X6 → M4. Not committed; for owner review.

### 11.1 Results per case

| Case | Result | Evidence |
|---|---|---|
| W4-01…04, 06 | Pass | suite (`test_ux_wave4.sh`); browser: strip on KDS and board, Service preset hides it (EN, JA) |
| W4-05 | Pass | browser part 2: a branch with nothing Placed or Cooking has no strip on either page |
| W4-07…09 | Pass | suite (cards, order, summary, alert id kept, shrink); browser: cards at 390/768/1440 |
| W4-10 | Pass (unchanged) | Pickups panel untouched; `test_ux_wave5`, `test_kitchen` green |
| W4-11, 12, 16 | Pass | suite: the restored row is byte-identical (`row_to_json`, option, note, ¥100 off, takeout tax, timestamps); browser: toast, Undo, identical row |
| W4-13 | Pass | suite: Delete selected (2) → "Removed 2 lines", Undo brings both; no confirm sheet |
| W4-14 | Pass | suite: Undo after 8 s → "Too late to undo.", nothing restored; browser: toast leaves after 5 s |
| W4-15 | Pass | suite: placed within the window → the order has no removed line; Undo then refused |
| W4-17 | Pass | browser part 2: `/`, ↓/↑ highlight, Enter adds |
| W4-18…20 | Pass | browser: known code adds, unknown → "No item with barcode 0000000000000" and focus kept, sold-out never added; a scanner burst with focus outside a field adds too |
| W4-21, 22 | Pass | browser part 2: F9 places once; nothing on an empty slip; `/` inert on Items |
| W4-23, 25, 26 | Pass | browser (390): stored only after the done page; prefilled with the note; never auto-submitted; Clear empties and forgets |
| W4-24 | Pass | browser part 2: a refused checkout (bad phone) stores nothing |
| W4-27 | Pass (by construction) | storage is per browser; dine-in pages carry no form for it |
| W4-28, 29 | Pass | browser: Advanced folded; an error inside it (display order) reopens it with the error; `test_menu` green |
| W4-30 | Pass | browser: JA and EN cards side by side at 1440, follow name/price typing, ticked tags show on both, "ask staff" per language; none below 1180 |
| W4-31…37 | Pass | suite on a fixture branch: card and "n of 7 done", links, failed vs printed test print, N/A counts + audit sentence + undo, unknown step 404, all settled → card gone and the page still opens, no-permission account (no card, 403), tables-only account (its step only is a link) |
| W4-38, 39 | Pass | suite: steps row; the X-check answer redraws it with ② done; browser part 2: ③ ticks when a count is typed |
| W4-40, 41 | Pass | suite on a fixture branch: refused with the message and nothing recorded; with a reason → counted ¥0, note "Not counted: drawer key lost / see manager", `register.close_uncounted` audit |
| W4-42 | Pass | suite: a closed date shows no steps |
| W4-46…48 | Pass (2026-12-28) | suite on a fixture branch. Before the fix W4-46 closed the day and set the next float to ¥0. Browser: the refusal shows at 390, 768 and 1440 in EN and JA, no sideways scroll, no page errors |
| W4-49, W4-50 | Pass (2026-12-28) | `item_sheet_proof.py` in test_ux_wave4, 390, 768 and 1440 in EN and JA. Before: no message, and two taps recorded two blocked attempts. After: the visit-ended page with one blocked attempt; a failed add shows its message in the sheet; no sideways scroll |
| W4-43 | Pass | browser: KDS offline → "Reconnecting…" within one poll; clears when back |
| W4-44 | Pass | browser: answer lost after the server acted → one post, "Checking…", reload shows it added once; never-arrived → one post, reload shows not added, pressing again adds once |
| W4-45 | Pass | browser part 2: guest page shows the same Checking bar, one post, the cart kept |

### 11.2 Suites (run standalone on :3200)

| Suite | Result |
|---|---|
| `test_ux_wave4` (new) | 36 / 36 |
| kitchen | 37 / 37 |
| counter_entry | 31 / 31 (UW1-62 now asserts the Undo path for Delete selected; Delete slip keeps its sheet) |
| billing | 57 / 57 |
| register | 36 / 36 |
| dashboard | 61 / 61 |
| menu | 40 / 40 |
| takeout | 42 / 42 |
| i18n | 24 / 24 |
| rbac | 148 / 148 |
| reskin | 45 / 45 |
| tamper | 105 / 105 |
| dine_in | 83 / 83 |
| ux_wave2 | 45 / 45 |
| ux_wave3 | 18 / 18 |
| ux_wave5 | 44 / 44 |
| printing | 33 / 33 (a first run failed P-28 once: the capture printer received another fixture's kitchen ticket first; the re-run passed) |
| cms / staff / options / stock | 23 / 36 / 19 / 29, all passing |

`scripts/check.sh`: lint, fmt, clippy, tests (146 + 8) and docs
pass; `cargo audit` reports the same 5 advisories as before
Wave 4 (no dependency changed).

Kitchen K-09/K-10 and counter CE-12 grep English text on the
admin's board; they fail while the admin account's saved
language is Japanese (the owner's setting) and pass with it in
English. This dependency predates Wave 4 (the account was
switched to English for those runs and set back to Japanese).

### 11.3 Browser proof

Part 1: 85 / 85. Every new screen at 390, 768 and 1440 in EN
and JA with no sideways scroll (home, setup, orders, kitchen,
service, counter, item form, closing), plus the behaviour
checks. Part 2: 14 / 14 (the cases part 1 did not reach). No
script errors. One fix came out of it: the Undo toast sat over
"Place order" at 390; under 900px it now sits under the
header.

### 11.4 Wording (EN | JA)

| Key | EN | JA |
|---|---|---|
| all_day_label | All day | 注文済み・調理中の合計 |
| svc_tables | At the tables | テーブル対応 |
| svc_card_serve / svc_card_call | Serve {} / Call: {} | 提供 {}件 / 呼び出し: {} |
| pos_undo_removed_one / many | Removed 1 line / Removed {} lines | 1行を削除しました / {}行を削除しました |
| pos_undo_button / too_late | Undo / Too late to undo. | 元に戻す / 元に戻せる時間を過ぎました。 |
| pos_scan_not_found | No item with barcode {} | バーコード {} の商品はありません |
| pos_scan_sold_out | {} is sold out | {}は売り切れです |
| remember_saved / clear (guest) | Saved on this phone / Clear | この端末に保存しています / 消去 |
| item_form_advanced (+ hint) | Advanced — Codes, cost, printer, display, availability, stock | 詳細設定 — コード・原価・プリンター・表示・提供時間・在庫 |
| item_preview_title / note | Guest preview / Updates as you type. | お客様の画面 / 入力に合わせて変わります。 |
| setup_title / progress | Set up this branch / {1} of {2} done | この店舗の準備 / {2}項目中 {1}項目 完了 |
| setup steps | Shop details: name, address and phone · Invoice registration number · Business-day start time · Printers: a test print that printed · Menu: at least one item on sale · Tables and QR codes · Staff: at least two accounts | 店舗情報（店名・住所・電話番号）· インボイス登録番号 · 営業日の切り替え時刻 · プリンター（テスト印刷の成功）· メニュー（販売中の商品1品以上）· テーブルとQRコード · スタッフ（2名以上） |
| setup_mark_na / unmark | Mark not applicable / Undo | 対象外にする / 取り消す |
| closing steps | Open bills · X-check · Count the drawer · Close (Z) | 未会計の伝票 · 点検（X）· レジ内の現金を数える · 締め（Z） |
| closing_no_count_summary / reason | Can't count the drawer? / Reason for closing without a count | 現金を数えられない場合 / 数えずに締める理由 |
| closing_count_or_reason | Count the drawer, or give a reason for closing without a count. | 現金を数えるか、数えずに締める理由を入力してください。 |
| closing_uncounted_note (stored) | Not counted: {} | 未計数: {} |
| conn_reconnecting / checking | Reconnecting… / Checking whether that went through… | 再接続しています… / 送信できたか確認しています… |

### 11.5 Decisions taken in the build (for review)

- **M2 "Business-day start: saved once"** reads the shop profile's
  `updated_by`: set by a Shop settings save, and also by the copy a
  new branch's profile is seeded from — a new branch starts with
  this step done (it inherits the main branch's changeover time).
- **M2 "Staff ≥ 2"** counts active accounts that can work in the
  branch: its home staff, Owners and Super Administrators, and
  Administrators assigned to it.
- **M4 ③ Count** is ticked by the page as soon as a count is typed
  (display only); the server alone decides whether a Z may go.
- **C8** keeps only the last removal; a second removal replaces
  the first's Undo. The server allows 2 s past the 5-second toast
  for the tap's round trip.
- **X6** verifies a failed write by reloading the page from the
  server once it answers (a GET): carts, slips and drafts live on
  the server; a field typed but not yet sent is not kept across that
  reload (README W4-R8 says so).
- **C5** treats keys arriving under 60 ms apart and ending in Enter
  as a scanner when focus is outside any field.

### 11.6 Findings outside Wave 4 (not changed)

- **Counter entry, phone widths:** the fixed "Current order ¥…" bar is
  built once at page load and is not refreshed after a slip swap
  (add, remove, Undo), so it can show a stale total until the page
  reloads. Seen during the C8 proof; present since the bar was added
  (2026-12-02).
- The sibling dev apps on :3000 and :3100 were not running after the
  machine's 11:25 reboot; nothing in this build touches them.
