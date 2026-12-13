# Workbook — Table access (KR-1 fix: the visit ends at payment)

| | |
|---|---|
| **Purpose** | Stop a billed-out guest's phone from ordering again through the table's permanent QR link, without rotating printed codes, without raising the guest bar, and with **no staff step** |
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
| TQ-1 | How long does a billed-out phone stay **blocked at that table**? | (a) The rest of the business date. (b) Only while the next party's visit is open. (c) Always (a long-lived cookie) | (a): it covers the guest walking home with the link; a guest returning another day is a new visit. (b) would let the phone open a visit at the empty table; (c) blocks real regulars on their next visit |
| TQ-2 | When does a joining phone show as **"New phone"** on the tile? | (a) Joining more than 15 minutes after the visit opened. (b) Never; Phone n labels only | (a): a notice only, it blocks nothing, and it is the one hint a stranger leaves |
| TQ-3 | Where does **"Phone n"** show? | (a) The board, the bill (S-12) and the guests' own orders page; not the kitchen slip. (b) Also on the slip | (a): the label matters when sorting out a bill, not when cooking |
| TQ-4 | **Going live** with visits already open | (a) A phone bound to an open visit before the deploy gets its phone row on its next request (no break for seated guests). (b) Deploy before opening only | (a): a few lines of code, no disruption whenever it ships |

### 1.1 Answers

Owner, 2026-12-12: "go ahead with all the recommended".

| ID | Answer |
|---|---|
| TQ-1 | (a) blocked at that table for the rest of the business date |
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
| Bill closed | Session closed; every phone right ends; each phone keeps "visit to Table 5 ended, date D" | That phone: C-04c at that table for the rest of D | Free tile |
| Next party scans | New session, new Phone 1… | Menu | As above |
| Billed-out phone reopens the link | Nothing opened or joined; `join_refused` recorded | C-04c | "Blocked attempt · 19:05" on the tile and board |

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
| TA-04 | That phone reopening the link the same business date: while the table is free, no session is opened (C-04c); while the next party's visit is open, it does not join (C-04c), and the next party's cart and orders are untouched |
| TA-05 | The same phone on the next business date opens or joins normally (TQ-1 (a)) |
| TA-06 | A fresh browser context (no cookies) opening the same link joins the current visit: documented residual risk; it shows as Phone n / "New phone" |
| TA-07 | Remove phone 2: Phone 2's next add is refused (C-04c) and the others carry on; Reset phones: every phone must scan again |
| TA-08 | Each phone round shows "Phone n" on the board, S-12 and C-08; counter rounds show "Staff entry" |
| TA-09 | Remove and Reset by an account without `service` or `billing` → 403; for another branch's session → 404; each is audited |
| TA-10 | A refused attempt shows as "Blocked attempt · {time}" on the board and the tile, and clears at the day rollover |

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

Filled in when built.
