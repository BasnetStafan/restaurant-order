# Staff pages — Tables and QR (S-25, S-26)

Part of the [page specification](README.md). Product rules:
spec §3.3 (A2), §7.10, §11. Permission: `tables`. Tables
belong to the working branch.

> **Security invariant.** Only the SHA-256 hash of a table
> token is stored. The ordering URL exists in readable form
> **once**: in the flash after a create or Print QR, and
> on the QR sheet opened from that flash. Opening the sheet
> uses up the one-time display. No page, log or export can
> show it again. This must never be weakened.

---

## S-25 Tables — `/admin/tables`

Template `tables.html` + `parts/tables_body.html` +
`parts/tables_list.html` + `parts/table_row.html` +
`parts/table_flash.html`.

```
1440
┌────────┬─────────────────────────────────────────────────────────────────┐
│sidebar │ Dining tables                                                    │
│        │ ┌ Ordering URL for Table 12 (shown once — print it now) ──────┐  │
│        │ │ https://…/t/Xk2…   [QR image]   [Open the printable QR sheet] │ │
│        │ └──────────────────────────────────────────────────────────────┘  │
│        │ New table   Table label* [________] [Add table]                   │
│        │ Label      Status    Token          Updated (JST)   Actions       │
│        │ Table 1    Active    ••••••••       12-05 09:10     [Rename][Print QR][Deactivate] │
│        │ Table 2    Active    ••••••••       …                                  │
│        │ Table 10   Inactive  ••••••••       …               [Activate]          │
│        │ ‹ Prev 1/2 Next ›                                                  │
└────────┴─────────────────────────────────────────────────────────────────┘
390: one card per table; actions in a row of buttons.
```

| Element | Rule |
|---|---|
| New table | Label required, ≤ 50, unique within the branch → the table is created with a fresh token → the one-time flash with the URL, an inline QR and the sheet link. The new QR panel scrolls into view and takes the focus |
| List | Natural sort by label (DV-12), paginated. The token column never shows the token (masked) |
| Rename | Inline label edit; the token is unchanged. A refusal is shown on the row and keeps what was typed |
| Print QR | One click, no question: a new token, and its slip goes to the counter (receipt) printer. The old link stops working at once. A message names the table and the panel with the new QR appears for a second slip or the sheet. With guests at the table the button is disabled ("Occupied") and a post is refused. If the slip cannot be sent, the new QR is shown with the reason and takes the focus. The same button is on every free tile of the Billing floor, where staff stay on Billing |
| Activate / Deactivate | Deactivate asks "Deactivate {label}? Its QR code stops working and the table cannot take orders until it is reactivated." With an unpaid visit open, the question names it and the amount left to pay. The visit is not closed: Billing keeps showing the table until it is |
| Delete | Not offered: tables are never deleted |

| ID | Check |
|---|---|
| S25-A1 | After the flash is dismissed or the sheet opened, no page shows the URL again |
| S25-A2 | After Print QR, the old URL → C-04 (C03-A2) |
| S25-A3 | A duplicate label in the same branch is refused; the same label in another branch is allowed |
| S25-A4 | The database holds no raw token (only 64-character hex hashes) |

**Wave 5 additions 🟤 (UX-M7 Regenerate and print all)**

A table's QR lasts until its bill is paid (owner, 2026-12-31; the text
below predates that): every
party at the table scans the same code and gets its own
session (C-03, spec §6.1). This panel is only for the first
print of a setup or replacing every sticker; it is not part
of daily service.

```
┌ Regenerate and print all QR codes ───────────────────────┐ ← --danger-tint panel at the foot of the page
│ ⚠ Every printed QR code for Main stops working now.       │
│   18 tables · 3 have guests seated (their phones must     │
│   scan the new code).                                     │
│ Type the branch name to confirm:  [ Main            ]     │
│ [ Regenerate all and print ]   ← disabled until it matches │
└───────────────────────────────────────────────────────────┘
```

| Element | Rule | EN | JA |
|---|---|---|---|
| Visibility | Rendered only for an account holding `tables` and `qr_reset` (UQ5-9); everyone else sees nothing. The server refuses a crafted post with 403 and audits the refusal | | |
| Warning | Names the branch, the table count and the tables with an open session (every table, active and inactive; allowed while guests are seated, UQ5-10) | Every printed QR code for {branch} stops working now. | {branch}の印刷済みQRコードはすべて、今すぐ使えなくなります。 |
| Typed confirmation | The branch's name exactly as shown (leading and trailing spaces ignored; case and full/half width must match). The button stays disabled until it matches; the server compares again and refuses a mismatch with "The branch name does not match. Nothing was changed." / 「店舗名が一致しません。変更は行われていません。」 | Type the branch name to confirm | 確認のため店舗名を入力してください |
| Run | One transaction replaces every table's hash (every table of the branch, active and inactive); the button disables in flight (A6); a double submit runs once (form ticket) | Regenerate all and print | すべて再発行して印刷 |
| Result | Redirect to the all-tables sheet (S-26, below). Audited `tables.regenerate_all` with the count; no token in the audit, the log or the flash text | | |

| ID | Check |
|---|---|
| S25-A5 🟤 | An Owner account typing the exact branch name regenerates every table: each old link → C-04, each new link opens its table |
| S25-A6 🟤 | A Branch Manager (all keys but `settings`) sees no panel and a crafted post → 403, nothing changed |
| S25-A7 🟤 | A mismatched name (e.g. "main") → refused, no hash changed |
| S25-A8 🟤 | After the run the database still holds only 64-character hex hashes, and the audit row holds the count only |

**Deviations**

| ID | Today |
|---|---|
| PD-21 | Labels are hard-coded English (DV-16) |
| PD-22 | The list sorts by text, not naturally (DV-12) |
| PD-24 | Table labels are unique across **all** branches (a database constraint from before branches existed), so a second branch cannot have its own "Table 1". The label must be unique per branch (workbook SA-5-06) |

---

## S-26 QR sheet — `/admin/tables/qr`

Template `table_qr.html`. Opened only from the one-time
flash.

```
┌──── A4 portrait / print ────┐
│        TIMuRu · Shibuya      │ ← branch name only when 2+ branches
│                              │
│           Table 12           │
│        ┌────────────┐        │
│        │  QR code   │        │
│        └────────────┘        │
│ Scan with a phone to open    │
│ this table's ordering page.  │
│ スマートフォンで読み取ってご注文ください │
└──────────────────────────────┘
[Print this sheet]  Back to tables       ← hidden when printing
```

| Rule | Detail |
|---|---|
| Content | Shop name, the branch name (when there are 2+ branches), the table label, the QR code, and bilingual scan guidance (customers read it) |
| Use once | Opening the sheet uses up the flash. A reload or a direct visit → back to S-25 with nothing shown |
| Print | Browser print: A4, one table per page, controls hidden |

| ID | Check |
|---|---|
| S26-A1 | A second visit to `/admin/tables/qr` redirects to the list |
| S26-A2 | The printed QR opens the table's menu on a phone |
| S26-A3 | With one branch, no branch name is printed (D12) |

**Wave 5 🟤 (UX-M7) — all-tables sheet** `/admin/tables/qr`
(the same one-time slot, holding every table). One A4 page
per table, in natural label order, each laid out exactly as
the single sheet. A header line on screen only: "{n} QR
codes · print them now — this sheet can't be opened again"
/ 「QRコード{n}件 · 今すぐ印刷してください（このページは再表示できません）」.
Opening it uses up the slot, as today (A2 unchanged).

| ID | Check |
|---|---|
| S26-A4 🟤 | The all-tables sheet shows n pages for n tables; a reload or a second visit redirects to S-25 with nothing shown |

**Deviations.** PD-23: the guidance on the sheet is
English only; the sheet is read by guests, so it must
carry the Japanese line too.
