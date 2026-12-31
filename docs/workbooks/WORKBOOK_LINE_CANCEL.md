# Workbook: cancel one dish of an order

Owner request, urgent, 2026-12-31. An order holds five dishes and the guest
wants one of them cancelled. Until now only the whole order could be.

## 1. Rules

- **Where:** a Cancel button beside each dish, on the Kitchen display and on
  the Orders board (dishes past the fourth are under Details). It opens the
  confirm window: the dish's name, how many when there is more than one, and
  an optional reason. (Owner, 2026-12-31, replacing a list to choose from.)
  Reject and Cancel for the whole order stay as they were, reason required.
- The boards do not refresh while a confirm window is open: a refresh took
  the form away, and the answer did nothing.
- **When:** as for a whole order: placed or cooking, the bill open and unpaid.
- **How it is kept:** the dish moves into an order of its own, linked to the
  first by `orders.split_from` (migration 78), and that order is cancelled the
  usual way. The bill, tax, reports and stock already leave cancelled orders
  out, so no money rule changes. The guest's page shows the dish as cancelled.
- **Paper:** a CANCELLED slip with that dish only, under the number of the
  order it came from, at the station that dish prints at.
- A dish with its own item discount is cancelled whole, not in part.
- A takeout order's bill discount is worked out again on what is left, by the
  rule used when it was placed.

## 2. Expected results (LC-nn)

| ID | Case | Expected | Outcome |
|---|---|---|---|
| LC-01 | Kitchen and Orders, an order of several dishes | A Cancel button on every dish that names it; a quantity only when there is more than one | PASS (test_line_cancel) |
| LC-02 | Cancel one dish of three | The order keeps the other two and its status; the dish is cancelled with the reason and staff name | PASS (test_line_cancel) |
| LC-03 | The bill | Total and tax drop by that dish exactly | PASS (test_line_cancel) |
| LC-04 | Stock | Only that dish's stock comes back | PASS (test_line_cancel) |
| LC-05 | The slip | CANCELLED, the first order's number, that dish only, at its own station; the order's slip printed again leaves the dish out | PASS (test_line_cancel) |
| LC-06 | 1 of 3 portions | 2 stay on the order and the bill; 1 comes back to stock; the slip says 1 | PASS (test_line_cancel) |
| LC-07 | The same post twice | The second changes nothing and says the order changed | PASS (test_line_cancel) |
| LC-08 | The last remaining dish | The order itself is cancelled, no second order | PASS (test_line_cancel) |
| LC-09 | Bill requested, ready or paid order; an order waiting for its online payment; a whole order without a reason; no dish; a line of another order | Refused, nothing changes | PASS (test_line_cancel) |
| LC-10 | Options and a note on the dish | Go with it to the cancelled order and its slip | PASS (test_line_cancel) |
| LC-11 | Takeout with a bill discount | Discount, tax shares and total as if placed without the dish; the guest's status page still finds the order | PASS (test_line_cancel) |
| LC-12 | An item-discounted dish | Whole only; the bill drops by its discounted price | PASS (test_line_cancel) |
| LC-13 | Whole order | As before | PASS (test_line_cancel) |
| LC-14 | Day report, paid afterwards | Sales equal the bill paid | PASS (test_line_cancel) |
| LC-15 | 390/768/1440, EN and JA, light and dark | Fits, no console errors, works by tapping; Go back changes nothing; the window outlasts a refresh | PASS: 29 browser checks |

## 3. Deploying while the restaurant is open (owner, 2026-12-31)

Orders already in the database can be cancelled dish by dish, and the update
may go in during service. Rehearsed on dev: orders placed and slips printed by
the running old build, then the new build started on the same database.

| ID | Case | Expected | Outcome |
|---|---|---|---|
| LC-16 | An order placed before the update | One dish cancels; bill, stock and slip as LC-02..LC-05; the sign-in survives | PASS (rehearsal) |
| LC-17 | A page opened before the update, its old "Cancel order" pressed after | The whole order is cancelled, as that button says | PASS (rehearsal) |
| LC-18 | The old build still running once migration 78 is in | Orders, kitchen moves and cancels keep working | PASS (rehearsal) |
| LC-19 | An existing table order with a discount figure from a reopened bill | Its total drops by the dish's price only | PASS (test_line_cancel) |
| LC-20 | A Kitchen display or Orders board left open through the update | At its next refresh it loads itself again, once, so a dish's Cancel always asks first | PASS (rehearsal, in a browser) |

Notes:

- Reports count a cancelled dish as one cancelled order, as they would a
  cancelled round.
- The server does not start on a database with a migration it does not know.
  Going back to the previous release after migration 78 therefore needs the
  backup restored, which loses the orders taken since.
- A Kitchen display that reloads itself may need one tap before its sound
  alert can play again (a browser rule).
