# Workbook — W6 Product stock

Platform programme W6 (PLAN.md section W6). Product-level
finished stock only; ingredient/BOM inventory stays parked.
Stock never touches money: no price, total or tax figure
reads a stock value anywhere in this design.

## 1. Data model (migration 40)

`menu_items` gains:

- `stock_quantity BIGINT NULL` — the count on hand.
  NULL = untracked: the item never blocks, never
  decrements, exactly today's behaviour. A CHECK keeps it
  `>= 0` as a backstop behind the conditional updates
  of section 3.
- `low_stock_threshold BIGINT NULL` — the staff-facing
  low-water mark. NULL = no low-stock signal. CHECK
  `>= 0`. Config, not a counter: edited only by humans
  through the item form (section 5).

`stock_movements` — the append-only ledger (the plan's
shape; adjustments and sales both live here, so no
separate adjustment history is needed):

- `id`, `item_id` (FK menu_items), `branch_id`
  (denormalised from the item, like menu_items.branch_id,
  so branch reports never join for scope),
- `delta BIGINT` — signed; negative leaves the shelf,
  positive returns to it. Zero only on the tracking-boundary
  markers (an initial stock of 0; stop tracking —
  section 5).
- `kind TEXT` CHECK in ('sale', 'adjust', 'waste',
  'restore').
- `note TEXT NULL` — the staff reason for manual kinds
  (required by the form, section 5); system kinds leave
  it NULL.
- `order_id BIGINT NULL` (FK orders) — set on 'sale' and
  'restore'.
- `staff_id BIGINT NULL` (FK staff) — the register staff
  who placed (sale), the staff who cancelled/voided/
  adjusted; NULL for phone placements and the prepay
  sweeper.
- `created_at TIMESTAMPTZ DEFAULT now()`.
- Indexes on (item_id, created_at DESC) and
  (branch_id, created_at DESC).

## 2. The availability gate composition

Stock becomes one more gate in the W5 predicate family
(workbook MENU section 3) — composed in the same place,
never forked. `menu_repository::availability_of` gains
the item's stock as an input, and the precedence becomes:

1. `Inactive` — item/category/parent inactive (unchanged;
   hides the item entirely).
2. `SoldOut` — the manual flag **or stock = 0**. One
   display state: every surface that badges the flag
   badges stock 0 identically (customer menu and item
   page, takeout, register tiles/list), with the same
   sold-out label. On display, sold out still outranks
   the schedule badge (W5's rule, unchanged).
3. `OutOfWindow` — item or category window closed
   (unchanged).
4. `Orderable`.

Stock above 0 does not change display: an item with 2
left shows normally; the QUANTITY gate below is what
refuses a request for 3. Low stock is a staff-only
signal (section 5); customers never see counts.

Quantity gate (tracked items only):

- Cart add (`ordering_service::add_to_cart`, every
  owner): refuses when stock < (the item's total
  quantity already in this cart, summed over lines —
  option variants share one physical stock) + the added
  quantity. Refusal is the W5 bilingual refusal,
  `CUSTOMER_ITEM_UNAVAILABLE_MESSAGE`.
- Placement: the conditional decrement of section 3 IS
  the check; insufficient stock refuses the whole
  placement with the W5 wording (「name」+ unavailable),
  exactly like a window closing between cart and
  placement.

Untracked items (stock NULL) pass every layer untouched.

## 3. Decrement at placement

Inside each placement transaction (dine-in
`place_dine_in_order`, takeout/register
`place_takeout_order_for_owner`), for every cart line
with a master item, after the availability re-check:

- Collect the tracked lines and decrement in ascending
  item_id order (a deterministic lock order across
  flows, so two placements holding different carts can
  never deadlock on item rows).
- Per line, one conditional update:

```sql
UPDATE menu_items
   SET stock_quantity = stock_quantity - $qty
 WHERE id = $item AND stock_quantity >= $qty
```

  - 1 row: insert the 'sale' movement (delta = -qty,
    order_id, staff_id = the placement's
    entered_by_staff_id).
  - 0 rows: the item is tracked but cannot cover the
    line — refuse the placement (the transaction rolls
    back; earlier lines' decrements in the same order
    roll back with it, so a refused order moves no
    stock at all).
- Untracked items: no update, no movement.
- Custom register lines (item_id NULL) have no stock
  by construction: no update, no movement.
- Several lines of one item in one order decrement
  sequentially in the same transaction; each conditional
  update sees the running balance.

Concurrency: the UPDATE takes the item row's write
lock; a racing placement's identical UPDATE blocks
until the first transaction commits, then re-evaluates
`stock_quantity >= $qty` against the committed value
(PostgreSQL READ COMMITTED). Two placements racing for
the last unit: exactly one wins, the loser refuses
with the sold-out wording, and the count can never go
negative (the CHECK is the backstop). No new locks are
introduced ahead of the existing ones: the item locks
are taken inside the placement transaction, after the
session row lock (dine-in) / advisory lock (takeout).

Prepay takeout orders decrement at placement (status
awaiting_payment), like any placement: the stock is
reserved by the order. Capture changes no stock. The
sweeper's cancellation restores it (section 4).

## 4. Restoration — the state table

Restore rides the SAME transaction as the status
change, per order line with a master item, and only
for items still tracked at restore time:

```sql
UPDATE menu_items
   SET stock_quantity = stock_quantity + $qty
 WHERE id = $item AND stock_quantity IS NOT NULL
```

plus a 'restore' movement (delta = +qty, order_id,
staff_id = the acting staff, NULL for the sweeper).
The IS NOT NULL guard means an item staff stopped
tracking after placement does not resurrect a count.

| Transition | From status | Stock |
|---|---|---|
| Staff cancel -> cancelled | placed, cooking, awaiting_payment | RESTORE all lines |
| Staff cancel -> cancelled | served, ready | NO — food is made/served (the refund rules' boundary, design section 2.2) |
| Whole-bill void -> voided | per order: placed, cooking, awaiting_payment | RESTORE that order's lines |
| Whole-bill void -> voided | per order: served, ready, picked_up | NO |
| Prepay sweeper -> cancelled | awaiting_payment | RESTORE all lines |
| Item return (refund) | any | NEVER — returns are money-only; returned food is not resold |
| Any advance (cooking/served/ready/picked_up) | — | no stock effect |

Idempotence: every restore path's status change is
conditional (the M9 conditional set_status, the
sweeper's status predicate, the void's already-voided
refusal), so a second cancel/void attempt moves no
status and runs no restore. Stock can be restored at
most once per order.

## 5. Admin surface

All gated by the `menu` permission (the items screens'
existing gate), all branch-scoped (an item of another
branch reads as absent, W1's rule).

Items list:

- New Stock column. Untracked shows "—". A tracked
  count shows as the number; 0 carries the sold-out
  styling; a count at or below the item's threshold
  (and above 0) carries a Low badge (warning styling).
- New stock filter (a select beside category/search):
  All / Low stock / Out of stock / Tracked / Untracked,
  server-side like the category filter, composing with
  it and with the name search. "Low stock" includes
  stock 0 (at-or-below threshold semantics need a
  threshold; stock 0 without a threshold is found by
  Out of stock).
- Inline adjustment on each row: a compact form —
  action (Set / Add / Subtract), quantity, kind
  (Correction / Waste; Waste only valid with
  Subtract), reason text (required), submit disabling
  in flight like every staff submit. Failures return
  to the list with an error banner (the orders board's
  ?error= pattern, added to this page).
- POST /admin/items/{id}/stock applies the adjustment
  in one transaction: the stock write + the movement
  ('adjust', or 'waste' for a waste subtract; delta
  signed accordingly; Set on an untracked item starts
  tracking with delta = +N; Set writes the difference
  as delta) and the audit row (below).
  - Subtract may not drive stock negative: refused.
  - "Stop tracking" (its own action in the same form):
    sets stock_quantity NULL and writes an 'adjust'
    movement with delta 0 and the note carrying the
    level at stop — the ledger's only zero-delta row.
- Every adjustment writes staff_audit_logs via the
  shared audit helper: action `menu_item.stock_adjust`,
  detail = action/kind/quantity/reason/resulting level.
  Sales and restores live in stock_movements, not the
  audit log (they are order events, already audited as
  order events).

Item editor:

- A Stock section: the current level (or "Not
  tracked"), the low-stock threshold input — part of
  the MAIN form (blank = none, must be >= 0) — and the
  same adjustment form as a separate POST, so the main
  form never writes stock_quantity and a sale between
  render and save cannot be overwritten by a stale
  form. (Stock writes do bump the item's updated_at
  like every write, so an edit form rendered before a
  sale saves as stale and reloads — the form-ticket
  system's standing behaviour, LOCKING_INVENTORY.)
- Create form: an initial stock quantity input (blank
  = untracked) + the threshold. A given initial
  quantity writes an 'adjust' movement (delta = +N,
  note "Initial stock") with the create.

Dashboard: alert A5 (the WORKBOOK_DASHBOARD family) —
branch items with a threshold set and
stock_quantity <= threshold, count + label, linking
to the items list filtered to Low stock. Bilingual
via staff_text (dash_alert_stock_label), like A1–A4.

## 6. What does NOT change

- Money: prices, totals, tax, discounts, refunds —
  untouched. A refused placement prints nothing and
  charges nothing, as today.
- CSV export/import (W5 section 4): the column format
  is unchanged; stock is managed on the list/editor.
  Recorded as a deliberate non-goal of this build.
- Print output: no ticket gains or loses a line.
- Customer displays never show counts or thresholds.

## 7. Expected results — scripts/test_stock.sh

Fixtures are the suite's own (RUN-stamped names), the
bootstrap admin, a fresh table + token per flow.

- S-01 Dine-in decrement: tracked item stock 5; phone
  places 2 -> stock 3; one 'sale' movement, delta -2,
  order_id set.
- S-02 Takeout decrement: stock 4; phone takeout
  places 1 -> stock 3.
- S-03 Register decrement: stock 4; draft places 3 ->
  stock 1.
- S-04 Refusal at 0, every flow: stock set 0 -> the
  customer menu badges the item sold out; cart add
  refuses; a cart loaded while stock was 1, then
  stock adjusted to 0, refuses at placement with the
  unavailable wording; stock stays 0; no order row.
- S-05 Cart quantity gate: stock 2; add 3 refuses;
  add 2 succeeds; a further add of 1 refuses.
- S-06 Race for the last unit: stock 1; two carts
  (two sessions) place in parallel -> exactly one
  order exists, stock 0, the loser's placement
  refused; stock never negative; exactly one 'sale'
  movement.
- S-07 Restore on unserved cancel: stock 5 -> place 2
  -> 3; staff cancel (placed) -> 5; 'restore'
  movement +2.
- S-08 No restore after served: place, advance to
  served, cancel -> stock unchanged; no 'restore'
  movement.
- S-09 Void boundary: paid unserved takeout order
  voided -> stock restored. Served dine-in order,
  paid at the counter, bill voided -> stock NOT
  restored.
- S-10 Sweeper restore: prepay order placed
  (awaiting_payment, stock decremented); created_at
  aged past 30 minutes; app restarted (the sweeper
  runs a pass at startup) -> order cancelled, stock
  restored.
- S-11 Adjustments: set/add/subtract/waste with
  reasons move the level and write movements + one
  audit row each; subtract below zero refused;
  missing reason refused; stop tracking -> NULL and
  the item orderable with no gate; an untracked item
  accepts a full 20-quantity placement untouched.
- S-12 Low stock: threshold 2 with stock 2 -> the
  list row carries the Low badge; the Low stock
  filter finds it; the dashboard shows the A5 alert
  count including it.
- S-13 Branch isolation: a same-named item in branch
  2 at stock 0 does not affect branch 1's item;
  adjusting branch 2's item while working branch 1
  is refused (not found).
- S-14 Custom lines: a register slip mixing a custom
  line and a tracked line places; the tracked line
  decrements; no movement exists for the custom line.
- S-15 Refund never restores: a served, paid order's
  item return completes; stock unchanged.
- S-16 Display parity: a stock-0 item shows the
  sold-out badge on the customer menu in Japanese
  and in English, and "Sold out" on the register
  tile — identically to a manually flagged item.

Regression: the full battery at the standing
baselines (menu, options, dine_in, takeout,
counter_entry, register, billing, dashboard,
branches, rbac, i18n, tax, cms, staff, printing,
printer_settings, locking).
