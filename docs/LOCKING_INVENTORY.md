# Locking and Concurrency Inventory — restaurant-order

- **Written:** 2026-11-21, from a sweep of the staff admin's
  form surfaces and every repository UPDATE site, as the
  working document for the lost-update guard port (Basnet's
  direction 2026-11-20: the EC form-ticket programme,
  agentic-commerce `b7200b9`, applied here too).
- **Status markers:** "guarded" = the form-ticket guard is
  built and suite-proven; "by construction" = the write is
  already conditional/locked so no ticket is bolted on;
  "not applicable" = no think-time full-form edit exists,
  with the reasoning.

## 1. The failure shape this programme answers

The lost update over think-time: an edit form is rendered
from a record, the human edits for minutes, and the submit
writes absolute values — a second tab (or a second staff
member) that saved in between is silently overwritten. Row
locks cannot help: they serialise the two save statements
(milliseconds), not the minutes the forms were open. Only a
version check that travels with the form — an Optimistic
Offline Lock — closes this gap.

## 2. The mechanism (ported from agentic-commerce)

- **Form ticket** (`app/src/services/form_ticket_service.rs`,
  a port of EC's service of the same name): each render of a
  guarded form mints a one-time random ticket; the session
  keeps the ticket note — scope (which record) and stamp
  (the record's `updated_at` at render time, epoch
  microseconds) — server-side. The form carries only the
  meaningless ticket; `updated_at` NEVER travels in the form
  (Basnet's 2026-11-17 ruling in EC). Submit spends the
  ticket: unknown, replayed, expired or wrong-scope tickets
  match nothing and the save is refused. Tickets are capped
  per session, oldest evicted first; the cap is the
  `form_ticket_limit` config field (code default 1024;
  EC: 10) because the tables list mints one ticket
  per row for its inline rename forms — the cap must
  cover a whole list, times the renders a session may
  hold at once (a first cut at 64 silently starved
  rows beyond the last 64 minted; their fresh tickets
  were refused as stale, caught by the LK-09 suite
  case). The dev `config.toml` sizes the field to
  8192: the dev database carries ~600 test tables, and
  on 2026-11-21 LK-09 starved again at 1024 with three
  list renders in flight (fix pass, CR-29). The
  mechanism is unchanged, the cap is sized to the
  data it must cover.
- **CAS write**: the guarded UPDATE carries the stamp in
  its WHERE (`AND updated_at = $stamp`). Zero rows affected
  means the record moved after the form was rendered: the
  service answers `AppError::Conflict` with the one shared
  wording (`messages::STALE_FORM_MESSAGE`) and the
  controller redirects back to the record's own edit page,
  which reloads the fresh values under a fresh ticket. A
  deliberate second save from there is an informed
  overwrite; a stale one can never land silently. A missing
  record answers the surface's existing not-found.
- **Spend atomicity (CR-28)**: spending a ticket is a
  session read-modify-write, not an atomic operation:
  two submits racing on one ticket can both pass the
  ticket gate. Safety does not rest on the ticket — it
  rests on every guarded write being a CAS: the second
  submit's UPDATE still misses on the moved stamp and
  is refused as stale. A surface whose write is not a
  CAS must never rely on the ticket alone.
- **Stamp discipline**: every guarded table's `updated_at`
  is maintained by a `trg_*_set_updated_at` BEFORE UPDATE
  trigger — printer_settings included since migration
  20261114000020 (fix pass, CR-04; its upsert SQL no
  longer hand-stamps) — so ANY write — including quick
  toggles — moves the stamp and invalidates open forms. Standing rule: a new full-form
  edit surface is guarded the same way before it ships; a
  new write path to a guarded table needs no stamp code
  (the trigger has it) but must not bypass the guard.

## 3. Guarded surfaces (form ticket + CAS)

| Surface | Form | Scope | Stamp |
|---|---|---|---|
| Menu item edit | /admin/items/{id}/edit | `item:{id}` | menu_items.updated_at |
| Category edit | /admin/categories/{id}/edit | `category:{id}` | menu_categories.updated_at |
| Option group edit | /admin/options/{id} | `option_group:{id}` | option_groups.updated_at |
| Shop profile | /admin/content/shop | `shop_profile` | shop_profile.updated_at |
| Notice edit | /admin/content/notices/{id}/edit | `notice:{id}` | notices.updated_at |
| Content page edit | /admin/content/pages/{id}/edit | `content_page:{id}` | content_pages.updated_at |
| Staff account edit | /admin/staff/{id}/edit | `staff:{id}` | staff.updated_at |
| Table rename (inline, list) | /admin/tables | `table:{id}` | dining_tables.updated_at |
| Printer setup | /admin/printers | `printer_settings` | printer_settings.updated_at |

Notes per surface:

- **Staff account edit** composes several writes
  (profile, optional password, active flag, permissions).
  All of them run in ONE transaction (fix pass,
  CR-03): the always-run profile UPDATE carries the
  CAS and runs first inside it, so a stale form rolls
  the whole transaction back and nothing is written —
  no side write can land for a refused save, and no
  racing save can interleave between the profile write
  and the side writes. Note the permissions write
  REPLACES the stored set wholesale with the submitted
  checkboxes (CR-20): an unchecked box is a revocation,
  on this form and on the create form alike.
- **Printer setup** is a single-row upsert; the CAS rides
  the ON CONFLICT DO UPDATE's WHERE clause.
- **Table rename** is a one-field inline form on the list.
  It is guarded like the rest (the list mints one ticket
  per row) — a stale list tab cannot silently rename over
  a fresher label.

## 4. Already safe by construction (no ticket)

- **Order status advance and cancel**
  (/admin/orders/{id}/advance and the cancel action):
  `order_repository::set_status` is an expected-status
  CAS — `UPDATE ... WHERE id = $1 AND status = $expected`,
  returning whether it landed; the handler treats a miss
  as a conflict, never a silent overwrite. Two staff
  advancing the same order race on the status itself.
- **Order placement** (phone and counter entry alike):
  `ordering_service` locks the table session row
  FOR UPDATE and re-checks the bill freeze inside the
  lock, so two placements on one session serialise and
  the frozen-bill rule is evaluated on fresh state.
- **Counter-entry cart adds** are additive action posts
  against the session's shared cart (the same cart the
  customer's phone writes), not full-form record edits;
  quantities merge in the cart, and placement — the
  committing step — is the locked path above.
- **Print jobs**: the worker and the CloudPRNT claim both
  take jobs with conditional status UPDATEs (pending →
  claimed/printed with token and status predicates in the
  WHERE); a job is taken exactly once.
- **Billing (start / pay / unlock)**: money path. Writes
  run against the frozen bill snapshot with their own
  conditional flips; per the brief for this programme,
  money rules and the freeze semantics are NOT changed
  here, and no overwrite hazard was found on these paths
  (payments are append-only rows; the snapshot is written
  once at freeze time under the session lock).

## 5. Not applicable, with reasoning

- **Create forms** (item, category, group, notice, page,
  staff, table): nothing exists to overwrite; EC's stance
  — the ticket field stays empty and is never consumed.
- **Deletes**: single-purpose action posts with their own
  confirm semantics; a delete racing an edit makes the
  edit's save answer not-found (or stale), never a
  resurrection.
- **Quick toggles and single actions** (sold-out flip,
  table activate/regenerate-token, item image upload /
  remove, option value add/remove, item-option
  attach/detach/reorder): action posts against the
  current record, not think-time forms. They still move
  the record's stamp via the trigger, so an edit form
  left open across a toggle refuses its next save —
  the EC behaviour matrix's T5.
- **Dashboard**: read-only (counts + audit log), no form.
- **Customer surfaces**: carts and orders are
  owner-scoped action posts (the table session's token,
  the takeout cart key); there is no customer record-edit
  form. The bill request freezes under the session lock
  (section 4).

## 6. Proof

Workbook: docs/WORKBOOK_LOCKING.md (LK-01..LK-13). Suite:
scripts/test_locking.sh — all nine guarded surfaces (menu
item, category, table rename, shop profile, staff account
including the permissions column, printer settings,
option group, notice, content page), plus the
order-advance CAS: two-tab stale save refused, two-session
stale save refused, replayed ticket refused, fresh save
succeeds, and the refusal leaves the first save's stored
values intact. The option-group, notice and content-page
cases (LK-11..LK-13) and LK-06's permissions assertion
were added by the 2026-11-21 fix pass (CR-13/CR-14).

## 7. As built (2026-11-21)

All nine surfaces in section 3 are guarded as designed;
no migration was needed (the ticket store is the existing
session table, and every guarded table already carries a
trigger-maintained `updated_at`). Results:
scripts/test_locking.sh 11 passed / 0 failed (LK-01..
LK-10 plus setup); scripts/check.sh ALL CHECKS PASSED
(80 unit tests, including the ported SetStamp tests);
regression at baseline — staff 26/0, counter entry 18/0,
printer settings 9/0, CMS 18/0, options 19/0, printing
19/0, billing 25/0, dine-in 33/0, takeout 22/0.

Fix pass (2026-11-21, code review CR-03/CR-04/CR-13/
CR-14/CR-20/CR-27..CR-31): the staff edit's writes are
transactional behind the CAS (section 3), printer_settings
gained its trigger (migration 20), the ticket cap became
the `form_ticket_limit` config field, and the suite grew
to 14 passed / 0 failed (LK-01..LK-13). Full record:
docs/CODE_REVIEW_2026-11-21.md, fix-pass appendix.

Two build findings worth keeping:

- The ticket cap had to fit the tables list: at 64, rows
  beyond the last 64 minted had their fresh tickets
  evicted before submit and were refused as stale
  (section 2; the cap is 1024).
- Guarding a form changes its contract for the suites:
  every suite helper that posts an edit now harvests the
  ticket from the edit page it already fetches for CSRF
  (staff account edits in test_staff / test_counter_
  entry / test_printer_settings, the printers save in
  test_printer_settings, spost in test_cms and
  test_options). New suite helpers must do the same.
