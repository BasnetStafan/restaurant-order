# Staff pages — Dashboard, reports, audit (S-30 … S-35)

Part of the [page specification](README.md). Product rules:
spec §3.1 (M5), §4.1, §7.12, §8. Permission: `reports`.
Every figure is for the working branch, by **business
date**, after discounts and net of refunds.

> **Reconciliation rule (M5).** For any date, the Day
> report = the closing (S-15) = the sum of the receipts,
> for totals and for the tax per rate. A difference is a
> defect, not a display choice (DV-1).

Common report chrome: tabs **Day · Daily list · Items ·
Categories**, and a date or date range with ‹ previous /
next ›.

---

## S-30 Dashboard — `/admin/dashboard`

Template `analytics.html`.

```
1440
┌────────┬────────────────────────────────────────────────────────────────────┐
│sidebar │ Dashboard · Today (business date 2026-12-05)                       │
│        │ ┌Gross ¥126,400┐┌Net ¥125,300┐┌Orders 84┐┌Avg ¥1,492┐┌Paid ¥125,300┐│
│        │ │vs last Fri +8%││            ││         ││          ││             ││
│        │ └──────────────┘└────────────┘└─────────┘└──────────┘└─────────────┘│
│        │ Alerts: 1 printer problem · 2 low stock · 1 open call    (links)  │
│        │ Orders by status: Placed 3 · Cooking 5 · Ready 1 · Served 60 · …   │
│        │ Net sales — last 14 days  ▁▃▅▂▇▆▄▅▆▇█▆▅▇                           │
│        │ Payments by method: Cash ¥48,200 (31) · Card ¥77,100 (53)          │
│        │ Table occupancy: 7 of 18 tables in use                             │
│        │ Popular items (today | last 7 days) · Popular categories (…)       │
│        │ Recent orders (latest 10) → Orders board                           │
└────────┴────────────────────────────────────────────────────────────────────┘
390: KPI cards 2 per row; every other block stacks full width.
```

| Block | Rule |
|---|---|
| KPI cards | Gross, net, orders, average order value, payments received; each compared with the same weekday last week |
| Alerts | Failed print jobs, low-stock items, open staff calls, open sessions from earlier dates. Each links to its page |
| Orders by status | Counts in the staff status set (DV-7: today "Pending / Preparing") |
| Chart | Net sales over the last 14 business dates; negative days are drawn below the axis |
| Payments by method | Cash, card. Online payment only for historical dates |
| Occupancy | Tables with an open session / active tables |
| Popular | Top items and categories, today and over the last 7 days |
| Recent orders | The latest 10, linking to S-05 |

| ID | Check |
|---|---|
| S30-A1 | Today's net equals S-31 for today (SA-1-07) |
| S30-A2 | Status counts use the staff vocabulary (SA-7-01) |
| S30-A3 | With no orders today, every block shows its empty text and nothing breaks |

---

## S-31 Day report — `/admin/reports?date=`

Template `reports_day.html` + `parts/report_day_body.html`.

```
1440
┌────────┬───────────────────────────────────────────────────────────┐
│sidebar │ Sales report   [Day | Daily list | Items | Categories]    │
│        │ ‹ 2026-12-04   Business date [2026-12-05]   2026-12-06 ›  │
│        │ Gross sales ¥127,500  Discounts given ¥1,100              │
│        │ Sales from orders (after discounts) ¥126,400              │
│        │ Refunds recorded ¥1,100   Net sales ¥125,300               │
│        │ Orders: 84 (dine-in 61, takeout 23, counter-entered 9)    │
│        │ Average spend / order ¥1,492                               │
│        │ Tax by rate                                                │
│        │  Rate | Base (tax incl.) | Tax included (sum of receipts)  │
│        │  10%  | ¥98,000          | ¥8,909                          │
│        │  8%   | ¥27,300          | ¥2,022                          │
│        │ Sales by payment method                                    │
│        │  Cash ¥48,200 · Card ¥77,100                               │
│        │ Orders vs payments: ¥125,300 vs ¥125,300 ✓                 │
│        │ Payments (time, method, amount, staff) …                   │
│        │ Refunds (time, kind, amount, reason, staff) …              │
│        │ Register closing: Closed (Z) 22:10 · expected · counted · difference │
└────────┴───────────────────────────────────────────────────────────┘
```

| Figure | Definition |
|---|---|
| Discounts given | Item discounts + bill discounts (including table-bill discount shares, DV-1) |
| Sales from orders (after discounts) | Σ order totals after all discounts; cancelled and voided orders excluded |
| Refunds recorded | Refunds dated to this business date, all methods |
| Net sales | Sales from orders − refunds |
| Tax by rate | Post-discount base per rate, and the tax **summed from the receipts** (spec §8, WB Phase 3) |
| Orders vs payments | Sales from orders compared with captured payments. A difference is shown with its amount and a one-line reason (for example, an unpaid open session) 🔵 |
| Register closing | The date's X/Z rows, or "No check or close recorded for this date." |

| ID | Check |
|---|---|
| S31-A1 | The ¥1,190 bill with 10% off reports ¥1,071 sales, ¥119 discount, tax ¥79 (SA-1-01) |
| S31-A2 | A closed date shows "Closed (Z)" with its frozen closing |
| S31-A3 | An order at 01:30 with a 04:00 changeover counts toward the previous date |

---

## S-32 Item report — `/admin/reports/items`

Template `reports_items.html` + `parts/report_items_body.html`.

Filters: From · To · name search · sort (best sellers
first / worst sellers first). Columns: Item · Qty sold ·
Gross · Item discounts · Returns (qty, amount) · Net.
Totals row. Empty: "No item sales in this period."

| ID | Check |
|---|---|
| S32-A1 | Σ Net over all items = Net sales on S-34 for the same range, less the bill discounts (bill discounts are not attributed to items and are shown as a separate total row) |

---

## S-33 Category report — `/admin/reports/categories`

Template `reports_categories.html` +
`parts/report_categories_body.html`.

The item report rolled up by menu category (subcategories
roll up into their parent). The same filters, columns and
totals. Empty: "No category sales in this period."

---

## S-34 Daily list — `/admin/reports/range`

Template `reports_range.html` + `parts/report_range_body.html`.

From · To → one row per business date: Orders · Gross sales
· Refunds · Net sales; each date links to S-31. Totals row.
Empty: "No days in this period."

| ID | Check |
|---|---|
| S34-A1 | Each row equals S-31 for that date |

---

## S-35 Audit log — `/admin/audit`

Template `audit.html` + `parts/audit_rows.html`.

Filters: date · person (combobox) · kind of action (the
action family: Orders, Billing, Counter entry, Menu items,
Categories, Register, Staff accounts, Branches, Tables,
Content pages, Printing, …) · text. Columns: Time (JST) · Staff · Action ·
Target · Detail. Paginated. **Export CSV** exports the
filtered rows. The log is read-only: there is no edit or
delete.

| ID | Check |
|---|---|
| S35-A1 | A void appears with its reason in Detail |
| S35-A2 | The CSV export contains exactly the filtered rows |

**Deviations (area)**

| ID | Today |
|---|---|
| PD-29 | Report and audit headings and column labels are hard-coded English (DV-16) |
| PD-30 | The Day report omits table-bill discounts, so its sales and tax disagree with the receipts (DV-1) |
| PD-31 | The S-32 bill-discount total row does not exist yet |
