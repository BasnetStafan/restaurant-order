# Design: KR-1 table access

## Data (migration 70)

- `table_session_phones`: `id`, `table_session_id` (FK, cascade), `phone_no INT` (unique with the session), `joined_at`, `removed_at`, `removed_by` (staff FK), `removal` (`'removed'` | `'reset'`). `removal` tells the two staff tools apart. A removed phone is refused for this visit, while a reset phone may scan again and rejoin as a new Phone n.
- `table_access_events` (append-only): `id`, `branch_id`, `table_id`, `table_session_id` (nullable), `kind` in (`join_refused`, `add_refused`, `order_refused`, `action_refused`), `created_at`. Indexed by `(branch_id, created_at)`.
- `orders.phone_id` → `table_session_phones(id)`. NULL for counter entry and takeout.
- Grants: the app role gets SELECT/INSERT/UPDATE on phones and SELECT/INSERT on events, plus sequence usage.

## Session keys

- `table_phone_id`: the phone's row id (its right).
- `ended_visits`: a short list of `(table_id, business date, visit ID)`. Entries from earlier dates are dropped when read.

## The gate (`controllers/customer/mod.rs`)

`table_right(pool, session, attempt) -> Right`:
1. **Binding.** As today: the bound session, its table, the active table and the token fingerprint (RP-06). If any fails, the result is `Unbound`, which keeps today's rescan refusal.
2. **Closed visit.** A closed session writes the ended note (the business date of `closed_at`, by the branch cutoff), records an event for the attempt and returns `Ended` (C-04c).
3. **Phone right.**
   - A missing `table_phone_id` on an unclosed binding is the go-live case (TQ-4). The phone gets its row now.
   - A row of another visit, or one with `removal = 'removed'`, returns `Ended`. One with `removal = 'reset'` returns `Rescan`, the rescan refusal. Both record an event.
4. Otherwise the result is `Allowed(ctx)`, with the phone on the context.

`Attempt::{Add, Order, Action, Poll}` maps to the event kind. `Poll` records nothing. `Ended` answers with a 303 to `/visit-ended`, or `hx-redirect` for htmx requests. `/visit-ended` is a static C-04c page: no table data, no state.

The read-only pages (menu, item, cart, orders, bill) keep `table_view_context`. The "bill complete" banner (UX-G1) stays.

## Entry (`/t/{token}`)

1. Resolve the table, as today.
2. Write the ended note of every closed visit the phone joined: the bound one, and those at tables it scanned before (`other_table_phone_ids`).
3. If an ended note matches this table and today's business date (branch cutoff) and a visit is open that the phone's own party did not start again: record `join_refused` against it and redirect to `/visit-ended`. At a free table the phone opens a new visit (changed 2026-12-28). Steps 3 onwards run in one transaction under a lock on the table's row, so the phone joins only the visit it was checked against.
4. If the phone's row belongs to this table's open visit with `removal = 'removed'`: same refusal.
5. Open or join the visit. Reuse the phone's live row when it already belongs to this visit; otherwise insert a new one. The new `phone_no` is the maximum plus one, under the session row lock. Then store the keys.

## Placement

`place_dine_in_order` takes `phone_id: Option<i64>`. With `Some`, after locking the session row it re-checks inside the transaction that the row belongs to the session and is not removed. A removal that commits between tap and placement wins, and the order is refused. The order stores `phone_id`. Counter entry passes `None`. Reorder places through the same path.

## Staff surfaces

- S-11 tiles: "{n} phones" (live rows), "New phone · {time}" (the latest live join more than 15 minutes after `opened_at`), and "Blocked attempt · {time}" (the latest event for the table today). A ⋯ panel lists the phones with Remove buttons, plus Reset phones.
- S-12 rounds and the S-05 board rows: "Phone n" / "Staff entry". The board header lists today's blocked attempts.
- C-08 rounds: "Phone n".
- Routes: `POST /admin/table-sessions/{id}/phones/{phone_no}/remove` and `POST /admin/table-sessions/{id}/phones/reset`. Guarded by `service` or `billing` (403), branch (404), CSRF and form ticket. Audited as `table.phone_remove` and `table.phone_reset`.

## Risks

- A cleared browser or another device still joins (stated residual risk, §15.4). It shows as Phone n / New phone.
- Customer sessions expire after 12 h without use; the note dies with them (stated in §15.4).
