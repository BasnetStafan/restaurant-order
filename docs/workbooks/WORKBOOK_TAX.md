# Workbook — Tax-calculation audit (floor-of-tax)

The rule (Basnet's OQ-1 ruling, 2026-11-14): the included
tax for each tax class is floor(class_total × rate /
(100 + rate)), computed ONCE per class on the class total,
display only — the amount the customer pays never changes.
Single helper: `tax_from_inclusive` in
app/src/models/tax.rs, with the display rounding pinned
to Floor in code (`TaxRounding::configured()`, M16).
All expected figures below are hand-computed from the
rule, never echoed from the app.

| ID | Check | Hand computation | Expected |
|----|-------|------------------|----------|
| TX-01 | Reference figure, 8% | 500 × 8 / 108 = 37.03… | Cart + bill show 8% class ￥500, 内消費税 ￥37 |
| TX-02 | Reference figure, 10% | 5100 × 10 / 110 = 463.63… | Cart + bill show 10% class ￥5,100, 内消費税 ￥463 |
| TX-03 | Mixed basket in one bill | TX-01 + TX-02 together | Total ￥5,600; both class rows as above, on the customer bill view AND the staff billing screen |
| TX-04 | Per-item vs per-class disagreement | 3 × ￥10 @8%: per item floor(10×8/108) = 0, sum 0; per class floor(30×8/108) = 2 | The cart/bill class figure is ￥2 (the per-class rule is what runs); the single-item page keeps its own ￥0 figure |
| TX-05 | ¥1 edge | floor(1 × 10 / 110) = 0 | 10% class ￥1, 内消費税 ￥0, total still ￥1 |
| TX-06 | ESC/POS receipt bytes | TX-03 basket, settled | Receipt capture shows 8%対象 ￥500 / （内消費税 ￥37), 10%対象 ￥5,100 / （内消費税 ￥463), 合計 ￥5,600 |
| TX-07 | StarPRNT receipt bytes | TX-03 basket, counter format starprnt | Same figures in the StarPRNT capture |
| TX-08 | Frozen bill | TX-03 basket, bill requested | frozen_tax_json stores [[8,500,37],[10,5100,463]]; the frozen customer bill view and staff billing still show ￥37 / ￥463 from the snapshot |
| TX-09 | An item carries a tax rate that is neither 8 nor 10 (C-13) | No tax-class note is rendered for it on cards or item pages (either front): the class note is derived by matching the item's actual rate (8 = 軽減税率， 10 = 標準税率） and an unlisted rate is never silently labelled as the standard rate. Rates 8 and 10 keep their exact current notes |

Suite: scripts/test_tax.sh.
