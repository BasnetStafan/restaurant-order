# Workbook — W7 Kitchen operations: status events, KDS, service view

Written before code (Basnet's workbook-first rule). Expected
results below are designed from the state machine and the
fixture choreography, never echoed from the app.

## 1. The status machine — one definition

The transition table moves out of `controllers/staff/orders.rs`
into `models/ordering.rs`, so the board, the KDS, the service
view and every future API path validate against ONE table:

```rust
pub fn next_status(kind: &str, status: &str) -> Option<&'static str>
pub fn transition_area(kind: &str, from: &str, to: &str) -> Option<TransitionArea>
```

Advance transitions (the only ones the advance endpoint may
perform):

| kind    | from    | to        | area    |
|---------|---------|-----------|---------|
| any     | placed  | cooking   | kitchen |
| takeout | cooking | ready     | kitchen |
| dine_in | cooking | served    | service |
| takeout | ready   | picked_up | service |
| dine_in | cooking | ready     | kitchen |
| dine_in | ready   | served    | service |

The last two rows were added 2026-12-28: `ready` is an optional
dine-in step (WORKBOOK_UX_WAVE1.md §7.2, UW1-67…72).

Side paths (NOT advance transitions; each keeps its own
guarded handler, all recorded as events):

| from             | to        | path                                |
|------------------|-----------|-------------------------------------|
| can_cancel set   | cancelled | board/KDS cancel (reason required)  |
| awaiting_payment | placed    | KOMOJU capture sighted (system)     |
| awaiting_payment | cancelled | stale-prepay sweeper (system)       |
| any live status  | voided    | refund-service void (register_admin)|

**Transition permission rule** (advance endpoint): a holder of
the `orders` permission may perform any advance transition.
Otherwise the transition's area permission is required:
`kitchen` for kitchen transitions, `service` for service
transitions. A refusal changes nothing and writes no event.
(The Service role preset carries `orders` + `service`; the
Kitchen preset carries `kitchen` only — so the area rule is
what a kitchen-only account lives by, and what a service-only
custom account is tested against.)

## 2. Status history (migration 41)

```sql
CREATE TABLE order_status_events (
    id         BIGSERIAL PRIMARY KEY,
    order_id   BIGINT NOT NULL REFERENCES orders(id) ON DELETE CASCADE,
    branch_id  BIGINT NOT NULL REFERENCES branches(id),
    from_status TEXT,
    to_status  TEXT NOT NULL,
    staff_id   BIGINT REFERENCES staff(id),
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX order_status_events_order_idx  ON order_status_events (order_id, created_at, id);
CREATE INDEX order_status_events_branch_idx ON order_status_events (branch_id, created_at);
ALTER TABLE orders ADD COLUMN priority TEXT NOT NULL DEFAULT 'normal';
-- priority is 'normal' or 'urgent' (validated in the handler).
```

Writers — the event rides the SAME transaction as the status
change, written only when the change actually happens:

- `insert_order_with_discount` — the birth event
  (from NULL, to the initial status, staff = entered_by).
- `order_repository::set_status` / `set_status_in_tx` — after a
  successful conditional move (from = expected, to = new,
  staff = updated_by). The cancel path and the pickup-payment
  path ride `set_status_in_tx`, so they are covered here.
- `refund_repository::mark_order_voided_in_tx`
  (move_status = true) and `void_session_orders_in_tx` —
  event(s) inserted from the rows' current status BEFORE the
  update overwrites it.
- `billing_service` capture path (awaiting_payment -> placed)
  and stale-prepay sweeper (awaiting_payment -> cancelled) —
  staff NULL (system actor).

No backfill: pre-W7 orders have no events; durations for them
simply do not exist (section 3 handles absence).

## 3. Preparation durations

Computed from one order's events (ordered by created_at, id),
a pure function in `models/ordering.rs` (unit-tested):

- `wait_secs`  = first(cooking) − birth(placed)
- `prep_secs`  = first(ready | served) − first(cooking)
- `ready_secs` = first(picked_up) − first(ready)

Display: the board and the service view show "Prep N min"
(prep_secs, rounded to whole minutes, minimum "<1 min" as
"0 min" is wrong — display "<1 min") on orders that reached
ready/served/picked_up; KDS Ready cards show the prep time
the kitchen achieved. Absent events -> no figure, never a
guess.

## 4. KDS — /admin/kitchen

- Gate: the `kitchen` permission, server-side (refusal = the
  standard staff error page, same shape as the board gate).
- Standalone full-screen template (no sidebar chrome, like
  the login page): slim top bar (title, branch, staff name,
  back-to-admin link), three columns **Placed / Cooking /
  Ready**, `data-board-refresh="10"` (the board's RP-09
  deferred-refresh discipline at 10 s instead of 30 s).
- Population: today's (JST) orders of the working branch in
  status placed / cooking / ready that carry at least one
  kitchen-target line. Cards show KITCHEN LINES ONLY (name,
  quantity, option snapshots, line note). An order whose
  lines are all counter-target never appears. awaiting_payment
  orders never appear (not paid, not placed).
- Card: kind badge (Dine-in + table label / Takeout +
  pickup number + customer name), urgent badge when
  priority = urgent, age = minutes since placement with
  escalation classes: < 5 min normal, 5–9 min `age-warn`,
  >= 10 min `age-late`. Sort within a column: urgent first,
  then oldest first (waiting time is the priority).
- Actions (all POST to the EXISTING endpoints; a `ret=kitchen`
  field brings the redirect home to the KDS):
  - Placed: **Start cooking** (advance to=cooking).
  - Cooking: **Mark ready** (advance to=ready).
  - Ready, dine-in: no button — a "With service" chip
    (serving is the service area's transition).
  - Ready, takeout: no button — a "Ready for pickup" chip.
  - **Urgent toggle** (priority endpoint, section 6).
  - **Reject**: a details block with a reason input posting
    to the existing cancel endpoint (placed/cooking only).
- All strings through the W3 catalogue (`kds_*`, EN + JA).

## 5. Service view — /admin/service

- Gate: the `service` permission, server-side.
- Admin chrome (base layout), nav key `service`. Sections:
  1. **Ready for pickup** — takeout `ready` orders, oldest
     first (urgent first): pickup number, customer name,
     payment label (Prepaid / Pay at pickup), age in ready;
     the advance form to picked_up INCLUDING the
     method/tendered inputs for pay-at-pickup orders
     (the same fields, the same endpoint, the same §5.4
     payment transaction).
  2. **To serve** — dine-in `cooking` or `ready` orders: table label,
     age; **Mark served** (advance to=served).
  3. **Just served** — the latest dine-in `served` orders of
     the day (max 10): table, served time, prep duration.
  4. **Open calls** — unresolved staff calls with the
     existing resolve endpoint (ret=service).
- Strings through the catalogue (`svc_*`, EN + JA).

## 6. Priority + board search (board completion)

- `POST /admin/orders/{id}/priority` { priority:
  normal|urgent, ret }: board-gated (orders/service/kitchen),
  branch-guarded like every order handler, audited
  (`order.priority`). Toggle offered on board rows, KDS
  cards and service rows.
- Board search: the list gains `q` — matches pickup_number
  (substring, case-insensitive), customer_phone suffix, or
  the exact order id when `q` is numeric. Applies to
  count + page queries alike; the pager preserves it.
- Board rows gain: the urgent badge, and "Prep N min" where
  section 3 yields a figure. Board sort order UNCHANGED
  (baseline protection); urgent-first sorting applies to
  the KDS and the service view, the live-work screens.

## 7. Navigation

- `NavAccess` gains `kitchen` and `service`; the sidebar
  gains Kitchen (kitchen) and Service (service) links in the
  operations group; the home tiles gain Kitchen and Service
  tiles riding the same permissions (`tile_kitchen_*`,
  `tile_service_*` catalogue keys).

## 8. Expected results — suite test_kitchen.sh (K-01..K-20)

Fixtures: bootstrap admin; a kitchen-role account; a
service-role account; a service-ONLY custom account (perm
service only); a branch-manager account (K-19's void
actor); items with printer_target kitchen and counter;
takeout and dine-in orders placed through the real
customer flows.

- K-01 placement writes the birth event (NULL -> placed,
  staff NULL) and the kitchen print job still exists.
- K-02 the KDS (as kitchen) shows the placed takeout
  order with its kitchen line; the same order's counter
  line does NOT show.
- K-03 gates: kitchen account refused the service view
  (403); service account refused the KDS (403); a
  full-permission account passes both (200).
- K-04 kitchen Start cooking: status cooking; event
  (placed -> cooking, staff = kitchen account).
- K-05 kitchen POSTs dine-in cooking -> served: refused
  (the area gate), status unchanged, NO new event, the
  refusal is carried home to /admin/kitchen?error=...
- K-06 the service-only account opens the service view
  (200) and marks the dine-in order served from it;
  event (cooking -> served, staff = service account).
  Note: the pre-existing W2 board gate admits any floor
  permission (orders/service/kitchen), so the board is
  viewable by floor staff by design — the service view
  is the service area's working home, not a wall; this
  suite asserts the serve, not a board refusal.
- K-07 pickup completion: service POSTs ready ->
  picked_up WITHOUT payment details: refused (status
  stays ready, no event). With method=cash and the exact
  tendered: status picked_up, a captured cash payment
  row exists, event (ready -> picked_up, staff =
  service account).
- K-08 invalid transitions write nothing: placed ->
  served and placed -> picked_up refused; cooking ->
  cooking refused; the one legal step lands once.
- K-09 priority: two placed orders list oldest first;
  marking the younger urgent moves it first on the KDS;
  the change is audited (order.priority) and the board
  badges it Urgent; clearing restores normal.
- K-10 the board's prep figure follows the history:
  with the cooking event shifted to 30 s before the
  ready event (fixture shift) the board shows
  "Prep <1 min"; shifted to 3 minutes it shows
  "Prep 3 min".
- K-11 branch isolation: with the working branch
  switched to a new annex branch the KDS shows none of
  branch 1's orders; switching back restores them.
- K-12 rejection from the KDS is the cancel path:
  status cancelled, the reason is stored, event
  (placed -> cancelled, staff = kitchen account), the
  card leaves the board.
- K-13 aging: an order whose created_at is shifted 12
  minutes back (fixture shift) renders with the
  age-late escalation and a "12 min" age.
- K-14 the ready card on the KDS and the pickup row on
  the service view both show the history-derived prep
  (cooking event shifted 4 minutes back: "Prep: 4 min"
  / "4 min").
- K-15 the service view lists a cooking dine-in order
  under To serve and its table's open staff call;
  serving lands; resolving the call from the service
  view (ret=service) stamps it resolved; the table then
  appears under Just served. (The call is placed with
  the CSRF token from the customer's /orders page —
  the /menu page has outgrown the 1 MiB public CSRF
  cap on dev residue; see section 9.)
- K-16 board search: q finds the order by pickup
  number, by customer phone and by exact order id.
- K-17 kitchen limits: the kitchen account is refused
  the billing list (403) and cannot void a paid order
  (the void is refused; the order stays picked_up,
  unstamped).
- K-18 an unpaid prepay (awaiting_payment) order never
  appears on the KDS.
- K-19 a session void records its event: a
  branch-manager fixture (billing + register_admin)
  starts billing on a dine-in session and voids it;
  the order is voided and the event (-> voided) names
  the manager. (The bootstrap admin holds no
  register_admin permission and can never void — the
  stock suite's manager pattern is the precedent.)
- K-20 a counter-only order is on the orders board
  but never on the KDS.

Regression: the full battery at the W6 baselines (the three
known-red environmental checks — takeout TO-20, cms C-04,
i18n I18N-08 — excluded and named).

## 9. Deviations recorded during verification (2026-12-03)

- K-06's original premise (service staff refused the
  orders board) contradicted the W2 board gate; the
  suite asserts the service-view serve instead. No app
  change.
- K-19's actor changed from the bootstrap admin to a
  branch-manager fixture (register_admin). No app
  change.
- K-15's call-staff token source changed from /menu to
  /orders: the public menu page exceeds the 1 MiB CSRF
  injection cap on dev fixture residue — the same
  environmental root cause as the three known-red
  checks. Not a W7 defect; the residue wipe remains
  the owner's call.
