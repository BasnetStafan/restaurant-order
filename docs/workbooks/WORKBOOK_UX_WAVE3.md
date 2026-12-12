# Workbook — UX Wave 3 (Japanese and accessibility)

| | |
|---|---|
| **Purpose** | Build the five Wave 3 items of `docs/UX_IMPROVEMENT_PROPOSAL.md` (§11): UX-X1, X5, X8, M8, M9. Each is now written into the spec and the page specs |
| **Opened** | 2026-12-12 |
| **Baseline** | HEAD `ea00fcf` (UX Wave 2 complete, committed) |
| **Approval** | Waves 2–4 approved by the owner 2026-12-12 ("complete them"; spec §17). Each wave is written up and its owner questions are answered before it is built |
| **Specs** | `RESTAURANT_ORDER_SPEC.md` L1, §7.12, DV-16 · `docs/pages/README.md` §1.6 · `staff-reports.md` S-31, S-35 · `docs/COPY_GUIDE.md` (new, X8) |
| **Money** | **No Wave 3 item changes a money, tax or permission rule.** M9 compares figures that already exist and shows the result; M8 reads stored audit rows. If a build step seems to need a money change, it stops and goes to the owner |
| **Data** | No migration. M8 reads the append-only audit table as it is; nothing stored is rewritten |
| **Status** | Answered 2026-12-12 (all as recommended, §1.1). Built in one pass; testing at the end per the owner |

---

## Contents

1. [Owner questions](#1-owner-questions)
2. [How this workbook runs](#2-how-this-workbook-runs)
3. [Cross-check against the code](#3-cross-check-against-the-code)
4. [Pre-flight (every batch)](#4-pre-flight-every-batch)
5. [Batch A — the floor and the register in Japanese](#5-batch-a--the-floor-and-the-register-in-japanese)
6. [Batch B — every other staff screen, and the lint](#6-batch-b--every-other-staff-screen-and-the-lint)
7. [Batch C — accessibility, audit and reports](#7-batch-c--accessibility-audit-and-reports)
8. [Task measures (proposal §12)](#8-task-measures-proposal-12)
9. [Suite plan](#9-suite-plan)
10. [Browser proof](#10-browser-proof)
11. [Found during the cross-check](#11-found-during-the-cross-check)
12. [Outcome record](#12-outcome-record)

---

## 1. Owner questions

Each question has options and a recommendation. The specs
are written to the recommendation and marked "pending
UQ3-n"; a different answer is a small doc edit before the
build.

| ID | Item | Question | Options | Recommendation |
|---|---|---|---|---|
| UQ3-1 | X1 | About **1,050 strings** are still English-only: about 880 in 83 staff templates and about 160 messages sent by handlers (§3). In what order? | (a) **By role**, two batches. A: the screens Japanese-only staff use all day (orders board, kitchen, service, order entry, held receipts, billing, register cash, closing) and their messages, and the error pages. B: every other staff screen (menu, tables, content, staff, branches, printers, dashboard, reports, audit, password), then the lint is switched on. (b) One sweep of everything, then the lint | (a): floor staff get Japanese first, each batch is a reviewable size, and the lint only goes on when nothing is left to fail it |
| UQ3-2 | X8 | Approve the **glossary** (`docs/COPY_GUIDE.md` §4)? It settles today's clashes: 無効 means both "Voided" and "Inactive"; カテゴリ and カテゴリー both appear; 提供済 and 提供済み both appear; 商品 is both the Products heading and Items | (a) As drafted: Voided → 取消済み, Cancelled → キャンセル済み, Inactive stays 無効; カテゴリー; 提供済み, 注文済み, 受取済み; the Products heading → 商品管理; opening float → 釣銭準備金. (b) As drafted with the owner's changes to named terms | (a), unless the shop already uses other words at the counter: the glossary should match what staff say |
| UQ3-3 | X1 | Which words may stay in **Latin letters** inside Japanese screens? | (a) The `COPY_GUIDE.md` §5 list: TIMuRu, CloudPRNT, Star mC-Print, TCP, MAC, IP, QR, CSV, PDF, JST, ID, URL, X and Z (closing). (b) Fewer: also write QR, CSV and ID in katakana | (a): these are what is printed on the equipment and in the manuals staff will look things up in |
| UQ3-4 | X5 | Field borders measure **1.38:1** against the surface; WCAG 1.4.11 asks 3:1 for the edge of a text field, select or checkbox. Card and divider borders are not affected | (a) A new token, `--field-border: #A0888A` (a blend of today's border and muted colours: 3.19:1 on the surface, 3.06:1 on the page), used only for field edges; cards and dividers keep `--border`. (b) Leave field borders as they are and record the gap | (a): a field you cannot see is a field you skip; the change stays inside Marigold & Maroon and touches only inputs |
| UQ3-5 | M8 | How readable should the **audit log** be? Today a row shows the action code (`billing.counter_payment`), a target ID and an English detail such as "cash 900 tendered 10000 change 9100" | (a) One sentence per action from a catalogue template (about 85), with the target resolved (table label, order number, item name). For the money and register actions whose detail has a fixed form, the amount, method and reason are read into the sentence; any other detail is shown as stored. The code stays on a second line and in the CSV. Nothing stored changes. (b) As (a), and new entries also store amount and reason in their own columns (a migration on the append-only table) | (a): readable for every past entry, no migration. (b) can follow if (a)'s parsing proves fragile |
| UQ3-6 | M9 | What does "**✓ when the Day report matches the closing**" compare? A closed date's headline figures already **are** the close's certified values (design 5.5/6.2), so they always match | (a) The certified close against a **live recount** of gross sales, refunds, cash and card sales: ✓ "Matches the closing" when equal; ⚠ "Changed after the close" with each differing figure (certified, live, difference) and a link to that date's audit log. The headline keeps the certified value. (b) Only a ✓ "Closed" mark on closed dates, no recount | (a): under the M5 rule a difference is a defect, and (a) is the only version that can show one |
| UQ3-7 | X1 | **CSV exports** (audit, reports): column headers and fixed values (method, kind) in which language? | (a) Follow the account's language, like the screen. (b) Always English, so a spreadsheet or import that reads the columns keeps working whoever exports. (c) Both: an English header row, Japanese values on a Japanese account | (b): a CSV is read by programs as well as people, and today's headers are English. Easy to change later; hard to change once someone imports it |

**Recorded without a question (rule already settled).**
Japanese wording is drafted during the build. Each batch is
presented with a two-column EN | JA table of every string it
adds or changes (generated from the catalogue), so the owner
can correct wording before the commit. Data shown as typed
(menu names, table labels, notes, reasons) is never
translated (README §1.6 T3).

### 1.1 Answers

| ID | Answer | Lands in |
|---|---|---|
| UQ3-1 | (a) by role. Owner 2026-12-12: "I approve all. build all of them at once and do the test at the end": the three batches are built together and tested once, at the end, instead of batch by batch | §5–§7, §9 |
| UQ3-2 | (a) the glossary as drafted (COPY_GUIDE §4) | `staff_text.rs` JA strings, UW3-06 |
| UQ3-3 | (a) the Latin allowlist (COPY_GUIDE §5) | lint G7, UW3-09/10 |
| UQ3-4 | (a) `--field-border: #A0888A` on field edges only | `admin.css`, UW3-16 |
| UQ3-5 | (a) sentences built from the stored rows; fixed-form money details read; no migration | `services/audit_text.rs`, UW3-21–26 |
| UQ3-6 | (a) the certified close compared with a live recount; ✓ or ⚠ with each differing figure and an audit link | `controllers/staff/reports.rs`, UW3-29–31 |
| UQ3-7 | (b) CSV headers stay English | UW3-12 |

---

## 2. How this workbook runs

| Step | Rule |
|---|---|
| 1 | The owner answers §1. The specs are adjusted where an answer differs from the recommendation |
| 2 | Three batches, A → B → C (per UQ3-1). Each batch is built, has its suite checks added, passes every suite, gets its browser proof (EN + JA at 390 / 768 / 1440) and a self-review of the final diff. It is presented **with its EN \| JA string table**. Commit only after the owner's approval; never push |
| 3 | Batch C's audit and report work reads the catalogue from A and B, so it goes last |
| 4 | Each check below has an ID (UW3-nn). Its outcome is recorded in §12 with the evidence (suite line, screenshot, or measure), and the record states which checks were tested and how (the Wave 2 lesson) |
| 5 | A failure found in the browser proof is fixed in the same batch and recorded in §12 |

---

## 3. Cross-check against the code

State at `ea00fcf`, read 2026-12-12.

| Item | Today | Wave 3 work |
|---|---|---|
| X1 templates | 883 Latin-letter strings in 83 staff templates (text nodes and user-facing attributes, outside `{{ }}`). Largest: bill body 60, Day report 47, item form 44, printers form 44, slip 42, orders board 32, register cash 25. Guest templates: 10, mostly skip links and labels | Catalogue every string (EN + JA), following the copy guide. Long Japanese strings checked for overflow at 390 |
| X1 handlers | About 163 English sentences returned by staff handlers: order entry 37, register 21, orders 17, billing 13, others fewer; plus the error pages in `controllers/staff/mod.rs` | Each comes from the catalogue in the account's language |
| X1 lint | `lint_templates.py` has G1–G6 (htmx, confirm and placeholder guards); nothing for hard-coded text | New rule G7 with the §5 allowlist; on for staff and guest templates at the end of Batch B |
| X5 contrast | Measured from the theme tokens: body text, muted, chips, maroon buttons and the dark kitchen theme all pass AA. Marigold is never body text on the light theme (2.0:1 if it were); it is used for fills, borders and on maroon (4.58:1). Field borders 1.38:1 (UQ3-4). Urgent badge as styled 4.91:1 | A browser sweep measuring every visible text element's contrast against its real background on every staff page, light and dark; fixes only where it fails |
| X5 focus | `:focus-visible` rules exist for links and buttons in the admin body (two blocks); fields and the custom selects are not checked | Visible ring on every interactive element, ≥ 2px, 3:1 |
| X5 live regions | Toast host, To collect and the change box already announce (Wave 2). The slip total and the Home badges do not | Add where missing (README §1.6 A4) |
| X8 | No copy guide. Wave 1–2 strings follow unwritten rules (count-neutral English, full-width ￥) | `docs/COPY_GUIDE.md` drafted; glossary pending UQ3-2 |
| M8 | Rows show code, target ID and a free-form English detail. 79 action kinds in the data, about 85 in the code. Filters (person, kind, date, text) already exist; the kind names are English literals | Sentence templates, target resolution, fixed-form detail parsing, fallback for unknown actions |
| M9 | The Day report has a Definition table only in the page spec; on screen there is one long English note for tax. "Orders vs payments" already shows ✓ or the difference | ⓘ per figure from the catalogue; the closing comparison per UQ3-6 |

---

## 4. Pre-flight (every batch)

| Step | Detail |
|---|---|
| 1 | `git status`: only this wave's files changed; the untracked `.claude/` folder is not staged |
| 2 | `. ~/.cargo/env`, `scripts/check.sh` green on the baseline |
| 3 | No migration is planned. If UQ3-5 is answered (b): `scripts/backup_db.sh` first, proven by a scratch restore, then `touch app/src/lib.rs` |
| 4 | Restart only with `scripts/lib.sh` `restart_app`, output to a file with `< /dev/null`; poll healthz. Never a broad kill; :3000 and :3100 are untouched |
| 5 | Log in once per suite through the lib helpers (cookie jar); never hand-probe login |
| 6 | After the battery: `scripts/cleanup_fixtures.sh`, then confirm branch 1 still has 43 items, 9 categories, 18 tables and shop name TIMuRu. Run the printing suite only after a cleanup (queued jobs from other suites print on its test printer) |

---

## 5. Batch A — the floor and the register in Japanese

Screens: S-05 orders board, S-06 kitchen, S-07 service,
S-08 order entry and S-09 item sheet, S-10 held receipts,
S-11/S-12 billing, S-14 register cash, S-13 receipt, S-15
closing; the messages their handlers send; the staff error
pages (S-04).

| ID | Check |
|---|---|
| UW3-01 | With a JA account, none of the Batch A screens shows Latin-letter text outside the §5 allowlist and typed data, at 390, 768 and 1440 (browser scan of visible text, `aria-label`, `title`, `placeholder`) |
| UW3-02 | The same screens in EN are unchanged in meaning (spot list in §10) |
| UW3-03 | Every refusal and notice a Batch A handler sends reads in Japanese for a JA account: one forced case per handler family (order entry, register, orders, billing) |
| UW3-04 | The 404, 403 and 500 pages read in the account's language; a signed-out visitor sees the language chosen on the sign-in page (English until one is chosen) |
| UW3-05 | No Japanese label overflows or truncates at 390 (no horizontal scroll; buttons keep ≥ 44px and wrap rather than clip) |
| UW3-06 | Glossary terms appear exactly as approved (UQ3-2): a scan of the catalogue for the replaced forms finds none |
| UW3-07 | Data stays as typed: an English menu name and an English note stay English on a JA screen |

---

## 6. Batch B — every other staff screen, and the lint

Screens: S-01 sign in, S-02 Home, S-03 change password,
S-16…S-24 categories, items, options, bulk edit and CSV
import, S-25/S-26 tables and QR, S-27…S-29 shop profile,
notices and info pages, S-30 dashboard, S-31…S-35 reports
and audit, S-36…S-40 staff, sessions, branches and
printers; the guest
leftovers (skip links, breadcrumbs, the language toggle's
label).

| ID | Check |
|---|---|
| UW3-08 | With a JA account, none of the Batch B screens shows Latin-letter text outside the allowlist and typed data, at 390, 768 and 1440 |
| UW3-09 | Lint G7 is on in `check.sh`: a probe template with a hard-coded English word fails the lint; the real tree passes |
| UW3-10 | G7 allows `{{ }}` values and the §5 words, and covers `placeholder`, `aria-label`, `title`, `alt`, `data-label`, `data-confirm*` and `hx-confirm` |
| UW3-11 | Guest pages: the skip link, navigation label and breadcrumb label follow the guest's language |
| UW3-12 | CSV exports follow UQ3-7 |
| UW3-13 | The audit kind-of-action filter names come from the catalogue |
| UW3-14 | `test_i18n.sh` and the JA catalogue test (every key has both languages, no empty JA) pass with the new keys |

---

## 7. Batch C — accessibility, audit and reports

### 7.1 UX-X5 Accessibility (after UQ3-4)

| ID | Check |
|---|---|
| UW3-15 | Contrast sweep: on every staff page, light theme and the kitchen dark theme, every visible text element meets 4.5:1 (3:1 if large) against its computed background. Failures listed and fixed |
| UW3-16 | Field edges meet 3:1 (UQ3-4 (a)), cards and dividers unchanged |
| UW3-17 | Keyboard: Tab through Home, the orders board, order entry, a bill and the items list; every stop shows a ring ≥ 2px at 3:1; no stop is invisible or trapped |
| UW3-18 | The slip total and the Home badges are live regions; refusals are `role="alert"` |
| UW3-19 | Every field has a label; every icon-only button has a catalogued `aria-label` (automated scan) |
| UW3-20 | Colour is never the only signal: status chips, failed prints and the short-tender box also carry text |

### 7.2 UX-M8 Readable audit (after UQ3-5)

| ID | Check |
|---|---|
| UW3-21 | A cash payment, a bill discount, a refund return, an order cancel and a register close each read as one sentence with who, what, target and amount, in EN and JA |
| UW3-22 | Every action kind present in the showcase data has a template (no fallback row on the full log) |
| UW3-23 | An unknown action code renders the fallback row without an error |
| UW3-24 | A deleted target (for example a removed item) shows its kind and number instead of a name |
| UW3-25 | The code and target ID remain on the second line and in the CSV; the CSV rows are unchanged apart from UQ3-7 |
| UW3-26 | The page stays fast: the 50-row page renders with a bounded number of queries (targets resolved in one batch per kind) |

### 7.3 UX-M9 Report figures (after UQ3-6)

| ID | Check |
|---|---|
| UW3-27 | Every headline figure on S-31 has an ⓘ; its note matches the Definition table, in EN and JA |
| UW3-28 | The ⓘ opens with tap and with keyboard (Enter), closes with Esc; one note open at a time; `aria-expanded` follows |
| UW3-29 | A closed date with no later change shows ✓ "Matches the closing" / 「精算と一致」 |
| UW3-30 | A suite-only change to a closed date's order shows ⚠ with the figure, the certified and live values and the difference; the headline keeps the certified value; the line links to the audit log for that date |
| UW3-31 | An unclosed date shows no mark |

---

## 8. Task measures (proposal §12)

| Task | Target | How |
|---|---|---|
| A Japanese-only staff member completes their role's main task | No English encountered | Scripted in the browser with a JA account per role: kitchen bumps a ticket; service hands over a ready order and resolves a call; cashier takes a payment from the floor; manager runs a check (X). Every visible string on the path is scanned |

---

## 9. Suite plan

| Suite | Change |
|---|---|
| `test_ux_wave3.sh` (new) | UW3-03, 04, 06, 07, 09, 10, 12, 13, 14, 21–26, 29–31 |
| `test_i18n.sh` | Extended for the handler messages (UW3-03) |
| Existing suites | Any assertion on an English literal that becomes a catalogue string is updated to the catalogue text, never weakened. Each such change is listed in §12 |

---

## 10. Browser proof

Rig: `~/workspace/ux-wave3-2026-12-12/` (from the Wave 2
rig). For each batch, at 390, 768 and 1440, in EN and JA:

| Batch | Screens |
|---|---|
| A | The visible-text scan on each Batch A screen; screenshots of the board, kitchen, order entry with the payment panel, a bill, register cash and closing in JA |
| B | The scan on each Batch B screen; Home, items, the item form, printers, a report and the audit log in JA |
| C | The contrast sweep, the keyboard walk, the audit sentences and the report ⓘ and closing mark |

---

## 11. Found during the cross-check

| ID | Finding | Handling |
|---|---|---|
| F1 | The JA catalogue already has clashing terms: 無効 for both Voided and Inactive; カテゴリ and カテゴリー; 提供済 and 提供済み; 商品 for both the Products heading and Items | UQ3-2 |
| F2 | A closed date's Day report headline already equals the certified close, so a ✓ against the close alone would always show | UQ3-6 |
| F3 | The audit detail is free text in mixed formats ("cash 900 tendered 10000 change 9100", "line yen 99999 -> 800 yen"); only some actions have a fixed form | UQ3-5 (a) parses the fixed forms only |
| F4 | The audit test data (79 action kinds) comes mostly from suites; the showcase alone has fewer kinds. UW3-22 runs on the full log so every kind is exercised | Noted |

---

## 12. Outcome record

Built in one pass at the owner's request (2026-12-12, "build all
of them at once and do the test at the end"); the build is
commit 7df3ee6, the test-phase fixes below follow it.

### 12.1 Results

| Check | Result |
|---|---|
| `scripts/test_ux_wave3.sh` (UW3-03, 04, 06, 07, 09, 10, 12, 13, 21–26, 29–31) | 18 / 18 |
| Browser proof, 390 / 768 / 1440, EN and JA (`~/workspace/ux-wave3-2026-12-12/proof.py`): UW3-01, 05, 08, 11, 15–19, 27, 28 | 26 / 26, no page or console errors |
| `scripts/check.sh` | fmt, clippy, 135 unit tests and the template lint (G7 included) pass; the only failure is the 5 known cargo-audit advisories |
| Suites re-run after the test-phase fixes | i18n 24, rbac 148, staff 36, dashboard 61, register 36, billing 57, printing 33, kitchen 37, reskin 45, ux_wave2 45, menu 40 |

UW3-02 (EN unchanged in meaning) and UW3-20 (colour never the
only signal) were checked by eye on the proof screenshots: status
chips, failed prints and the short-tender box all carry text.

### 12.2 Fixed during the test phase

| Found by | Defect | Fix |
|---|---|---|
| UW3-04 | An unknown `/admin` address answered from the outer router fallback, outside the staff session and language layers, so its 404 was always English | A staff catch-all route inside the staff layers |
| UW3-04 | The staff error page hard-coded `<html lang="en">` | `lang` follows the catalogue locale |
| UW3-04 | The workbook said a signed-out visitor sees Japanese; the code (rightly) uses the language chosen on the sign-in page, English until one is chosen | Expected result reworded |
| UW3-01/08 scan | Permission and role names (account list, account form, the in-shell refusal) came from English constants | Catalogue `perm_*` / `role_*` keys through `StaffText::permission_label` / `role_label` |
| UW3-03 scan | Thirteen permission refusals were hard-coded English literals | One catalogued refusal naming the permission (`msg_no_permission`), plus the orders-board and kitchen/service ones |
| UW3-01 scan | The shared pager read "Page 1 of N" in English everywhere but items and accounts | The pager uses the catalogue |
| UW3-01 scan | The closing page's order count line was a `format!` literal | `register_orders_summary` |
| UW3-01 scan | Category sales named lost lines "Uncategorised" in SQL | A sentinel the views map to `report_uncategorised` (未設定) |
| UW3-01 scan | The print-failed and pending-jobs tables showed raw station and kind codes (counter, receipt, drawer) | `print_target_label` / `print_kind_label` |
| UW3-16 | The X5 field-edge rule (0,4,0) lost to an older `.admin-body .admin-form input:not()×3` rule (0,5,1): form fields kept the 1.38:1 edge | The field rule also points `--line` / `--line-strong` at the field edge on the field itself, so the older rules draw it; hover, focus and error states are untouched |
| UW3-16 | `#A0888A` reaches only 2.81:1 on tinted panels (bill discount form, system category row) | `--field-border` deepened to `#9A8082`: 3.52:1 on the surface, 3.1:1 on tinted panels |
| UW3-15 | White text on the order-entry category tiles measured 2.7–4.2:1 on eight of the twelve colours | Those tile colours run a shade deeper (all ≥ 4.6:1); the tile edges and the category chips (dark text) keep the originals |
| UW3-15 | The coral category chip measured 4.46:1 with its dark text | Chip background a touch lighter (`#D56262`, 4.65:1) |
| UW3-15 | The kitchen's "No orders" text measured 4.39:1 | `#676E7C` (4.66:1) |
| UW3-19 | The orders board's cancel-reason field had a placeholder only | `aria-label` from the catalogue |
| billing B-24 | The bill-requested tile check leaned on a session a previous run left open (failed after every cleanup) | The check makes its own bill-requested table first |

### 12.3 Findings for the owner (not changed)

| ID | Finding |
|---|---|
| W3-F1 | The register suite closes real business days on branch 1 (2026-12-02 … 12-11) and `cleanup_fixtures.sh` then deletes those days' orders while the closes stay; the new closing check now (correctly) shows ⚠ Changed after the close on those dates. Either the suite should close on a fixture branch, or cleanup should remove suite-made closes |
| W3-F2 | The raw printer error (`connect failed: Connection refused (os error 111)`) shows as stored on the board in both languages; it is diagnostic text for support, so it was left as stored |
| W3-F3 | The guest info handlers keep their Japanese strings in `controllers/customer/info.rs` instead of the guest catalogue |
| W3-F4 | The stored reason "Carried forward from …" for a float carried over is English data written by the register service |
| W3-F5 | The dashboard's recent-activity panel still shows audit codes; only the audit log reads in sentences |
| W3-F6 | COPY_GUIDE §5 gained HTTPS, VPS and HTML (printer setup and shop content help); please confirm |
