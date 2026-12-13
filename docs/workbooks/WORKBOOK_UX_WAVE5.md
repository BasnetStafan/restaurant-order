# Workbook — UX Wave 5 (needs approval)

| | |
|---|---|
| **Purpose** | Build the six Wave 5 items of `docs/UX_IMPROVEMENT_PROPOSAL.md` (§11, "Needs approval"): UX-G10, C4, G3, G9, G2, M7. Each is now written into the spec and the page specs |
| **Opened** | 2026-12-12 |
| **Baseline** | HEAD `7df3ee6` (UX Wave 3 built, testing pending). Wave 5 is built **after Wave 4**; the code cross-check (§3) is repeated on Wave 4's final commit before the build starts. **Changed 2026-12-12 (owner): Wave 5 is built and committed first**, on top of the print cluster (`5a238c5`); Wave 4 starts after Wave 5's commit and builds on it |
| **Approval** | The WHAT of every item was approved by the owner on 2026-12-06 (proposal §13): G10 = Q5, C4 = Q6, G3 = Q3, G9 = Q4, G2 = Q2, M7 = Q7. Spec §17 entry 2026-12-12. The settled decisions are written as rules (§1.2) and are not re-asked. The HOW questions in §1 are answered before the build |
| **Build order** | G10 → C4 → G3 → G9 → G2 → M7 |
| **Specs** | `RESTAURANT_ORDER_SPEC.md` L4, §2.3, §5.1, §5.2, §5.3, §7.3, §7.5, §7.7, §7.9, §7.10, §9, §13 · `docs/pages/README.md` §1.7 · `customer-dine-in.md` (chrome, C-05, C-06) · `customer-takeout.md` (chrome, C-10, C-11, C-13, C-14) · `staff-billing.md` S-12 · `staff-orders.md` S-05, S-06, S-07 · `staff-menu.md` S-19, S-24 · `staff-tables.md` S-25, S-26 · `staff-settings.md` |
| **Money** | **No Wave 5 item changes a money or tax rule.** C4 is a display aid: no column, no form field and no server path; the server sees ordinary payments (spec §8.4, DV-20). If a build step seems to need a money change, it stops and goes to the owner |
| **Permissions** | M7 is owner-only. How that is enforced under spec A3 ("a role is never a second check") is UQ5-9; under (a) it adds a permission key, which is a permission rule and is presented with the 💴 care (owner sees the exact key, presets and refusal) |
| **Data** | Migrations for G3 (call reasons) and G2 (item tags; the order-line snapshot if UQ5-2 is (a)); a permission backfill if UQ5-9 is (a). Full `pg_dump` and a scratch restore first (§4) |
| **Status** | Owner answered UQ5-1…UQ5-11 on 2026-12-12, all as recommended (§1.3), and asked for the build. Spec updated (§17, §7.1 `qr_reset`, §15 KR-1) |

---

## Contents

1. [Owner questions and settled rules](#1-owner-questions-and-settled-rules)
2. [How this workbook runs](#2-how-this-workbook-runs)
3. [Cross-check against the code](#3-cross-check-against-the-code)
4. [Pre-flight (every item)](#4-pre-flight-every-item)
5. [UX-G10 Guest language by browser](#5-ux-g10-guest-language-by-browser)
6. [UX-C4 Split evenly](#6-ux-c4-split-evenly)
7. [UX-G3 Call staff with a reason](#7-ux-g3-call-staff-with-a-reason)
8. [UX-G9 Typical takeout wait](#8-ux-g9-typical-takeout-wait)
9. [UX-G2 Allergen and dietary tags](#9-ux-g2-allergen-and-dietary-tags)
10. [UX-M7 Regenerate and print all QR](#10-ux-m7-regenerate-and-print-all-qr)
11. [Task measures (proposal §12)](#11-task-measures-proposal-12)
12. [Suite plan](#12-suite-plan)
13. [Browser proof](#13-browser-proof)
14. [Found during the spec work](#14-found-during-the-spec-work)
15. [Outcome record](#15-outcome-record)

---

## 1. Owner questions and settled rules

### 1.1 Owner questions

Each question has options and a recommendation. The specs
are written to the recommendation and marked "pending
UQ5-n"; a different answer is a small doc edit before the
build.

| ID | Item | Question | Options | Recommendation |
|---|---|---|---|---|
| UQ5-1 | G9 | When is the takeout wait shown, and which figure? | (a) Shown once **≥ 10 takeout orders** were completed (placed → Ready) at the branch in the last 7 days; the **median** prep time, **rounded to the nearest 5 min**, never below 5. All takeout orders count, counter-entered and drink-only ones included (the guest waits for the whole order). (b) Another threshold or statistic (for example the 75th percentile, which promises less often) | (a): ten orders is about two quiet days; the median is not pulled by an order forgotten on the pass; 5-minute steps read as "about" and stop the figure flickering |
| UQ5-2 | G2 | Do allergen flags also print on the **kitchen slip**? | (a) **Yes, on the slip.** Under each kitchen line whose item has allergen tags, a boxed warning row in English: a rule of `*`, then bold `ALLERGENS: EGG, WHEAT`, then a rule of `*`, built with the commands both printer channels already use (no new printer command). Read from a snapshot taken at placement (spec M3), so a reprint matches the original. Vegetarian and spicy are not printed. (b) As (a), **and** the same boxed ⚠ row on the KDS card (S-06), in the K2 note style. (c) No; the guest note line stays the only allergy signal | (b): the kitchen needs them more than the guest does, and the screen and the paper should say the same thing. If the owner prefers the KDS unchanged, (a) |
| UQ5-3 | G10 | How long is the guest's **toggle choice remembered**? Today it lives in the phone session, which ends after **12 hours** without use (`customer_session_ttl`); after that the phone's language decides again | (a) A separate **preference cookie** `guest_lang` holding only `en` or `ja`, kept for **1 year**, readable by the server only (`HttpOnly`, `SameSite=Lax`). It identifies nobody and carries no session. (b) The phone session only, as today (12 h of inactivity) | (a): "remembered" should survive tomorrow's lunch; a guest who chose Japanese on an English phone should not have to choose again |
| UQ5-4 | C4 | What happens to the split **after a part is paid**? | (a) The device remembers N for this bill (browser storage, per session id; nothing sent to the server). Paid parts show ✓; each next part is `floor(remaining ÷ parts left)`, the last the remaining balance. If guests pay exactly as shown this gives the same amounts as the first split; if one pays a different amount the rest re-spreads. Cleared when the bill closes or on "Cancel split". (b) The helper resets after each payment; staff choose N again | (a): a table of four paying one by one is the normal case, and (a) keeps the parts right even when someone pays a round number |
| UQ5-5 | G3 | A guest picks a **second reason while a call is open** (today a second tap creates nothing: one open call per table session) | (a) The new reason is **added to the open call** (stored as a set); the call keeps its first time; staff see both reasons and the screen alerts as for a new call. The guest's sheet shows reasons already sent as ticked. (b) The open call keeps its first reason; the sheet says "Staff has been called" and sends nothing | (a): "Water" then "Question" are two needs; dropping the second makes the guest wave anyway |
| UQ5-6 | G2 | How is an item whose allergens were **never entered** treated? Today no item has tags; with "no tags = none", every existing item would look allergen-free and pass every "No wheat" filter | (a) Items carry an **"allergens checked"** state, set when staff tick "I have checked this item's allergens" on the item form (and saved with the tags). Until then the guest sees "Allergens: ask staff" in place of icons, and **any allergen filter hides the item** (fails safe). A checked item with no allergen ticks shows "None of the 8 listed allergens" with the note. (b) No tags means none | (a), strongly: (b) turns a missing entry into a false safety claim. The showcase's 43 items start unchecked |
| UQ5-7 | G2 | Which **filter chips**, and how do they combine? | (a) **Vegetarian** (show only vegetarian items) plus one **"No {allergen}"** chip for each allergen that appears on at least one item of this menu, in the fixed order; chips combine with AND, and with the search. No chip for spicy (its icon is enough). The chip row is hidden when no item has a tag. Chip state is per page view, not remembered. (b) All 10 chips always shown | (a): at 390 a row of ten mostly-useless chips is noise; a chip that can only ever remove nothing is clutter |
| UQ5-8 | G2 | Do tags travel in the **items CSV**, and do **option values** get tags? | (a) The items CSV export and import gain `tags` (codes joined with `;`) and `allergens_checked` (`1` / `0`); an unknown code fails validation with its line; a file without the columns leaves tags unchanged (S24-A3 round trip holds). **Option values carry no tags** in Wave 5 (for example "Add cheese" adds milk): the confirm-with-staff note covers them; recorded as a follow-up. Bulk edit unchanged. (b) No CSV support; tags only on the item form | (a): owners who keep the menu in a spreadsheet would otherwise re-enter 43 items by hand; option tags are a bigger design and can follow |
| UQ5-9 | M7 💴 | "**Owner role only**" — how? Spec A3 says a role is a preset that fills the permissions and is never a second check | (a) A **new permission key** `qr_reset`, held by the **Restaurant Owner and Super Administrator** presets only, not offered as a tick on any other role or on Custom (shown read-only). The action needs `tables` **and** `qr_reset`. A one-off migration adds the key to existing Owner and Super Administrator accounts. (b) Check the account's role is Restaurant Owner, recorded in §17 as the one exception to A3 (Super Administrator excluded) | (a): it keeps A3 intact (one kind of check everywhere) and survives a role rename; Super Administrator already has every key by definition |
| UQ5-10 | M7 | **Which tables**, and what about **open sessions**? (Context, owner 2026-12-12: the QR is printed once and kept; each new party gets a new session from the same code, so this action is for a first setup or replacing every sticker, not daily use) | (a) **Every table of the working branch, active and inactive**, regenerated in one transaction; the sheet prints all of them, natural order. Allowed while guests are seated: the warning shows how many tables have an open session, and their phones must scan the new code (their bills and carts are untouched; staff can still bill them). (b) Active tables only, and refused while any table has an open session | (a): "all" should mean every sticker in the shop, so a table reactivated later already has a working printed code; refusing on a forgotten open session would block a new setup for no money reason |
| UQ5-11 | M7 (found) | With a **permanent** QR, the table link stays in every past guest's browser history. A former guest who reopens it later, from anywhere on the shop's network or the internet if the server is reachable, joins whichever party is seated at that table and can add orders to their cart and bill. Nothing is paid by phone (M7), so no money is at risk, but there could be fake orders and a confused bill. This is true today and is not caused by Wave 5. The proposal is not to change it in Wave 5 | (a) **Record it as a known risk** (spec §15, low priority) and keep today's behaviour. Staff already see every order and placement still needs the live session. Decide on a fix separately. (b) Plan a fix after Wave 5, for example a phone joins a new session only after staff mark the table seated, or a short code on the table card that changes with each session. (c) Fix it inside Wave 5 | (a) now, with (b) as a proposal for later. How far the risk reaches depends on whether the server is reachable from outside the shop LAN (spec §2.5); if only shop Wi-Fi reaches it, a past guest has to be back in the shop. A real fix changes how guests start ordering and needs its own design |

### 1.2 Settled rules (approved 2026-12-06; not questions)

| Item | Rule (as written in the spec) |
|---|---|
| G10 | Guest language follows the browser on the first visit (spec L4; README §1.7 G-L1…G-L5): first preferred language `ja` → Japanese, any other → English, none → Japanese. The manual toggle wins and is remembered. Staff side untouched |
| C4 | Split evenly is a display aid only: ÷N, the last part absorbs the remainder yen; each part is recorded as a normal payment under the existing split-payment rules. No money-rule change |
| G3 | Call reasons are the fixed list Water · Cutlery · Question · Other; the reason is stored on the call and shown on the service view and the board. No free text |
| G9 | The wait is worded "usually about N min", computed from the last 7 days' completed takeout prep times, and hidden until enough history exists |
| G2 | The fixed tag set: the 8 allergens (egg, milk, wheat, buckwheat, peanut, shrimp, crab, walnut) plus vegetarian and spicy. Guest cards show icons, a filter chip row and a legend; every surface carries the "please confirm with staff" note. Bilingual labels via the catalogues, never hard-coded |
| M7 | Regenerate-and-print-all QR is owner only, behind a typed branch-name confirmation. Stored tokens stay hash-only; the one-time display rule (A2) is not weakened |

**Recorded without a question.** Every new string is drafted
in EN and JA during the build and presented in an EN | JA
table per item (generated from the catalogues) so the owner
can correct wording before the commit. The Japanese follows
`docs/COPY_GUIDE.md`.

### 1.3 Answers

Owner, 2026-12-12: "All answers approved as recommended"; build the wave in the order G10 → C4 → G3 → G9 → G2 → M7. Verification asked for: `check.sh`; the menu, i18n, kitchen, billing, staff and rbac suites plus new Wave 5 coverage (unchecked-item filter, call-reason append, split re-spread after a round-number part, `qr_reset` refusal for non-holders); browser proof EN + JA at 390 / 768 / 1440; **one real print on the Star** showing the boxed ALLERGENS row. No commit, no push.


| ID | Answer | Lands in |
|---|---|---|
| UQ5-1 | (a) ≥ 10 completed in 7 days, median, nearest 5 min, floor 5, drink-only orders count | §8 |
| UQ5-2 | (b) boxed ALLERGENS row on the slip from the placement snapshot, and the same boxed row on the KDS | §9, spec §9 |
| UQ5-3 | (a) 1-year `guest_lang` cookie, `en`/`ja` only | §5 |
| UQ5-4 | (a) N remembered per bill on the device; next part = remaining ÷ parts left | §6 |
| UQ5-5 | (a) appended to the open call; staff alerted again | §7 |
| UQ5-6 | (a) `allergens_checked` tick; unchecked → "ask staff", hidden by every allergen filter; showcase starts unchecked | §9 |
| UQ5-7 | (a) Vegetarian + "No X" for allergens present; AND; no spicy chip | §9 |
| UQ5-8 | (a) CSV `tags` + `allergens_checked`; no option tags this wave | §9 |
| UQ5-9 | (a) new key `qr_reset`, Owner and Super Administrator presets only. Permission-rule change: money-change care, RBAC coverage of holder and non-holder paths required | §10, spec §7.1 |
| UQ5-10 | (a) every table, active and inactive; allowed with guests seated; warning shows the seated count | §10 |
| UQ5-11 | (a) known risk in spec §15 (KR-1); no fix this wave | spec §15 (if (a)) |

---

## 2. How this workbook runs

| Step | Rule |
|---|---|
| 1 | The owner answers §1.1. The specs are adjusted where an answer differs from the recommendation, and §1.3 is filled in |
| 2 | ~~Wave 4 is complete and committed first.~~ Changed 2026-12-12: Wave 5 lands first; Wave 4 (K5, M5) builds on it and re-reads Wave 5's call reasons and item-form section. §3 was re-read against `5a238c5` (print cluster: option names in English on the slip and KDS) |
| 3 | Items are built in the order G10 → C4 → G3 → G9 → G2 → M7. Each item is built, has its suite checks added, passes every suite, gets its browser proof (EN + JA at 390 / 768 / 1440) and a self-review of the final diff, and is presented with its EN \| JA string table. Commit only after the owner's approval; never push |
| 4 | Each check has an ID (UW5-nn). Its outcome is recorded in §15 with the evidence (suite line, screenshot or measure), stating which checks were tested and how |
| 5 | A failure found in the browser proof is fixed in the same item and recorded in §15 |

---

## 3. Cross-check against the code

State at `7df3ee6`, read 2026-12-12. Repeated on Wave 4's
final commit before the build.

| Item | Today | Wave 5 work |
|---|---|---|
| G10 | The guest language is `SESSION_LANG` in the customer session (`customer_session` cookie, Postgres session store, 12 h inactivity expiry). `is_en()` returns false when it is unset, so every first visit is Japanese. Toggles: `set_lang` in `controllers/customer/dine_in.rs` and `takeout.rs`. Nothing reads `Accept-Language`. Layouts set `<html lang>` from `en` | One resolver used by every guest handler: remembered choice (UQ5-3) → `Accept-Language` → Japanese. The toggles also write the preference cookie under UQ5-3 (a). `Vary: Accept-Language` on guest pages |
| C4 | The S-12 payment panel (UX-C1) with "Pay part of the bill" (DV-20 amount field). The server validates method, amount ≤ remaining and the cash tender | Client-side helper on the panel only; it fills the existing amount field. No server change |
| G3 | `staff_calls` (migration 9): id, table session, created, resolved. `open_call` inserts only when none is open. `POST /call-staff` takes no form fields. `list_open` returns table label and time. Calls show on S-05 and S-07; the dashboard counts them; the rollover expires them | Migration: reasons on the call. The call block becomes the reason sheet; the handler validates the code; `list_open` returns the reasons; S-05 and S-07 render them from the staff catalogue. Wave 4 K5's per-table card also shows them |
| G9 | `order_status_events` (migration 41) records every status move with its time and branch; placement time is on the order. Takeout done (C-13) and status (C-14) pages exist | A per-branch query over the last 7 days (placement → first Ready, kind takeout, not cancelled or voided), cached 5 min; the wait line on C-13 and C-14 |
| G2 | No tag data anywhere. Allergies reach the kitchen only as the guest's free-text note ("Note (allergies, etc.)"), printed as a plain `  Note: …` line (`escpos.rs` `render_kitchen_ticket`) and boxed on the KDS (K2). The ticket builders offer bold, double size and alignment | Migration: tags and the checked state on items (and the line snapshot under UQ5-2 (a)/(b)); item form section; guest icons, chips, legend and note; CSV columns (UQ5-8); the slip row (UQ5-2) |
| M7 | Single-table regenerate stores one readable URL in the staff session's one-time slot (`set_flash_table_url` / `peek` / `take` in `controllers/staff/mod.rs`) until the sheet is opened; QR rendered server-side as SVG. Permissions are a `TEXT[]` on the staff row with no database check; roles are presets (spec A3) | A one-time slot holding every table's URL; the all-tables sheet; the owner-only action (UQ5-9) with the typed confirmation; audit `tables.regenerate_all` |

---

## 4. Pre-flight (every item)

| Step | Detail |
|---|---|
| 1 | `git status`: only this wave's files changed; the untracked `.claude/` folder and `docs/CODE_REVIEW.md` (another session's) are not staged |
| 2 | `. ~/.cargo/env`, `scripts/check.sh` green on the baseline (the known cargo-audit advisories excepted, as recorded) |
| 3 | Before G3's and G2's migrations (and M7's under UQ5-9 (a)): a full `pg_dump` of `restaurant_order` to `~/backups/restaurant-order/`, proven by a scratch restore. Migration numbers follow the last one in the tree: 56 (call reasons), 57 (tags and the line snapshot), 58 (`qr_reset` backfill); 55 is the print cluster's. Then `touch app/src/lib.rs` |
| 4 | Restart only with `scripts/lib.sh` `restart_app`, output to a file with `< /dev/null`; poll healthz. Never a broad kill; :3000 and :3100 untouched |
| 5 | Log in once per suite through the lib helpers (cookie jar); never hand-probe login |
| 6 | After the battery: `scripts/cleanup_fixtures.sh`, then confirm branch 1 still has 43 items, 9 categories, 18 tables and shop name TIMuRu. M7's suite runs on a **suite-created branch**, never branch 1, so the showcase tables keep their tokens. Run the printing suite only after a cleanup |

---

## 5. UX-G10 Guest language by browser

| ID | Check |
|---|---|
| UW5-01 | A new phone (no cookies) with `Accept-Language: en-US,en;q=0.9` opening `/t/{token}` lands on an English menu; `<html lang="en">` |
| UW5-02 | `ja-JP,ja;q=0.9,en;q=0.8` → Japanese; no header → Japanese; `zh-CN,ja;q=0.8` → English (first preference decides); `en;q=0.5, ja;q=0.9` → Japanese (q order, not header order); a malformed header → Japanese, no error |
| UW5-03 | The same detection on `/takeout`, `/takeout/b/{code}`, `/` and `/info/{slug}` |
| UW5-04 | Toggle to JA on an EN phone → every later guest page is JA, dine-in, takeout and info, even though the header still says English |
| UW5-05 | The remembered choice survives as UQ5-3 decides: (a) a new phone session (old session cookie deleted, preference cookie kept) still shows the chosen language; the preference cookie holds only `en`/`ja`, is `HttpOnly` and `SameSite=Lax`. (b) it lasts as long as the session |
| UW5-06 | Before any toggle, changing the header between requests changes the language (detection is not stored) |
| UW5-07 | Guest pages answer with `Vary: Accept-Language` |
| UW5-08 | Staff pages ignore the header: an EN staff account stays EN with `Accept-Language: ja`, a JA account stays JA with `en`; the KDS stays English |
| UW5-09 | A crafted preference cookie value (`fr`, a long string) is ignored and treated as absent |

---

## 6. UX-C4 Split evenly

| ID | Check |
|---|---|
| UW5-10 | ¥1,000 ÷ 3 → parts ¥333, ¥333, ¥334; ¥2,754 ÷ 4 → ¥688, ¥688, ¥688, ¥690; ¥1,001 ÷ 2 → ¥500, ¥501. Every split sums to the remaining balance (browser unit check over N = 2…20 for 20 balances) |
| UW5-11 | N is limited to 2…20 and to the remaining yen (¥3 offers at most 3); the entry is hidden at a remaining balance of ¥1 |
| UW5-12 | Choosing a part fills the DV-20 amount and To collect; Record payment posts exactly the fields a manual Pay part posts (request bodies compared) |
| UW5-13 | Three parts paid cash / card / cash close the bill on the third with one receipt; the drawer kicks on each cash part (DQ-4-1); the Day report and closing show the three payments (M5 reconciliation unchanged) |
| UW5-14 | UQ5-4 (a): after part 1 the panel shows part 1 ✓ and part 2 selected; a reload keeps the split; a guest paying ¥500 instead of ¥333 on ¥1,000 ÷ 3 re-spreads the rest to ¥250 + ¥250; the stored split clears when the bill closes. (b): the helper resets after each payment |
| UW5-15 | Without JavaScript the helper is absent and Pay part works as before |
| UW5-16 | A crafted amount above the remaining is refused exactly as before (tamper suite unchanged) |

---

## 7. UX-G3 Call staff with a reason

| ID | Check |
|---|---|
| UW5-17 | Call staff opens the sheet with four reasons in fixed order; Esc and Cancel close it; focus returns to the button |
| UW5-18 | Each reason creates an open call storing its code; S-05 and S-07 show it in the staff member's language (EN account "Water", JA account 「お水」), with an icon and the word (never colour alone) |
| UW5-19 | `reason=beer` → 400, no call; a post with no reason (old page) → stored as `other` |
| UW5-20 | UQ5-5 (a): Water then Question while open → one call with both reasons, first time kept; the guest sheet shows Water ticked; the service view alerts again with sound on. (b): the second tap creates and changes nothing |
| UW5-21 | A call stored before the migration shows "Call" / 「呼び出し」 and resolves normally |
| UW5-22 | Resolve, the day rollover expiry and the dashboard count work as before (dine-in and dashboard suites unchanged) |
| UW5-23 | The Kitchen board preset still hides calls; the Service preset shows them with reasons |
| UW5-24 | Without JavaScript the four reasons are plain buttons and each places the call |

---

## 8. UX-G9 Typical takeout wait

| ID | Check |
|---|---|
| UW5-25 | With 10 takeout orders completed at the branch in the last 7 days whose prep times have a median of 13 min, C-13 and C-14 read "Usually ready in about 15 min" / 「通常 約15分でご用意できます」 (UQ5-1 (a)) |
| UW5-26 | With 9 completed orders, no wait line and no empty gap |
| UW5-27 | Orders older than 7 days, dine-in orders, cancelled and voided orders, and orders not yet Ready are left out; another branch's orders never count |
| UW5-28 | Prep time is placement → **first** move to Ready (an order moved back and forth counts its first Ready) |
| UW5-29 | A median of 2 min shows "about 5 min" (minimum); 22.5 → 25; the value is never a clock time |
| UW5-30 | The line shows while Received or Cooking and disappears at Ready (the G7 card), Picked up and Cancelled |
| UW5-31 | The figure is computed at most once per 5 minutes per branch (query count on 20 rapid status refreshes) |

---

## 9. UX-G2 Allergen and dietary tags

### 9.1 Staff side

| ID | Check |
|---|---|
| UW5-32 | The item form has the Allergens (8) and Dietary (2) ticks with icons, labels from the staff catalogue in EN and JA; saving stores exactly the ticked codes and audits `menu_item.tags` with codes added and removed |
| UW5-33 | A crafted code outside the fixed ten is refused; nothing is saved |
| UW5-34 | UQ5-6 (a): saving allergen ticks needs "I have checked this item's allergens"; an item never checked reads as "ask staff" to guests |
| UW5-35 | UQ5-8 (a): the items CSV export carries `tags` and `allergens_checked`; re-importing unchanged changes nothing (S24-A3); an unknown code fails with its line number; a file without the columns leaves tags unchanged |
| UW5-36 | Changing an item's tags never changes a placed order or a reprint (M3) |

### 9.2 Guest side

| ID | Check |
|---|---|
| UW5-37 | A card tagged wheat, milk and spicy shows three icons with accessible names in the page language; a card with six tags shows four and "+2" |
| UW5-38 | The chip row follows UQ5-7: (a) Vegetarian plus "No X" only for allergens present on the menu; chips combine with AND and with the search; "No items match these filters." with Clear filters; the row is hidden when no item has a tag |
| UW5-39 | UQ5-6 (a): an unchecked item shows "Allergens: ask staff" and is hidden by every allergen chip; a checked item with no allergen ticks shows "None of the 8 listed allergens" and is shown by every allergen chip |
| UW5-40 | The legend lists all ten icons with EN and JA labels; it opens by tap and keyboard, closes with Esc |
| UW5-41 | The note is visible without any tap on C-05, C-06, C-10 and C-11 at 390 / 768 / 1440 in EN and JA, and in the legend |
| UW5-42 | Tags show while the bill is frozen (information, not an add control) |
| UW5-43 | No label, the note or the legend text is hard-coded (lint G7 and the catalogue completeness test pass) |

### 9.3 Kitchen (UQ5-2)

| ID | Check |
|---|---|
| UW5-44 | (a)/(b): a kitchen line whose item has egg and wheat prints the boxed row `ALLERGENS: EGG, WHEAT` between `*` rules under the line, at 48 and 32 columns, on the TCP and CloudPRNT stub renderers; vegetarian and spicy are not printed; a line with no allergens prints no row |
| UW5-45 | (a)/(b): the row reads the line's snapshot: removing the tag from the item afterwards and reprinting still prints it |
| UW5-46 | (b): the KDS card shows the same row as a boxed ⚠ "Allergens: Egg, Wheat" in light and dark themes |
| UW5-47 | (c): slip and KDS unchanged (printing and kitchen suites unchanged) |

---

## 10. UX-M7 Regenerate and print all QR

| ID | Check |
|---|---|
| UW5-48 | UQ5-9 (a): only accounts holding `tables` and `qr_reset` see the panel; Owner and Super Administrator presets include `qr_reset`; it is not offered as a tick on other roles or Custom; the migration added it to existing Owner and Super Administrator accounts and to no one else. (b): only the Restaurant Owner role sees the panel |
| UW5-49 | Every other account, including a Branch Manager and an Administrator holding `tables`, gets 403 on a crafted post; the refusal is audited; nothing changes |
| UW5-50 | The typed name must match the branch name exactly (trimmed): "main" for "Main", a full-width variant, or another branch's name → refused, no hash changed. The button is disabled until it matches |
| UW5-51 | On the suite branch (n tables, UQ5-10 (a): active and inactive): after the run every old link → C-04, every new link opens its table, all n hashes changed in one transaction (a forced failure mid-run changes none) |
| UW5-52 | The all-tables sheet has n pages in natural order; a reload or a second visit → S-25 with nothing shown |
| UW5-53 | The database holds only 64-character hex hashes; no readable URL appears in the audit row (count only), the server log or any page after the sheet |
| UW5-54 | Phones bound to a table with an open session are sent to C-04 on their next request; the session, cart and bill are untouched and billable from S-12; the warning showed the open-session count (UQ5-10 (a)) |
| UW5-55 | A double submit regenerates once (form ticket); the button disables in flight |
| UW5-56 | Single-table regenerate and create still behave as S25-A1…A4 |

---

## 11. Task measures (proposal §12)

| Task | Target | How |
|---|---|---|
| First order from QR scan to "Order received" (2 items, 1 option), **English phone** | ≤ 60 s, ≤ 10 taps, **no language toggle needed** | A browser context with `en-US`, from the QR link, stopwatch and tap count, before (today: toggle first) and after |
| Take a split payment for a table of 3 | ≤ 3 taps per part after opening the bill | From the Take payment tile, Split evenly ÷ 3, record three parts |
| Find a vegetarian, wheat-free dish | ≤ 2 taps from the menu | Chips on C-05 at 390 |

---

## 12. Suite plan

| Suite | Change |
|---|---|
| `test_ux_wave5.sh` (new) | UW5-01…09, 12, 13, 14 (server side), 16, 18…23, 25…29, 31, 32…36, 39 (server side), 44, 45, 48…56 |
| `test_dine_in.sh` | Call staff now posts a reason; existing call checks updated to post one (never weakened) |
| `test_billing.sh` | UW5-13 split-parts reconciliation added |
| `test_rbac.sh` | UW5-48, 49 (the new key or role check) |
| `test_tamper.sh` | UW5-16, 19, 33, 50 crafted posts |
| `test_menu.sh` | UW5-35 CSV round trip with tags |
| `test_printing.sh` | UW5-44, 45 (stub renderers only; never the real printer) |
| `test_i18n.sh` | Catalogue completeness for every new key, guest and staff |
| Existing suites | Any assertion broken by a new required field is updated to send it, never weakened; each change is listed in §15 |

---

## 13. Browser proof

Rig: `~/workspace/ux-wave5-2026-12-12/` (from the Wave 3
rig: `~/tools/vp-venv`, `LD_LIBRARY_PATH=~/tools/chromelibs`).
At 390, 768 and 1440, in EN and JA, after each item:

| Item | Screens and checks |
|---|---|
| G10 | Browser contexts with `locale` / `Accept-Language` en-US, ja-JP, zh-CN and none: first QR visit, takeout and info; toggle then reload; UW5-01…06 |
| C4 | S-12 with a ¥1,000 and a ¥2,754 bill: the split row, part buttons, keypad interplay, three recorded parts, the change card; no horizontal scroll at 390 with N = 20 (parts wrap) |
| G3 | The reason sheet on C-05, C-06 and C-08 (keyboard and touch); S-05 and S-07 with reasons on EN and JA accounts; the K5 card if Wave 4 built it |
| G9 | C-13 and C-14 with and without enough history; the Ready card replacing the wait line |
| G2 | C-05 / C-10 icons, chip row and legend; C-06 / C-11 tag list and note; the item form section; the KDS row under UQ5-2 (b) in both themes; screen-reader names on the icons (accessibility tree dump) |
| M7 | The panel at all widths, the typed confirmation enabling the button, the all-tables sheet in print preview (A4, one table per page, controls hidden) |

---

## 14. Found during the spec work

| ID | Finding | Handling |
|---|---|---|
| F1 | "Owner role only" conflicts with spec A3 (a role is a preset, never a second check) | UQ5-9 |
| F2 | With no "entered" state, every untagged item would read as allergen-free and pass every allergen filter | UQ5-6 |
| F3 | The guest language choice lives in the phone session, which expires after 12 h idle; "remembered" would last a meal, not a week | UQ5-3 |
| F4 | Only one call can be open per table session, so a second reason has nowhere to go today | UQ5-5 |
| F5 | The kitchen slip prints a guest note as a plain `  Note:` line; the K2 box exists only on screen. UQ5-2's paper box (rule + bold + rule) could later be applied to notes too | Recorded as a follow-up suggestion; not in Wave 5 unless the owner asks |
| F6 | Takeout orders with only counter lines (drinks) reach Ready without the kitchen and shorten the wait figure slightly | UQ5-1 (a) counts them: the guest waits for the whole order, and the median absorbs it |
| F7 | Option values can carry allergens ("Add cheese") but have no tags | UQ5-8; the note covers them; follow-up |
| F8 | The all-tables one-time slot holds n readable links in the staff session record until the sheet is opened, as the single-table slot holds one today. Not a weakening of A2 (same place, same one-time use), but larger. Recommended at build: the slot is cleared on sign-out, as today, and also when not opened within 30 min | Built with M7; checked in UW5-52/53 |
| F9 | Wave 4 changes two screens Wave 5 touches: UX-K5 groups calls into per-table cards on S-07, and UX-M5 splits the item form into Basics and Advanced | §2 step 2; G3 renders reasons on whichever layout is live; G2's section goes in Basics |
| F11 | The owner's plan (2026-12-12) is one permanent QR per table, with each party getting a new session from it. The build already does this (C-03, §6.1). It makes M7 a rare action, and it means a past guest's browser history keeps a working link to the table | UQ5-10 context; UQ5-11 |
| F10 | Spec §14's suite count table predates the current suites (CLAUDE.md holds the 2026-12-12 counts) | Not changed in this pass; to refresh with the Wave 5 outcome record |

---

## 15. Outcome record

Built 2026-12-12/13 on the main tree over `5a238c5`, in the
order G10 → C4 → G3 → G9 → G2 → M7. Uncommitted, awaiting the
owner's review.

### 15.1 Database

| Step | Result |
|---|---|
| Backup | `~/backups/restaurant-order/restaurant_order-20261212-224550.sql`, proven by a scratch restore (table counts equal) |
| Migration 56 | `staff_calls.reasons TEXT[]`, values checked against the four codes; old rows read as no reason ("Call") |
| Migration 57 | `menu_items.diet_tags TEXT[]` (the ten codes), `menu_items.allergens_checked`, `order_items.allergen_tags` (the placement snapshot, allergens only) |
| Migration 58 | `qr_reset` added to existing Super Administrator and Owner accounts (1 account on the dev data: the super admin) |

### 15.2 Items

| Item | Outcome | Rows |
|---|---|---|
| G10 | Built as UQ5-3 (a): the `guest_lang` cookie (`en`/`ja` only, one year) → the old session choice → the first `Accept-Language` preference → Japanese. `Vary: Accept-Language` on guest pages | UW5-01, 02, 04, 07, 09 suite; 03, 05, 06, 08 by browser and code reading |
| C4 | Built as UQ5-4 (a): parts re-spread over the remaining balance after any recorded part | UW5-10, 14 in a real browser (¥10,000 ÷ 3 → 3,333 / 3,333 / 3,334; a round ¥4,000 part → the rest re-spreads to 3,000 / 3,000) |
| G3 | Built as UQ5-5 (a): one open call per table session, a later reason is appended once; the alert id becomes `c{id}-{n}` so the service view alerts again | UW5-18, 19, 20 suite |
| G9 | Built as UQ5-1 (a): median prep time (placement → first Ready) of the branch's last 7 days of takeout, shown from 10 orders, nearest 5 min (at least 5), cached 5 min per branch | UW5-25…28, 30 suite (three suite branches); 29 unit test |
| G2 | Built as UQ5-6 (a), 7 (a), 8 (a), 2 (b): ten tick boxes plus "I have checked this item's allergens"; guest icons, chips, legend, note; CSV `tags` + `allergens_checked` (19-column files still import, tags unchanged); boxed `ALLERGENS:` row on the slip and the KDS from the snapshot | UW5-32…39, 41, 44, 46 suite; 37…41 browser; 45 by the snapshot test (36) |
| M7 | Built as UQ5-9 (a), 10 (a), 11: preset-only `qr_reset`; panel with the typed branch name; one transaction; one-time all-tables sheet, one table per printed page; slot dropped after 30 min unopened (F8) | UW5-48…53, 55 suite; the 30-minute drop is reviewed code, not exercised by a suite (the session store is encoded) |

### 15.3 Verification

| Check | Result |
|---|---|
| `scripts/check.sh` | lint 0, fmt, clippy, 142 + 8 unit tests, docs all pass. `cargo audit` fails: 5 advisories on unchanged `Cargo.lock` (cookie, serde_json ×3, url), newly published, not Wave 5. Bump proposed, not done |
| `test_ux_wave5.sh` (new) | 44 / 44 |
| Affected suites | menu 40, i18n 24, kitchen 37, billing 57, staff 36, rbac 148 |
| Other suites | dine_in 83, takeout 42, tamper 105, printing 33, counter_entry 31, dashboard 61, register 36, branches 51, reskin 45, stock 29, options 19, cms 23, locking 14, tax 7, reconcile 24, ux_wave2 45, ux_wave3 18 |
| `test_printer_settings.sh` | 20 / 21: PS-04 fails, not from Wave 5 (§15.5 W5-F4). PS-07 failed once from a port clash with another session's scratch instance and passes standalone |
| Browser proof | `~/workspace/ux-wave5-2026-12-12/shots/` (EN, JA × 390, 768, 1440): C-05 menu, chips, filter, legend, call sheet; C-06 item (checked and unchecked); C-10 takeout menu; C-13 done; C-14 wait line; S-05, S-06 KDS, S-07, S-12 split, S-19 item tags, S-25 panel, S-31 locked permission row; S-26 all-tables sheet on screen and in print media. No horizontal overflow at any width |
| Real Star print | Not done: the Star mC-Print3 must be polling CloudPRNT through the tunnel, as for the print cluster's proof. The slip renderer test (`allergen_row_is_boxed_under_the_line`) covers the bytes |

### 15.4 Existing suite changes (never weakened)

| Suite | Change | Why |
|---|---|---|
| `test_kitchen.sh` UW1-25 | Expected alert id `c{id}` → `c{id}-1` | G3: the id carries the reason count so an appended reason alerts again |
| `test_rbac.sh` RB-19 | Super Administrator's set ends with `qr_reset` | M7 preset |
| `test_dashboard.sh` SA-9-01 | The suite's annex branch gets a counter printer row before the reprint check | Print cluster D (`5a238c5`): a station with no printer queues no job, so the reprint made no copy; the same fix `5a238c5` gave `test_tamper.sh` |

### 15.5 Found during the build

| ID | Finding | Handling |
|---|---|---|
| W5-F1 | The bottom sheets (call reasons, legend) sat under the sticky category tabs and the bottom nav | Fixed: raised to the item modal's layer, under toasts |
| W5-F2 | Admin switches stretched to 38 × 48 at ≤ 640 px (the mobile 48 px field floor reached checkboxes); pre-existing, visible on every switch | Fixed: switches keep their 22 px track |
| W5-F3 | Two phones calling at the same moment could both open a call (pre-existing) | Fixed: the call locks the table session row first |
| W5-F4 | A branch with a partial printer settings row inherits the config file's stations, MAC included, so a suite annex row makes the config MAC resolve to that annex (PS-04) | Reported, not changed (print routing is the owner's call) |
| W5-F5 | The KDS card is built in English (print cluster), so its allergen row is English on a JA account too | As designed; UW5-46 reads in English |
| W5-F6 | `test_kitchen.sh` is tracked without its execute bit | Run with `bash`; not changed |
| W5-F7 | Unused code removed: 19 staff and 3 guest catalogue strings, `has_open_call`. Still unused and kept (existing functionality, owner's call): 24 functions in tax, throttle, refund, register and repository modules; `nav_dashboard` (only a test reads it) | List available on request |
| W5-F8 | The order changed: Wave 5 lands before Wave 4 (owner, 2026-12-12) | §2 step 2, Baseline row |
