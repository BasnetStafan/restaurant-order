# Workbook — menu completion (W5)

Suite: `scripts/test_menu.sh` (checks M-01..). Extends
`docs/workbooks/WORKBOOK_OPTIONS.md` (the registry design;
its O-01..O-14 expectations are unchanged — W5 widens the
selection rules without moving the defaults) and
`docs/workbooks/WORKBOOK_CMS.md` (category/item CRUD).
Design sources: PLAN.md W5, the Airレジ guide's 商品 flow
(categories first, then products, then variations) and
training video 4 (Registering products) for the management
screens' shape. Migration numbering continues from 36
(35 was consumed by W3's staff_lang after the plan was
written; the plan's 35/36/37 read as 36/37/38 here).

## 1. Subcategories (migration 36)

`menu_categories.parent_id` (nullable FK to menu_categories).
Two levels maximum, enforced in the service
(`catalog_admin`), never trusted from the form:

- A parent must belong to the same branch and be top-level
  (`parent_id IS NULL`).
- A category that HAS children cannot gain a parent (that
  would build a third level). The edit form replaces the
  parent select with a note in that case, and the service
  refuses a submitted parent anyway.
- A category cannot be its own parent; cycles are
  impossible under the two rules above (a child is never
  top-level, so a child can never be chosen as a parent).

Rendering and scope rules:

- Customer menu: top-level categories render as sections
  in display order. A parent's own items come first, then
  each child as a subsection (heading + grid) inside the
  parent section. Menu tabs list top-level categories;
  child subsections carry their own `cat-<id>` anchors
  (the item page breadcrumb targets them).
- An inactive parent hides its whole subtree; an inactive
  child hides only itself. A section/subsection with no
  visible items is skipped, as flat categories are today.
- Register tiles: one row per category that holds items —
  the parent's own row first, then one row per child named
  `Parent › Child` in the parent's colour slot (colour
  follows the top-level category, so a family reads as one
  colour). List view groups the same way.
- Admin: the categories list shows children indented under
  their parent; the item form's category select and the
  items-list filter show children as `Parent › Child`.
  Filtering the items list by a parent matches the parent
  AND its children (staff convenience); filtering by a
  child matches the child only.
- Flat categories (parent_id NULL, no children) render and
  behave exactly as before W5.

## 2. Modifier groups v2 (migration 37)

`option_groups` gains `selection_kind` (`single` default,
or `multi`), `min_select`, `max_select` (both nullable,
meaningful only for `multi`; the service normalises a
`single` group's limits to NULL on save).
`item_option_attachments` gains `is_required` (BOOLEAN,
default true). Existing rows land exactly on today's
behaviour: single, exactly-one, required.

Effective selection bounds, resolved in ONE place
(`ordering_service::validate_choices`, used by the
customer dine-in add, the takeout add and the register
add — the three paths share the service):

| kind | required? | min | max |
|---|---|---|---|
| single | yes | 1 | 1 |
| single | no | 0 | 1 |
| multi | either | `min_select` if set, else 1 if required else 0 | `max_select` if set, else unbounded |

An explicit `min_select` always wins over the required
flag's default (a required group with min_select = 0
allows zero picks; the number is the stronger statement).
Duplicate submitted values count once. A submitted value
that belongs to no attached group, or is inactive, refuses
the add (the existing tamper rule, unchanged).

Refusal messages (bilingual; JA in `messages.rs`,
EN via `customer_text::localize_message`, staff wording
via the register's `staff_message`):

- Nothing picked where min ≥ 1 and the count is 0 → the
  existing `CUSTOMER_OPTION_REQUIRED_MESSAGE`.
- 0 < picked < min → 「{group}」は{min}つ以上選択してください。
- picked > max → 「{group}」は{max}つまで選択できます。

Item-page rendering: single+required keeps today's radios
with the first value pre-checked (O-12). Single+optional
adds a leading "None" choice (pre-checked). Multi renders
checkboxes, none pre-checked, with a hint line giving the
bounds. Snapshots are unchanged in shape: every picked
value snapshots onto the cart line as today, the unit
price stays price + Σ deltas floored at ¥0 (M13), and
line merging still compares the chosen SET.

Admin: the registry editor gains a Selection section
(kind select; min/max number inputs, blank = default).
The registry list summarises the kind (`Single` /
`Multi 1–3`). The item options page gains a Required
toggle per attachment and a Required checkbox (checked by
default) on the attach form.

## 3. Scheduled availability (migration 38)

`menu_items` and `menu_categories` each gain
`available_from` / `available_to` (DATE, nullable),
`available_weekdays` (SMALLINT bitmask, bit 0 = Monday …
bit 6 = Sunday, nullable), `available_start_time` /
`available_end_time` (TIME, nullable). All NULL = always
available; every existing row is unchanged.

The window predicate lives in ONE place
(`menu_repository::window_allows` + `item_orderable_at`)
and is evaluated against JST now by: the customer menu,
the customer item page, the takeout menu/item pages, the
register menu, cart add (`orderable_item`) and placement
(re-checked inside the placement transaction, both
dine-in and takeout — a window that closes between cart
and placement refuses the order with the existing
「name」+ unavailable message).

Window semantics:

- Dates: `from ≤ today(JST) ≤ to`; either end open when
  NULL.
- Time: both NULL = all day; start only = `time ≥ start`;
  end only = `time < end`; start < end = `start ≤ time <
  end`; start > end = overnight (`time ≥ start OR
  time < end`). start = end is refused by the admin forms
  (the predicate defensively treats it as all-day).
- Weekdays: the mask tests the SERVICE day — today,
  except in the after-midnight leg of an overnight window
  (time < end when start > end), where the service day is
  yesterday (a Friday 22:00–02:00 window still serves at
  Saturday 01:00).
- Category windows gate the category's DIRECT items only;
  a parent category's window does not cascade to child
  categories. `is_active` does cascade (an inactive parent
  hides its subtree, §1).
- Sold-out combination: the manual flag and the schedule
  are independent gates — either blocks ordering. On
  display the sold-out badge wins when both apply (the
  staff member's explicit signal outranks the clock).

Display: an out-of-window item stays listed (like sold
out) with a distinct badge — customer: 時間外 / "Not
available now"; register: "Unavailable" — and cannot be
added from any surface. The item page shows the same
no-form state as sold out, with the matching label.

Admin forms (item + category) gain an Availability
section: from/to date inputs, seven weekday checkboxes
(none checked = every day), start/end time inputs.
Validation: from ≤ to; start ≠ end when both are given.

## 4. Bulk operations + CSV (migration 39)

All bulk surfaces are gated by the `menu` permission,
scoped to the working branch, confirmed through a
preview step, applied in ONE transaction, and audit-logged
(one row per operation, counts in the detail). The plan
gated CSV import by `settings`; the W5 tasking gates all
bulk actions by `menu` — `menu` wins, recorded here.

Bulk page `/admin/items/bulk`:

- Activate / deactivate: scope = one category (its direct
  items) or the whole branch menu. Preview shows the
  affected count and the first 10 names. Apply updates
  `is_active` only. Audit `menu_item.bulk_activate` /
  `menu_item.bulk_deactivate`.
- Price adjustment: scope as above. Mode fixed (delta ¥,
  ≠ 0) or percent (integer −99..1000, ≠ 0). New price:
  fixed → `price + delta`; percent →
  `(price × (100 + p) + 50) / 100` in integer math —
  round-half-up to whole yen (prices and 100+p are
  non-negative, so the +50 form is exact). Preview shows
  count, lowest and highest resulting price; if any
  resulting price would go below ¥0 the apply is refused
  at preview with the offending count. Audit
  `menu_item.bulk_price` with mode and parameters.
- Money safety: bulk price edits have exactly the
  semantics of a single-item price edit — open carts
  reprice (carts are live-priced until placement, the
  existing design); placed orders, frozen bills and
  payments never change. No tax computation changes.

CSV export (GET, menu-gated): UTF-8 with BOM (Excel-JA),
the EC header discipline — exact header, checked on
import. Items file columns:
`id,category_id,category_name,name,name_en,description,description_en,price_yen,tax_rate,printer_target,highlight,is_sold_out,is_active,display_order,available_from,available_to,available_weekdays,available_start_time,available_end_time`
(`category_name` is informational on export and ignored
on import; import keys on `category_id`). Categories file:
`id,parent_id,name,name_en,display_order,is_active,available_from,available_to,available_weekdays,available_start_time,available_end_time`.
Weekdays cell: empty (every day) or 7 characters of 0/1,
Monday first. Dates `YYYY-MM-DD`, times `HH:MM`.

CSV import at `/admin/items/import` (the EC discipline:
decode UTF-8/BOM or Shift_JIS, parse with the csv crate,
exact header check, per-line error report): upload
(multipart, ≤ 2 MiB, CSRF via the header pattern) →
validation report stored as a batch row (migration 39:
`menu_import_batches` — the plan said no migration for
this sub-build; the preview→confirm flow needs the
validated payload to survive across requests, and the EC
batch row is the house pattern, so the migration is
taken and recorded here) → preview page (new/update
counts, every line error) → confirm applies in ONE
transaction, all-or-nothing: any line error refuses the
whole file. A batch applies at most once, and only under
the branch it was uploaded in. Row rules mirror the
single-row forms (name required ≤ 100 chars, price a
whole yen amount ≥ 0, tax 8 or 10, target kitchen or
counter, category must exist in the branch, category
parent rules from §1, availability formats valid,
booleans as 1/0/true/false). `id` blank = create; `id`
present = update that row (must exist in the branch).
At most 2000 data rows per file. Audit `menu_csv.import`
with kind and counts.

## 5. Expected results (suite M)

| ID | Scenario | Expected result |
|---|---|---|
| M-01 | Create parent + child category and an item in the child | Customer menu shows the parent section with the child subsection and the item; the item adds and places |
| M-02 | Try to give a parent (with children) a parent; try to pick a child as a parent | Both refused by the service; the category keeps parent_id NULL |
| M-03 | Deactivate the parent | The whole subtree leaves the customer menu; the register shows the child row as `Parent › Child` while active (checked before deactivation) |
| M-04 | Multi group (min 1, max 2) attached required: customer adds with 0 / 1 / 2 / 3 picks | 0 refused (required message), 1 and 2 accepted (line total = price + chosen deltas), 3 refused (max message) |
| M-05 | Optional single group: add with none, then with one | Both accepted; the none line carries no option snapshot |
| M-06 | Optional multi group (no min): add with 0 picks | Accepted |
| M-07 | Register add with 2 multi picks; register add over max | Accepted with both deltas on the slip; over-max refused with the staff wording |
| M-08 | Item windowed to exclude today's weekday; a second item windowed to include now | Excluded item: badge on the menu, add refused. Included item: orderable. Then: add the included item to a cart, close its window from admin, place | Placement refused naming the item |
| M-09 | Category window excludes today; item window open | Item unorderable (category gate). Admin form refuses start = end |
| M-10 | Bulk deactivate a category (preview → apply); bulk price +10% percent and a fixed delta; a fixed delta that would drive a price negative | Preview counts match the fixture; rows flip; ¥995 at +10% becomes ¥1,095 (half-up); negative case refused at preview; audit rows exist for each applied op |
| M-11 | CSV: export items; edit one price in the file; import preview; apply. Then a file with one bad row | Export carries the BOM + exact header + the fixture row; preview reports update = 1; apply changes the price; the bad-row file lists the line error and applies nothing. A batch uploaded under branch 1 cannot be applied while working in branch 2 |
| M-12 | Regression: a plain item with no groups, and a legacy single-required group | Both add exactly as before W5 (also covered by test_options.sh / test_cms.sh staying at baseline) |
