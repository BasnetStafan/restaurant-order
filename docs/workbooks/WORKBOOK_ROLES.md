# Workbook — named roles & RBAC (platform programme W2)

Suite: `scripts/test_rbac.sh` (checks RB-*), plus extensions
to `scripts/test_staff.sh` (checks S-28..S-31). Design sources:
PLAN.md W2 (the spec), AUDIT.md §6 (3 permission keys today,
every login opens every login-gated page, no kitchen/service
split, no session admin, no self-service password change),
the mission's seven roles, and Basnet's standing rules
(workbook-first; no silent access changes; server-side gates
only; long selects pair with a search input; submits disable
in flight).

## 1. Permission catalogue v2 (11 keys)

The three existing keys keep their meaning and their gates,
byte for byte:

| Key | Label | Gates (unchanged) |
|---|---|---|
| `order_update` | Counter order entry | counter entry (all handlers), billing discount |
| `settings` | Settings & staff accounts | staff accounts, printers, branches |
| `register_admin` | Register closing, cash & refunds | register cash/closing, billing unlock/void/refund, order void/refund |

Eight NEW area keys gate the surfaces that are login-only
today. A gate below names the ONLY key(s) that open it from
W2 on; every check stays server-side, read fresh per request
(`staff_auth::has_permission` / `has_any_permission`), exactly
like the existing gates.

| Key | Label | Gates (new) |
|---|---|---|
| `menu` | Menu management | categories, items (+ sold-out, image), options registry & attachment |
| `orders` | Orders board | orders board list/advance/cancel/reprint/calls/payment-alerts (any of `orders`/`service`/`kitchen`) |
| `service` | Service (floor) | orders board (same any-of gate); the W7 service view will gate on this |
| `kitchen` | Kitchen display | orders board (same any-of gate); the W7 KDS will gate on this |
| `billing` | Billing | billing list/detail/start/pay/receipt reprint (discount stays `order_update`; unlock/void/refund stay `register_admin`) |
| `tables` | Tables & QR | tables list/create/rename/regenerate/active, QR sheet |
| `content` | Shop content | shop profile, notices, content pages |
| `reports` | Sales reports | reports day/items/categories/range |

Deliberately NOT gated in W2 (documented, invariant-driven):
the dashboard/home (every role needs a landing page) and the
audit log page (read-only; gating it behind an existing key
would revoke it from current holders, and no area key fits;
W12 may revisit).

## 2. ACCESS INVARIANT (the migration contract)

Migration 34 must neither grant nor revoke any existing
account's EFFECTIVE access. Mechanism:

- The `permissions` column of every existing staff row gains
  exactly the eight new keys (set union, existing keys and
  order preserved). Every surface those keys gate was
  reachable by ANY signed-in account before W2, so the
  backfill restores precisely today's reach — no more
  (the three old gates are untouched, and no existing key is
  added), no less (every login-only surface stays reachable).
- `staff.role` is added NULL for every existing account
  ("Custom"): W2 assigns no role to anyone unasked.
- Proof: a before/after dump of (id, email, is_active,
  permissions) for all staff rows; after = before ∪ {8 keys}
  for every row, and the RB suite's matrix run against a
  pre-W2-shaped account (the bootstrap admin) still passes
  the pages it passed before.

## 3. Roles (named bundles over the catalogue)

A role is a PRESET applied at account save: when a role is
chosen on the account form, the server stores the bundle as
the account's permission set (checkbox state is ignored) and
stores the role key on the row. With "Custom" chosen, the
checkboxes rule, exactly as today, and the role is NULL. The
stored grant set remains the ONLY input to request-time
checks — roles never become a second check path.

| Role key | Label | Bundle |
|---|---|---|
| `super_admin` | Super Administrator | all 11 keys |
| `owner` | Restaurant Owner | all 11 keys |
| `branch_manager` | Branch Manager | all except `settings` (10) + home-branch restriction (§4) |
| `administrator` | Administrator | all except `settings` (10) |
| `cashier` | Cashier | `order_update`, `billing` |
| `kitchen` | Kitchen Staff | `kitchen` |
| `service` | Service Staff | `service`, `orders` |

Notes: Super Administrator vs Owner converge on one bundle
in this single-install system (the bootstrap account is the
super administrator; a fresh bootstrap is created with all
keys and role `super_admin`). Administrator is "all but
staff management": at today's key granularity that is the
`settings` key, which also carries printers and branches —
recorded here so the bundle is a decision, not an accident.
Cashier holds no `orders` key (plan-literal): the register
flow (counter entry → billing) never needs the board.

## 4. Branch Manager restriction

An account whose stored role is `branch_manager` works ONLY
in its home branch:
- `session::working_branch` ignores any session branch
  selection for them and resolves the home branch;
- the layout's branch switcher offers them no other branch
  (single-option list → the switcher does not render);
- the branch switch endpoint ignores a switch away from
  home (defence in depth; resolution already ignores it).
Other roles switch freely, as today (W1 behaviour).

## 5. Role assignment guards

- Only `settings` holders reach the account forms at all
  (existing gate, unchanged) — so only they assign roles.
- Role changes are audit-logged: create writes `staff.create`
  (as today); an edit that changes the role adds "role
  updated" to the `staff.update` detail (D14 convention: one
  row naming every effect).
- Last-settings guard (new, extends the existing lockout
  philosophy): an edit is refused (conflict, nothing stored)
  when it would leave ZERO active accounts holding
  `settings` — by unticking `settings`, by applying a role
  whose bundle lacks it, or by deactivating the holder.
  Self-deactivation and last-active guards stay as they are.

## 6. Self-service password change

`GET/POST /admin/account/password`, any signed-in staff
member (no permission key). Fields: current password, new
password, confirmation. Expected: a wrong current password
is refused with a field error and nothing changes; a new
password under 12 characters or a mismatched confirmation
is refused; on success the hash is replaced, the change is
audited (`staff.password_change`, actor = target = self),
the old password no longer signs in and the new one does.
The page is linked from the sidebar footer ("Change
password", beside Log out).

## 7. Admin session view

`GET /admin/staff/sessions` + `POST /admin/staff/sessions/revoke`,
both behind the existing `settings` gate. The list shows
every unexpired STAFF session (the store-table (`tower_sessions.session`) row whose
record carries a staff ID; customer phone sessions never
appear and can never be revoked here): staff name + email,
expiry (JST), and a "This session" marker on the viewer's
own. Revoking deletes the session row; the revoked member's
next request resolves as signed out (the S-14 mechanism).
Refusals: revoking your own current session (use Log out),
revoking a record that is not a staff session, revoking an
unknown ID. Every revocation is audited
(`staff.session_revoke`, target = the session's staff
account). Linked from the sidebar (Staff section) and the
staff list page.

## 8. Display filtering (never the gate)

The sidebar and the home tiles show a section only when the
signed-in member passes that section's gate (the §1 map;
dashboard and audit stay always-visible). This is display
only — §1's server-side checks are the enforcement, and the
RB suite proves refusal with direct URLs, not by reading
the sidebar.

## 9. Migration 34 sketch

```sql
ALTER TABLE staff ADD COLUMN role TEXT;
CREATE INDEX idx_staff_role ON staff (role);
UPDATE staff SET permissions = permissions || ARRAY(
  SELECT k FROM unnest(ARRAY['menu','orders','billing','tables',
    'content','reports','kitchen','service']) AS k
  WHERE NOT (k = ANY(permissions)));
```
Additive only; no grant storage change; no role backfill.

## 10. Expected results — test_rbac.sh (RB)

Fixtures (created through the real account form by the
bootstrap admin): one account per role (kitchen, cashier,
service, branch_manager with home branch = a second branch
created for the suite, administrator, owner, super_admin)
plus a Custom account with nothing ticked. Page matrix uses
GET status: 200 = opens, 403 = the permission page.

| ID | Scenario | Expected result |
|---|---|---|
| RB-01 | Kitchen opens the orders board | 200 (the `kitchen` key passes the board's any-of gate) |
| RB-02 | Kitchen opens billing, register cash, day closing, reports, items, tables, content, staff, printers | 403 on every one |
| RB-03 | Kitchen POSTs an item create and a billing payment | 403 on both; no item row, no payment row (DB) |
| RB-04 | Kitchen advances an order on the board | Not refused (redirect); the order's status moved |
| RB-05 | Cashier opens counter entry and billing | 200 on both |
| RB-06 | Cashier opens the orders board, register cash, reports, items, tables, staff, printers | 403 on every one (register surfaces need `register_admin`; staff/printers need `settings`) |
| RB-07 | Cashier POSTs a staff account create | 403; no account row (DB) |
| RB-08 | Service opens the orders board and advances an order | 200; advance not refused |
| RB-09 | Service opens billing and counter entry | 403 on both |
| RB-10 | Branch Manager opens orders, billing, counter entry, tables, register cash, reports, items, content | 200 on every one |
| RB-11 | Branch Manager opens staff, printers, branches | 403 on every one (no `settings`) |
| RB-12 | Branch Manager attempts a branch switch away from home, then opens the items list | Still sees the home branch's items, not the other branch's (working branch pinned) |
| RB-13 | Administrator opens register cash, reports, items, billing, counter entry | 200 on every one |
| RB-14 | Administrator opens staff, printers, branches | 403 on every one |
| RB-15 | Owner and Super Administrator open staff, printers, branches, register cash | 200 on every one |
| RB-16 | Custom (no grants) opens dashboard and audit | 200 on both |
| RB-17 | Custom (no grants) opens orders, billing, counter entry, items, reports, tables, staff | 403 on every one |
| RB-18 | Create with role Cashier | Stored permissions are exactly {order_update, billing} and role = `cashier` (DB); the staff list shows the Cashier role label |
| RB-19 | Edit the Cashier (name only, role unchanged) | Grants and role unchanged (CR-20: no key wiped by an edit) |
| RB-20 | Edit the Cashier to Custom with only Billing ticked | Stored permissions = {billing}, role NULL (DB) |
| RB-21 | Edit an account from Custom to role Kitchen | Stored permissions = {kitchen}, role = `kitchen` (DB); a `staff.update` audit detail names the role change |
| RB-22 | Last-settings guard: with the other settings fixtures deactivated, the admin edits their own account unticking Settings | Refused with the guard message; the admin still holds `settings` (DB) |
| RB-23 | Cashier changes own password with a wrong current password | Refused; the old password still signs in |
| RB-24 | Cashier changes own password correctly | `staff.password_change` audited; old password refused at login, new password admitted |
| RB-25 | Admin opens the session list | 200; the signed-in fixtures' sessions are listed with their accounts; own session marked |
| RB-26 | Kitchen opens the session list / posts a revocation | 403 on both |
| RB-27 | Admin revokes the Kitchen session | The kitchen jar's next board request no longer answers 200 (signed out); `staff.session_revoke` audited |
| RB-28 | Admin tries to revoke their own current session | Refused; the admin is still signed in |
| RB-29 | Sidebar/home for Kitchen | Orders shown; billing/register/staff entries absent (display only — RB-02/RB-03 are the enforcement proof) |

## 11. Expected results — test_staff.sh extensions

| ID | Scenario | Expected result |
|---|---|---|
| S-28 | The register and edit forms | A role picker lists the seven roles plus Custom; the staff list shows a Role column |
| S-29 | Register with role Cashier chosen | The stored set is the Cashier bundle and the role is stored (DB) |
| S-30 | Register Custom with the Reports key ticked, then edit the display name only (role left Custom, checkboxes as rendered) | The Reports key survives the edit (CR-20 for new keys) |
| S-31 | Edit an account's role from Custom to Service | The stored set becomes the Service bundle (DB) |

## 12. New English strings (for the W3/W11 i18n sweep)

Role picker: "Role", "Custom (individual permissions)",
the seven role labels, "Choosing a role applies its
permission bundle when you save. Custom keeps the ticked
permissions below." Permission labels: the eight in §1.
Sessions page: "Active Sessions", "Staff member", "Expires",
"This session", "Revoke", "Revoke session", refusal texts.
Password page: "Change Password", "Current password",
"New password", "Confirm new password", the refusal texts.
Guard: "At least one active account must keep the settings
permission." Nav: "Active Sessions", "Change password".
