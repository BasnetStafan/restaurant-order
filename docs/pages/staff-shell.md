# Staff pages — Shell, sign-in, Home (S-01 … S-04)

Part of the [page specification](README.md). Product rules:
spec §7.1, §11, §12.

---

## Shell (every signed-in staff page)

Layout `staff/layouts/base.html`.

```
1440 (> 1180px)                                        390 / 768 (≤ 1180px)
┌────────────┬──────────────────────────────────┐      ┌──────────────────────────────┐
│ TIMuRu     │ [Branch: Main ▾]  EN|JA  Sato ▾  │      │ ☰ Home   TIMuRu    EN|JA  ⎋  │
│            ├──────────────────────────────────┤      ├──────────────────────────────┤
│ REGISTER   │ ✓ Saved                          │      │ ✓ Saved                      │
│  Orders    │                                  │      │                              │
│  Kitchen   │  Page h1                         │      │  Page h1                     │
│  Service   │  …                               │      │  …                           │
│  Counter   │                                  │      │                              │
│  Held      │                                  │      │                              │
│  Billing   │                                  │      │                              │
│  Cash      │                                  │      │                              │
│  Closing   │                                  │      │                              │
│ SALES      │                                  │      │                              │
│  Dashboard │                                  │      │                              │
│  Reports   │                                  │      └──────────────────────────────┘
│ PRODUCTS   │                                  │      No sidebar: "Home" opens S-02,
│  Menu      │                                  │      whose tiles are the navigation
│  Items     │                                  │
│  Options   │                                  │
│ SETTINGS   │                                  │
│  Branches… │                                  │
│ [Sign out] │                                  │
└────────────┴──────────────────────────────────┘
```

| Part | Rule |
|---|---|
| Sidebar (> 1180px) | Dark. Groups: **Register** (Orders, Kitchen, Service, Counter entry, Held receipts, Billing, Register cash, Checks & closing) · **Sales** (Dashboard, Sales reports) · **Products** (Menu, Items, Options) · **Settings** (Branches, Tables & QR, Staff accounts, Active sessions, Printers, Shop profile, Notices, Pages, Audit log). Only links the user's permissions allow are shown; an empty group is hidden. The current page is highlighted |
| Top bar | Branch switcher · EN/JA switch · the user's name (menu: Change password, Sign out) |
| ≤ 1180px | No sidebar. The top bar has **Home** (→ S-02) and Sign out |
| Branch switcher | Lists the branches the user may reach (spec §7.1, DV-4). Hidden when there is only one. Switching reloads the current page in the new branch; if the page belongs to another branch's record, it goes to that area's list instead |
| Flash | One line under the top bar for the result of the last action (success in green, refusal in maroon). It dismisses on the next action |
| Language | EN/JA saved on the account (`staff.lang`) |
| Sign out | POST, CSRF-protected → S-01 |

**Acceptance**

| ID | Check |
|---|---|
| SH-A1 | A Kitchen Staff account sees only Kitchen in the sidebar and on Home |
| SH-A2 | At 1180px exactly there is no sidebar; at 1181px there is |
| SH-A3 | A Cashier with two branches existing sees no switcher (DV-4) |
| SH-A4 | Switching language persists across sign-out and sign-in |

---

**Wave 4 🟠 (UX-X6, W4-R8, UQ4-7).** A slim "Reconnecting…" bar while requests fail; reads and polls retry; a failed write is never re-sent — the page checks the outcome with the server ("Checking…") and then shows it. The guest pages carry the same bar. Workbook W4-43…45.

## S-01 Sign in — `/admin` (signed out)

Template `login.html`.

```
┌──────────── 390 ────────────┐      1440: the same card, centred on a
│            EN | JA          │      maroon background
│   ┌─────────────────────┐   │
│   │ TIMuRu              │   │
│   │ Log in              │   │
│   │ Email               │   │
│   │ [_________________] │   │
│   │ Password            │   │
│   │ [_________________] │   │
│   │ [      Log in     ] │   │
│   └─────────────────────┘   │
└─────────────────────────────┘
```

| Field | Rule |
|---|---|
| Email | Required |
| Password | Required, never echoed back |

| Action | Result | Refusal |
|---|---|---|
| Log in | Session created (8h) → S-02 at the account's home branch and language | Wrong email or password, or an inactive account: one generic message, "Email or password is incorrect." / メールアドレスまたはパスワードが正しくありません。 Throttled (5 failures per 15 min per email and IP): "Too many failed attempts. Please wait a while and try again." |
| EN / JA | Switches the sign-in page language (before sign-in) | — |

The IP allowlist is checked before this page renders; a
blocked IP gets a bare 403.

| ID | Check |
|---|---|
| S01-A1 | The wrong-password and unknown-email messages are identical |
| S01-A2 | The 6th failure within 15 min is refused even with the right password |
| S01-A3 | A missing CSRF token → 403 |

---

## S-02 Home — `/admin` (signed in)

Template `dashboard.html`.

**Purpose.** The launch pad. At ≤ 1180px it is the only
navigation.

```
┌──────────── 390 ────────────┐      ┌──────────────── 1440 ────────────────┐
│ Home                        │      │ sidebar │ Home                        │
│ ┌────────┐ ┌────────┐       │      │         │ ┌──────┐┌──────┐┌──────┐┌──────┐
│ │ 🍽      │ │ 🧾      │       │      │         │ │Order ││Order ││Dash- ││Orders│
│ │Order   │ │Order   │       │      │         │ │tables││counter││board ││      │
│ │(tables)│ │(counter)│      │      │         │ └──────┘└──────┘└──────┘└──────┘
│ └────────┘ └────────┘       │      │         │ ┌──────┐┌──────┐ …           │
│ ┌────────┐ ┌────────┐       │      │         │                             │
│ │Dashboard│ │Orders │       │      │         │ 4 tiles per row              │
│ └────────┘ └────────┘ …     │      │         │                             │
└─────────────────────────────┘      └──────────────────────────────────────┘
 2 per row (390) · 3 per row (768)
```

**Tiles, in order** (each shown only with its permission):

| # | Tile EN / JA | Goes to | Permission |
|---|---|---|---|
| 1 | Order entry (tables) / 注文入力（テーブル） | S-08 dine-in mode | order_update |
| 2 | Order entry (counter) / 注文入力（カウンター） | S-08 takeout mode | order_update |
| 3 | Dashboard / ダッシュボード | S-30 | reports |
| 4 | Orders / 注文ボード | S-05 | orders |
| 5 | Kitchen display / キッチンディスプレイ | S-06 | kitchen |
| 6 | Service / サービス | S-07 | service |
| 7 | Held receipts / 保留中の伝票 | S-10 | order_update |
| 8 | Tables & QR / テーブル・QR | S-25 | tables |
| 9 | Billing / 会計 | S-11 | billing |
| 10 | Register cash / レジ現金 | S-14 | register_admin |
| 11 | Checks & closing / 点検・精算 | S-15 | register_admin |
| 12 | Sales reports / 売上レポート | S-31 | reports |
| 13 | Products / 商品 | S-18 | menu |
| 14 | Categories / カテゴリー | S-16 | menu |
| 15 | Options / オプション | S-21 | menu |
| 16 | Branches / 店舗 | S-39 | settings |
| 17 | Staff accounts / スタッフアカウント | S-36 | settings |
| 18 | Active sessions / ログインセッション | S-38 | settings |
| 19 | Printers / プリンター | S-40 | settings |
| 20 | Shop profile | S-27 | content |
| 21 | Notices | S-28 | content |
| 22 | Pages | S-29 | content |
| 23 | Audit Log / 監査ログ | S-35 | none on the tile (as in the sidebar; the page gates on reports) 🟢 F6 |

Each tile shows an icon, the label and a one-line
description. An account with no permissions sees an empty
state: "No areas have been granted to your account. Ask a
manager."

| ID | Check |
|---|---|
| S02-A1 | A Cashier sees tiles 1, 2, 7 and 9 only |
| S02-A2 | An Owner sees all 23 (Audit log added to this table 2026-12-12, Wave 2 F6) |
| S02-A3 | Tiles are links (keyboard reachable) with ≥ 44px targets |

**Grouped Home with live badges 🟢 (UX-M1, Wave 2).**

```
┌──────────── 390 ────────────┐
│ Home        Sat 12 Dec      │
│ REGISTER                    │ ← group heading = sidebar heading
│ ┌────────┐ ┌────────┐       │
│ │Orders 9│ │Kitchen3│       │ ← badge: count + word, top right
│ └────────┘ └────────┘ …     │
│ SALES                       │
│ ┌────────┐ ┌────────┐       │
│ PRODUCTS  …   SETTINGS  …   │
└─────────────────────────────┘
```

| Rule | Detail |
|---|---|
| Groups | Tiles sit under the sidebar's four headings, in the sidebar's order: **Register** (Orders, Kitchen, Service, Order entry ×2, Held receipts, Billing, Register cash, Checks & closing) · **Sales** (Dashboard, Sales reports) · **Products** (Products, Categories, Options) · **Settings** (Branches, Tables & QR, Staff accounts, Active sessions, Printers, Shop profile, Notices, Pages, Audit log). A group with no visible tile is not rendered. Headings are `h2` |
| Order | Within a group, the sidebar's order: a tile and its sidebar link sit in the same place |
| Badges | Orders: in-flight orders ("9 in flight" / 「進行中 9」) · Kitchen display: placed orders ("3 new" / 「新規 3」) · Billing: bills waiting (Bill requested, Bill started, Paying at register: "2 waiting" / 「待ち 2」) · Printers: unresolved failed jobs ("1 failed" / 「異常 1」, danger colours). Service (UQ2-4 (b)): open staff calls and orders ready to hand over ("2 calling · 1 ready" / 「呼出 2・提供待ち 1」; one part alone when the other is zero). Wording is count-neutral so English needs no plural forms The figures are the same queries the board, KDS, billing floor and print panel use (UNRESOLVED_FAILED for printers). A zero shows no badge |
| Refresh | The badges refresh every 30 s (the board's interval), the tiles do not move; the refresh pauses while the page is hidden |
| Accessibility | The badge text is part of the link's accessible name ("Orders, 9 in flight"); colour is never the only signal |
| Empty (PD-5) | Kept: "No areas have been granted to your account. Ask a manager." |

| ID | Check |
|---|---|
| S02-A4 🟢 | An Owner sees four group headings in sidebar order; a Cashier sees only Register (tiles 1, 2, 7, 9) |
| S02-A5 🟢 | With 2 placed orders and 1 cooking, Orders shows "3 in flight" and Kitchen "2 new"; a requested bill makes Billing "1 waiting"; a failed print makes Printers "1 failed"; an open call makes Service "1 calling"; with nothing, no badges |
| S02-A6 🟢 | A badge updates within 30 s without a reload |

**Deviations.**

| ID | Today |
|---|---|
| PD-5 | An account with no permissions sees an empty Home with no explanation |

---

**Wave 4 🟠 (UX-M2, W4-R7, UQ4-1, UQ4-2).** A setup checklist card leads Home for anyone who can fix an open step: seven steps, "n of 7 done", each fixable step a link; Not applicable per step (audited, undoable); gone when complete; reopened from Settings (`/admin/setup`). Workbook W4-31…37.

## S-03 Change password — `/admin/account/password`

Template `password_change.html`. Any signed-in user.

| Field | Rule | Error |
|---|---|---|
| Current password | Required, must match | "The current password is not correct." |
| New password | ≥ 12 characters and different from the current one | "Password must be at least 12 characters." / "The new password must differ from the current one." |
| Confirm | Must equal the new password | "The new password and its confirmation do not match." |

| Action | Result |
|---|---|
| Save | Hash updated; the user's **other** sessions are signed out; this session stays; audit `staff.password_change` → "Password changed" |

| ID | Check |
|---|---|
| S03-A1 | After a change, a second browser signed in as the same user is signed out |
| S03-A2 | An 11-character password is refused |

**Deviations.**

| ID | Today |
|---|---|
| PD-2 | The page title, section heading and the three error messages are hard-coded English (DV-16) |

---

## S-04 Error and forbidden pages

Templates `error.html`, `forbidden_shell.html`.

| Page | When | Content |
|---|---|---|
| Error | 404, 409 conflict, 500 | Heading, a plain explanation, **Back to Home**. 500 never shows internal details |
| Forbidden | Signed in but lacking the permission | Inside the shell: "You don't have access to this page." Then **Who can do this**: the names (and emails) of up to three active accounts that hold the key and can work in this branch, its own accounts first, so the user knows whom to ask |
| Not signed in | Any `/admin/*` URL | Redirect to S-01 |

| ID | Check |
|---|---|
| S04-A1 | A Kitchen account opening `/admin/billing` gets the forbidden page listing the billing holders |
| S04-A2 | A 500 page contains no stack trace or SQL |

**Deviations.** PD-3: "Who can do this" is hard-coded
English (DV-16).
