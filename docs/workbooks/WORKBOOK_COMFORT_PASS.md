# Workbook: phase 3 comfort pass (release audit §4, §5)

OpenSpec change: `openspec/changes/phase-3-comfort-pass/`. Scope and the tax wording are decisions D15 and D16 in `docs/AUTONOMOUS_DECISIONS_2026-12-26.md`. Measurements come from one browser script (Chromium, logged in once as the owner account, branch 1 showcase data): open bill = session 12374 (Table-2, no payments), closed paid bill = session 12236, counter = Table-2, guest dine-in = a fixture table "CF-G-…" (removed by cleanup).

## 1. Expected results

| Case | Spec scenario | Expected |
|---|---|---|
| CF-01 | Phone Home | 390×844 and 1024×768, EN and JA: first Home tile top < viewport height; the setup line sits after the tiles and is at most 64 px tall |
| CF-02 | Desktop Home unchanged | 1440: the full setup card shows above the tiles |
| CF-03 | Admin field on a phone | 390 and 768 with a coarse pointer: smallest visible input/select/textarea font ≥ 16 px on the bill, board, closing and tables pages |
| CF-04 | Open bill | Session 12374 at every width: "Start billing" top < 900 px at 390 (before 2035) and before the items; 0 return/void forms; 0 "Go to payment" links |
| CF-05 | Paid bill | Session 12236: the return form exists but is hidden inside a closed disclosure; its submit is not `primary-button`; reprint/formal receipt appear before the items |
| CF-06 | Floor phone | Board at 390×844: the first board content (order list or empty state) at y ≤ 450 (before 744 EN / 790 JA); "Reprint all" visible when today has failed jobs; the filter fields hidden in a closed disclosure at 390 and shown at ≥768 |
| CF-07 | Phone counter | Table-2 at 390×844 and 768×1024: action bar ≤ 80 px tall (before 162); at least one menu tile fully visible above the bar (before: none at 390); tapping the count control shows the slip; no horizontal overflow |
| CF-08 | Account menu on a phone | 390: `.admin-user` ≥ 44×44 (before 10×44) |
| CF-09 | Top bar | Every width: top bar ≤ 56 px (before 88–91) |
| CF-10 | Connection refused | Unit test: "connect failed: Connection refused (os error 111)" → unreachable class; the board row shows the catalogue sentence in EN and JA, the raw text only under "Details" |
| CF-11 | Page help | Orders, billing, tables, printers, closing: the intro text is inside a closed "About this page" / 「このページについて」 disclosure |
| CF-12 | Figures on phone | Dashboard and closing at 390: page height in screens drops versus before; no figure wraps; no overflow |
| CF-13 | Item sheet on a phone | Guest takeout and dine-in at 375 and 390, EN and JA: the sheet's add button is inside the viewport without scrolling the sheet (before: no) |
| CF-14 | Back with the sheet open | Back closes the sheet and keeps the page (marker survives) (before: the page navigated) |
| CF-15 | Focus kept inside the sheet | 25 Tabs never leave the open sheet (before: focus escaped) |
| CF-16 | Guest weight | Logo request ≤ 20 KB (before 398 KB); total image bytes on takeout at 390 lower than before (2.11 MB) |
| CF-17 | Guest phone space | 390 with one item in the cart: fixed chrome ≤ 25 % of the viewport (before 35 % takeout, 45 % dine-in); first card top ≤ 330 px takeout (before 463 EN) and ≤ 400 px dine-in (before 587) |
| CF-18 | Card tax line | Each card has one tax line (before 2); add buttons carry unique labels naming the dish (before 3 distinct labels for 43 buttons) |
| CF-19 | Copy | EN cart "10% items"; full-width ￥ on the home page and the sheet's add button; homepage Popular has no sold-out dish |
| CF-20 | Regression | `scripts/check.sh`; suites standalone 0 failed; no horizontal overflow on any measured page; impeccable detector shows no new findings on the changed files |

## 2. Baseline (before, 2026-12-26 01:0x JST)

Admin (EN / JA):

| Measure | 390 | 768 | 1024 | 1440 |
|---|---|---|---|---|
| Top bar height | 88 | 88 | 88 | 91 |
| Account menu target | 10×44 | 82×44 | 82×44 | 82×44 |
| First Home tile top | 850 / 864 | 728 / 746 | 728 / 746 | 743 / 761 |
| Setup card height | 622 | 500 | 500 | 500 |
| Open bill "Start billing" top | 2035 / 2156 | 1926 / 2022 | 1934 / 2030 | 1949 / 2045 |
| Open bill return forms / jump links | 1 / 1 | 1 / 1 | 1 / 1 | 1 / 1 |
| Smallest input font (bill) | 13.3 | 13.3 | 13.3 | 13.3 |
| Board first content top | 744 / 790 | 560 / 629 | 474 / 495 | 489 / 510 |
| Counter action bar height | 162 / 165 | 162 / 165 | 82 | 82 |
| Counter tile visible above the bar | no | yes | yes | yes |
| Counter slip top | 5177 / 5165 | 2061 / 2089 | 488 | 503 |

Guest at 390 (EN; JA within ±25 px):

| Measure | Takeout | Dine-in |
|---|---|---|
| First card top | 463 | 587 |
| Fixed chrome with one item in the cart | 294 px, 35 % (header 61, chips 83, cart bar 74, nav 76) | 383 px, 45 % (header 150) |
| Logo bytes | 398,296 | 398,296 |
| Image bytes | 2,113,816 | 2,002,452 |
| Card tax lines | 2 | 2 |
| Distinct add-button labels | 3 of 43 | 3 of 48 |
| Sheet add button in view | no | no |
| Focus leaves the open sheet | yes | yes |
| Back closes the sheet in place | no | no |

## 3. Outcomes (2026-12-26 01:15–02:00 JST)

Rig: `measure.py after1` (admin and guest) and `after2` (guest after the chip/price fixes); raw JSON kept beside `before.json` in the session scratchpad and copied to `~/backups/restaurant-order/phase3-after*.json`.

| Case | Result | Measured (before → after) |
|---|---|---|
| CF-01 | PASS | First Home tile top 850 → 172 (EN 390), 186 (JA 390), 169/183 at 1024; setup line 56–64 px, after the tiles |
| CF-02 | PASS | 1440: setup card unchanged above the tiles |
| CF-03 | PASS | Smallest field font 16 px on bill, board and closing at 390/768/1024 (coarse pointer); desktop keeps 13–14 px |
| CF-04 | PASS | "Start billing" top 2035 → 706 (EN 390), 802 (JA 390); 0 return/void forms; 0 "Go to payment" links on the open bill |
| CF-05 | PASS | Paid bill: return form inside the closed "Returns and voids" disclosure, submit `secondary-button danger`; reprint at 730 (was 2846) |
| CF-06 | PASS | Board first content 744 → 429 (EN 390), 790 → 439 (JA 390); filters closed at 390 (52 px row), open at ≥768. "Reprint all" not measurable (no failed jobs today on the stub) |
| CF-07 | PASS | Counter bar 162 → 69 px at 390 and 768; a menu tile visible above it; slip opens as a sheet from the count button; no overflow |
| CF-08 | PASS | `.admin-user` 10×44 → 44×44 at 390 |
| CF-09 | PASS | Top bar 88–91 → 56 (390), 53 (768/1024/1440) |
| CF-10 | PASS | Unit test `print_error_classes`; the row shows the catalogue sentence, raw text under "Details" |
| CF-11 | PASS | "About this page" closed on 11 screens; closing and cash keep their intro (business date; D19) |
| CF-12 | PASS | Screens at 390 EN: closing 5.03 → 4.09; analytics 4.70 → 4.07 (JA, after the two-line recent-orders rows); bill 2.53 → 1.43; billing 2.06 → 1.74; no figure wraps |
| CF-13 | PASS | Sheet add button in view without scrolling at 375/390, EN and JA, takeout and dine-in |
| CF-14 | PASS | Back closes the sheet; the page marker survives |
| CF-15 | PASS | 25 Tabs stay inside the open sheet |
| CF-16 | PASS | Logo 398 KB → 6.2 KB (WebP); takeout image bytes at 390 2.11 MB → 0.39 MB (320 px variants, 43 backfilled) |
| CF-17 | PASS | Fixed chrome at 390: takeout 35 % → 23 %, dine-in 45 % → 23 %; first card takeout 463 → 322, dine-in 587 → 311 (after the 12 px top spacing) |
| CF-18 | PASS | One tax line per card; add labels unique per dish (43 of 43 takeout, 48 dine-in) |
| CF-19 | PASS | EN "10% items"; ￥ on homepage and sheet; homepage Popular filters sold-out items in SQL |
| CF-20 | PASS | check.sh ALL CHECKS PASSED (178 app tests); 15 suites standalone, 0 failed (billing 68, register 43, reconcile 24, tamper 107, printing 66, counter_entry 34, dashboard 61, dine_in 83, takeout 44, options 21, i18n 24, reskin 45, ux_wave2 45, ux_wave3 18, kitchen 40); detector anti-patterns 22 → 18 on the changed files, the two new ones fixed; tables page overflow at 390 (pre-existing, regen panel 406 px) fixed |

Notes:
- First run: billing SF-07 failed (hiding the empty refunds block also hid the "correct an open bill" hint); fixed with a one-line hint for open bills without payments.
- kitchen SF-27 failed at 01:36 JST: the test expected a cooking takeout order on the service view (it lists takeout only when ready) and read the leftovers strip with a greedy match. The test was fixed (order advanced to ready; strip bounded by the first column). The app was right: the order sat in today's Cooking column. Before tonight this case only ran outside the 23:xx skip, so it never ran in the after-midnight window.
- ux_wave2 UW2-33 failed for want of a quiet branch once cleanup retired fixture branches; the test now makes its own stamped branch.
- test_billing.sh used `serve` before defining it (from HEAD); the definition moved up.
- Cleanup: 43 items, 8 categories (CLAUDE.md says 9; the 2026-12-25 17:20 backup also has 8, so this is not from tonight), 18 tables, shop "Timmur", 6 active staff, 1 active branch, lang ja.
