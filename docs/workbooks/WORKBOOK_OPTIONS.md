# Workbook — options registry (T1 Stage 2)

Suite: `scripts/test_options.sh`. Design sources: Phase D
rulings in IMPLEMENTATION_ROADMAP.md and the reference
audit §7 (the registry is restaurant-born: option_groups /
option_values in one master registry; item pages attach and
detach registry groups through the searchable combobox;
groups are single-select, exactly-one, first value
pre-checked; order snapshots are never rewritten by later
registry edits), RESTAURANT_ORDER_SPEC Session 2 (option
deltas snapshot into the order line's unit price), and
RESTAURANT_AUDIT M13 (a placed order's unit price can never
go below ¥0: item price + the sum of chosen deltas is
floored at zero, enforced at admin and/or placement time).

| ID | Scenario | Expected result |
|---|---|---|
| O-01 | Create a registry group with Japanese + English names | The group exists; staff lands on its editor; creation is audited |
| O-02 | Add values to the group (name, English name, price delta, display order) | The values exist under the group with their deltas and orders |
| O-03 | Rename the group | The new name is stored; attached items show the new group name |
| O-04 | Delete one value | The value is gone from the group and from item pages |
| O-05 | Attach the group to a menu item with a display order | The item's customer page offers the group; its values appear in display-order order |
| O-06 | Attach a second group with a lower display order | On the item page the second group is offered before the first |
| O-07 | Change an attachment's display order through the order form | The offered order on the item page flips accordingly |
| O-08 | Detach a group from the item | The group is no longer offered on the item page; the attachment row is gone |
| O-09 | Snapshot integrity: place an order using a +¥100 value, then rename the group and delete that value from the registry | The placed order's line option snapshot still shows the original value name and +¥100 delta; the order total is unchanged |
| O-10 | M13 regression: attach a group whose value carries a −¥2,000 delta to a ¥500 item; a guest chooses it and places the order | Placement is refused (a unit price can never be negative); no order with a negative total exists |
| O-11 | Audit trail for registry work | `option_group.create` and the attach/detach actions write audit rows naming the acting staff member |
| O-12 | First value pre-checked: a guest opening the item page | The first value (by display order) is the pre-checked default, per the reference audit's exactly-one semantics |
| O-13 | A non-numeric price delta submitted to the value form | Refused by the form contract; no value is created |
| O-14 | Delete a group that is still attached to an item; then detach it and delete again. (The group's value sits in a placed order's snapshot.) | The attached delete is REFUSED (options_admin guard: deleting would silently strip the option from those dishes); after detaching, the delete succeeds — group and values gone — and the order's snapshot rows are untouched |
| OPEN-1 | Runtime dedupe: creating a second registry group with the same name (and identical values) | The DESIGN's dedupe (reference audit / roadmap) describes the one-time MIGRATION that converted per-item groups into the registry (by name + identical value set). No runtime rule for duplicate registry creates is stated anywhere, and the schema carries no unique constraint on group names. Whether create should reuse, refuse, or allow is Basnet's call — the suite does not encode it |
| OPEN-2 | Editing a value in place | The routes offer value create + delete only (no update). Whether in-place value editing is wanted is unspecified |
| OPEN-3 | Deleting a value that an OPEN cart line references | Design-silent. Observed behaviour (2026-11-15, suite run 1): the delete is refused at the database foreign key (cart_line_options references option_values with no cascade), the value survives, and a group deletion is blocked the same way. Whether in-use values should be deletable (clearing carts), refused with a staff-facing message, or blocked only while carts are open is Basnet's call — the suite asserts none of it |

## W5 extension (2026-12-03)

Modifier groups gained selection rules in W5:
`selection_kind` (single/multi), `min_select` /
`max_select`, and a per-attachment `is_required` flag.
The full design (bounds table, refusal messages,
item-page rendering) and its checks (M-04..M-07, M-12)
live in `docs/workbooks/WORKBOOK_MENU.md` section 2.
The defaults land exactly on this workbook's semantics:
every pre-W5 group is single, exactly-one, required,
and O-01..O-14 above are unchanged.
