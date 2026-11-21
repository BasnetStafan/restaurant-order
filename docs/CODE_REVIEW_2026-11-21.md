# Code Review — 2026-11-21

Scope: everything uncommitted on top of HEAD `ae9eb33` (104 paths) — the StarPRNT
renderer plus the five builds of 2026-11-20/21 (CloudPRNT endpoints, counter order
entry + staff permission model, admin printer setup page, lost-update form-ticket
guards, tax audit), and the `scripts/lib.sh` restart scoping patch.

Method: four parallel read-only reviewer tracks (A print pipeline & CloudPRNT,
B counter entry & permissions, C locking guards, D cross-cutting), each reading
the diff and the full new files against `basnet_rust_ec_coding_rules`,
`rust_best_practices` and `basnet_testing_rules`. No suites were run, no app was
restarted, nothing was written to the database — dynamic verification is not
part of this review. The coordinator personally re-verified every P1 and P2
finding against the code before including it, and spot-verified the P3s
(dead-code grep, cap constant, template attributes, suite bodies). No reviewer
finding was discarded; one duplicate (the `messages.rs` doc displacement,
reported by both B and D) was merged.

Severity: P0 money/security/data-loss · P1 correctness · P2 robustness /
maintainability / truth-in-documentation · P3 style/nit.
Result: **P0: 0 · P1: 4 · P2: 11 · P3: 20.**

## Findings

| ID | Sev | Track | Location | Finding | Recommendation |
|----|-----|-------|----------|---------|----------------|
| CR-01 | P1 | A | `app/src/services/cloudprnt_service.rs:133,188`; `app/src/repositories/print_job_repository.rs:194-203` | CONFIRMED. Two concurrent polls can claim two different jobs for the same station. The claim UPDATE conditions only on the job being `pending`; the per-station single-claim invariant is checked in sequential service code (`find_claim_for_target` before claiming), not in the mutation. The second poll claims the *next* pending job, `find_claim_for_target` (`ORDER BY id LIMIT 1`) hides the second claim, and a later token mismatch can release the wrong job and burn its attempts. The repository doc comment claims the statement shape already prevents this — it does not. | Add `AND NOT EXISTS (SELECT 1 FROM print_jobs WHERE target=$1 AND status='claimed')` to the claim UPDATE, and/or a partial unique index on `(target) WHERE status='claimed'`; fix the doc comment. |
| CR-02 | P1 | A | `app/src/services/cloudprnt_service.rs:86-99` (`decide_poll`); `docs/CLOUDPRNT.md:59-61` | CONFIRMED. `printingInProgress` is honoured only when a claim is outstanding. A busy printer with no server-side claim is offered a fresh claim it never fetches; its next poll releases that claim as a failed attempt, and repeated cycles can exhaust a job's 8 attempts without the job ever being sent. The doc states a poll reporting `printingInProgress` "is offered nothing". Unit tests exercise Busy only with a claim present. | Return `Busy` whenever `printing_in_progress` is true, before the claim/offer logic; add the no-claim Busy case to the `decide_poll` tests. |
| CR-03 | P1 | C | `app/src/services/staff_admin.rs:227-253`; `app/src/repositories/staff_repository.rs:170,188,207` | CONFIRMED. On the staff account edit, the form-ticket CAS gates only the first write (`update_profile`). The password, active-flag and permission writes that follow are unconditional (`WHERE id = $3`), non-transactional, and run on the bare pool; the Argon2 hash is computed *after* the gate, widening the window. Interleaving: save A passes the gate → tab B renders in the window (fresh ticket, but checkbox state read before A's permission write landed) → B saves completely → A's pending side writes land last and silently overwrite B's password/active/permissions. The inventory's claim that a racing guarded save "cannot be overwritten by them" is false for the side fields. This is the check-then-write race the programme exists to kill, one level up. | Wrap the whole `update_staff` write set in one transaction with the CAS UPDATE first (or add the stamp condition to each side UPDATE); move password hashing before the gate. |
| CR-04 | P1 | D | `migrations/20261114000019_printer_settings.sql:13-30`; `app/src/repositories/printer_settings_repository.rs` (`save_settings`) | CONFIRMED. `printer_settings` is an admin-edited mutable table with `updated_at`/`updated_by` but **no `set_updated_at()` trigger** — every comparable earlier table has one (migration 11: shop_profile, notices, content_pages). The save path compensates by hand-writing `updated_at = now()` in the upsert, which the house rule explicitly forbids relying on. Any other writer (e.g. the direct `UPDATE printer_settings …` statements the suites use for cleanup) silently fails to move the stamp — and that stamp is what this surface's form-ticket CAS compares against. | Add the trigger in migration 19 (same shape as migration 11) and drop reliance on the hand-written stamp. |
| CR-05 | P2 | A | `app/src/services/cloudprnt_service.rs:261-262,307-316`; `app/src/repositories/print_job_repository.rs:230-278` | CONFIRMED. `confirm_claim`/`release_claim` are documented to report `false` when the claim has moved on, but both callers discard the bool: `handle_confirm` logs "cloudprnt job {} printed" unconditionally, and `release_job` always logs the release. Racing the stale-claim sweep, the log can record a job as printed that is actually back in the queue. DB state stays correct — this is a log-truth defect, and the log is what an operator trusts. `exhausted` is also computed from the caller's stale `attempts` snapshot. | Branch on the returned bool; log a "claim already moved on" line when it is false. |
| CR-06 | P2 | A | `app/src/services/billing_service.rs:610`; `docs/CLOUDPRNT.md:79-85`; `scripts/cloudprnt_sim.py:372-378` | CONFIRMED. CloudPRNT fetch is not byte-stable for receipts. `render_receipt_job` re-derives the bill on every render and stamps the current time (`jst_text(Utc::now())`), so two fetches of one claim a minute apart print different receipt times — against CLOUDPRNT.md's "a job is identical on either channel" wording (kitchen tickets are stable; their time comes from `order.created_at`). The sim's idempotency check compares only body length and the 合計 line, not the bytes. | Either render once at claim time and serve stored bytes, or soften CLOUDPRNT.md to "same job, re-rendered" and note the timestamp is fetch-time. |
| CR-07 | P2 | A | `app/src/services/cloudprnt_service.rs:223-242` (`handle_fetch`); `app/src/controllers/cloudprnt.rs:161-192` | CONFIRMED. The fetch path never checks the station's format. The poll path guards the cloudprnt+escpos misconfiguration, but fetch checks only the channel and renders with the *current* effective format — if an admin flips the station to `escpos` on the setup page between poll and fetch, the printer receives ESC/POS bytes with `Content-Type: application/vnd.star.starprnt`. The setup/testing period is exactly when such flips happen. | In `handle_fetch`, refuse (404/release) when the station's effective format is not StarPrnt, mirroring the poll guard. |
| CR-08 | P2 | A | `docs/CLOUDPRNT.md:121-128`; `app/src/services/printer_settings.rs:190-197`; `migrations/20261114000019_printer_settings.sql` | CONFIRMED. CLOUDPRNT.md's authentication contract is stale: it states credentials live only in the `CLOUDPRNT_USERNAME`/`CLOUDPRNT_PASSWORD` env vars and the endpoint 404s while either is unset. The code merges the printer-settings page row over the env layer, so with env unset but page credentials saved, the endpoint is live, not 404. The DB credential is a plain `TEXT` column (plaintext at rest). Workbook P-16 repeats the env-only claim. The page-owned credential was a directed feature, so the doc is the stale side — but the plaintext storage should be a conscious, documented decision. | Update CLOUDPRNT.md's Authentication section (and P-16) to describe both layers and the plaintext storage; consider whether the DB copy should exist at all. |
| CR-09 | P2 | A | `app/src/services/cloudprnt_service.rs:28-37` (`PollInfo`); `docs/CLOUDPRNT.md:31-33` | SUSPICION (protocol-fidelity gap). The poll's `statusCode` is never read — zero hits in the new code. A printer reporting cover-open/offline in its poll is still offered jobs, which then fail at confirm and burn attempts. CLOUDPRNT.md documents the field and its "2 = online" semantics but states no explicit server behaviour for non-2xx poll status, so this is a gap against the protocol guide rather than against the project's own doc. | Capture `statusCode` in `PollInfo` and decide explicitly (offer nothing on non-2xx), or document the deliberate choice to ignore it. |
| CR-10 | P2 | A | `app/src/repositories/print_job_repository.rs:94-151` | CONFIRMED. The TCP worker's settlement writes carry no status CAS: `mark_printed` and `record_failure` update `WHERE id = $1` only, and `find_next_due_for_targets` selects a pending job without claiming it; the worker renders and sends before settling. If a station's channel is flipped TCP→cloudprnt in that window, a poll can claim the same job and the worker's unconditional `mark_printed` flips a `claimed` row to `printed` (double print; the printer's later DELETE reads as an unknown claim). The same shape means two worker processes can both send the same job — the `AppRole` doc in `configuration/src/config.rs` claims background tasks are safe under several processes via "atomic claims", which the print worker does not make. Pre-existing shape, now racing a second channel. | Give the worker a claim of its own (pending→claimed with a worker token, or condition the settlement writes on the observed status), or correct the AppRole doc claim. |
| CR-11 | P2 | A | `configuration/src/config.rs:585-631` (`validate`), `:166-182` (`station_for_mac_in`) | CONFIRMED. A duplicate MAC across stations is rejected on the setup page (`printer_settings::validate`) but not in `config.toml`: `Config::validate` checks neither MAC shape nor duplication, and `station_for_mac_in` matches kitchen first. A duplicated MAC in the config file silently routes the counter printer's polls to the kitchen station, which would claim and print kitchen jobs on the counter unit. | Add duplicate/empty-MAC checks to `Config::validate` for symmetry with the page. |
| CR-12 | P2 | B | `app/src/controllers/staff/counter_entry.rs:134,542`; `app/src/repositories/table_session_repository.rs:40-54` | CONFIRMED. The register never checks the table is active. Both `resolve_owner` and `place` pass the raw form `table_id` to `open_table_session`, and `open_for_table` inserts/joins a session with no `is_active` check. The phone flow refuses inactive tables in `ordering_service::resolve_table` (`CUSTOMER_TABLE_INACTIVE_MESSAGE`). The register picker filters inactive tables out of the *displayed* options only, so a crafted POST — or a table deactivated while the register page sits open — opens a session and places real, printing orders on a deactivated table. | Check `is_active` when resolving the register's table and refuse with a staff-facing message, mirroring `resolve_table`. |
| CR-13 | P2 | C | `docs/WORKBOOK_LOCKING.md:17-28`; `scripts/test_locking.sh`; `docs/LOCKING_INVENTORY.md` §3/§7 | CONFIRMED (tests-vs-claims). 3 of the 9 guarded surfaces have no suite case at all: option group edit, notice edit and content page edit appear in no LK case — no two-tab, replay, or DB-value assertion exists for them. The inventory's own status definition says "guarded = the form-ticket guard is built **and suite-proven**", and §7 claims all nine are guarded "as designed" with the suite as proof. The code for those three is CAS-correct (see the per-surface table in the review working papers), but the proof claim overstates coverage by a third. | Add LK cases for options/notices/pages, or downgrade those three rows' status wording to "built, CAS-verified by inspection". |
| CR-14 | P2 | C | `docs/WORKBOOK_LOCKING.md:24`; `scripts/test_locking.sh` (LK-06 block) | CONFIRMED (tests-vs-claims). LK-06 does not assert what the workbook promises for staff accounts. The workbook says the stored account keeps tab 2's values "including its permission set"; the suite's `acct_save` posts no `perm_*` fields at all, both save responses are discarded, and the only assertions are the shared response file's stale wording and `display_name` in the DB. The permission set — the field family CR-03 shows is the actually-vulnerable one — is never written or read back. LK-07 has the same response-discarding shape, though it does assert the stored port. | Have LK-06 submit differing permission sets per tab and assert the `permissions` column after the refusal. |
| CR-15 | P2 | D | `app/src/controllers/staff/printers.rs:138-150` (`cloudprnt_url`) | CONFIRMED (code fact) / SUSPICION (exploitability). The CloudPRNT URL shown on the printer page is built from the `Host` header verbatim and an unconditionally trusted `x-forwarded-proto` header (fallbacks `"http"` / `"127.0.0.1:3200"`), and rendered as the URL staff are told to paste into each printer's own web page. Contrast `app/src/session.rs` (`client_ip`), which honours forwarded headers only when `TRUST_PROXY_HEADERS=1`. Askama escaping prevents HTML injection, so this is not XSS; the risk is operational — a spoofed host/proto reaching a settings-permission holder's browser produces a wrong (potentially attacker-chosen) CloudPRNT endpoint that a printer would then poll while presenting the shop's Basic credentials. | Derive the URL from a configured public base URL, or gate the forwarded-proto trust on the same `TRUST_PROXY_HEADERS` check and validate the host shape before display. |
| CR-16 | P3 | A | `app/src/controllers/cloudprnt.rs:33,94`; `app/src/services/cloudprnt_service.rs:128,231` | CONFIRMED. Poll/fetch load printer settings two to three times per request, from different snapshots: the controller's `gate` loads `EffectivePrinters` for auth, `poll` discards it and `handle_poll` loads again; fetch routes on the gate snapshot, then `handle_fetch` loads a third snapshot for rendering. Auth and routing for one request can straddle an admin save. Cost is trivial (one PK lookup) — a consistency/clarity nit. | Pass the gate's snapshot into `handle_poll`/`handle_fetch`. |
| CR-17 | P3 | A | `scripts/cloudprnt_sim.py:222-224`; `docs/WORKBOOK_PRINTING.md` P-16 | CONFIRMED. The unconfigured→404 path is untested despite P-16 bundling it into the sim row: the sim exits unless credentials *are* set, so it can never exercise the 404 behaviour, and `auth_gate` has no unit test (only the pure `credentials_match` does). The code path is simple and was verified by reading. | Add an `auth_gate` unit test over a hand-built `EffectivePrinters`; split P-16's 404 clause into its own row. |
| CR-18 | P3 | A | `app/src/repositories/print_job_repository.rs:284-301`; `app/src/services/cloudprnt_service.rs:105-107,269,316`; `app/src/services/printer_settings.rs:159-164` | CONFIRMED nit bundle. (a) `list_stale_claims` has no batch `LIMIT`, against the sweep-cap rule — normally ≤2 rows, unbounded only via CR-01. (b) `code_reports_success` is `code.starts_with('2')`, so a malformed `"2"` or `"2abc"` from the printer marks a job printed. (c) That printer-supplied `code` is interpolated into a log line via `release_job`'s error — an authenticated printer can inject newlines into the plain-text printer log. (d) `printer_settings::merge` silently drops an out-of-range DB port (`u16::try_from` guard) with no log or comment — reachable only via direct DB writes, but every silent fallback should say why. | Cap the sweep query; require a 3-digit parse before the '2' test; keep printer text out of log messages; log the dropped port once. |
| CR-19 | P3 | B | `app/src/controllers/staff/counter_entry.rs` (`home`/`add`/`place`/`discard`) | SUSPICION. A nonexistent `table_id` produces a 500, not a refusal: `open_for_table`'s INSERT hits the `table_sessions.table_id` FK for a bogus id, surfacing as `server_error`. Reachable only with a stale or crafted id. | Resolve the table first (not-found → clean staff message) — the same fix point as CR-12. |
| CR-20 | P3 | B | `app/src/services/staff_admin.rs` (`update_staff`, permissions block) | SUSPICION (latent). Whole-set permission replacement is driven by a two-field form: the stored set is *replaced* by whatever `permissions()` yields, and that can only ever yield the two hard-coded checkbox fields. Today catalogue and form match exactly, so there is no live bug; but a third key added to `ALL_PERMISSIONS` (or granted by any other means) would be wiped by the next unrelated account edit. Direction is fail-closed (loss, never escalation). | When the catalogue grows, derive the form from it or merge instead of replace; note the trap at the catalogue. |
| CR-21 | P3 | B | `app/src/services/staff_admin.rs:39-48,76-85`; `app/src/models/staff.rs` (`ALL_PERMISSIONS` doc) | CONFIRMED. The `permissions()` bodies on `StaffCreateForm` and `StaffEditForm` are byte-identical duplicates, each hard-coding one field per permission; a new permission needs a catalogue row *plus* a field and a line in both structs — the catalogue doc's "one row plus its check" claim understates the change surface. | One shared helper taking the checkbox states; correct the `ALL_PERMISSIONS` doc. |
| CR-22 | P3 | B | `app/src/services/staff_auth.rs` (`authenticate`); `app/src/controllers/staff/accounts.rs` (`render_current_edit`) | CONFIRMED. Silent error swallows on permission reads: `find_permissions(...).unwrap_or_default()` in `authenticate`, and `.ok().flatten()` / `.unwrap_or_default()` in the accounts controller — a DB failure silently becomes "no permissions", with no log and no comment. Both fail closed (empty = deny), so no security impact, but they break the "every `unwrap_or_default()` on a fallible operation logs or carries a comment" rule. | Log once at each site, or add the comment stating why silence is safe. |
| CR-23 | P3 | B | `app/src/controllers/staff/counter_entry.rs:580-604` (`discard`); `views/staff/pages/counter_entry.html` | SUSPICION. Register `discard` clears a frozen session's shared cart: it calls `cart_repository::clear` with no session-status check, and the template renders the Discard form whenever the cart is non-empty, including when `session_frozen`. The phone flow refuses every cart change on a non-open session. The frozen *bill* is safe (its snapshot lives on the session row), but staff can silently delete a customer's unplaced lines on a frozen table; after a billing unlock they are simply gone. | Refuse/hide discard when the session is not open, for parity — or record it as a deliberate staff-only exception in the workbook. |
| CR-24 | P3 | B | `app/src/controllers/staff/counter_entry.rs:270-271` | CONFIRMED. Takeout validation failure loses the typed name/phone: the template is always built with `name_value: String::new(), phone_value: String::new()`, and `place()` redirects on a name/phone refusal carrying only `msg`, so staff retype both fields. The phone checkout re-renders with the typed values kept. The two echo fields are dead as wired. | Carry name/phone through the redirect, or delete the two dead view fields. |
| CR-25 | P3 | B | `app/src/controllers/staff/counter_entry.rs` (repository call sites) | CONFIRMED (standing deviation). The register controller calls repositories directly (`staff_repository::has_permission` for the gate, `cart_repository`, `menu_repository`, `options_repository`, `table_repository`). Per the yardstick this is a finding; in fairness it matches this codebase's established shape (the customer `dine_in.rs`/`takeout.rs` controllers do the same), so it is a standing project deviation, not a new divergence introduced here. | Leave for a project-wide decision; if touched, a thin `staff_auth` service wrapper for the gate is the highest-value first step. |
| CR-26 | P3 | B+D | `app/src/messages.rs:7-15` | CONFIRMED (reported independently by two tracks, merged). Displaced doc comment: `GENERIC_FAILURE_MESSAGE`'s doc line ("Shown when an operation fails for a reason the user cannot fix.") now heads `STALE_FORM_MESSAGE`'s doc block, and `GENERIC_FAILURE_MESSAGE` itself is left undocumented. A doc displaced onto the wrong item is a defect under the best-practices rule. | Move the line back above `GENERIC_FAILURE_MESSAGE`. |
| CR-27 | P3 | C | `app/src/repositories/{menu,cms,options,staff,table}_repository.rs`; `printer_settings_repository.rs:41ff` | CONFIRMED (latent seam, not a live bypass). A `NULL` stamp silently means "no guard" in every guarded repository: every CAS is written `AND ($N::timestamptz IS NULL OR updated_at = $N)`, every service converts with `expected.and_then(DateTime::from_timestamp_micros)`, and refusal requires `rows == 0 && expected.is_some()`. If the micros→DateTime conversion ever returned `None`, the service would believe a guard was supplied while the repository applies none. Today it is unreachable (any real Postgres `timestamptz` micros value is inside chrono's range), the `Option` seam itself is EC parity (EC's CSV-import bypass), and no restaurant caller passes `None` — all 9 controller call sites pass `Some(expected)` after a successful `consume`. | Compare the stamp as i64 micros in SQL (EC's `ensure_fresh` never converts back), or map conversion failure to `stale_conflict()`. |
| CR-28 | P3 | C | `app/src/services/form_ticket_service.rs:107-127` | CONFIRMED. `consume()`'s one-time spend is not atomic: `load()` → `position()` → `remove()` → `session.insert()` are separate awaits over a session snapshot, so two concurrent submits in one session can both observe the ticket, and the later session save can resurrect a ticket the other request spent. The resurrected ticket returns an old stamp and the CAS UPDATE then refuses it — no single-write surface can be corrupted this way; only CR-03's post-gate writes sit outside that protection. Faithful to EC (identical shape), but the docs' "one-time" claim is stronger than the mechanism. | None required while every guarded write is CAS; note the dependency in the inventory so a future non-CAS consumer of `consume()` doesn't inherit a false guarantee. |
| CR-29 | P3 | C | `app/src/services/form_ticket_service.rs:51-58` | CONFIRMED. The 1024 ticket cap is a bare `const` (a tunable threshold as a compile-time constant, against the one-definition/config rule; EC's 10 is also a bare const, so the port is faithful — the 100× raise is this project's own call). The tables justification is mechanically true (`render_list` mints one ticket per row and `list_tables` has no LIMIT), but the comment's own reasoning sizes production behaviour partly to dev-database test residue; at ~110 bytes/entry the session JSON can reach ~110 KB in the Postgres session row, loaded/saved on every staff request. Eviction itself is safe-direction: an evicted fresh ticket is *refused as stale* (availability nit, cured by reload), never accepted. | Move the cap to typed config, or paginate/cap the tables list and return the constant to a product-sized value. |
| CR-30 | P3 | C | `app/src/controllers/staff/accounts.rs:45-52`; `options.rs:56-68`; `printers.rs:159-166` | CONFIRMED. The `fresh_ticket` helpers swallow stamp-read failures silently (`_ => String::new()`, no log, no comment): on any error or missing row the page renders normally with an empty ticket, and every submit is then refused as stale with no server-side trace. The direction is fail-closed (safe), but the decision point is silent, against the "never swallow an error silently" rule. EC's `issue()` at least logs session-insert failures. | `tracing::error!` in the fallback arm (the record ID is at hand at every call site). |
| CR-31 | P3 | C | `app/src/services/form_ticket_service.rs:152ff,168ff` | CONFIRMED. Dead ported code: `ensure_fresh` and `SetStamp` have no call sites in this project (grep-verified — only the service file itself and `SetStamp`'s own unit tests reference them). In EC both are load-bearing; here the CAS design made `ensure_fresh` unnecessary and the file's own doc admits "no surface in this project needs it yet" for `SetStamp`. ~90 lines of unused mechanism, against the delete-don't-park rule. | Drop both until a set-shaped surface actually arrives; git and the EC repo keep the reference. |
| CR-32 | P3 | C | `docs/LOCKING_INVENTORY.md:54` (§3) vs §5; `app/src/controllers/staff/orders.rs:466ff` | CONFIRMED. Inventory wording vs code on the missing-record case: §3 claims "A missing record answers the surface's existing not-found", but a delete landing between the service's existence check and the CAS UPDATE yields `rows == 0` → the stale landing, not not-found (§5 hedges with "(or stale)", so the doc disagrees with itself). Harmless UX, wrong contract text. Separately, order **cancel** rides the same by-construction status CAS as advance but is named in neither §4 nor §5 of the inventory. | Fix the §3 sentence to "not-found, or stale if the delete raced the save"; add cancel to §4. |
| CR-33 | P3 | D | `migrations/20261114000019_printer_settings.sql`; `app/src/models/printer_settings.rs` | CONFIRMED. Comment overstatement: both say the CloudPRNT credential "is only ever rendered back masked". The code never renders it back at all — the template hardcodes `value=""` and the controller passes only a state string. The spec (`docs/RESTAURANT_ORDER_SPEC.md`) states it correctly ("never rendered back"). Doc/comment inaccuracy only. | Change both comments to "never rendered back". |
| CR-34 | P3 | D | `views/staff/pages/printers.html:38,70` | SUSPICION. Native `min="1" max="65535"` attributes on the two port inputs. Not a `required` attribute (that rule is clean), but range attributes can trigger the same browser-bubble interception the server-side-only validation rule was written to avoid, hiding the per-field error list. The server-side 1..=65535 check exists and is correct (`services/printer_settings.rs::validate_station`). | Drop `min`/`max` and rely on the server-side check, or confirm the bubble behaviour is accepted. |
| CR-35 | P3 | D | `views/staff/pages/counter_entry.html`; `app/src/controllers/staff/counter_entry.rs:269` | SUSPICION (convention question). Japanese tax notation on the English staff register surface: tax rows render `{{ row.0 }}対象 {{ row.1 }}（内消費税 {{ row.2 }}）` and the total as `合計`, reusing the customer surface's `tax_summary_rows` inside an otherwise fully English staff page. Defensible as receipt-identical notation (receipts are Japanese by design), but it breaks the staff=English surface convention as written. | Basnet's call — localise the register's tax/total labels to English, or record the receipt-notation exception in the spec. |

## Per-track clean areas

**Track A (print pipeline & CloudPRNT).** Settlement CAS is correct: `confirm_claim`
and `release_claim` both condition on `id + status='claimed' + cloudprnt_token`, so a
late DELETE carrying a superseded token is a true no-op acked 200 as documented, and a
claim for one job cannot be double-claimed (CR-01 is strictly about a *second* job).
Auth shape fails closed: unconfigured → 404 for all three methods before any routing;
wrong/missing → 401 with `WWW-Authenticate: Basic realm="cloudprnt"`;
`credentials_match` evaluates both constant-time comparisons before the `&&`, and
`split_once(':')` keeps colons inside the password intact. No credential/token/MAC
leakage into logs (the request logger records path only; poll-from-unknown-MAC
deliberately logs without the address). Unknown MACs get a bare 403 before any token
lookup — no job-existence leak; cross-station token use fails. The poll-side
misconfiguration path (cloudprnt + escpos → jobReady false + error log) matches the
doc exactly. Renderer bytes verified in code: StarPRNT init `1B 40 1B 24 01`, drawer
kick `1B 07 0C 18 07` (120/240 ms, matching the ESC/POS kick), cut `1B 64 03`; no
ESC/POS-only sequence can leak through the shared layout (Shift_JIS lead bytes can
never forge `1D 56`/`1B 70`/`1D 21`), and the no-leak test asserts this. ESC/POS
byte-identity through the TicketBuilder refactor holds: the diff moves method bodies
unchanged and the pin tests are hand-derived, not captured from the renderer's own
output. Token strength is 32 random bytes hex (256-bit) as documented. SQL discipline
in the new code: bound parameters, explicit column lists (the changeset also removes
a pre-existing `SELECT *` from the worker query), no transaction held across the TCP
send or the render. Printer-settings merge honours the documented per-field NULL
semantics, logs a DB read failure once and degrades to config — and for the auth gate
that degradation fails closed. Per-request resolution cost is one PK lookup per load;
at any plausible poll cadence the pattern is the right trade (the defect is only the
redundant reload, CR-16). Migrations 16/17 (print semantics): claim columns nullable
and NULL for never-claimed jobs; the status CHECK widens to exactly
`pending/claimed/printed/failed`.

**Track B (counter entry & permissions).** Gate placement and freshness are sound:
`gate()` runs a fresh `SELECT EXISTS(... is_active AND $2 = ANY(permissions))` as the
first statement of all five register handlers, `routes.rs` registers exactly those
five routes, nothing permission-related is read from the session, and a DB error
returns 500 — fail closed. Default deny holds (migration 18 backfills `'{}'`). Sidebar
hiding via `can_counter_entry` is cosmetic only and never substitutes for the check.
Grant/revoke mechanics are sound today: the form can only yield catalogue constants,
`sanitise_permissions` filters against `ALL_PERMISSIONS` again, and no other write
path touches the column. The register is a true skin over the phone pipeline — the
same `ordering_service` paths for validation, options snapshots, pricing, tax rows and
print-job creation; quantity parsing is character-identical to the customer handlers;
money stays integer yen throughout. Post-freeze parity holds for add and place (the
placement re-check rides the same `FOR UPDATE` session lock; the only exception is
discard, CR-23). `entered_by_staff_id` provenance is clean: set only from the
authenticated staff id in the two register place paths, never from a form field, NULL
on phone orders. Templates follow the house rules (combobox contract on the table
picker, no `required` attributes, plain POST forms under the existing admin.js
in-flight guard).

**Track C (locking guards).** Mechanism fidelity to EC's `b7200b9` is high and in one
respect better: per-render one-time tickets stored server-side as ticket → scope +
stamp, the form carries only the ticket, `updated_at` never travels in any form
(grep-verified across all 9 templates and form structs), view fields are explicit
`pub form_ticket: String`, no proc-macro — all of Basnet's 2026-11-17 rulings
honoured — and the port uses CAS-in-WHERE on the primary write of all nine surfaces,
which is strictly the yardstick's required shape (EC itself uses CAS only on the
review edit and a transactional re-read elsewhere). Per-surface verification:

| # | Surface | UPDATE location | Stamp in WHERE |
|---|---------|-----------------|----------------|
| 1 | Menu item edit | `menu_repository.rs:216` | yes |
| 2 | Category edit | `menu_repository.rs:95` | yes |
| 3 | Option group edit | `options_repository.rs:100` | yes |
| 4 | Shop profile | `cms_repository.rs:57` | yes |
| 5 | Notice edit | `cms_repository.rs:153` | yes |
| 6 | Content page edit | `cms_repository.rs:274` | yes |
| 7 | Staff account edit | `staff_repository.rs:122` | gate only — side writes **no** (CR-03) |
| 8 | Table rename | `table_repository.rs:62` | yes |
| 9 | Printer setup | `printer_settings_repository.rs:41` (upsert `ON CONFLICT … WHERE`) | yes |

Sequential replay is genuinely refused (`consume` removes and persists the removal
before returning the stamp, and fails closed if that persist fails). Ticket storage
is bounded (1024/session FIFO) with no unbounded accumulation path. Toggle
invalidation (EC's T5) verified in code and suite: the sold-out toggle's UPDATE bumps
`updated_at` via the shared trigger, and every guarded table has its trigger —
except `printer_settings`, which bumps the stamp in its upsert SQL instead (see
CR-04). Every guarded POST maps `AppError::Conflict` to its stale landing with the
single shared `STALE_FORM_MESSAGE`; no guarded POST falls through to the generic 500
arm for a Conflict. Suite helper harvesting is sound (the ticket is harvested from
the very edit page being posted to, so a missing-ticket defect would surface as a
stale refusal, not be masked). Inventory completeness was cross-checked against
`routes.rs`: no unguarded, unlisted full-form edit surface exists (the only gap is
the naming omission for order cancel, CR-32).

**Track D (cross-cutting).** Migration 16 (nullable claim columns; `print_jobs`
already carries its trigger) and migration 17 (the new CHECK list is a strict
superset of the original three states, so it validates cleanly against a populated
table) are sound; the absence of down-migrations matches house convention.
Migration 18's `permissions TEXT[] NOT NULL DEFAULT '{}'` is safe on a populated
table and `entered_by_staff_id BIGINT REFERENCES staff(id)` follows BIGINT
discipline. Wiring claims hold: `/cloudprnt` is its own router (64 KiB body limit)
merged as a sibling alongside the webhook — outside the session and CSRF layers,
exactly as its doc comment claims — carrying only the request log with
`Surface::Printer`, which is registered end-to-end (logging enum, log routing,
own `printer_app.log` daily file). All `/admin/counter-entry/*` and `/admin/printers`
routes sit behind session + CSRF + IP guard, and both printer-page handlers call the
same fresh per-request `gate()`. The one new numeric config knob
(`cloudprnt_claim_timeout_secs`) is validated at startup; the format/channel
fail-open-to-default behaviour is a stated, unit-test-pinned design decision.
Frontend rules are clean across the diff: no `required` attribute anywhere (badges +
`aria-required` instead), the combobox contract is carried exactly, new forms rely
on the global admin.js in-flight guard, and no CDN/htmx references appear.
`STALE_FORM_MESSAGE` is defined once and referenced from all guarded controllers;
no const-on-const aliases exist anywhere in the diff. The 2-line diffs in the
customer `dine_in.rs`/`takeout.rs` are purely the new `entered_by_staff_id: None`
argument — no customer-surface behaviour change.

## Claims checked

The five build reports' headline claims, against the code (read-only; suite
*execution* was out of scope, so run-result claims are checked for internal
consistency and suite-file content, not re-run):

| Claim | Verdict | Evidence |
|-------|---------|----------|
| StarPRNT renderer byte-correct; ESC/POS output byte-identical through the TicketBuilder refactor | **Supported** | Command bytes verified in `starprnt.rs`; the refactor diff moves method bodies unchanged; pin tests are hand-derived literals with hand-computed padding, not captured output. Caveat: a hand-derived pin proves conformance to the expectation — the diff inspection is what closes the identity gap, and it is clean. |
| CloudPRNT protocol implemented as `docs/CLOUDPRNT.md` documents | **Mostly** | Poll/fetch/confirm shapes, token lifecycle and auth shape all match. Deviations: CR-02 (`printingInProgress`), CR-06 (fetch byte-stability wording), CR-08 (auth section stale). |
| Simulator proves the CloudPRNT behaviour, 29 checks | **Count true; coverage partial** | Exactly 29 `check(...)` call sites (counted independently by two tracks). Genuinely covers auth failures, unknown MAC, claim-under-token, failure requeue with fresh token, success confirm, stale-claim sweep, TCP channel isolation. Not covered anywhere: concurrent polls (CR-01), wrong-token fetch/confirm, 415, the 404-unconfigured path (CR-17). |
| Counter entry suite 18/0 with hand-computed expectations | **True** | Expected values are hand-written literals (¥5,600 basket, ￥37/￥463 floor-of-tax figures, normalised phone). CE-04 genuinely re-requests in the same session after revoke (the cookie jar is never re-logged-in between the revoke POST and the 403 assertion). Gaps that are not claim violations: `item_page`/`discard` gates untested; no bogus-`table_id` case (CR-12/CR-19 paths untested). |
| Permission model: assignable per staff member, default deny, per-request check, revoke effective immediately | **Supported** | Fresh `SELECT EXISTS` per request, `'{}'` backfill, catalogue-filtered grants; see Track B clean areas. |
| Post-freeze refusal mirrors the phone flow | **Supported, one exception** | Add and place ride the identical service checks and `FOR UPDATE` placement lock. Exception: `discard` mutates a frozen session's cart (CR-23). |
| Printer setup page takes effect live without restart | **Code supports it; not re-executed** | Settings resolve per job/poll from the DB-over-config merge; suite count 9 matches the file's `ok` invocations. The live-effect run itself is the builder's record, consistent with the code as read. |
| Lost-update programme: "all nine surfaces guarded" | **Overstates the proof** | Code: 9/9 primary writes carry the stamp CAS, but the staff surface's side writes do not (CR-03). Suite proof: 6/9 surfaces exercised (CR-13), and LK-06 never touches the permission set it promises to verify (CR-14). |
| Tax audit changed no code | **True** | `git diff ae9eb33 -- app/src/models/tax.rs` is empty; the only `tax_from_inclusive` hits in the whole diff are in the new docs. `billing_service.rs` only re-routes receipt rendering through the format-selected TicketBuilder over the existing `bill.tax_rows`; `ordering_service.rs` only threads `entered_by_staff_id`. No tax computation touched. |
| Tax suite expectations are hand-computed, incl. the frozen-bill path | **True** | `docs/WORKBOOK_TAX.md` shows the arithmetic (500×8/108=37.03…, 5100×10/110=463.63…, 3×¥10 per-class ¥2 vs per-item ¥0); `test_tax.sh` greps for those literal figures and never derives them from the app. TX-08 genuinely exercises the freeze (billing start → `frozen_tax_json` asserted in the DB → both frozen views re-checked). |
| `restart_app` is port-scoped to :3200; no broad pkill remains | **True** | `scripts/lib.sh` replaces `pkill -f 'target/debug/serve[r]'` with a PID resolved from `ss -ltnp 'sport = :3200'`; a whole-`scripts/` grep for `pkill` returns only the explanatory comment in lib.sh. |
| TEST_RESULTS suite counts match the suite files | **True for the new suites + sim** | `ok`-invocation counts: counter entry 18, locking 11, printer settings 9, tax 7, sim 29 — all equal to the recorded claims. Unit-test totals (63→72→77→80) and regression baselines are internally consistent across sections but were not re-executed under the read-only mandate. |
| CloudPRNT credential is never rendered back | **True** | The template input is hardcoded `value=""`; the controller receives only a `credential_state` description string; the validation-error re-render has no path that places the submitted or stored credential into the template; a blank submit keeps the stored value via `COALESCE`. (The code is stronger than the "masked" comments claim — CR-33.) |

## Bottom line

The change set is disciplined: the settlement CAS, the permission gate, the
pipeline reuse, the renderer bytes and the docs' honesty about what was not
proven all survive direct verification, and two of the five build reports'
claims (tax no-change, restart scoping) are exactly true. Four P1s stand
between this and a clean commit: the CloudPRNT single-claim invariant lives
in sequential code instead of in the claim statement (CR-01), a busy printer
can burn a job's attempts without paper moving (CR-02), the staff account
save keeps the lost-update race alive on exactly the fields the guard was
built to protect (CR-03), and one guarded surface's stamp is maintained by
hand against the project's own audit-column rule (CR-04). All four are
small, local fixes. No fixes were applied by this review; the fix scope is
Basnet's call.

---

## Fix pass — 2026-11-21

Basnet's decision (2026-11-21): fix all confirmed
findings; suspicions investigated first. Backup before
migrations: ~/backups/restaurant-order/
restaurant_order-20261121-072007.sql (restore-proven
into a scratch DB, counts matched). Migrations added:
20261114000020_printer_settings_updated_at_trigger.sql
(CR-04) and 20261114000021_print_jobs_one_claim_per_
target.sql (CR-01). Tax code untouched; no money rules
changed. Everything uncommitted for Basnet's review.

Per-finding status:

| ID | Status |
|---|---|
| CR-01 | FIXED — claim carries a per-target NOT EXISTS, its own `status = 'pending'` predicate, and the migration-21 partial unique index. The first fix (NOT EXISTS + index) was INCOMPLETE: the new sim concurrency case caught two simultaneous polls offered the same job under two tokens (the loser's UPDATE overwrote the winner's token; a CTE snapshot cannot see a racing claim). The status predicate — the qual PostgreSQL re-checks after the row-lock wait — closes it. Sim concurrency case passes. |
| CR-02 | FIXED — a poll whose decoded statusCode is non-2xx is treated as busy (offered nothing, claims nothing) even with no claim outstanding; sim-proven. |
| CR-03 | FIXED — the staff edit's profile CAS and the password/active/permissions side writes run in one transaction; a stale form writes nothing. LOCKING_INVENTORY §3 corrected. |
| CR-04 | FIXED — migration 20 adds trg_printer_settings_set_updated_at; the upsert no longer hand-stamps updated_at. |
| CR-05 | FIXED — release_claim takes the attempt ceiling, decides exhaustion inside the UPDATE, and returns the outcome; confirm/release log when a claim has already moved on instead of reporting false success. |
| CR-06 | FIXED — receipt renders are stamped with the job's creation time; the sim asserts a repeat fetch is byte-identical (full equality, not length + substring). CLOUDPRNT.md updated. |
| CR-07 | FIXED — a fetch whose station format no longer is StarPRNT answers 404 and releases the claim as a failed attempt; sim-proven. |
| CR-08 | FIXED — page-typed credentials are stored only as Argon2id (PHC) hashes; the gate verifies the presented password against the hash (page layer) or constant-time compare (env layer); legacy plaintext page values fail closed and must be re-saved. CLOUDPRNT.md's Authentication section and workbook P-16 now describe the real two-layer contract (page wins per field; 404 only when no complete pair exists on either layer). PS-07 asserts the stored value is a hash. |
| CR-09 | SUSPICION → REAL → FIXED — with CR-02: the raw statusCode is percent-decoded and strictly parsed before the busy decision. |
| CR-10 | FIXED — the TCP worker claims via claim_next_due before sending and settles via the token-conditioned confirm/release; the orphaned mark_printed / record_failure / find_next_due_for_targets are deleted. |
| CR-11 | FIXED — Config::validate rejects non-12-hex non-empty MACs, a cloudprnt channel without a MAC, and identical kitchen/counter MACs. |
| CR-12 | FIXED — counter entry resolves its table through the phone flow's own existence/active checks (register_table mirrors resolve_table); bogus or inactive tables get the customer messages in staff wording instead of a 500 or a live session. |
| CR-13 | FIXED BY PROOF — LK-11 (option group), LK-12 (notice), LK-13 (content page) two-tab cases added; all pass. |
| CR-14 | FIXED BY PROOF — LK-06 now posts perm_settings in tab 2 and asserts the stored permissions set equals tab 2's, alongside the name. |
| CR-15 | FIXED IN CODE — cloudprnt_url honours x-forwarded-proto only under TRUST_PROXY_HEADERS=1 (mirroring session.rs), whitelists http/https, validates the Host shape, and falls back to 127.0.0.1:3200. |
| CR-16 | FIXED — the gate's one EffectivePrinters snapshot is passed into handle_poll and handle_fetch; no second settings read per request. |
| CR-17 | FIXED BY PROOF — auth_gate unit tests cover Unconfigured (including half-configured), Rejected, Ok, and the stored-hash path; the unconfigured→404 path is also verified live against the default config. |
| CR-18 | FIXED — stale-claim listing is LIMIT 100; confirmation success requires an exactly-three-digit code; the raw printer code is never interpolated into logs or last_error (parsed number or "unreadable"); the settings merge warns when dropping an out-of-range DB port. |
| CR-19 | SUSPICION → REAL → FIXED — with CR-12 (an inactive table previously took real, printing counter orders). |
| CR-20 | ADDRESSED AS PRESCRIBED — wholesale-replacement warnings commented at ALL_PERMISSIONS and at the update_staff replacement block, and stated in LOCKING_INVENTORY §3: an unchecked box is a revocation, on both account forms. |
| CR-21 | FIXED — one shared permissions_from() collects the checkbox fields for both the create and edit account forms; the catalogue comment lists the full checklist for adding a permission. |
| CR-22 | FIXED — permission-read failures in authenticate and in the staff edit render log at error level and fail closed (previously indistinguishable from "no permissions"). |
| CR-23 | SUSPICION → REAL → FIXED — discard refuses on a non-open session with the frozen refusal's staff wording, and the template hides Discard while frozen. Proven by the new CE-15 case (refusal leaves cart + session untouched; after unlock the same discard empties the cart). |
| CR-24 | FIXED — the takeout retry redirect carries the typed name/phone back into the form (ContextQuery + prefill), so a validation refusal no longer discards them. |
| CR-25 | PARTIALLY ADDRESSED, per this review's own recommendation — a staff_auth::has_permission wrapper now exists and the counter-entry and printers gates call it; the remaining call sites keep the model method (mechanically identical). |
| CR-26 | FIXED — the displaced doc line sits above GENERIC_FAILURE_MESSAGE again. |
| CR-27 | FIXED — one expected_stamp() helper converts a ticket stamp (corrupt → stale conflict) and every call site uses it: staff, catalog (×2), tables, CMS (×3), options, printers. |
| CR-28 | ADDRESSED AS PRESCRIBED — LOCKING_INVENTORY §2 now states that consume()'s spend is not atomic and that safety rests on every guarded write being a CAS. |
| CR-29 | FIXED — the ticket cap is the typed `form_ticket_limit` config field (serde default 1024, validated ≥ 1). During the pass LK-09 starved at 1024 (dev DB ~600 tables × 3 renders in flight); the dev config.toml sizes the field 8192 with the reasoning inline. |
| CR-30 | FIXED — fresh_ticket failure arms in accounts, printers and options log at error level (record id where at hand). |
| CR-31 | FIXED — ensure_fresh, SetStamp and their tests deleted (zero call sites). |
| CR-32 | ADDRESSED AS PRESCRIBED — LOCKING_INVENTORY §4 names order cancel alongside advance; §3's missing-record wording aligned. |
| CR-33 | FIXED — the credential column's model comment now says it holds the Argon2id hash (the column name is unchanged deliberately; migration 19's applied comment was not edited, per sqlx checksum discipline). |
| CR-34 | SUSPICION → REAL → FIXED — the min/max attributes are removed from both port inputs on the printers page (they blocked typing a full value; server-side 1..=65535 validation already exists and still refuses bad saves, PS-06). |
| CR-35 | FIXED — the register's tax rows and total carry explicit labels ("N items: ¥X (incl. tax ¥Y)", "Total ¥Z"); receipts and customer pages untouched. |

Gates after the pass: scripts/check.sh ALL CHECKS
PASSED; suites serial — locking 14/0, staff 26/0,
counter entry 20/0, printer settings 9/0 with the
CloudPRNT sim at 38/0, CMS 18/0, options 19/0,
printing 19/0 (P-12 failed once on its known
retry-window timing, passed on re-run), billing 25/0,
dine-in 33/0, takeout 22/0, tax 7/0. Full record in
docs/RESTAURANT_TEST_RESULTS.md (fix-pass entry).

Still unproven: CE-14's Place-button mid-flight
disabled state (Playwright rig now launches and
reaches the register under a granted session, but the
drive hung with an idle browser and was stopped; the
guard is the shared admin.js every admin form uses).
