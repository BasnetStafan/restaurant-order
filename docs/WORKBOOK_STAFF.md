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
| S-13 | Deactivate an account, then log in with its correct password | Refused with the same generic message as a wrong password |
| S-14 | Deactivate an account that holds a live session | That session loses access immediately |
| S-15 | Deactivate an already-deactivated account's peer, then reactivate the deactivated account | Reactivation works; the account can log in again; `staff.activate` is audited |
| S-16 | The signed-in staff member deactivates their OWN account | Refused ("cannot deactivate your own account"); the account stays active and usable |
| S-17 | Bootstrap discipline: the app has booted many times over a non-empty staff table | Exactly one account row carries the bootstrap email (bootstrap never re-runs or duplicates) |
| S-18 | Five failed logins for one account, then a sixth attempt with the CORRECT password | The sixth attempt is refused (the pair is locked); the refusal is the throttle shape, not a credential error |
| S-19 | While one account's pair is locked, a different account logs in | Admitted (the lock is per account+IP pair, not global) |
| OPEN-1 | Last-active protection on its own: an active actor deactivates a DIFFERENT account that is the last other active account | The service guard exists (count of active accounts ≤ 1 refuses), but through HTTP the acting account is itself active, so the pure branch cannot be reached from the UI. Design states the guard; how Basnet wants it proven (service-level test?) is his call |
| OPEN-2 | Failed and throttled logins write no audit row (audit D12c) | Design is silent on whether brute-force attempts should leave a forensic audit trail; audit flags it as a gap to accept explicitly or close in Stage 3 |
| OPEN-3 | Roles/permissions: any staff account can administer all staff accounts (audit S5) | Documented single-role design for now; gating /admin/staff is roadmap R1–R4 territory, Basnet's call |
