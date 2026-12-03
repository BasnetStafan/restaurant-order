# WORKBOOK_DASHBOARD — W4 Dashboard & analytics (platform programme)

Design and expected results, written before the build (Basnet's
workbook-first rule). Source spec: PLAN.md W4 section (dashboard
half), mission §2 (Dashboard) and §8, PRINCIPLES.md usability bar.
Suite: scripts/test_dashboard.sh (DASH-xx below). **No migration**
— every figure is an aggregate over existing tables (PLAN W4
states the same).

## Design decisions

D1. **One page, one gate.** `GET /admin/dashboard` renders the
analytics dashboard. The `/admin` tile home stays the landing.
The gate is the `reports` permission, read fresh from the
account row on every request — the reports controller's own
gate pattern (W2): no grant, no page. Sales figures are
sensitive; kitchen/service roles without `reports` never see
them. The home tile and the sidebar entry follow the same
gate (NavAccess.reports), so they never lead to a refusal.

D2. **No new money math.** Every yen figure traces to the
closing's or the reports' existing computation, so the
dashboard can never disagree with either:

| Figure | Source (existing) | Definition |
|---|---|---|
| Gross sales | `register_service::daily_summary.gross_sales_yen` | SUM(orders.total_yen) for the business date, cancelled/voided excluded |
| Refunds | `daily_summary.refunds_yen` | refunds rows of the business date (stored date), all methods |
| Net sales | `daily_summary.net_sales_yen` | gross − refunds |
| Order count | `daily_summary.order_count` | orders of the date, cancelled/voided excluded (the reports definition — includes awaiting_payment) |
| AOV | gross / order count, floor | the reports day view's average-spend definition, verbatim; ¥0 at 0 orders |
| Method amounts | `daily_summary.cash/card/komoju_sales_yen` | captured payments by capture business date (KOMOJU: updated_at; counter: created_at) |
| Method counts | `report_repository::day_payments_by_method` | same capture rule — the two sources agree by construction (both implement design §5.2's capture stamp; verified by reading both) |
| Chart days | `report_repository::range_days.net_yen` | per-day gross − refunds, the range report's own rows |
| Popular items | `report_repository::item_sales` | units = qty_sold; revenue = net_yen (post-discount, returns netted) |
| Popular categories | `report_repository::category_sales` | same shape |

D3. **Status counts** are the one new aggregate
(`dashboard_repository::status_counts`), over the same
population the floor works: orders whose business date (of
`created_at`, the branch's own cutoff — the
`report_repository` business-date expression, reused, not
re-implemented) is today, branch-scoped, **all** statuses,
bucketed onto the lifecycle this codebase actually has:
pending = `placed`, preparing = `cooking`, ready = `ready`,
completed = `served` + `picked_up`, cancelled = `cancelled` +
`voided`, awaiting payment = `awaiting_payment` (its own chip:
unpaid takeout is money-relevant and the order count in D2
includes it, so the composition stays transparent).

D4. **Chart.** Last 14 business days (today included) as
server-rendered SVG bars of net sales (`range_days` over
today−27..today supplies both windows in one call). Bar
heights scale to the largest absolute value; a negative day
(refunds above sales) hangs below the zero line in the refund
colour. Under the chart: the comparison — last 14 days total
vs the previous 14 days total with a signed % change (one
decimal; an em dash when the previous window is ¥0) — and the
same-weekday note: today's net vs the same weekday last
week's net. No JS, no chart dependency (codebase discipline).

D5. **Occupancy** (`dashboard_repository::occupancy`):
active tables of the branch (total), tables with a live
session (`open`/`bill_requested`) (occupied), live sessions
(active). Occupancy % = occupied / total, floor; 0 when the
branch has no tables.

D6. **Recent orders** (`dashboard_repository::recent_orders`):
the branch's latest 10 orders by id, all dates — id, JST time,
kind, table label or pickup number, status, total. Rows link
to the orders board, where orders are worked.

D7. **Alerts** — data-backed only; the section renders only
when at least one fires, each row links to the page that
resolves it:
- A1 **Failed print jobs**: count of `print_jobs` status
  `failed` in the branch → `/admin/orders` (the board lists
  them with reprint).
- A2 **Open staff calls**: `staff_call_repository::list_open`
  count + oldest wait → `/admin/orders` (the board resolves).
- A3 **Long-open sessions**: live sessions with
  `opened_at` older than **3 hours**
  (`LONG_OPEN_THRESHOLD_HOURS`, a named constant — a sitting
  that outlasts a long meal service wants a look) → count +
  oldest table and age → `/admin/tables`.
- A4 **Yesterday unclosed**: no `close` row in
  `register_closings` for yesterday's business date **and**
  yesterday had orders (`day_order_totals.order_count > 0`,
  so a closed-shop day stays silent) → `/admin/register/closing`.

D8. **i18n from the start.** Every new string is a `dash_*` /
`nav_analytics` / `tile_dashboard_*` key in the W3 catalogue
(`staff_text`), EN + JA. Method and status labels on this
page come from the catalogue too (the reports pages' English
labels are W11's sweep, not this page's). Numbers and money
use `display_price`; dates use the catalogue-aware long form;
durations render locale-aware in the view (EN "2 h 5 min",
JA "2時間5分").

D9. **Entry points.** Home tile after the two order-entry
tiles (icon: a new `dashboard` gauge glyph in the home
template's icon set), gated on `reports`. Sidebar entry
"Analytics" under Operations after Sales Reports, same gate,
`nav = "analytics"` active state.

## Expected results — the suite's fixture branch

The suite builds its own branch ("DASH Annex", RUN-stamped),
switches the admin's working branch to it, creates categories
X/Y and items A ¥1,000 (X), B ¥2,000 (X), C ¥500 (Y) through
the real forms, then seeds rows by SQL at fixed JST wall-clock
times (business-date deterministic; the branch profile cutoff
is 00:00). Insert order matters for the recent list: the
backdated orders go in first.

Backdated:
- O9 (−20 days, takeout, served, ¥2,000): B×1. Chart's
  previous-14 window only.
- O8 (−1 day, takeout, served, ¥3,000): A×3. Yesterday's
  chart bar + the A4 alert's activity condition.

Today (12:00 JST):
- O1 dine-in served ¥4,000 — A×2 + B×1, session S1 (table 1)
- O2 takeout placed ¥1,500 — A×1 + C×1
- O3 dine-in cooking ¥2,000 — B×1, session S1
- O4 takeout ready ¥500 — C×1
- O5 dine-in cancelled ¥10,000 — B×5 (excluded everywhere
  except the cancelled chip)
- O6 takeout picked_up ¥1,000 — A×1
- O7 takeout awaiting_payment ¥500 — C×1
- P1 cash captured ¥6,000 (session S1), P2 KOMOJU captured
  ¥4,000 (order O6)
- R1 refund ¥1,500, kind `return`, against P1 / S1,
  business_date = today
- Tables T1–T4; S1 on T1 open (−30 min), S2 on T2 open
  (−30 min) with one open staff call (−10 min), S3 on T3
  open (−4 h, the A3 alert); T4 no session
- Two failed print jobs (kitchen target)

Expected dashboard (working branch = DASH Annex, today):
- Gross **¥9,500** (4000+1500+2000+500+1000+500), refunds
  **¥1,500** (1 refund), net **¥8,000**, orders **6**,
  AOV **¥1,583** (9500/6 floor)
- Payments received **¥10,000**: Cash ¥6,000 ×1,
  KOMOJU ¥4,000 ×1
- Status chips: pending 1, preparing 1, ready 1,
  completed 2, cancelled 1, awaiting payment 1
- Chart: today ¥8,000 (net of the ¥1,500 refund),
  yesterday ¥3,000, last-14 total **¥11,000**, previous-14
  total **¥2,000**, change **+450.0%**; same-weekday note
  shows today ¥8,000 vs last week ¥0
- Popular today — items: A 4 units ¥4,000; B 2 ¥4,000
  (A first: net tie broken by name); C 3 ¥1,500.
  Categories: X ¥8,000, Y ¥1,500
- Popular 7 days — items: A 7 units ¥7,000 (O8's 3 land
  here), B 2 ¥4,000, C 3 ¥1,500. Categories: X ¥11,000,
  Y ¥1,500
- Occupancy: 3 of 4 tables, 75%, 3 active sessions
- Recent orders: 9 rows, newest first = O7 (awaiting
  payment, ¥500)
- Alerts: all four fire — 2 failed print jobs, 1 open
  staff call, 1 long-open session (T3), yesterday unclosed
- Isolation: none of these figures appears on branch 1's
  dashboard (¥9,500 and "DASH Item A" absent there)
- Gate: a no-permission staff account gets 403 on
  /admin/dashboard and sees neither the tile nor the
  sidebar entry; the bootstrap admin gets 200 and both
- JA: with the session language set to Japanese, the page
  renders the JA catalogue strings (ダッシュボード,
  総売上)

The suite deactivates its branch at the end (the branches
suite's pattern), leaving the labelled rows in place.

## Verification notes (2026-12-03, W4 build)

- `scripts/test_dashboard.sh`: 52 passed, 0 failed against the
  fixture above (one erratum found while authoring it: the JA
  assertion names the catalogue string 総売上, not 本日の売上).
- Full battery at baselines, with two findings:
  - DI-26 (test_dine_in) failed once at 55/1 in the battery:
    its table-position count was global while the tables page
    has been branch-scoped since W1, so the dashboard suite's
    annex tables (labels sorting earlier) pushed the computed
    page by one. The check was repaired W0-style to count
    within the suite table's own branch; solo re-run 56/0.
    The app was never wrong.
  - TX-07 (test_tax) failed once at 6/1 in the battery: its
    `wait_new_cap` latched onto a takeout-suite cancellation
    slip that a pending-job backlog flushed into its capture
    window. Solo re-run 7/0. Pre-existing cross-suite race in
    the suite's capture selection; no W4 code touches
    printing. Worth a future hardening (match the capture to
    the suite's own order id) — not done here.
