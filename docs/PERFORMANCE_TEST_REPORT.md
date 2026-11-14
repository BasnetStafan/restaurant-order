# Performance Test Report — Restaurant Order (smoke)

- **Date:** 2026-11-14 (JST). Dev app on sagar, localhost timings.
  Controlled smoke only — small data volumes, no load testing, no DoS.
- **Raw tally (battery b7): 9/9 PASS.** Raw results in
  `docs/qa/evidence/results/results_b7.json`.

## Page timings (localhost, warm)

| Surface | Result |
|---|---|
| Dine-in menu, **122 active items** seeded | 15–18 ms |
| Takeout menu | ~16 ms |
| Admin orders (52 KB page) | 51 ms |
| Admin billing | 138 ms |
| Admin items | 5 ms |
| Item detail | 11 ms |
| Cart | 5 ms |

The 120 seeded items were deleted after measurement (they were QA-named
and in the QA category).

## Concurrency smoke

**10 concurrent order placements across 10 different tables: 10/10
succeeded, every order total exactly ¥600 (2× cola)**, wall time 513 ms
for the burst. No lost updates, no cross-table leakage under parallel
placement (the append-only cart/order writes and per-session ownership
held). Webhook burst behaviour is covered in the financial report
(replays are acked and idempotent — a burst cannot double-apply a
capture).

## Reading of the numbers
These are single-host, warm-cache, dev-database figures: they prove the
pages are not accidentally quadratic (a 122-item menu renders in the same
band as a 2-item one) and that the placement path serialises correctly.
They are **not** a capacity statement for the in-store deployment —
Session 6 should re-measure on the shop hardware with the real menu size
and the printer attached.
