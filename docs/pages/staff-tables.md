# Staff pages — Tables and QR (S-25, S-26)

Part of the [page specification](README.md). Product rules:
spec §3.3 (A2), §7.10, §11. Permission: `tables`. Tables
belong to the working branch.

> **Security invariant.** Only the SHA-256 hash of a table
> token is stored. The ordering URL exists in readable form
> **once**: in the flash after a create or regenerate, and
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
│        │ Table 1    Active    ••••••••       12-05 09:10     [Rename][Regenerate token][Deactivate] │
│        │ Table 2    Active    ••••••••       …                                  │
│        │ Table 10   Inactive  ••••••••       …               [Activate]          │
│        │ ‹ Prev 1/2 Next ›                                                  │
└────────┴─────────────────────────────────────────────────────────────────┘
390: one card per table; actions in a row of buttons.
```

| Element | Rule |
|---|---|
| New table | Label required, ≤ 50, unique within the branch → the table is created with a fresh token → the one-time flash with the URL, an inline QR and the sheet link |
| List | Natural sort by label (DV-12), paginated. The token column never shows the token (masked) |
| Rename | Inline label edit; the token is unchanged |
| Regenerate token | Confirm ("Regenerate the token for {label}? Every printed QR for this table stops working.") → a new token and a one-time flash; the old link and every phone bound to it stop working at once |
| Activate / Deactivate | Deactivate asks "Deactivate {label}? Its QR code stops working and the table cannot take orders until it is reactivated." An open session is not closed |
| Delete | Not offered: tables are never deleted |

| ID | Check |
|---|---|
| S25-A1 | After the flash is dismissed or the sheet opened, no page shows the URL again |
| S25-A2 | After a regenerate, the old URL → C-04 (C03-A2) |
| S25-A3 | A duplicate label in the same branch is refused; the same label in another branch is allowed |
| S25-A4 | The database holds no raw token (only 64-character hex hashes) |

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

**Deviations.** PD-23: the guidance on the sheet is
English only; the sheet is read by guests, so it must
carry the Japanese line too.
