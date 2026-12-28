# Workbook — Table access (KR-1 fix: the visit ends at payment)

| | |
|---|---|
| **Purpose** | Stop a billed-out guest's phone from ordering on the next party's bill through the table's permanent QR link, without rotating printed codes, without raising the guest bar, and with **no staff step** |
| **Opened** | 2026-12-12 |
| **Decision** | Spec §15.4 (KR-1 decision). **Approved by the owner 2026-12-12**, TQ-1…TQ-4 as recommended (§1.1). Not yet built; built after Wave 5 |
| **Owner requirements** | 2026-12-12: everyone at the table scans and orders at once; no staff step at all (no seating tap, no approvals, no codes). An earlier draft (staff Seat, join window, invites) was dropped |
| **Risk it fixes** | Spec §15 KR-1 (UQ5-11). The residual risk (a link on a device the server has not seen at that table today) is stated in §15.4 |
| **Money** | No money or tax rule changes. Refused actions never reach the order transaction; nothing already placed changes |
| **Security** | A2 unchanged: table tokens stay random, permanent and stored as SHA-256 hashes only. The fix is a per-visit phone right in the session layer |
| **Data** | One migration (§3). A `pg_dump` with a scratch restore first |
| **Spec / pages** | Spec §5.2 step 1, §6.1, §15.4, §17 · `customer-dine-in.md` C-03, C-04c, C-05/C-08 · `staff-billing.md` S-11, S-12 · `staff-orders.md` S-05 · `staff-counter.md` S-08 (all marked 🔒) |

---

## 1. Owner questions

| ID | Question | Options | Recommendation |
|---|---|---|---|
| TQ-1 | How long does a billed-out phone stay **blocked at that table**? | (a) The rest of the business date. (b) Only while the next party's visit is open. (c) Always (a long-lived cookie) | (a): it covers the guest walking home with the link; a guest returning another day is a new visit. (b) would let the phone open a visit at the empty table; (c) blocks real regulars on their next visit. **Replaced 2026-12-28, see §1.1** |
| TQ-2 | When does a joining phone show as **"New phone"** on the tile? | (a) Joining more than 15 minutes after the visit opened. (b) Never; Phone n labels only | (a): a notice only, it blocks nothing, and it is the one hint a stranger leaves |
| TQ-3 | Where does **"Phone n"** show? | (a) The board, the bill (S-12) and the guests' own orders page; not the kitchen slip. (b) Also on the slip | (a): the label matters when sorting out a bill, not when cooking |
| TQ-4 | **Going live** with visits already open | (a) A phone bound to an open visit before the deploy gets its phone row on its next request (no break for seated guests). (b) Deploy before opening only | (a): a few lines of code, no disruption whenever it ships |

### 1.1 Answers

Owner, 2026-12-12: "go ahead with all the recommended".

| ID | Answer |
|---|---|
| TQ-1 | Answered (a) on 2026-12-12; **replaced by the owner 2026-12-28:** a guest may order again the same day after paying, by starting a new visit (TA-13…TA-16, close to option (b)). The owner was told first that a saved link cannot be told from a fresh scan, so a guest who has left can open a visit at an empty table and order |
| TQ-2 | (a) "New phone" after 15 minutes, a notice only |
| TQ-3 | (a) "Phone n" on the board, S-12 and C-08; not the kitchen slip |
| TQ-4 | (a) phones bound to an open visit at go-live get their phone row on their next request |

---

## 2. How it fits together

| Stage | Server state | Guest sees | Staff see |
|---|---|---|---|
| Free table, first scan | Session opened (as today); Phone 1 | Menu | Occupied tile, "1 phone" |
| Others scan | Phone 2, 3… (any time during the visit) | Menu, shared cart | "{n} phones"; "New phone · 19:40" after 15 min (TQ-2) |
| Ordering | Each round stores its phone | "Phone n" on C-08 | "Phone n" on the board and S-12 |
| Bill requested | Existing freeze (M6) | Frozen banner | As today |
| Bill closed | Session closed; every phone right ends; each phone keeps "visit to Table 5 ended, date D" | That phone's open pages: C-04c, until it scans again | Free tile |
| Next party scans | New session, new Phone 1… | Menu | As above |
| Billed-out phone reopens the link, table free (since 2026-12-28) | New session, new bill; the phone row's `returned_from` names the paid visit | Menu | As a first scan |
| Billed-out phone reopens the link, another party ordering | Nothing opened or joined; `join_refused` recorded | C-04c | "Blocked attempt · 19:05" on the tile and board |

---

## 3. Data changes (one migration)

| Change | Detail |
|---|---|
| `table_session_phones` (new) | `id`, `table_session_id` (FK, cascade), `phone_no INT` (1, 2, 3… per session; unique with the session), `joined_at`, `removed_at`, `removed_by` |
| `table_access_events` (new, append-only) | `id`, `branch_id`, `table_id`, `table_session_id` (nullable), `kind CHECK IN ('join_refused','add_refused','order_refused','action_refused')`, `created_at`. Feeds "Blocked attempt" (TA-5) |
| `orders` | `phone_id BIGINT REFERENCES table_session_phones (id)`: the phone that placed the round; null for counter entry and takeout |
| Grants | The app role gets SELECT/INSERT/UPDATE on `table_session_phones`; INSERT/SELECT only on `table_access_events` |

No change to `dining_tables` or the token hashes.

## 4. Session-state changes

| Item | Today | After |
|---|---|---|
| `/t/{token}` | Binds the phone to the live session, opening one when none is open | Before binding: if this phone's customer session holds "visit to this table ended" for today's business date → C-04c, `join_refused` event, nothing opened or joined. Otherwise as today, plus a phone row (Phone n) for this phone and visit |
| Customer session keys | `table_session_id`, `table_token_hash` | Plus `table_phone_id` (the right) and `ended_visits` (a short list of `(table_id, business_date)`; entries from earlier dates are dropped when read) |
| Close | The session closes on payment, void or rollover | Same. The phones' rights end with it (the check reads the session state). The "visit ended" note is written to a phone's session the next time that phone makes a request and finds its bound session closed, so no cross-session write is needed at close time |
| Rights check | Binding + token fingerprint (RP-06) | One function used by every changing dine-in handler (add, line change, place, reorder, call staff, request bill, pay at register, cart poll): binding + fingerprint + phone row not removed + session open (or frozen, for the read-only bill paths). Failing → C-04c or the closed banner, and an access event. Re-checked **inside** the placement transaction under the session lock, so a removal between tap and commit wins |
| Staff routes (new, optional tools) | — | `POST /admin/table-sessions/{id}/phones/{phone}/remove`, `POST /admin/table-sessions/{id}/phones/reset`. Keys `service` or `billing`; branch guard (404); CSRF; double-submit guard; audited |
| Counter entry | Opens a session when needed | Unchanged; needs no phone right |

**Note on "visit ended" timing.** A phone that closed its bill and never makes another request carries no note in its session yet. That is fine: the note is checked when the phone opens the link. At that point the bound session is closed, so the check writes the note and refuses in the same step. The refusal therefore holds even if the phone's first request after payment is the reopened link.

---

## 5. Expected results (TA-nn)

| ID | Check |
|---|---|
| TA-01 | The first scan at a free table opens the visit as Phone 1; two more phones become Phone 2 and 3 and share one cart (UX-G5 unchanged); no staff action anywhere |
| TA-02 | A phone joining 20 minutes after the visit opened orders normally and shows "New phone · {time}" on the tile (TQ-2) |
| TA-03 | After the bill is paid, a phone of that visit: add, place, reorder, call staff and request bill are refused; nothing prints; an access event is written |
| TA-04 | That phone reopening the link the same business date while the next party's visit is open does not join (C-04c), and the next party's cart and orders are untouched. At the free table it opens a new visit (TA-13; until 2026-12-28 it was refused there too) |
| TA-05 | The same phone on the next business date opens or joins normally |
| TA-06 | A fresh browser context (no cookies) opening the same link joins the current visit: documented residual risk; it shows as Phone n / "New phone" |
| TA-07 | Remove phone 2: Phone 2's next add is refused (C-04c) and the others carry on; Reset phones: every phone must scan again |
| TA-08 | Each phone round shows "Phone n" on the board, S-12 and C-08; counter rounds show "Staff entry" |
| TA-09 | Remove and Reset by an account without `service` or `billing` → 403; for another branch's session → 404; each is audited |
| TA-10 | A refused attempt shows as "Blocked attempt · {time}" on the board and the tile, and clears at the day rollover |
| TA-11 | A visit opened before the day start and paid (or voided) after it: a phone of that visit reopening the link later that business date during the next party's visit gets C-04c and does not join (added 2026-12-28) |
| TA-12 | A visit nobody ordered on, closed by the day rollover, still blocks nothing on the new date (added 2026-12-28) |
| TA-13 | After paying, the old open page stays refused. Scanning again the same day at the free table opens a new visit with its own bill; the paid visit's orders and payments do not change |
| TA-14 | The other paid phones of that party join the visit their own party started again, also after a further bill; a rescan does not add a second row |
| TA-15 | A visit that only returning phones joined, with nothing ordered, in the cart or asked of staff for 15 minutes, closes when another party's phone scans: that party gets a fresh visit, and the returning phone is not in it. With a cart line it stays open |
| TA-16 | A phone staff removed from a visit stays out of that table for the rest of the business date, also after the bill, when the table is free |
| TA-17 | A paid phone scans the free table at the same moment another party's visit opens there: it gets C-04c and is not in that visit. Two phones of one paid party scanning together land in one new visit |
| TA-18 | Party 1 (A and P9) pays; A returns and a stranger B joins; that bill is paid; B starts the next visit. P9 never sat with B and gets C-04c; A did and may join |
| TA-19 | A phone joins table A and, without paying, scans table B. The rest of the A party pays; a new party opens a visit at A. The phone scans A: C-04c, no row and no order in the new party's visit, one event; its visit at B still works. Once A is free it may start a new visit there, as if it had never scanned B |
| TA-20 | A phone that scans B and comes back to A while A's visit is still open keeps its Phone n (no second row). One that staff removed at A stays out of A after scanning B, during the visit and after its bill |

---

## 6. Suite plan

| Suite | Change |
|---|---|
| `test_tamper.sh` | **New probes.** (1) **Stale link**: a phone whose visit was paid reopens the link, (a) at the free table and (b) during the next party's visit, and then posts crafted add, place and reorder requests. All are refused, order and print-job counts are unchanged, and an access event is written. (2) **Uninvited join**: a crafted `table_phone_id` or a session binding copied from another visit or branch (forged form fields, replayed cookies from a removed phone) is refused. A phone of table A acting on table B's session is refused. (3) **Ordering after the bill closes**: every changing dine-in action from a phone of the closed visit is refused and nothing prints. (4) A removed phone's place post racing the removal is refused inside the transaction |
| `test_dine_in.sh` | TA-01…TA-05, TA-07, TA-08 |
| `test_rbac.sh` | TA-09 for every role |
| `test_counter_entry.sh` | Counter entry still opens and orders without a phone right; "Staff entry" label |
| Existing suites that scan a table (18) | No change expected: the scan flow stays the same. Any suite that reuses a cookie jar across a paid bill and the same table on the same day must use a fresh jar. Each such change is listed in §9 |
| `test_i18n.sh` | Every new guest and staff string in both catalogues |

## 7. Browser proof

At 390, 768 and 1440, in EN and JA:
- Three phones join and order.
- The bill is paid.
- One of those phones reopens the link (C-04c), both while the table is free and while a second party is ordering.
- The S-11 tile shows the phone count, "New phone" and "Blocked attempt".
- "Phone n" shows on S-12 and C-08.

## 8. Build order and size

1. Migration and repositories (phones, access events, `orders.phone_id`).
2. The rights check, the `/t/{token}` change, and the "visit ended" note; the C-04c page.
3. Labels and staff notices on S-11, S-12, S-05 and C-08; the Remove and Reset tools.
4. Suites, tamper probes, and the browser proof.

This is about 2–3 days. It touches the same dine-in handlers as Wave 5's G3, so it is built **after Wave 5** lands.

## 9. Outcome record

Built 2026-12-26 as OpenSpec change `kr-1-table-access`. Uncommitted; awaits the owner's review.

### 9.1 What was built

- **Migration `20261114000070_table_access.sql`** (the one migration):
  - `table_session_phones`, written with SELECT/INSERT/UPDATE grants and no DELETE;
  - `table_access_events`, append-only (SELECT/INSERT);
  - `orders.phone_id`.
  - The phones table has one column more than §3: `removal` ('removed' or 'reset'). It lets S-12 and C-04c tell a staff removal from a reset, where a reset phone may scan again.
- **Rights check** (`controllers/customer/access.rs`), on every changing dine-in action: add, line change, place, reorder, call staff, pay at register and request bill.
  - A closed visit, or a removed or foreign phone, gets C-04c (`/visit-ended`).
  - A reset phone is told to scan again.
  - Each refusal writes a `table_access_events` row. Reads (cart badge, orders page) are refused but not logged; the cart poll stops (htmx 286).
  - The place transaction re-proves the phone under the session lock (TM-KR-4).
- **`/t/{token}`**: a phone whose visit to the table was billed on the business date does not join another party's visit, and one staff removed stays out (C-04c, `join_refused`). At a free table the billed-out phone opens a new visit (§10). Every other phone joins as the visit's next Phone n.
- **Orders** carry `phone_id`. Counter entry leaves it empty and is labelled "Staff entry".
- **Labels and notices**:
  - S-11 tiles: "{n} phones", "New phone · time" after 15 min (TQ-2), "Blocked attempt · time".
  - S-12: a "Phones at this table" panel (Remove per phone, Reset phones, both confirm sheets). Each line reads "#id · Phone n ·".
  - S-05 board: "Blocked attempts today" above the cards, plus the phone label on each dine-in card.
  - C-08: "Phone n" / "Staff entry" on each round.
  - All strings come from the EN+JA catalogues: 27 staff strings and 4 guest strings.
- **Staff tools**: `POST /admin/table-sessions/{id}/phones/{n}/remove` and `/phones/reset`.
  - They need `service` or `billing` (otherwise 403). Another branch's session gives 404.
  - Both are audited (`table.phone_remove` with the phone number, `table.phone_reset` with the count).

### 9.2 Clarifications made in the build (spec decision log 2026-12-26)

1. **Which date the ended-visit note carries.** The ended-visit note uses the business date the visit *opened* on, not the date it closed. Without that, a visit that the day rollover closes would keep its own phones out the next morning, which SA-6-03 caught. **Corrected 2026-12-28** (TA-11): the opening date is now used only for an empty visit the rollover closed; a billed or voided visit uses the date it ended on.
2. **Where Remove and Reset live.** They sit on S-12, not in a ⋯ menu on the S-11 tile. The tile is a link that re-renders every 30 s, so a menu on it would close mid-tap. The tile keeps the notices.
3. **The board list groups repeats.** The board's blocked list folds repeats of one kind at one table into one line ("Reopened the table link ×2 · 19:05"; JA "2回"). The browser pass showed six identical lines from one guest. The tile still reads "Blocked attempt · time".
4. **Owner note vs workbook.** The owner's note mentions "seat/join window/invite" and "TQ-1..TQ-6". This workbook has TQ-1..TQ-4, and §1 and spec §15.4 record that the staff Seat step, join window and invites were dropped (2026-12-12). The build follows this workbook: no Seat step, no join window, no invites. The late-join notice is the TQ-2 answer. The mismatch is flagged in the report.

### 9.3 Expected results

| ID | Result | Where |
|---|---|---|
| TA-01 | PASS | dine_in TA-01; browser KB-01 |
| TA-02 | PASS | dine_in TA-02; browser KB-S11 (×6) |
| TA-03 | PASS | dine_in TA-03; tamper TM-KR-1a |
| TA-04 | PASS | dine_in TA-04; tamper TM-KR-1a/1b; browser KB-05/06 |
| TA-05 | PASS | dine_in TA-05 (next business date via the session dates) |
| TA-06 | Documented | Residual risk as stated; a fresh context shows as Phone n / New phone |
| TA-07 | PASS | dine_in TA-07; browser KB-07, KB-S12 (×6) |
| TA-08 | PASS | dine_in TA-08; counter_entry TA-08; browser KB-03, KB-C08 (×6), KB-S05 (×6) |
| TA-09 | PASS | rbac TA-09 for every role: super/owner/admin/cashier/service allowed; kitchen and custom 403; annex manager on a branch-1 session 404; audited |
| TA-10 | PASS | dine_in TA-10: shows on the board and tile, clears at the rollover |
| TA-11 | PASS (2026-12-28) | dine_in TA-11. Before the fix the paid phone opened a new visit at the free table and then rejoined during the next party's |
| TA-12 | PASS (2026-12-28) | dine_in TA-12, with SA-6-03 |

Tamper: TM-KR-1a, 1b, 2 and 4 pass. TM-KR-4 holds the session lock in psql while the removal and the place race; the place is refused.

### 9.4 Gate, suites, browser

- **Gate**: `scripts/check.sh`: ALL CHECKS PASSED.
- **Suites**: all 28 suites, 1,292 checks, 0 failed, each on a throwaway branch with the branch-1 guard clean.
  - KR-touched suites: dine_in 96, rbac 172, tamper 111, counter_entry 35, i18n 25.
  - The others: app_review 15, billing 68, branches 54, cms 29, dashboard 61, kitchen 40, locking 14, menu 40, options 21, printer_settings 21, printing 69, reconcile 31, register 43, reskin 45, square 40, staff 38, stock 29, takeout 45, tax 7, ux_wave2 45, ux_wave3 18, ux_wave4 36, ux_wave5 44.
- **Browser** (`scripts/kr1_browser_proof.py`, Playwright, a throwaway branch): 41/41 checks pass at 390, 768 and 1440 in EN and JA. Thirty screenshots were reviewed by eye.
  - Three phones join and order; the bill is paid.
  - Phone 1 reopens the link at the free table and again during the next party: C-04c both times, and it does not join.
  - A late phone joins; a removed phone is refused.
  - The S-11 tile, the S-12 Phones panel (remove tools ≥ 44 px), the S-05 blocked list and labels, C-08 "Phone n", and C-04c (title, guidance, two exits ≥ 44 px, its own language toggle) all show correctly, with no sideways scroll.
  - Defects found and fixed in the pass:
    - C-04c had no language toggle, and its exits were small text links. It now has the C-05 toggle, a primary "Order takeout" button and a 44 px "Back to top".
    - The board repeated identical blocked lines; they are now grouped (9.2 item 3).

### 9.5 Suite changes caused by KR-1

- `test_dine_in.sh` UW1-05: a phone reopening the link after its visit was billed now expects 303 → `/visit-ended`. Before, it expected a fresh session, which is exactly the behaviour TA-4 removes.
- The dine_in KR section uses its own option-free item ("T1 KR Tea"), because the suite's shared item has a required option group.
- No other scanning suite needed a fresh jar.

## 10. Ordering again the same day (2026-12-28) — outcome

**Owner's rule.** A phone whose visit was paid may open a new visit at the same table on the same business date when the table is free. It still may not join a visit opened by another party, and an empty visit closed by the day rollover still keeps nobody out.

**Before.** On 39b03b6 the paid phone was refused at the free table (its TA-04 and TA-11 asserted that).

| Case | Result | Evidence |
|---|---|---|
| TA-04, TA-11…TA-18 | Pass | `test_dine_in.sh` (104 checks). TA-17 and TA-18 failed on the first build (found in review) and pass since |
| Stale and forged links | Pass | `test_tamper.sh` (TM-KR-1…4) |
| Browser | Pass | Old page → C-04c → scan → new order → new bill, EN and JA; C-04c at 390, 768 and 1440 |

**Second table (TA-19, TA-20).** Reproduced on fe910d1: a phone that scanned table B before its bill at A was paid joined the next party at A and ordered on their bill. The same cause let a phone staff removed at A back in after one scan of B. Fixed by keeping every visit the phone joined, not only the last. No migration. `test_dine_in.sh`: 104 passed, 2 failed (TA-19, TA-20) before; 106 passed after. Browser, on the final build: the second-table journey in EN and JA, with C-04c at 390, 768 and 1440, and the ordering-again journey; `kr1_browser_proof.py` 40/40.

**Beyond the rule's wording** (each can be dropped on its own):

1. **Same party rejoins (TA-14).** The paid visit's other phones may join the visit one of them started again. Without it, only the first phone of a group that stays could order.
2. **An unused returned visit closes (TA-15).** After 15 minutes with nothing ordered, in the cart or asked of staff, it makes way when another phone scans. Without it, a guest who opened the saved link at home would be Phone 1 on the next party's bill.
3. **Migration 74**, `table_session_phones.returned_from`, which both of these need. It adds one nullable column and changes no existing row.
4. **Removed phones (TA-16).** A phone staff removed stays out of the table for the rest of the date, as it did before; the new rule would otherwise have let it back in once the bill was paid.

**Limits of the extras.** The server cannot tell a returning group reading the menu from a guest who left. If a returning group adds nothing for 15 minutes and then a friend's new phone scans, the group's old visit closes and only the friend's phone may order; the others see C-04c until staff enter their order or they use the friend's phone. Likewise (TA-18), a phone that sat out a returned visit which a new phone joined needs staff at the visit after it.

**Residual risk.** A saved link cannot be told from a fresh scan. A guest who has left can open a visit at an empty table and order; and a newcomer who scans within the 15 minutes, or after that phone put something in the cart, shares its visit.
