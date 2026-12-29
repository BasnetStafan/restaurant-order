# TIMuRu — Page Specification (general)

| | |
|---|---|
| **Document status** | Normative. The page-level expression of `RESTAURANT_ORDER_SPEC.md` rev 2.0 |
| **Revision** | 1.0 · 2026-12-05 |
| **Authority** | Below the product spec. A page spec may add detail but never contradict the product spec; a conflict is raised with the owner |
| **Scope** | Every screen in the **target** product: pages being removed by DV-18 are omitted, and pages planned by the spec-alignment workbook are included and marked 🔵 |

This file is the **general spec**: the catalogue of every
page, the rules all pages share, and the navigation map.
Each page's **detail spec** lives in the area file named in
the catalogue.

---

## Contents

1. [Shared rules for every page](#1-shared-rules-for-every-page)
2. [Detail spec template](#2-detail-spec-template)
3. [Page catalogue — customer](#3-page-catalogue--customer)
4. [Page catalogue — staff](#4-page-catalogue--staff)
5. [Navigation maps](#5-navigation-maps)
6. [Area files](#6-area-files)
7. [Page deviations index](#7-page-deviations-index)

---

## 1. Shared rules for every page

### 1.1 Layout and breakpoints

| Width | Customer pages | Staff pages |
|---|---|---|
| **390** (phone) | Single column. Sticky header (shop, table or "Takeout", language toggle). Sticky bottom cart bar while ordering | Single column. Top bar with a menu button back to **Home tiles**. No sidebar |
| **768** (tablet) | Single column, wider cards (2-up menu grid) | As 390, with 2-column forms and tile grids. No sidebar |
| **1440** (desktop) | Centred column (max ≈ 720px) | **Dark sidebar** grouped as Register · Sales · Products · Settings, with content to the right. Sidebar only above 1180px |

Design language: Marigold & Maroon tokens
(`docs/themes/theme-marigold.css`). Pages improve within it
and never replace it.

### 1.2 Behaviour every page must have

| ID | Rule |
|---|---|
| P1 | **Every string** comes from the EN/JA catalogues. Every page is verified in both languages at 390, 768 and 1440 |
| P2 | **Every submit button disables in flight** and shows its working state; a double tap never submits twice (CSRF/form ticket refuses a repeat) |
| P3 | **Prices** are tax-inclusive with the ¥ sign and thousands separators (`¥1,100`); totals show the tax per rate beneath |
| P4 | **Long selects** (more than ~10 options) use the combobox pattern: a search input above the list |
| P5 | **Errors** appear next to the field (forms) or as a flash at the top (actions), in the page language; no raw codes or English in JA mode |
| P6 | **Confirmations** for destructive or money actions use `hx-confirm` (or a confirm sheet), never inline `onsubmit`. From Wave 1 every confirmation is shown in the **confirm sheet** (§1.4, UX-X2); no browser `confirm()` box remains 🔵 |
| P7 | **Empty states** say what is missing and offer the next action (e.g. "No orders yet — Back to menu") |
| P8 | **Live pages** (orders, bill, KDS, board) refresh in the background without losing what the user is typing; the refresh pauses while a form field has focus |
| P9 | **Permissions**: a staff page or action the user lacks is not shown; a direct URL returns the forbidden page (§4, S-41) |
| P10 | **Accessibility**: one `h1` per page; buttons are real buttons; touch targets ≥ 44px; steppers have labelled ± buttons; colour is never the only signal |
| P11 | **Dates and times** are JST, formatted per language (EN `5 Dec 2026 18:30`, JA `2026年12月5日 18:30`) |

### 1.3 Page states

Every page spec defines, where they apply:

| State | Meaning |
|---|---|
| Default | Normal content |
| Empty | No data yet |
| Loading | Partial update in flight (htmx): the affected area dims; buttons disabled |
| Error | Validation or action failure |
| Refused | The rule forbids the action (sold out, bill frozen, closed date, no permission) |
| Offline | The request failed to reach the server: the connection-error toast, and nothing changes |

### 1.4 Shared patterns 🔵 (UX Wave 1)

Components that look and behave the same wherever they
appear (proposal principle D7). Each is built once and used
by every page named.

#### Confirm sheet (UX-X2)

One styled, bilingual confirmation replaces every browser
`confirm()` box on the staff pages. Guest pages have no
confirmations today; the review sheet (C-07, UX-G4) uses the
same layout.

```
390 (bottom sheet)                    768 / 1440 (centred, max 440px)
┌─────────────────────────────┐      ┌──────────────────────────────────┐
│ (page, dimmed)              │      │  Void this bill?                 │
│┌───────────────────────────┐│      │  Every payment is refunded in    │
││ Void this bill?           ││      │  full and the bill's orders are  │
││ Every payment is refunded ││      │  voided.                         │
││ in full and …             ││      │          [ Go back ] [Void bill] │
││ [ Go back ]  [ Void bill ]││      └──────────────────────────────────┘
│└───────────────────────────┘│
└─────────────────────────────┘
```

| Part | Rule |
|---|---|
| Title | The question, from the catalogue |
| Consequence | One line saying what will happen, when the action has a consequence worth stating |
| Safe button | **Go back** / **戻る**. Secondary style, on the left, focused when the sheet opens. Not "Cancel", which would clash with Cancel order |
| Action button | The action's own verb (below). Destructive actions: filled maroon (`--primary`, text `--on-primary`). Others: the normal primary style |
| Closing | Esc, the backdrop and Go back close it and change nothing; focus returns to the button that opened it |
| Sending | The action button submits the original form once (plain forms and htmx forms alike) and disables in flight (P2) |
| Markup | A native modal `dialog`, `aria-labelledby` the title, `aria-describedby` the consequence |
| Without JavaScript | The form submits without asking, as today |
| Not covered | The browser's own "leave page with unsaved changes?" prompt (`data-unsaved-guard`). Browsers do not allow it to be styled |
| Lint | `lint_templates.py` gains a rule that fails on any `window.confirm(` or `confirm(` call in the shipped JavaScript or templates |

**Every confirmation (EN / JA).** Questions that exist today
keep their wording. Where today's single string holds both a
question and a consequence, it is split in two. A string has
at most one `{}` (lint G4).

| Page | Action | Title | Consequence | Action button |
|---|---|---|---|---|
| Shell | Log out | Log out? / ログアウトしますか？ | — | Log out / ログアウト (existing label) |
| Shell | Switch branch while a register slip is open | Switch to {branch}? / {branch}に切り替えますか？ | The slip you are entering stays in {branch}. / 入力中の伝票は{branch}に残ります。 | Switch branch / 店舗を切り替える |
| S-05 | Cancel order | Cancel this order? / この注文を取り消しますか？ | Stock is restored, and a cancellation ticket prints if a ticket was printed. / 在庫が戻り、伝票を印刷済みの場合はキャンセル伝票が印刷されます。 | Cancel order / 注文を取消 (existing) — destructive |
| S-07 | Remove order (comp) | Remove this order from the bill? / この注文を会計から除外しますか？ (existing) | — | Remove order / 注文を除外 — destructive |
| S-08 | Delete slip | Delete this slip? / この伝票を削除しますか？ | All its lines are discarded. Nothing is charged. / すべての明細が破棄されます。会計は発生しません。 | Delete slip / 伝票を削除 (existing label) — destructive |
| S-08 | Delete selected | Delete the selected lines? / 選択した明細を削除しますか？ | — | Delete / 削除する — destructive |
| S-10 | Delete held receipt | Delete this held receipt? / この保留伝票を削除しますか？ | Its items are discarded and nothing is charged. / 商品は破棄され、会計は発生しません。 | Delete / 削除する — destructive |
| S-12 | Record payment | Record a cash payment of {amount}? / 現金 {amount} の支払いを記録しますか？ — card: Record a card payment of {amount}? / カード {amount} の支払いを記録しますか？ | — | Record payment / 支払いを記録 |
| S-12 | Remove order (comp) | as S-07 | The order is cancelled and the bill is recalculated. / 注文は取消となり、会計が再計算されます。 | as S-07 |
| S-12 | Void bill | Void this bill? / この会計を取り消しますか？ | Every payment is refunded in full and the bill's orders are voided. / すべての支払いが全額返金され、この会計の注文は無効になります。 | Void bill / 会計を取り消す — destructive |
| S-15 | Z-close | Close this business day? / この営業日を精算しますか？ | This cannot be undone. / 元に戻せません。 | Close the day / 精算する — destructive |
| S-16 | Delete category | Delete the category "{name}"? / カテゴリ「{name}」を削除しますか？ | Saving the sheet applies it. / シートを保存すると反映されます。 | Delete / 削除する — destructive |
| S-19 | Change price | Change the price to {new}? / 価格を{new}に変更しますか？ | Now {old}. Orders already placed keep their price. / 現在は{old}です。注文済みの分は変わりません。 | Change price / 価格を変更 |
| S-20 | Detach option group | Detach this group from the item? / このオプショングループを商品から外しますか？ | The group stays in the registry. / グループ自体は残ります。 | Detach / 外す |
| S-22 | Delete option group | Delete this option group? / このオプショングループを削除しますか？ | All its values are deleted too. / そのすべての選択肢も削除されます。 | Delete / 削除する — destructive |
| S-22 | Delete value | Delete this value? / この選択肢を削除しますか？ | — | Delete / 削除する — destructive |
| S-25 | Deactivate table | Deactivate {table}? / {table}を無効にしますか？ | Its QR code stops working and the table cannot take orders until it is reactivated. / QRコードが使えなくなり、再び有効にするまで注文を受け付けません。 | Deactivate / 無効にする — destructive |
| S-25 | Regenerate token | Regenerate the token for {table}? / {table}のトークンを再発行しますか？ | Every printed QR for this table stops working. / このテーブルの印刷済みQRはすべて使えなくなります。 | Regenerate / 再発行する — destructive |
| S-28 | Delete notice (list and form) | Delete this notice? / このお知らせを削除しますか？ | Guests will no longer see it. / お客様に表示されなくなります。 | Delete / 削除する — destructive |
| S-29 | Delete page (list and form) | Delete this page? / このページを削除しますか？ | Its link stops working for guests. / お客様向けのリンクが使えなくなります。 | Delete / 削除する — destructive |
| S-37 | Deactivate staff account | Deactivate this staff account? / このスタッフアカウントを無効にしますか？ | They will no longer be able to sign in. / このスタッフはサインインできなくなります。 | Deactivate / 無効にする — destructive |

Shared button: **Go back** / **戻る**. Generic **Delete** /
**削除する**. The S-08 Delete slip and Delete selected
confirmations are required by S-08 today but not built; the
sheet supplies them. Six of the questions above are English
in the build today (log out, branch switch, category
delete, price change, staff deactivate, record payment);
they move to the catalogue.

#### Status chips (UX-K8)

The staff status words are fixed (spec §6.2, DV-7, done).
Each status also has a fixed colour, used for the badge on
S-05 and S-30, and for the column and section bars on S-06
and S-07. The text is always present, so colour is never
the only signal (P10, D4).

| Status | Staff word (EN / JA) | Look | Tokens (recommended; owner question UQ-2) |
|---|---|---|---|
| placed | Placed / 注文済 | Marigold: cream fill, 2px marigold border | fill `--surface`, border `--gold`, text `--ink` |
| cooking | Cooking / 調理中 | Amber fill | `--chip-cooking-bg` / `--chip-cooking-ink` |
| ready | Ready / 受取可 | Green fill | `--chip-ready-bg` / `--chip-ready-ink` |
| served, picked_up | Served / 提供済 · Picked up / 受取済 | Grey fill | `--chip-served-bg` / `--chip-served-ink` |
| cancelled, voided | Cancelled / 取消 · Voided / 無効 | Maroon outline: no fill, 1.5px maroon border | border `--primary`, text `--primary` |
| awaiting_payment | Awaiting payment / 支払待ち | Unchanged (neutral badge) | — |

The theme file defines `--chip-placed-*` as sand and
`--chip-cancelled-*` as grey-rose. Using marigold and a maroon
outline for those two (as the proposal fixes them) changes
the theme's chip tokens: owner question UQ-2.

#### Change card (UX-C2)

After a **cash** payment is recorded, a full-width card shows
the change so the cashier can read it out and count it.

```
┌───────────────────────────────────────────┐ ← --success-tint, --success-ink
│ Change                                    │
│                  ¥246                     │ ← ≥ 48px, tabular figures
│ Tendered ¥3,000 · Paid ¥2,754             │
│                       (tap to close)      │
└───────────────────────────────────────────┘
```

| Element | EN | JA |
|---|---|---|
| Label | Change | お釣り |
| Amount | ¥246, or **No change** when it is ¥0 | ¥246、またはお釣りなし |
| Detail (two strings) | Tendered {amount} · Paid {amount} | お預かり {amount}・お支払い {amount} |
| Close hint | Tap to close | タップして閉じる |

| Rule | Detail |
|---|---|
| Where | S-12 Record payment (cash) · S-08 Pay now (cash) · S-05 Picked up sheet (cash) · S-07 Picked up (cash). Card payments show no card |
| Figures | The change, tendered and paid amounts are the ones the server recorded for that payment. Display only: no money rule changes |
| Duration | 5 s, or until tapped, whichever is first. Then the page shows its normal result (S-12 keeps today's change line) |
| Placement | Top of the content area, full width, above the page; it does not block the page or take focus |
| Accessibility | `role="status"` with `aria-live="assertive"`; tapping or Esc closes it |

---

### 1.5 Shared patterns 🟢 (UX Wave 2)

Approved 2026-12-12 (spec §17). Built from
`docs/workbooks/WORKBOOK_UX_WAVE2.md`. 🟢 marks Wave 2
additions in the area files. None of them changes a money,
tax or permission rule: each displays or collects what the
server already validates.

#### Payment panel (UX-C1)

One panel for taking a counter payment, the same on S-12
Record payment and S-08 Pay now.

```
┌──────── Payment ────────────┐
│ To collect                  │
│              ¥2,754         │ ← ≥ 32px, tabular figures, aria-live
│ [   Cash   ] [   Card   ]   │ ← two toggles (aria-pressed), ≥ 56px
│ Tendered            ¥3,000  │ ← cash only
│ [+¥1,000][+¥5,000][+¥10,000]│ ← quick keys ADD (DV-11)
│ [ 7 ][ 8 ][ 9 ]   [ Exact ] │
│ [ 4 ][ 5 ][ 6 ]   [ Clear ] │
│ [ 1 ][ 2 ][ 3 ]   [  ⌫   ] │
│ [ 00 ][ 0 ]                 │
│ ┌ Change         ¥246 ────┐│ ← --success-tint box, ≥ 28px
│ └─────────────────────────┘│
│ [      Record payment     ] │
└─────────────────────────────┘
```

| Element | Rule | EN | JA |
|---|---|---|---|
| To collect | The amount this payment collects (S-12: the remaining amount the counter may collect, or the part typed under "Pay part of the bill"; S-08: the slip total) | To collect | 請求額 |
| Method toggles | Two buttons, one pressed; they set the posted `method`. Default Cash. Card hides the tendered row, the keypad and the change box. Labels are the existing method strings | Cash / Card (external terminal) | 現金 / カード（外部端末） |
| Tendered | Cash only. Display shows `¥` and separators; the posted value is digits only | Tendered | お預かり |
| Keypad | Digits, 00, ⌫; quick keys **add** (+¥1,000 / +¥5,000 / +¥10,000); Exact sets the amount to collect; Clear sets 0. Keys ≥ 48px | Exact / Clear | ちょうど / クリア |
| Change box | Tendered − to collect when ≥ 0; "Short by ¥n" in the danger colours when below; hidden when empty. `aria-live="polite"` | Change / Short by {amount} | お釣り / {amount}不足 |
| Pay part (S-12 only, DV-20) | A link under the amount opens the amount field for a partial payment; the amount then drives To collect | Pay part of the bill | 一部を支払う |
| Record | Primary, full width, disables in flight; the existing confirmation (UX-X2) and change card (UX-C2) follow | Record payment | 支払いを記録 |

| Rule | Detail |
|---|---|
| Server | Unchanged. The server still validates the method, the amount and the tendered amount (a cash tender below the amount is refused, as today); the panel only prevents the obvious mistake earlier (D3) |
| Without JavaScript | The plain fields remain (method select, amount, tendered) and post as today |
| Layout | S-12: in the page flow at every width (the bill page is one centred column by owner decision 2026-12-04), reached by "Go to payment ↓". S-08: inside the slip |

#### Feedback (UX-X3)

| Kind | Where | Behaviour | Example |
|---|---|---|---|
| Success toast | Bottom centre at ≤ 767px, top right at ≥ 768px | `role="status"`; closes after 3 s or on tap/Esc; at most one at a time (a newer one replaces it) | "Saved" / 「保存しました」 |
| Error | The existing inline field errors and the top flash | Stays until dismissed (× button) or the page changes; `role="alert"` | "The settings were not saved…" |
| Working | The submit button that started the request | Disabled (P2) and shows a spinner before its label; the label stays (no layout shift) | — |
| Connection error | Toast in the danger colours | Stays until dismissed: "Couldn't reach the server. Nothing was changed." / 「サーバーに接続できませんでした。変更は行われていません。」 | — |

Which page messages become toasts is listed per page in the
workbook (§ cross-check): an **action result** ("saved",
"updated", "reprint queued") becomes a toast; a **state
explanation** ("this form is out of date", a refusal) stays
an inline message.

#### Number fields (UX-X4)

| Rule | Detail |
|---|---|
| Keyboard | Every yen, quantity and count field uses `type="text"` with `inputmode="numeric"` and `autocomplete="off"` (a `type="number"` field scrolls on wheel and accepts `e`) |
| Separators | Yen fields show thousands separators while typing; the value is posted as digits only (stripped on submit). Quantity fields show none |
| Steppers | Quantity fields with ± buttons: each button ≥ 44px with an accessible name ("Increase quantity" / 「数量を増やす」) |
| Server | Unchanged: it already reads digits only |

#### Empty states (UX-X7)

Every list that can be empty says what is missing and
offers the next action when the user may take one (P7):
`[icon] {what is missing} — {action}`. Each page's wording
is in its area file and the workbook. A list the user cannot
fill (permission or nothing to do) says only what is
missing.

### 1.6 Shared rules 🟣 (UX Wave 3)

Approved for build 2026-12-12 (spec §17); owner questions
UQ3-1…UQ3-7 in `docs/workbooks/WORKBOOK_UX_WAVE3.md` are
answered before anything here is built. 🟣 marks Wave 3
additions in the area files. No Wave 3 item changes a money,
tax or permission rule.

#### Every staff string from the catalogue (UX-X1)

| # | Rule |
|---|---|
| T1 | Every text a staff member can see or hear comes from `staff_text.rs` in both languages: headings, labels, notes, placeholders, `aria-label`, `title`, table headers and `data-label`, confirm texts, empty states, toasts, refusals and errors sent from handlers and services, and the error pages |
| T2 | Template lint **G7** (`scripts/lint_templates.py`, run by `check.sh`) fails on Latin-letter text in a staff template's text nodes or user-facing attributes, outside `{{ }}`. Allowed: the words in `docs/COPY_GUIDE.md` §5, and a template value. The guest templates get the same rule |
| T3 | Data stays as entered: menu names, table labels, staff names, notes and reasons are shown as typed, in whatever language they were typed |
| T4 | Wording follows `docs/COPY_GUIDE.md`; one term per thing (its §4 glossary) |
| T5 | CSV exports: see UQ3-7 |

#### Accessibility (UX-X5)

| # | Rule |
|---|---|
| A1 | Text meets WCAG AA contrast against its own background: 4.5:1, or 3:1 for large text (≥ 24px, or ≥ 18.66px bold). Measured in the browser on every staff page, light and the kitchen dark theme |
| A2 | The boundary of a text field, select or checkbox meets 3:1 against its surroundings (UQ3-4 (a): `--field-border` #9A8082 (deepened from the approved #A0888A in the browser proof so fields on tinted panels also reach 3:1): 3.52:1 on the surface, 3.1:1 on tinted panels; before, 1.38:1) |
| A3 | Every link, button and field shows a visible focus ring with the keyboard (`:focus-visible`), ≥ 2px, meeting 3:1 |
| A4 | Totals and results that change without a page load are announced: `aria-live="polite"` on the slip total, To collect, the change box, the toast host and the Home badges; refusals use `role="alert"` |
| A5 | Every field has a programmatic label; icon-only buttons have an `aria-label` from the catalogue |
| A6 | Colour is never the only signal: a status chip, a failed print and a short tender also carry a word or icon |

#### Copy guide (UX-X8)

`docs/COPY_GUIDE.md`: voice per reader, shared rules,
Japanese rules, glossary and the words that stay in Latin
letters. Every new or changed string follows it; the X1
sweep applies it to existing ones.

### 1.7 Shared rules 🟤 (UX Wave 5)

Approved by the owner 2026-12-06 (proposal §13 Q2–Q7; spec
§17 entry 2026-12-12). Built from
`docs/workbooks/WORKBOOK_UX_WAVE5.md` after its owner
questions UQ5-1…UQ5-11 were answered 2026-12-12, all as
recommended. 🟤 marks Wave 5
additions in the area files. No Wave 5 item changes a money
or tax rule. M7 adds the permission key `qr_reset` (UQ5-9),
a permission-rule change reviewed with money-change care.

#### Guest language (UX-G10, spec L4)

| # | Rule |
|---|---|
| G-L1 | A guest request with no remembered choice takes its language from `Accept-Language`: the **first** language in preference order (highest q, then header order) decides. Primary tag `ja` → Japanese; any other → English; no header or an unreadable one → Japanese |
| G-L2 | The JA/EN toggle wins. Its choice is remembered on the phone for 1 year in a separate cookie `guest_lang` holding only `en` or `ja`; `HttpOnly`, `SameSite=Lax`, no other data (UQ5-3) and shared by dine-in, takeout and the information pages. Once remembered, the browser's language is never consulted again |
| G-L3 | The detected language is not "remembered": it is worked out again on each request until the guest toggles, so a phone that changes its language before toggling follows it |
| G-L4 | Every guest page sets `<html lang>` to the language shown and answers with `Vary: Accept-Language` |
| G-L5 | Staff pages are untouched: account language; the KDS English |

#### Allergen and dietary tags (UX-G2, spec §5.1)

| Code | Icon idea | EN label | JA label |
|---|---|---|---|
| `egg` | egg | Egg | 卵 |
| `milk` | milk carton | Milk | 乳 |
| `wheat` | wheat ear | Wheat | 小麦 |
| `buckwheat` | soba bowl | Buckwheat | そば |
| `peanut` | peanut | Peanut | 落花生 |
| `shrimp` | shrimp | Shrimp | えび |
| `crab` | crab | Crab | かに |
| `walnut` | walnut | Walnut | くるみ |
| `vegetarian` | leaf | Vegetarian | ベジタリアン |
| `spicy` | chilli | Spicy | 辛い |

| Rule | Detail |
|---|---|
| Icons | One inline SVG set in `views/assets/`, drawn in the Marigold & Maroon tokens, 20px on cards and 24px in the legend. Each icon carries its label as its accessible name (`<title>` / `aria-label`); allergens and the two dietary tags differ in shape as well as colour (README A6) |
| On a card | Up to 4 icons in the card's meta row, allergens first in the fixed order, then vegetarian, then spicy; more → "+n", which opens the legend |
| Legend | A sheet (phone) or popover (desktop) listing every icon with its label, opened from the "Allergen guide" link beside the chip row; on the item page the item's own tags are listed with labels |
| Note | "Allergen information is a guide. Please confirm with staff." / 「アレルギー情報は目安です。必ずスタッフにご確認ください。」 under the chip row, in the legend and on every item page. Never hidden or collapsed |
| Not entered | An item whose allergens are not checked (UQ5-6) shows "Allergens: ask staff" and is hidden by every allergen chip; it is never treated as free of anything |
| Catalogue | Every label, the note and the legend title come from `customer_text.rs` (guests) and `staff_text.rs` (item form, slip) |

### 1.8 Shared rules 🟠 (UX Wave 4)

Approved by the owner 2026-12-12 (Waves 2–4, spec §17); the
how-questions UQ4-1…UQ4-10 settled the same day. Built from
`docs/workbooks/WORKBOOK_UX_WAVE4.md`. 🟠 marks Wave 4 additions
in the area files. **No Wave 4 item changes how money is
calculated.** One closing rule is added (M4, UQ4-3) and is
recorded in spec §17.

| # | Item | Rule |
|---|---|---|
| W4-R1 | K3 | The **all-day strip** sums today's Placed + Cooking kitchen-target lines **per menu item**, options rolled in, most first, e.g. "Butter chicken ×7 · Naan ×12". Ready lines and the leftovers strip (open orders from before the business day) are not counted. It sits above the kitchen display's columns (English, as the display) and above the orders board's cards under the **All** and **Kitchen** presets (account language); it is hidden under Service and when nothing is counted |
| W4-R2 | K5 | The service view shows **one card per table** for dine-in work: the table's open calls (reasons, Resolve) and its orders to serve (Mark served), headed "Table 5 · Serve 2 · Call: water". Cards are ordered by the table's **oldest unhandled event** (a call's time, an order's placement time). Takeout pickups and Just served keep their own panels. Actions, posts and permissions are today's |
| W4-R3 | C8 | On the counter slip, Remove and Delete selected act **without a confirm** and show "Removed n lines · Undo" for **5 seconds**. Undo restores the **same** lines exactly (item, quantity, options, note, discount, tax kind, custom fields, place in the list). The server holds the removed lines for the window in the staff session and refuses Undo after it, or when the cart has since been placed or closed. Placed-order lines are never on the slip and keep their audited path |
| W4-R4 | C5 | **Counter entry only**, keyboard and scanner: `/` focuses search; ↓/↑ move a highlight over the visible tiles; Enter acts on it as a tap; a barcode typed by a scanner (fast keys + Enter) acts on the tile carrying that barcode; an unknown code shows "No item with barcode {code}" and stays in search; a **sold-out item is never added by a scan** (its note shows instead); F9 presses the slip's main button. No other page takes these keys |
| W4-R5 | G8 | Takeout name and phone are kept **on the guest's phone** (browser storage), written only after a successful order, prefilled next time with a visible "Saved on this phone · Clear" control, never submitted by themselves, never sent anywhere but the normal checkout |
| W4-R6 | M5 | The item form has **Basics** open (category, name, English name, descriptions, price, tax class, active, sold out, then the allergen and dietary tags) and **Advanced** folded (code, barcode, cost, printer station, highlight, display order, availability, stock); Advanced opens itself when a field inside has an error. At ≥ 1180px a live preview of the guest card shows **Japanese and English side by side**. Quick register is unchanged |
| W4-R7 | M2 | A **setup checklist** card leads Home for any staff member who can fix at least one open step; each step they can fix is a link to its fix. Steps: Shop details (name, address, phone), Invoice number, Business-day start (saved once), Printers (a test print that **printed**), Menu (≥ 1 active item), Tables and QR (≥ 1 table), Staff (≥ 2 active accounts). Every step can be marked **not applicable** (audited, undoable). The card disappears when every step is done or not applicable and reopens from Settings |
| W4-R8 | X6 | While requests fail, a slim **"Reconnecting…"** bar shows on staff and guest pages. Reads and polls retry with back-off. **A write is never re-sent by itself** (UQ4-7): the page shows "Checking…", blocks further sends, waits until the server answers, then reloads itself from the server, so what shows is what the server did (done, or not done with the button live again). Carts, slips and drafts live on the server and are never lost; a field typed but not yet sent is not kept across that reload |
| W4-R9 | M4 | Day closing is presented as **four steps** with a progress row: ① Open bills ② X-check ③ Count ④ Close (Z). The posts, DV-6 rules and the open-bills acknowledgement are today's; steps go in any order with Close last. A Z needs a **count, or a reason** for not counting; the reason is kept in the closing's note and the audit |

## 2. Detail spec template

Every page in the area files follows this order:

| Part | Content |
|---|---|
| **Header** | ID · name · path · template · access |
| **Purpose** | One or two sentences: who uses it, for what |
| **Entry / exit** | Where users come from and where actions lead |
| **Wireframes** | ASCII at 390 (phone) and 1440 (desktop) |
| **Content** | Each block, in order, with its data source |
| **Fields** | Each input: type, required, limits, validation message |
| **Actions** | Each button: permission, effect, success result, refusal |
| **States** | Empty, error, refused, live refresh |
| **Copy** | Key labels in EN / JA |
| **Acceptance** | Checks, by ID (`<page>-A<n>`), mapped to suites where they exist |
| **Deviations** | Where today's build differs: a product-level DV id, or a page-level PD id (§7) |

---

## 3. Page catalogue — customer

| ID | Page | Path | Access | Purpose | Main actions | Detail |
|---|---|---|---|---|---|---|
| C-01 | Home | `/` | Public | Shop landing: name, hero, notices, info, link to takeout | Start takeout · open info pages | customer-info.md |
| C-02 | Info page | `/info/{slug}` | Public | A published content page (access, allergens, etc.) | — | customer-info.md |
| C-03 | Table entry | `/t/{token}` | Token | Binds the phone to the table's live session, then redirects to the menu | — (redirect) | customer-dine-in.md |
| C-04 | Table unavailable | (rendered by C-03) | Public | Explains that the QR is invalid, the table inactive or the branch closed | Back to top · Takeout | customer-dine-in.md |
| C-04b | Scan again | `/scan-again` | Public | Tells a phone that lost its table (phones reset, QR code made anew, table out of use) to scan the QR code again | Back to top · Takeout | customer-dine-in.md |
| C-05 | Menu (dine-in) | `/menu` | Table session | Browse, search, add to the shared cart, call staff | Add · choose options · call staff | customer-dine-in.md |
| C-06 | Item (dine-in) | `/item/{id}` (also as a sheet) | Table session | Options, quantity, note for one item | Add to cart | customer-dine-in.md |
| C-07 | Cart (dine-in) | `/cart` | Table session | The table's shared cart; place the round | Change quantity · place order | customer-dine-in.md |
| C-08 | Orders | `/orders` | Table session | Every round and its status; reorder | Order again · call staff | customer-dine-in.md |
| C-09 | Bill | `/bill` | Table session | Request the bill; frozen itemised bill; pay-at-register | Request bill · pay at register | customer-dine-in.md |
| C-10 | Takeout menu | `/takeout`, `/takeout/b/{code}` 🔵 | Public | Browse and add for takeout; last order shortcut | Add · reorder last | customer-takeout.md |
| C-11 | Takeout item | `/takeout/item/{id}` | Public | Options, quantity, note | Add to cart | customer-takeout.md |
| C-12 | Takeout cart & checkout | `/takeout/cart` | Public | Cart plus name and phone; place the order (pay at pickup) | Change quantity · place order | customer-takeout.md |
| C-13 | Takeout done | `/takeout/done` | Phone session | Pickup number and what happens next | Check status | customer-takeout.md |
| C-14 | Takeout status | `/takeout/status` | Pickup no. + phone | Status of an order; today's orders for that phone | Look up · reorder | customer-takeout.md |

---

## 4. Page catalogue — staff

| ID | Page | Path | Key | Purpose | Detail |
|---|---|---|---|---|---|
| S-01 | Sign in | `/admin` (signed out) | Public (IP allowlist) | Email + password sign-in; language choice | staff-shell.md |
| S-02 | Home | `/admin` (signed in) | Any | Tiles to every area the user may open (navigation at ≤1180px) | staff-shell.md |
| S-03 | Change password | `/admin/account/password` | Any | Change own password | staff-shell.md |
| S-04 | Error / forbidden | (any) | Any | Error page; forbidden page naming who holds the permission | staff-shell.md |
| S-05 | Orders board | `/admin/orders` | orders / kitchen / service | Every order today: filter, advance, cancel, reprint, calls, printing problems | staff-orders.md |
| S-06 | Kitchen display | `/admin/kitchen` | kitchen | Full-screen KDS: Placed / Cooking / Ready | staff-orders.md |
| S-07 | Service view | `/admin/service` | service | Pickup hand-over, serving, calls | staff-orders.md |
| S-08 | Counter entry | `/admin/counter-entry` | order_update | Register: key in dine-in or takeout orders | staff-counter.md |
| S-09 | Counter item sheet | `/admin/counter-entry/item/{id}` | order_update | Options and quantity for one item at the register | staff-counter.md |
| S-10 | Held receipts | `/admin/counter-entry/drafts` | order_update | Recall or discard held takeout drafts | staff-counter.md |
| S-11 | Billing floor | `/admin/billing` | billing | Table tiles (or list) with state and balance | staff-billing.md |
| S-12 | Bill detail | `/admin/billing/{id}` | billing | One bill: lines, discounts, tax, payments; take payment | staff-billing.md |
| S-13 | Receipt | `/admin/billing/{id}/receipt` | billing | Receipt preview; reprint | staff-billing.md |
| S-14 | Cash | `/admin/register/cash` | register_admin | Float, cash in/out, open drawer, expected drawer | staff-register.md |
| S-15 | Closing | `/admin/register/closing` | register_admin | X-check, Z-close, closing history, print | staff-register.md |
| S-16 | Categories | `/admin/categories` | menu | List, reorder, bulk save, export | staff-menu.md |
| S-17 | Category edit | `/admin/categories/new`, `/{id}/edit` | menu | Create or edit a category | staff-menu.md |
| S-18 | Items | `/admin/items` | menu | Search, filter, sold-out toggle, quick register | staff-menu.md |
| S-19 | Item edit | `/admin/items/new`, `/{id}/edit` | menu | Full item form, image, stock, window | staff-menu.md |
| S-20 | Item options | `/admin/items/{id}/options` | menu | Attach, order, require option groups | staff-menu.md |
| S-21 | Option registry | `/admin/options` | menu | Option groups list | staff-menu.md |
| S-22 | Option edit | `/admin/options/new`, `/{id}/edit` | menu | Group settings and values | staff-menu.md |
| S-23 | Bulk edit | `/admin/items/bulk` | menu | Edit many items, preview, apply | staff-menu.md |
| S-24 | CSV import | `/admin/items/import` (+ preview) | menu | Upload → validate → preview → confirm | staff-menu.md |
| S-25 | Tables | `/admin/tables` | tables | Create, rename, regenerate token, activate | staff-tables.md |
| S-26 | QR sheet | `/admin/tables/qr` | tables | Printable QR stands | staff-tables.md |
| S-27 | Shop profile | `/admin/content/shop` | content | Branch name, contact, hours, invoice no., day start | staff-content.md |
| S-28 | Notices | `/admin/content/notices` (+ new/edit) | content | Customer notices | staff-content.md |
| S-29 | Info pages | `/admin/content/pages` (+ new/edit) | content | Customer info pages | staff-content.md |
| S-30 | Dashboard | `/admin/dashboard` | reports | Today at a glance: sales, statuses, alerts, charts | staff-reports.md |
| S-31 | Day report | `/admin/reports` | reports | One business date: sales, discounts, tax, methods | staff-reports.md |
| S-32 | Item report | `/admin/reports/items` | reports | Sales by item | staff-reports.md |
| S-33 | Category report | `/admin/reports/categories` | reports | Sales by category | staff-reports.md |
| S-34 | Range report | `/admin/reports/range` | reports | Sales over a date range | staff-reports.md |
| S-35 | Audit log | `/admin/audit` | reports | Staff actions, filter, export | staff-reports.md |
| S-36 | Staff accounts | `/admin/staff` | settings | List, filter, paginate | staff-settings.md |
| S-37 | Staff edit | `/admin/staff/new`, `/{id}/edit` | settings | Role, keys, branches, language, active | staff-settings.md |
| S-38 | Active sessions | `/admin/staff/sessions` | settings | See and revoke sign-ins | staff-settings.md |
| S-39 | Branches | `/admin/branches` (+ new/edit) | settings | Branch list and form | staff-settings.md |
| S-40 | Printers | `/admin/printers` | settings | Station channel and connection settings | staff-settings.md |

Shell parts shared by every staff page (specified in
`staff-shell.md`): sidebar, top bar, branch switcher,
language switch, sign-out, flash area.

---

## 5. Navigation maps

### 5.1 Dine-in guest

```
 QR scan ──► C-03 ──► C-05 Menu ◄──────────────┐
                 │      │  ▲                   │
          (invalid)     ▼  │                   │
                 │    C-06 Item ──add──► (cart bar)
                 ▼      │                      │
               C-04     ▼                      │
                      C-07 Cart ──place──► C-08 Orders
                                              │
                      C-09 Bill ◄─────────────┘
                        │ request bill → frozen
                        ▼
                   Pay at register → staff (S-12) → "Paid" on C-09
```
Header links on every dine-in page: Menu · Orders · Bill ·
Cart · language.

### 5.2 Takeout guest

```
 C-01 Home ──► C-10 Menu ──► C-11 Item ──► C-12 Cart & checkout
                                               │ place
                                               ▼
                                     C-13 Done (pickup no.)
                                               │
                                               ▼
                                     C-14 Status ──(ready)──► counter
```

### 5.3 Staff

```
 S-01 Sign in ──► S-02 Home (tiles)
                    ├─ Register ─ S-05 Board · S-06 KDS · S-07 Service · S-08 Counter · S-10 Held
                    │             S-11 Billing ─► S-12 Bill ─► S-13 Receipt
                    │             S-14 Cash · S-15 Closing
                    ├─ Sales ──── S-30 Dashboard · S-31…S-34 Reports
                    ├─ Products ─ S-16/17 Categories · S-18/19/20 Items · S-21/22 Options · S-23 Bulk · S-24 Import
                    └─ Settings ─ S-39 Branches · S-25/26 Tables · S-36/37 Staff · S-38 Sessions
                                  S-40 Printers · S-27 Shop · S-28 Notices · S-29 Pages · S-35 Audit
```

---

## 6. Area files

| File | Pages |
|---|---|
| [customer-dine-in.md](customer-dine-in.md) | C-03 … C-09 |
| [customer-takeout.md](customer-takeout.md) | C-10 … C-14 |
| [customer-info.md](customer-info.md) | C-01, C-02 |
| [staff-shell.md](staff-shell.md) | Shell, S-01 … S-04 |
| [staff-orders.md](staff-orders.md) | S-05 … S-07 |
| [staff-counter.md](staff-counter.md) | S-08 … S-10 |
| [staff-billing.md](staff-billing.md) | S-11 … S-13 |
| [staff-register.md](staff-register.md) | S-14, S-15 |
| [staff-menu.md](staff-menu.md) | S-16 … S-24 |
| [staff-tables.md](staff-tables.md) | S-25, S-26 |
| [staff-content.md](staff-content.md) | S-27 … S-29 |
| [staff-reports.md](staff-reports.md) | S-30 … S-35 |
| [staff-settings.md](staff-settings.md) | S-36 … S-40 |

---

## 7. Page deviations index

Page-level gaps between the build and these page specs.
Items covered by a product deviation are fixed with it; the
**new** items (no DV) are scheduled in
`docs/workbooks/WORKBOOK_SPEC_ALIGNMENT.md` §10 (Phase 7).

### 7.1 New page-level gaps (no DV)

| ID | Page | Gap |
|---|---|---|
| PD-1 | C-05 Menu | No frozen-bill banner; add buttons stay visible while the bill is frozen |
| PD-5 | S-02 Home | No explanation for an account with no permissions |
| PD-8 | S-08 Counter entry | The takeout button says "Proceed to payment" but places the order unpaid (fixed by DV-19) |
| PD-11 | S-10 Held receipts | No Delete action |
| PD-14 | S-11 Billing floor | Tiles do not show "Paying at register" |
| PD-16 | S-15 Closing | The Z confirm is an inline `onclick` |
| PD-23 | S-26 QR sheet | Guest guidance is English only |
| PD-24 | S-25 Tables | Table labels unique across all branches instead of per branch |
| PD-26 | S-27 Shop profile | No warning beside the business-day changeover field |
| PD-27 | S-29 Info pages | Slug rule (1–50) contradicts its message (3–60) |
| PD-31 | S-32 Item report | No bill-discount total row |
| PD-33 | S-37 Staff edit | No language field |

### 7.2 Covered by a product deviation

| DV | PDs |
|---|---|
| DV-1 Discounts in reports | PD-30 |
| DV-2 Tax class | PD-10, PD-20 |
| DV-6 Day end | PD-18 |
| DV-7 Status words | PD-7 |
| DV-12 Natural sort | PD-22 |
| DV-16 Hard-coded English | PD-2, PD-3, PD-6, PD-9, PD-12, PD-15, PD-17, PD-19, PD-21, PD-25, PD-28, PD-29, PD-32 |
| DV-18 Remove online payment | PD-13 |
| DV-19 Counter takeout Pay now | PD-8 |

PD-4 was withdrawn after checking: a password change
already signs the account's other sessions out.
