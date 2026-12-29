# Staff pages — Settings (S-36 … S-40)

Part of the [page specification](README.md). Product rules:
spec §7.1, §7.13, §9, §11, §12. Permission for every page:
`settings`.

---

## S-36 Staff accounts — `/admin/staff`

Template `staff_list.html` + `parts/staff_rows.html`.

```
1440
┌────────┬──────────────────────────────────────────────────────────────────┐
│sidebar │ Staff accounts                    [Active sessions] [+ Register staff] │
│        │ [ 🔍 name or email ] [Search]   Show inactive accounts           │
│        │ Name     Email           Role         Home    Permissions   Status  Last login │
│        │ Sato     sato@…          Owner        Main    All           Active  12-05 09:01 [Edit] │
│        │ Ito      ito@…           Cashier      Main    Counter, Billing Active 12-05 10:30 [Edit] │
│        │ ‹ Prev  1/3  Next ›                                              │
└────────┴──────────────────────────────────────────────────────────────────┘
390: one card per account.
```

| Element | Rule |
|---|---|
| Search | Name or email |
| Inactive | Hidden by default; "Show inactive accounts" toggles |
| Pagination | 20 per page (`staff_per_page`), with the filters kept (DV-14) |
| Role column | The role label, or "Custom" |
| Permissions column | A short summary of the keys |

| ID | Check |
|---|---|
| S36-A1 | 60 accounts → 3 pages (SA-14-01) |
| S36-A2 | An inactive account appears only with "Show inactive" |

---

## S-37 Staff edit — `/admin/staff/new`, `/admin/staff/{id}/edit`

Template `staff_edit.html` + `parts/staff_form.html`.

| Section | Field | Rule |
|---|---|---|
| Account | Display name | Required |
| | Email | Required, unique. Changing it signs the account out everywhere |
| | Password | Create: required, ≥ 12. Edit: blank keeps the current one; a new value signs the account out everywhere |
| | Language | EN / JA |
| Role | Role | Super Administrator, Restaurant Owner, Branch Manager, Administrator, Cashier, Kitchen Staff, Service Staff, or Custom. Choosing a role ticks its keys; editing the ticks makes it Custom |
| Permissions | 11 checkboxes | Counter order entry · Billing · Orders board · Kitchen display · Service (floor) · Menu management · Tables & QR · Shop content · Sales reports · Register closing, cash & refunds · Settings & staff accounts |
| Access | Home branch | Required (combobox). A new account starts at the branch being worked in |
| | Additional branches 🔵 | Checklist, shown for Administrator (DV-4) |
| | Active | |

**Wave 5 🟤 (UQ5-9, approved 2026-12-12).** A twelfth key `qr_reset` ("Regenerate all table QR codes" /
「全テーブルQRの一括再発行」) is held by the Restaurant Owner
and Super Administrator presets only and is not offered as
a tick on other roles or Custom; it is shown read-only on
the form. Choosing Owner or Super Administrator adds it;
choosing any other role removes it; a crafted post that gives
it to an account of any other role is refused and nothing
is saved.

**Guards** (refused with a conflict; nothing is stored):

| Guard | Message |
|---|---|
| Deactivating yourself | "You cannot deactivate your own account. Ask another staff member to do it." |
| Leaving no active account | "The last active staff account cannot be deactivated." |
| Leaving no active `settings` holder | "At least one active account must keep the settings permission. Grant it to another account first." |

Every save writes one audit row naming every effect (for
example, role updated, permissions changed, deactivated).

| ID | Check |
|---|---|
| S37-A1 | Applying Cashier stores exactly `order_update` and `billing` |
| S37-A2 | Removing `settings` from the last holder is refused (RBAC suite) |
| S37-A3 | A revoked key is refused on that user's very next request |
| S37-A4 | An Administrator with an assigned branch can switch only to home + assigned (SA-4-02) |

---

## S-38 Active sessions — `/admin/staff/sessions`

Template `staff_sessions.html` + `parts/staff_sessions_list.html`.

Columns: Staff member · Expires (JST) · **Revoke**. Your own
session is marked "Current session" and has no Revoke.
Revoke → that browser is signed out on its next request;
audited. Empty: "No active staff sessions."

| ID | Check |
|---|---|
| S38-A1 | A revoked session's next request goes to S-01 |

---

## S-39 Branches — `/admin/branches` (+ `/new`, `/{id}/edit`)

Templates `branches.html`; `branch_edit.html` +
`parts/branch_form.html`.

**List.** Order · Name · English name · Status · Updated
(JST) · Edit. "Current" marks the working branch. Shows
active branches by default, with a toggle to show all.

**Form**

| Field | Rule |
|---|---|
| Name (Japanese) | Required |
| English name, address, phone | Optional |
| Public code 🔵 | Required; lowercase letters, digits and hyphens; unique; used in `/takeout/b/{code}` (DV-5, WQ-4). The form shows the full takeout link |
| Display order | The order in the branch switcher |
| Status | **Activate branch** / **Deactivate branch** |

| Rule | Detail |
|---|---|
| Create | Seeds the branch's "Uncategorised" category, its shop profile and its printer settings |
| Deactivate | Refused when it would leave no active branch. An inactive branch's tables and takeout page refuse new orders; staff working in it fall back to their home or the default branch |
| Delete | Not offered |

| ID | Check |
|---|---|
| S39-A1 | Deactivating the last active branch is refused |
| S39-A2 | A new branch has its own Uncategorised category and empty menu |
| S39-A3 | A duplicate public code is refused |

---

## S-40 Printers — `/admin/printers`

Template `printers.html` + `parts/printers_form.html`.
Settings are for the **working branch**.

```
1440
┌────────┬──────────────────────────────────────────────────────────┐
│sidebar │ Printer setup · Main                                      │
│        │ Kitchen printer                                           │
│        │  Channel (•) TCP ( ) CloudPRNT    Format [ESC/POS ▾]      │
│        │  Host (TCP) [192.168.1.50]  Port (TCP) [9100]             │
│        │  MAC address (CloudPRNT) [__:__:__:__:__:__]              │
│        │  CloudPRNT user name / credential (optional) [____] [••••]│
│        │ Counter printer                                           │
│        │  (same fields; the MAC must differ from the kitchen's)    │
│        │ Shared CloudPRNT credentials                              │
│        │  User name [______]  Credential [•••• (set)]              │
│        │ CloudPRNT connection: https://…/cloudprnt                 │
│        │                                  [Save printer settings]  │
└────────┴──────────────────────────────────────────────────────────┘
```

| Field | Rule |
|---|---|
| Channel | TCP or CloudPRNT, per station |
| Format | ESC/POS or StarPRNT |
| Host / Port | TCP only; port 1–65535 |
| MAC | CloudPRNT only; the kitchen and counter MACs must differ (CloudPRNT routes by MAC) |
| Credentials | Write-only: never shown back ("set" or "not set"); blank keeps the stored value; never logged |
| Fallback | A blank field falls back to `config.toml` (or the environment for credentials); the effective value is shown as a hint |

Saving applies to the next print job with no restart, and
is audited without the credential.

**Test print 🔵 (UX-M3, Wave 1).** Each station section ends
with a **Test print** button and an inline result. The
product rule (what a test job is, how it is retried and
where it is shown) is in spec §9 and is owner question
**UQ-4**: it needs one migration that adds the job kind
`test` to the existing list. No new table or column.

```
│ Kitchen printer                                            │
│  … fields …                                                │
│  [ Test print ]  ✓ Printed at 18:42                        │ ← aria-live region
│  The test uses the saved settings. Save first.             │
```

| Element | EN | JA |
|---|---|---|
| Button (secondary, disables in flight) | Test print | テスト印刷 |
| Hint under it | The test uses the saved settings. Save first. | テストは保存済みの設定で行います。先に保存してください。 |
| Sending | Sending… | 送信中… |
| CloudPRNT, not yet collected | Waiting for the printer to collect it… | プリンターの受信を待っています… |
| Printed | ✓ Printed at {time} | ✓ {time}に印刷しました |
| Failed | Failed: {error} | 失敗しました：{error} |
| No answer in 60 s | No answer from the printer in 60 s. Check the power, cable and address. | 60秒以内に応答がありません。電源・ケーブル・アドレスをご確認ください。 |

| Rule | Detail |
|---|---|
| Permission | The page's own key (`settings`). Audited as `print.test` with the station and branch, never a credential |
| Target | The working branch's station, through its saved channel (TCP push, or a CloudPRNT job the printer collects) |
| Paper (Japanese, as all tickets) | 「テスト印刷」 large · the station (キッチン / レジ) · branch name · JST time · the channel (TCP host:port, or CloudPRNT MAC) · 「この用紙が出れば設定は正常です」. Cut. No drawer kick, no order data |
| Inline result | The page asks for the job's state every 2 s for up to 60 s and shows the matching line above. The result is for this tap only; nothing else on the page changes |
| One at a time | While a test for a station is in flight, its button stays disabled |

| ID | Check |
|---|---|
| S40-A1 | The credential never appears in the HTML, logs or audit detail |
| S40-A2 | Changing the kitchen host routes the next ticket to the new host |
| S40-A3 | The same MAC on both stations is refused |
| S40-A4 🔵 | Test print on a TCP station with the fake printer listening → the paper carries テスト印刷 and the station; the page shows ✓ Printed (UW1-52, UW1-53) |
| S40-A5 🔵 | With nothing listening → the page shows Failed or No answer; the job never appears in Printing problems, the dashboard alert or the Printing tab (UW1-54, UW1-55) |
| S40-A6 🔵 | A CloudPRNT test is collected by the printer simulator and shows ✓ Printed (UW1-56) |
| S40-A7 🔵 | An account without `settings` cannot post a test print (403); the audit row has no credential (UW1-57, UW1-58) |

**Deviations (area)**

| ID | Today |
|---|---|
| PD-32 | Every label on these pages is hard-coded English (DV-16) |
| PD-33 | The staff form has no language field (the language is set only from the top-bar switch) |
