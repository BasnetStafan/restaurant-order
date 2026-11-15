# Workbook — printing against the fake printer (T1 Stage 2)

Suite: `scripts/test_printing.sh`, against
`scripts/fake_printer.py` listening on :9100 (the
established stand-in; real hardware proof is Session 6).
Design sources: RESTAURANT_ORDER_SPEC (Kitchen print: an
order commits in ONE transaction together with its
print_jobs rows — no order can exist without a print job;
the supervised worker retries with backoff, then raises a
red alert on the staff floor screen; routing by item —
food to the kitchen printer, drinks to the counter
printer; ticket content: table number large, time, order
id, items and quantities, options, allergy notes; a
reprint is a new job stamped as a reprint; a staff cancel
prints a cancellation ticket; Billing: on full payment a
receipt job is created for the counter printer and the
cash drawer kicks for counter cash only) and the Session 3
record (retries at 10/20/40/80/120 s, failed after 8
attempts; the routing decision is snapshotted onto the
order lines so reprints follow the original routing).

Both configured printer hosts are 127.0.0.1 in dev, so one
listener receives both targets; the suite tells targets
apart by ticket content and by the job rows.

| ID | Scenario | Expected result |
|---|---|---|
| P-01 | Place a dine-in order with a kitchen item | A kitchen ticket is delivered to the printer containing the table label, the order id, the item name and its quantity; the job row ends printed |
| P-02 | The same order also holds a counter item | A separate counter ticket carries the counter item; the kitchen ticket does not contain it (and vice versa) |
| P-03 | Place a pay-at-pickup takeout order | Its ticket carries the pickup number and the takeout marker |
| P-04 | Staff reprints an order | A NEW job (kind reprint) is delivered, stamped 【再印刷】 |
| P-05 | Staff cancels a placed order | A cancellation ticket is delivered (キャンセル) for the order |
| P-06 | A session is settled with counter cash | A receipt is delivered for the session containing the shop name and the tax breakdown; the receipt bytes contain the drawer-kick pulse (ESC p) |
| P-07 | A session is settled with an external card | A receipt is delivered; its bytes contain NO drawer-kick pulse |
| P-08 | The printer is down when an order is placed | The job stays pending and its attempt count grows on the backoff schedule with the error recorded; ordering itself is unaffected |
| P-09 | The printer comes back while a job is retrying | The job is delivered and ends printed (recovery without staff action) |
| P-10 | A job that has already failed 7 times fails its 8th attempt | The job is marked failed, and the staff orders board shows the failure (failed alert / "print failed" badge) |
| P-11 | Every order placed in this suite | Has at least one print job row (the one-transaction invariant) |
| P-12 | Two orders placed while the printer is down, both burned one retry, then the printer returns | The earlier order's ticket is delivered before the later one's (the worker claims due jobs strictly by id — "ordered paper matters more than throughput", print_job_repository) |
| OPEN-1 | The exact retry wall-clock schedule end-to-end (10+20+40+80+120+… ≈ 8.5 min to failed) | The design fixes the schedule and the 8-attempt ceiling; the suite proves progression + recovery with the real printer down (P-08/P-09) and the failed flip from a seeded 7-attempt job (P-10), rather than holding the suite open for the full schedule |
