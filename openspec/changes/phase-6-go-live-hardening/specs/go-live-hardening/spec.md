# go-live-hardening

## ADDED Requirements

### Requirement: The audit log is a reports screen, scoped to the branch
The audit log page and its CSV export SHALL require the `reports` permission. Owners and super administrators SHALL see every entry; every other account SHALL see only entries made by staff whose home or assigned branch is its working branch. The Home tile and the sidebar link SHALL show only to accounts with `reports`.

#### Scenario: Kitchen account
- **WHEN** an account without `reports` opens `/admin/audit` or `/admin/audit/export`
- **THEN** it is refused, and Home shows no audit tile

#### Scenario: Branch administrator
- **WHEN** an administrator with `reports` exports the audit log while working in branch B
- **THEN** every exported row was made by staff of branch B

### Requirement: A password change ends the other sessions
A successful own-password change SHALL end every other session of that account and keep the current one. An administrator's password reset of an account SHALL end all of that account's sessions. Each SHALL be audited with the number of sessions ended.

#### Scenario: Two browsers
- **WHEN** a member signed in on two browsers changes the password on the first
- **THEN** the second browser's next request is signed out and the first stays signed in

### Requirement: Takeout placement is rate limited
A phone number SHALL place at most 10 takeout orders in 30 minutes, and a non-loopback client IP at most 30. A refused checkout SHALL keep the cart and show a bilingual message.

#### Scenario: Eleventh order from one phone
- **WHEN** the same phone places an eleventh takeout order within 30 minutes
- **THEN** no order is created and the guest sees the limit message with the cart intact

### Requirement: Login has a per-account ceiling
Thirty failed attempts for one account within an hour, from any IPs, SHALL lock that account's login for 15 minutes, in addition to the existing per-pair and per-IP limits.

#### Scenario: Rotating IPs
- **WHEN** one email fails 30 times from 30 different IPs inside an hour
- **THEN** the next attempt from a new IP is refused before the password is checked

### Requirement: Print stations do not block each other
The TCP print worker SHALL keep at most one send in flight per station, so one station's held or slow job never delays another station. A TCP claim older than 30 seconds, and every TCP claim present when the worker starts, SHALL be released as a failed attempt.

#### Scenario: Held counter claim
- **WHEN** a counter job's claim is held and a kitchen job is due
- **THEN** the kitchen job is sent without waiting for the counter claim

#### Scenario: Worker restarted mid-send
- **WHEN** the app restarts while a TCP job is claimed
- **THEN** the job returns to the queue as a failed attempt at worker start
