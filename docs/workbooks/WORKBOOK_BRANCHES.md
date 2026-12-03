# WORKBOOK_BRANCHES — W1 Branches (platform programme)

Design and expected results, written before the build (Basnet's
workbook-first rule). Source spec: the platform PLAN.md W1 section.
Suite: scripts/test_branches.sh (BR-xx below). Migrations 31–33.

## Design decisions

D1. **Branch 1 "Main"** is created by migration 31 and every
existing row is backfilled to it. With exactly one branch, the
customer surface is byte-identical and every staff flow behaves
as today. The only staff-visible additions in the one-branch
world are: a Branches link at the foot of the Shop Profile page,
and a Home branch field on the staff account forms (defaults to
Main). The layout branch switcher renders only when two or more
active branches exist.

D2. **Working branch resolution** — server-side, fresh on every
request, through one helper (`session::working_branch`): the
staff session's stored selection when it names an active
branch, else the staff member's home branch when active, else
the default branch (lowest-id active branch). A client-supplied
branch id is never trusted: the switch endpoint validates the
posted id against the branches table (must be active) before
storing it in the session, and no query takes a branch from
request parameters.

D3. **Home branch** — `staff.home_branch_id` (NOT NULL, default
branch 1), set on BOTH account forms (create and edit, CR-20
discipline) and written inside the account save transaction.
W1 does not restrict switching by home branch — any signed-in
staff member may switch the working branch; named-role
restrictions are W2's work. A fresh login starts at the home
branch (no stored selection).

D4. **Menu items** carry `branch_id` denormalised from their
category: the repository derives it from `menu_categories` in
SQL on insert and update, so an item can never disagree with
its category. Category CRUD is working-branch scoped, so an
item can never be moved into another branch's category (the
category lookup itself is branch-scoped and refuses).

D5. **Takeout** — the public takeout front belongs to the
default branch: its menu, placement, daily pickup sequence and
status lookup all scope to it. The counter register's takeout
works on the working branch (drafts carry `branch_id`; pickup
numbers are a per-branch daily sequence).

D6. **Dine-in** — branch flows from the table: token →
`dining_tables.branch_id` → `table_sessions.branch_id` →
`orders.branch_id`. The staff register lists only
working-branch tables; staff billing refuses (404) a session
whose branch differs from the working branch.

D7. **Money rows are stamped, never passed**: `payments.
branch_id` and `refunds.branch_id` are derived in SQL at
insert from the owning session/order/payment, so no caller
can stamp the wrong branch. Register closings are unique per
(branch_id, business_date); the closed-date guard is per
branch (closing branch B's date never blocks branch A). The
business-day cutoff is read from the working branch's own
shop profile.

D8. **Per-branch singletons** — `shop_profile` and
`printer_settings` hold one row per branch (`branch_id`
UNIQUE); the existing rows become branch 1's. Customer
footer/info pages read the context branch's profile (dine-in:
the table's branch; takeout/home/info: the default branch).
The receipt shop name is the branch of the session/order
being printed. CloudPRNT polls are matched to the branch
whose printer settings carry the station's credentials/MAC,
and a station only claims its own branch's jobs.

D9. **Print jobs** gain no column (not in the plan): the
worker resolves a job's branch through its owner row (order,
session, closing or refund) and loads that branch's printer
settings.

D10. **Deliberately global** (unchanged): notices, content
pages, option groups/values, the staff audit log, payment
alerts. Staff calls hang off table sessions; board display
joins through the session, so calls inherit session scoping.

D11. **Branch CRUD** at `/admin/branches` (settings-gated):
list, create (Japanese name required; English name, address,
phone optional), edit, activate/deactivate. Deactivation is
refused when it would leave zero active branches. A table on
an inactive branch refuses new customer sessions exactly
like an inactive table. Audit actions: `branch.create`,
`branch.update`, `branch.activate`, `branch.deactivate`.

D12. **Branch identity on the QR stand** (plan W1/W9
overlap): the QR sheet for a table shows its branch name
beside the table label when the shop has more than one
branch; with one branch the sheet is unchanged.

## Expected results (test_branches.sh)

| ID | Check | Expected |
| --- | --- | --- |
| BR-01 | Branch CRUD as the settings holder: create "Annex", rename it, deactivate it | Rows land with the posted values; the list shows them; audit rows `branch.create`/`branch.update` exist |
| BR-02 | `/admin/branches` as staff without `settings` | Refused (redirect/403), no branch created |
| BR-03 | Switcher with two active branches: POST the switch to Annex, load categories; switch back | Categories page shows Annex context after the switch (empty list), Main context after switching back; the switcher renders on admin pages only while ≥2 branches are active |
| BR-04 | Menu isolation: category + item created in Annex | Invisible in Main's staff lists and in Main's customer/register menus, and vice versa |
| BR-05 | Cross-branch direct access: open the Annex item's edit URL while working in Main | Refused without data (404/error page); the item is unchanged |
| BR-06 | Table + QR isolation: table created in Annex; scan its token as a customer | The customer menu shows Annex items only; Main's tables list never shows the Annex table |
| BR-07 | Order + report isolation: dine-in order placed on the Annex table | The orders board in Main does not list it; in Annex it does. The day report in Annex includes its total; Main's day report excludes it |
| BR-08 | Register isolation: set a float in Annex; Z-close today in Annex | Main's cash page shows no Annex float; Main can still record a cash movement for today (its date is not closed); the closing row carries branch_id = Annex |
| BR-09 | Home branch: fixture staff with home branch Annex signs in fresh | Their first categories page is Annex context without any switch |
| BR-10 | Cross-branch billing: open the billing detail of an Annex session while working in Main | 404; no session data rendered |
| BR-11 | Data integrity after migration | Zero NULL `branch_id` in every scoped table; pre-migration row counts and money totals unchanged |
| BR-12 | Single-branch regression | The full pre-existing battery passes at its W0 baselines (run outside this suite) |
