# Workbook — figures never wrap (prices, sales, totals)

Owner request 2026-12-13: "Fix the problem of the numbers related
to price, sales, etc getting wrapped. Make the space or make the
character small but do not let the numbers get wrapped."

## 1. Cause

- The shop's yen symbol is the full-width `￥` (U+FFE5). Line breaking
  treats it as an ideograph, so a browser may break between `￥` and
  the digits; with the `円` setting it may break before `円`.
- Several containers set `overflow-wrap: anywhere` or are narrow
  flex/grid cells, so a long figure (`￥123,456`) can also break
  inside its digits.
- Most money elements (`.admin-stat-value`, `.billing-hero-amount`,
  `.pay-panel-amount`, `.cart-total`, `.menu-price`, …) set no
  `white-space` rule at all.

## 2. Rule

A figure is one unbreakable unit: symbol, sign, digits, separators
and unit (`￥-1,500`, `1,234円`, `8%`). It never splits across lines,
at any width, in EN or JA. Where a figure does not fit, the figure gets
smaller or its neighbour gives up room; the figure never wraps
and is never cut off. Display only: no amount, rounding or money rule
changes.

## 3. Expected results

| ID | Case | Expected |
|----|------|----------|
| FN-01 | Scan of every money figure on the admin pages (home, dashboard, orders, kitchen, service, billing list + a bill, counter entry, register cash + closing, reports day/items/categories/range, items, options, tables, audit) at 390 / 768 / 1440, EN and JA | 0 figures whose own text spans more than one line box |
| FN-02 | Same scan on the guest pages (dine-in menu, item, cart, bill; takeout menu, cart, checkout, status) at 390 / 768 / 1440, EN and JA | 0 wrapped figures |
| FN-03 | No figure is cut off at the viewport edge after the change | 0 clipped figures in the same scans |
| FN-04 | No page gains a horizontal scrollbar from the change | `scrollWidth <= clientWidth` on every scanned page and width |
| FN-05 | Table money columns (`td.num` / `th.num`) and money elements use tabular digits | `font-variant-numeric: tabular-nums` computed on the money classes |
| FN-06 | Large headline figures (stat cards, bill hero amount, pay panel) shrink rather than wrap at 390 | font-size scales with the viewport (`clamp`), whole figure on one line |
| FN-07 | Design language unchanged: Marigold & Maroon tokens, weights and colours as before | visual check of the screenshots at 390 / 1440 |

## 4. Proof

The detector (Playwright, scratch tool `wrapscan.py`) walks every text
node, matches money figures, and measures each match's own
`Range.getClientRects()`: more than one line top means the
figure wrapped. Run before the change (baseline) and after.

## 5. Outcome (2026-12-13, uncommitted, for owner review)

**Change (display only; no amount, rounding or money rule touched):**

- `style.css` (every surface): one rule makes each figure an
  unbreakable unit with tabular digits: `.fig`, `td.num`, `th.num`
  and the money classes (stat values, bill hero, pay panel, change
  card, cart and slip totals, menu and detail prices, rail total,
  receipt lines, the JS-filled change readout).
  `td.num.num-phrase` lets a phrase cell wrap between its words.
- Templates: where a label and a figure share an element ("Total:
  ￥…", "Subtotal: ￥…", the dashboard 14-day note, the printable
  receipt's remaining line), the figure sits in `<span class="fig">`.
  The staff bill's per-rate line (`{1} (tax included: {2})`) renders
  through the new `StaffText::figure_parts2`, so the phrase wraps and
  each figure stays whole in either language's slot order.
- `admin.css`, phones (≤ 560px): KPI cards three to a row instead
  of four; the ⓘ clears the label only; the figure scales to its card
  (`clamp(0.78rem, 17cqi, 1.02rem)`). The quick-cash keys size to the
  keypad's own width (`5.6cqi`) instead of the screen's (`3.4vw`), so
  `+￥10,000` fits the narrow orders-board keypad at every width.

**Proof (Playwright, 20 admin + 5 guest + 5 takeout pages, a bill with
¥120,000 of items, 390 / 768 / 1440, EN and JA):**

| | Before | After |
|---|---|---|
| Figures split across lines (FN-01/02) | admin 390: stat cards 2–4 lines (dashboard, day report); options table 768/1440 | 0 everywhere |
| Figures past their box (FN-03) | stat cards at 390 once kept whole (`￥401,48`, cut by the next card); `+￥10,000` key 768/1440 | 0 everywhere |
| Page horizontal overflow (FN-04) | `/admin/kitchen` +29px, `/admin/tables` +30px at 390 | unchanged (same values; not figures, existing) |

FN-05: tabular digits computed on every class above. FN-06: the
screenshots at 390 JA show ￥401,488 / ￥398,888 whole in three-up cards,
and the bill's ￥120,000（うち税 / ￥10,909）wrapping between words.
FN-07: colours, weights and tokens unchanged.

Suites re-run after the change: dine_in 83, takeout 42, billing 57,
dashboard 61, app_review 15, tax 7 (its staff-bill helper now drops the
figure spans before matching the shown text).

Open: the two pre-existing 390px page overflows (kitchen, tables) are
not figures and were left as they are; they can be taken up separately.
