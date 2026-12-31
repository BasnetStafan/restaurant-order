# Workbook: delete an inactive table

Owner request, 2026-12-31: an admin can delete a table that is
inactive. This replaces the earlier rule "tables are never deleted"
(spec §7.10).

## 1. Rules

- **Who:** the `tables` permission, like every action on the screen.
- **Which tables:** inactive ones only. An active table has no Delete
  button, and the server refuses the request as well.
- **Open visit:** a table whose visit still has live orders, or a
  payment in progress, is not deleted: the bill is settled in Billing
  first. A visit nobody ordered on is closed with the table.
- **What deleting does:** the table leaves every list for good, its QR
  code never works again, and its label is free for a new table. The
  row itself is kept (`deleted_at`), because past visits, orders,
  payments and the audit log refer to it. No order, payment or sales
  figure changes.
- **No undo in the app.** The question says so before anything happens.
- **Audit:** `table.delete`, with the label.

## 2. Expected results (TD-nn)

| ID | Case | Expected | Outcome |
|---|---|---|---|
| TD-01 | The list with one active and one inactive table | Delete is offered on the inactive row only | Pass |
| TD-02 | Post a delete for an active table | Refused with a message; the table stays | Pass |
| TD-03 | Delete an inactive table that was never used | It leaves the list; the row holds `deleted_at`; audit names it | Pass |
| TD-04 | Scan the deleted table's QR | The invalid-QR page; no visit opens | Pass |
| TD-05 | Create a table with the deleted table's label | Accepted | Pass |
| TD-06 | Delete an inactive table with an unpaid order | Refused with a message; the table and visit stay; the row shows the reason instead of the button | Pass |
| TD-07 | Delete an inactive table with an open visit without orders | Deleted; the visit is closed | Pass |
| TD-08 | Delete a table with a paid visit | Deleted; its order, payment and table label still show on the closed bill | Pass |
| TD-09 | Activate, rename, regenerate or delete a deleted table by a crafted post | Not found; nothing changes | Pass |
| TD-10 | Delete a table of another branch | Not found; the table stays | Pass |
| TD-11 | An account without the `tables` permission posts a delete | Refused; the table stays | Pass |
| TD-12 | Delete the only table on the last list page | The list shows the page before it | Pass |
| TD-13 | The screen at 390/768/1440, EN and JA: question, delete, refusal | The question names the table; the row leaves without a reload; nothing overflows | Pass (browser) |

## 3. Outcome record

2026-12-31: `scripts/test_table_delete.sh` 18 passed, 0 failed (TD-01..TD-12).
TD-13 in a real browser at 390, 768 and 1440 px in EN and JA: the question
names the table, "Go back" deletes nothing, the row leaves without a reload,
a stale page is refused on its row, no sideways overflow, no console errors.
Migration 76 was applied to dev after a dump proven by a scratch restore.
Not committed; waits for the owner's review.
