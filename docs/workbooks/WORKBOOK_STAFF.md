# Workbook — staff accounts & login (T1 Stage 2)

Suite: `scripts/test_staff.sh`. Design sources:
RESTAURANT_ORDER_SPEC (Session 1: staff login with throttle,
bootstrap from the STAFF_EMAIL/STAFF_PASSWORD pair only while
the table is empty, append-only audit log), Phase E rulings
(register/edit/activate with self-deactivation and
last-active guards; no delete path), RESTAURANT_AUDIT §9
(throttle logic verified: pair 5 failures / 15 min → 15-min
lock, IP 20 / 60 min → 60-min lock, locks never extend,
success clears the pair only; deactivated accounts get the
same generic message as a wrong password; deactivation takes
effect on live sessions immediately) and audit S5 (single
role is the documented design, not a defect).

One row per scenario, one expected result per row. Rows
marked OPEN are design-silent: no suite check encodes them.

| ID | Scenario | Expected result |
|---|---|---|
| S-01 | Signed-out visitor opens /admin | The login form is served (200) with a CSRF token |
| S-02 | Login POST without a CSRF token | Refused (403); no session is created |
| S-03 | Login with a wrong password | Refused with the generic failure message; protected pages stay unreachable |
| S-04 | Login with the bootstrap account's correct credentials | Admitted; the dashboard and the orders board answer 200 |
| S-05 | Signed-out visitor opens a protected page (/admin/staff) | Not served (redirect to the login form) |
| S-06 | Register a new staff account (valid name, email, 12+ char password) | Account exists, active; a `staff.create` audit row names the acting staff member |
| S-07 | The new account logs in | Admitted; dashboard answers 200 |
| S-08 | Register with an email that already exists | Refused; exactly one account row carries that email |
| S-09 | Register with a password shorter than 12 characters | Refused; no account is created |
| S-10 | Edit an account's display name | The new name is stored; a `staff.update` audit row is written |
| S-11 | Reset an account's password through the edit form | The old password no longer logs in; the new one does; a `staff.password_reset` audit row is written |
| S-12 | Edit an account leaving the password blank | The current password keeps working |
| S-12b | Edit an account with the home-branch field left out (owner, 2026-12-26) | The rest saves; the account keeps its current home and is never moved to the default branch (branch 1). **PASS 2026-12-26**: before the fix the account moved from its branch to branch 1 (red); after it, home unchanged |
| S-13 | Deactivate an account, then log in with its correct password | Refused with the same generic message as a wrong password |
| S-14 | Deactivate an account that holds a live session | That session loses access immediately |
| S-15 | Deactivate an already-deactivated account's peer, then reactivate the deactivated account | Reactivation works; the account can log in again; `staff.activate` is audited |
| S-16 | The signed-in staff member deactivates their OWN account | Refused ("cannot deactivate your own account"); the account stays active and usable |
| S-17 | Bootstrap discipline: the app has booted many times over a non-empty staff table | Exactly one account row carries the bootstrap email (bootstrap never re-runs or duplicates) |
| S-18 | Five failed logins for one account, then a sixth attempt with the CORRECT password | The sixth attempt is refused (the pair is locked); the refusal is the throttle shape, not a credential error |
| S-19 | While one account's pair is locked, a different account logs in | Admitted (the lock is per account+IP pair, not global) |
| S-20 | A staff account WITHOUT the settings permission opens the account list, the register form or an edit form, or posts a create/edit (RP-02) | Refused with the 403 permission page on GET and POST alike; no account is created and no stored value changes |
| S-21 | A staff account WITH the settings permission uses the account screens (RP-02) | List, register and edit all work exactly as S-06/S-10 describe |
| S-22 | Fresh deployment: the first account is created from the STAFF_EMAIL/STAFF_PASSWORD pair on an empty staff table (RP-02) | The bootstrap account holds EVERY permission (order_update and settings), so the owner can administer accounts, printer setup and the register from the first login. Proven by a scratch-database boot in the 2026-11-22 batch record (the live table is never emptied for a suite) |
| S-23 | Create a table (or regenerate a token), then open the printable QR sheet (F-7, Batch 3b) | The tables page shows the one-time URL with its QR code inline and keeps showing it while the flash lives; the QR sheet (/admin/tables/qr) shows the table label, a large QR code for the URL and the URL itself, prints without the staff chrome, and CONSUMES the one-time display — back on the tables page no URL is shown, and opening the sheet again redirects to the list. The QR is generated server-side as SVG (the qrcode crate, already a dependency); the server still stores only the token's hash |
| S-24 | Open the Audit Log page (/admin/audit), filter by an action text (e.g. order.cancel), and page through (F-8, Batch 3b) | All recorded audit entries are listed newest first — not just the dashboard's latest 10 — with time (JST), staff, action, target and detail; the filter matches the action and the target kind as a case-insensitive substring; paging uses the shared admin pager at the staff page size and carries the filter |
| S-25 | Staff UI language and currency consistency (F-9, Batch 3b) | The combobox's empty state reads "No matching items" (English, like the rest of the staff UI), and every JavaScript-rendered yen amount (the price-change confirmation, the billing change readout) uses the full-width ￥ (U+FFE5), the same glyph the server renders |
| S-26 | Items list: type part of an item's name into the Name search and filter (F-10, Batch 3b) | The list narrows server-side to items whose Japanese OR English name contains the text (case-insensitive substring); the category filter and the search combine, the pager carries both, and % or _ typed in the search matches literally, not as a wildcard |
| S-27 | Any admin page's HTML head (F-11, Batch 3b) | No htmx script is loaded on the staff surface (verified before removal: zero hx- attributes in views/staff/** and zero htmx use in admin.js); the customer surface keeps its own htmx include untouched |
| OPEN-1 | Last-active protection on its own: an active actor deactivates a DIFFERENT account that is the last other active account | The service guard exists (count of active accounts ≤ 1 refuses), but through HTTP the acting account is itself active, so the pure branch cannot be reached from the UI. Design states the guard; how Basnet wants it proven (service-level test?) is his call |
| OPEN-2 | Failed and throttled logins write no audit row (audit D12c) | Design is silent on whether brute-force attempts should leave a forensic audit trail; audit flags it as a gap to accept explicitly or close in Stage 3 |
| OPEN-3 | Roles/permissions: any staff account can administer all staff accounts (audit S5) | SUPERSEDED 2026-11-22 (review programme RP-02, Basnet's authorisation): account management is gated behind the settings permission (S-20/S-21) and the bootstrap account receives all permissions (S-22); the permission's label now names what it gates |
