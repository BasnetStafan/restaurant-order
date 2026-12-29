# Staff pages — Register cash and closing (S-14, S-15)

Part of the [page specification](README.md). Product rules:
spec §4, §7.8, §8.5. Permission for both pages:
`register_admin`. All figures are for the working branch
and the **current business date** unless a past date is
chosen on S-15.

---

## S-14 Register cash — `/admin/register/cash`

Template `register_cash.html` + `parts/cash_figures.html` +
`parts/cash_movements.html`.

```
1440
┌────────┬──────────────────────────────────────────────────────────────┐
│sidebar │ Register cash · business date 2026-12-05                      │
│        │ ┌ Expected in drawer ─────────────────────────────────────┐   │
│        │ │ Opening float ¥20,000 + Cash sales ¥48,200               │   │
│        │ │ + Cash in ¥1,000 − Cash out ¥300 − Cash refunds ¥0       │   │
│        │ │ = Expected in drawer ¥68,900                             │   │
│        │ └──────────────────────────────────────────────────────────┘   │
│        │ Opening float [ 20,000 ] [Set float]                           │
│        │ Cash in   [ amount ] Reason* [__________] [Record cash in]     │
│        │ Cash out  [ amount ] Reason* [__________] [Record cash out]    │
│        │ [Open drawer]                         Go to day closing →      │
│        │ Today's movements                                              │
│        │ 09:02 Float ¥20,000 Sato ·  12:15 Out ¥300 "Ice" Ito  …        │
└────────┴──────────────────────────────────────────────────────────────┘
390: one column; the expected-drawer card first.
```

**Figures** (spec §4.3 formula)

| Figure | Source |
|---|---|
| Opening float | The latest float row of the date (a warning when none is set) |
| Cash sales | Cash payments of the date |
| Cash in / Cash out | Movements of the date |
| Cash refunds | Refunds against cash payments, dated to this date |
| Expected in drawer | float + cash sales + cash in − cash out − cash refunds |

**Actions**

| Action | Fields | Result | Refusal |
|---|---|---|---|
| Set float | Amount ≥ 0 | A new float row (the latest wins; earlier rows are kept as history) | Closed date |
| Record cash in / out | Amount > 0; reason required | A movement row; audit | No reason; closed date |
| Open drawer | Confirm | A bare drawer-kick job to the counter printer; audit `register.drawer` | — |

After a success the form is empty again; a refused one keeps
what was typed.

A wrong movement is corrected with an opposite movement;
nothing is edited or deleted (M4).

**States.** No float: a yellow note "No opening float has
been set for today.", gone as soon as one is set. Closed date: every form is disabled
with "This business day is already closed."

**Acceptance**

| ID | Check |
|---|---|
| S14-A1 | Float ¥20,000, cash sale ¥1,100, in ¥1,000, out ¥300 → expected ¥21,800 |
| S14-A2 | Cash out with an empty reason is refused |
| S14-A3 | Setting the float twice keeps both rows; the figure shows the second |
| S14-A4 | After the Z-close, every form refuses (RC-07) |

**Deviations.** PD-15: all labels are hard-coded English
(DV-16).

---

## S-15 Day closing — `/admin/register/closing`

Template `register_closing.html` + `parts/closing_summary.html`
+ `parts/closing_history.html`.

```
1440
┌────────┬──────────────────────────────────────────────────────────────┐
│sidebar │ Day closing        Business date [2026-12-05 ▾] [View date]   │
│        │ ┌ Still open ───────────────────────────────────────────────┐ │
│        │ │ 2 open table sessions:  Table 5 ¥2,700 · Table 9 ¥1,100   │ │
│        │ │ 1 held receipt                                            │ │
│        │ └───────────────────────────────────────────────────────────┘ │
│        │ Summary                                                       │
│        │  Gross sales ¥126,400   Refunds ¥1,100   Net sales ¥125,300   │
│        │  Cash ¥48,200 · Card (not drawer money) ¥77,100               │
│        │  Tax rate | Post-discount base | Tax included                 │
│        │  10%      | ¥98,000            | ¥8,909                       │
│        │  8%       | ¥27,300            | ¥2,022                       │
│        │  Expected in drawer ¥68,900                                   │
│        │ Count the drawer                                              │
│        │  ¥10,000 [ 4 ]  ¥5,000 [ 3 ]  ¥1,000 [ 12 ] … ¥1 [ 0 ]        │
│        │  or total [ ______ ]     Counted ¥68,850 · Difference −¥50    │
│        │  Note [________]                                              │
│        │  ☐ Carry the counted amount forward as tomorrow's float       │
│        │  ☐ I have checked the open bills listed above 🔵              │
│        │  [Record check (X)]   [Close the day (Z)]                     │
│        │ Checks and closes for this date                               │
│        │  18:00 X  expected ¥52,000 counted ¥52,000 diff 0  [Print]    │
└────────┴──────────────────────────────────────────────────────────────┘
```

**Content**

| Block | Rule |
|---|---|
| Date picker | The current business date by default; a past date is read-only |
| Still open | Open table sessions with their balances, and held receipts (DV-6 adds the per-session list) |
| Summary | Gross sales (post-discount) · refunds (all methods) · net sales · cash sales · card sales (not drawer money) · tax per rate (post-discount base and tax included, with refunds netted) · expected drawer · order counts (dine-in / takeout / counter entered). These must equal the Day report (M5) |
| Count | Denominations (¥10,000 … ¥1) or a total; counted and difference update live |
| History | Every X and Z for the date: time, kind, expected, counted, difference, denominations, staff, note, **Print report** |

**Actions**

| Action | Result | Refusal |
|---|---|---|
| Record check (X) | Stores an X row with the figures and the count; repeatable | Closed date |
| Close the day (Z) | Confirm sheet ("Close this business day? This cannot be undone.") → stores the Z row with frozen figures, prints the closing report, and with carry-forward sets the next date's float to the counted amount (a drawer counted at ¥0 carries ¥0) | Already closed; open sessions exist and the open-bills tick is not set 🔵 (DV-6) |
| Print report | Queues a report print job for that row; when its report was queued before (a Z always has one), the copy is marked 【再印刷】 | — |

**Online payment line.** "Online payment sales" appears
only for dates that have historical online-payment sales
(SA-18-11).

**Acceptance**

| ID | Check |
|---|---|
| S15-A1 | Gross, net and tax per rate equal the Day report for the same date (SA-1-06, RC-01, RC-02) |
| S15-A2 | A second Z for the same branch and date is refused |
| S15-A3 | Z with an open session and no tick is refused (SA-6-01); with the tick it succeeds (SA-6-02) |
| S15-A4 | Carry-forward sets the next business date's float to the counted amount; without a count the Z is refused while it is ticked (W4-46…48) |
| S15-A5 | A past closed date shows its frozen figures, even if later data changed |

**Deviations**

| ID | Today |
|---|---|
| PD-16 | The Z button uses an inline `onclick` confirm instead of the confirm pattern (P6) |
| PD-17 | All labels are hard-coded English (DV-16) |
| PD-18 | "Still open" shows counts only; there is no per-session list and no confirmation tick (DV-6) |

**Wave 4 🟠 (UX-M4, W4-R9, UQ4-3).** Four steps with a progress row — ① Open bills ② X-check ③ Count ④ Close (Z) — each marked done, waiting or blocked; the same posts and DV-6 rules; steps in any order, Close last. **Rule:** the server refuses a Z with no count unless a reason is given; the reason goes into the closing's note and the audit. **Carry forward needs a count** (2026-12-28): with a reason instead of a count and carry forward ticked, the server refuses the Z until the drawer is counted or the tick is removed. A closed date shows its record without steps. Workbook W4-38…42, W4-46…48.
