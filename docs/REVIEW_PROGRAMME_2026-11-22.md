# Review Programme — 2026-11-22

Mandate (Basnet, 2026-11-22): a comprehensive end-to-end review of the whole
restaurant ordering system, then independent prioritise → implement → test →
verify cycles until the system meets production-release standards, with a
maintained record. Bars: no destructive production changes, no real customer
transactions without explicit authorisation. Standing bars inside the loop:
review-before-commit; no deleting existing functionality without approval;
no silent money-rule changes; parked roadmap scope (branches, delivery,
ingredients/stock, coupons/promotions) stays parked.

Baseline: HEAD `f1de55b` + the uncommitted billing change-display set
(payment rows + Summary Tendered/Change rows, billing suite 28/0).
Method, cycle 1: five parallel read-only audit tracks (customer journey,
staff/admin, security & money, printing & platform, visual/responsive/
accessibility), judged against the workbooks/spec, not the code's own
habits. Full per-track evidence: the review workspace files customer.md,
staff.md, security.md, platform.md, visual.md (2026-11-22).

## Verdict after cycle 1

No P0. The integrity core is sound and was re-verified in current code:
webhook HMAC + atomic ledger, capture binding in one FOR UPDATE
transaction, frozen-bill integrity, single floor-tax helper, CSRF,
form-ticket guards on all 9 surfaces, transactional print-job creation,
CloudPRNT contract fidelity, Argon2/session handling, the multiple-click
guard on every staff submit. The gaps concentrate in five places:
account/permission gating, the print path's edges, the deploy gate,
staff-board workflow, and text contrast.

Totals (deduplicated): P1 ×3, P2 ×13, P3 ×35.

## Finding register

### P1
- RP-01 Receipt reprint is broken. `queue_reprint` re-inserts every job as
  kind "reprint"; the renderer dispatches that to the kitchen-ticket arm,
  which requires an order_id that receipt jobs do not have — a reprinted
  receipt fails rendering, burns 8 retries, and returns to the failed list.
  It is also the only re-issue path for a closed bill's receipt, and the
  billing screen offers no reprint at all. [platform P1, staff F-4]
- RP-02 Staff account management is gated by login only. Any staff login —
  even one with zero permissions — can reset the owner's password,
  self-grant `settings` + `order_update`, create accounts, or deactivate
  colleagues (accounts.rs handlers take only CurrentStaff). Coupled fix:
  the bootstrap first account is inserted with an EMPTY permission set, so
  gating the page behind `settings` must ship together with bootstrap
  receiving all permissions, or a fresh deploy locks itself out. This
  revises the practical stance of WORKBOOK_STAFF OPEN-3 (single-role
  design) — flagged for the owner at review; the permission LABEL
  "Settings pages" also overpromises (it gates only the printer page).
  [security S3-01, staff F-1]
- RP-03 Deploy gate is unguarded. The live config.toml still carries
  staff_allowed_ips = [0.0.0.0/0, ::/0] (self-commented TEMPORARY),
  cookie_secure=false and a loopback public_base_url, and
  Config::validate() never guards them — nothing stops this file being
  copied to the VPS as-is. Fix: production-mode boot validation.
  [platform P1, security S3-10]

### P2
- RP-04 /takeout/done fabricates confirmations: it renders any ?pickup=
  value with no order load or ownership check (live-verified with an
  invented number), and the genuine page shows no items/total. [C-01]
- RP-05 Dine-in KOMOJU pending payments never expire: the 30-minute
  sweeper covers takeout only; a dine-in pending reserves its amount
  forever, the counter path refuses reserved yen, and no staff action can
  fail it — an abandoned phone payment bricks the table's settlement.
  (Matches the owner's carried open item; 30 min was the recommendation.)
  [S3-02, platform P3]
- RP-06 Table-token regeneration / deactivation do not evict bound phones:
  table_context never checks is_active or token validity, so a leaked QR
  photo keeps ordering (12h sliding session) after the documented
  incident response. [S3-03]
- RP-07 CloudPRNT gate has no attempt throttling, and every guess costs a
  full Argon2 verify on the shared blocking pool (brute force +
  CPU-amplification against staff-login hashing). [S3-04]
- RP-08 Orders board hides takeout payment state: no payment column,
  though the repository already selects payment_method — staff at pickup
  cannot tell prepaid KOMOJU from pay-at-pickup. [staff F-2]
- RP-09 Orders board is static: no refresh/polling; new orders, staff
  calls and payment problems appear only after a manual reload. [F-3]
- RP-10 Counter-entry cart has no per-line remove/quantity edit: one
  wrong add forces Discard-all and full re-entry. [F-5]
- RP-11 app_role is dead config: AppRole/serves_http/runs_tasks have zero
  call sites; every process binds HTTP and starts all workers, so a
  web/worker split deploy silently runs everything. Wire it or remove it
  (removal recommended — less dead surface). [platform P2]
- RP-12 Print worker and prepay sweeper ignore the shutdown watch: ~20s
  of drain aborts per stop, and a mid-send abort strands a job in
  `claimed` until the 600s stale-claim sweep after reboot. [platform P2]
- RP-13 No backup tooling or documented posture for restaurant_order:
  zero pg_dump hits in repo scripts; migrations auto-run as owner at
  every boot. (Owner policy decision needed for production; tooling can
  be built.) [platform P2]
- RP-14 Printed receipt is incomplete as a Japanese receipt: shop
  address/phone exist in ShopProfile but are never printed; no invoice
  registration number (T-number) field exists anywhere; 8% item lines
  are unmarked. Per-rate totals/tax ARE present. [platform P2]
- RP-15 --muted #8A8A84 is 3.15:1 on paper / 3.47:1 on white (AA needs
  4.5:1) and is used for small informational text; the passing
  --muted-strong (6.52:1) already exists. [visual F-01]
- RP-16 White on --accent #B57A1A is 3.64:1 — staff primary buttons
  (incl. Record payment) fail AA; the customer surface passes (7.79:1).
  --accent-dark (5.69:1) is the ready fix. [visual F-02]
- RP-17 (P3, found in batch 2a) CSRF HTML rewrite cap × unbounded
  admin lists: the tables list renders every table (~1.26 KB/row
  with per-row forms); at 794 dev tables the page reached
  1,049,358 bytes — 782 over the csrf middleware's 1 MiB
  MAX_HTML_BYTES — and the middleware's fallback serves it WITHOUT
  injected tokens, silently killing every form on the page
  (create/rename/regenerate/activate) in browsers and suites
  alike. Production tables are few, so the trigger is dev-data
  growth; the wart is the silent degradation + no pagination.
  Fix options (paginate the list, raise the cap, refuse loudly)
  are the owner's call; full evidence in the Batch 2a record.
  **FIXED in Batch 2b by pagination (see the record below);
  the dev-residue wipe remains the owner's separate call.**

### P3 (grouped; full text in the track files)
Customer: hard-coded Japanese htmx toast + QR-entry 500s; language toggle
always returns to menu top; item-404 inconsistency between fronts; refusal
page is a dead end; info pages always link back to takeout; empty option
groups on takeout item page; no status auto-refresh; menu search matches
only the active language; 36px card add button + symbol-only stepper
labels; binary tax-class ternary (latent); reflected ?error= on takeout
pages (see also S3-06).
Staff: counter entry costs a page round-trip per item; Tables page shows
the one-time QR URL as raw text (no QR image/print helper); audit log
visible only as the dashboard's latest 10; combobox empty-state string is
Japanese inside the English UI and the JS change readout uses U+00A5 ¥
vs the server's full-width ￥; items list has no name search; htmx loaded
on every admin page, used nowhere.
Security: shared CloudPRNT credential + self-asserted MAC allows
cross-station impersonation; webhook ledger-before-processing crash
window (mitigate with a reconciliation sweep); re-starting a pending
payment mints a second live KOMOJU session (double capture refused and
alerted, customer charged twice pending manual refund); order-cancel vs
bill-freeze race leaves cancelled lines off a frozen bill's itemisation
(total unaffected).
Platform: TCP path counts socket-write success as printed; print-worker
logs land in the customer log file; cancellation tickets queued
post-commit outside a transaction; single shared printer_port and
unvalidated format/channel strings; receipt never prints the tendered
amount; non-Shift_JIS characters print as literal &#…;; staff cannot see
pending/claimed jobs; drawer kick rides the receipt (CloudPRNT can pop
minutes late); compose default DB password + run.sh wait-loop trap; log
retention prunes any file in logs/.
Visual: change readout has no aria-live; sub-44px targets (36px add,
~29px lang buttons); combobox ARIA incomplete; small-screen admin tables
lose SR semantics; no skip link; token drift (sidebar #1f2a26 literal,
#c9c2b6 ×14); dead EC CSS blocks incl. a print rule for a nonexistent
.receipt class; customer carts ignore the .empty-state pattern; no print
CSS for the table-URL page; cart bar ignores iPhone safe-area; language
toggle exposes no current language.

## Fix batches

- Batch 1: RP-01 (incl. a Reprint-receipt action on the billing page),
  RP-02 (gate + bootstrap, coupled), RP-03, RP-04, RP-05.
- Batch 2: RP-06 … RP-16.
- Batch 3: the P3 sweep, grouped by surface.
Each fix: workbook row first where behaviour changes, implementation,
the relevant suites, then the record below updated. Nothing is committed
without the owner's review.

## Owner decisions flagged (not silently taken)
- RP-02 revises the OPEN-3 single-role stance in effect (gate added;
  roles themselves are NOT introduced).
- RP-13 production backup policy (tooling built in batch 2; retention
  policy is the owner's).
- RP-14 the T-number VALUE is shop data only the owner can supply (the
  field can be built without it).
- RP-11 wire-vs-remove app_role (recommendation: remove).

## UNVERIFIED-LIVE register (honest limits)
Real MCP31LB behaviour (StarPRNT acceptance, CloudPRNT firmware, DK kick
firing the CMI drawer) — simulator + byte pins only; real Epson over TCP
likewise. Full browser QR→KOMOJU journey. Counter Place-button mid-flight
disabled state (3 rig attempts, all browser deaths — still unproven).
Shutdown drain timing (code-inferred). On-the-wire headers/cookies.
Deploy-day items (no production deployment exists yet).

## Completed improvements
- Batch 1 (2026-11-22): RP-01 receipt reprint kind + billing-page
  Reprint receipt; RP-02 accounts gate + bootstrap permissions;
  RP-03 production-mode deploy gate; RP-04 /takeout/done ownership;
  RP-05 dine-in pending-payment expiry. Detail: Batch 1 record.
- Batch 2a (2026-11-22): RP-06 token eviction (binding dies with
  the token; inactive tables refuse bound phones); RP-07 CloudPRNT
  gate failure throttle; RP-12 shutdown watch in the print worker
  and prepay sweeper; RP-13 restore-proven backup tooling.
  Detail: Batch 2a record.

## Test results
- Batch 1: printing 20/0, billing 31/0, takeout 26/0,
  counter_entry 20/0, printer_settings 9/0 (sim 38/0), locking
  14/0, tax 7/0, staff 30/0; check.sh ALL CHECKS PASSED;
  configuration unit tests 7/7.
- Batch 2a: dine_in 40/0 (DI-24/DI-25 new), billing 31/0,
  printing 20/0 (RP-07 run), printer_settings 11/0 with sim 38/0
  (PS-10 new, clean re-run after capture-proven residue),
  auth_throttle unit tests 5/5, check.sh ALL CHECKS PASSED.
  Printing on the RP-12 binary: 11 passed / 9 failed — every
  failure downstream of the RP-17 CSRF-cap crossing (diagnosed
  in the Batch 2a record), not of the RP-12 change; the direct
  RP-12 proof is the timed shutdown: SIGTERM→exit 20.18 s
  before, 0.056 s after, zero drain aborts.

## Remaining risks
(carried in the register above until each batch closes them)

## Batch 1 record (2026-11-22, implemented, UNCOMMITTED — owner's review pending)

- **RP-01** Receipt reprint: `queue_reprint` keeps kind `receipt` for
  receipt jobs (kitchen copies keep kind `reprint` + stamp); the closed
  billing page gains a **Reprint receipt** action
  (`POST /admin/billing/{id}/reprint-receipt`, audited as print.reprint).
  Workbook: WORKBOOK_PRINTING P-28, WORKBOOK_BILLING B-22.
  Suites: printing 20/0 (P-28 green), billing 31/0 (B-22 green).
- **RP-02** Accounts gate + bootstrap (coupled): all five account
  handlers (list/new/create/edit/update) require the `settings`
  permission, fresh per request, GET and POST (the printer page's
  pattern); `bootstrap_staff` inserts the first account with EVERY
  permission; the permission label is now "Settings & staff accounts";
  the sidebar's Staff Accounts entry follows the Printers rule (shown
  only with the grant). Workbook: WORKBOOK_STAFF S-20/S-21/S-22,
  OPEN-3 marked superseded. Proof: staff suite 30/0 (S-20/S-21 green);
  a scratch-database boot created bootstrap-probe@example.com holding
  {order_update, settings}, which then passed both gates live (staff
  page 200, printers page 200); the dev admin still reaches
  /admin/staff (200). Scaffolding fallout, fixed in the suites (no
  assertion changed): test_printer_settings / test_locking /
  test_tax used to SQL-reset the admin's permissions to '{}' after
  granting settings mid-suite — under the gate that strands the
  admin (the 2026-11-21 incident shape); all three now snapshot the
  admin's entry set and restore it.
- **RP-03** Deploy gate: new `environment` config key (default
  "dev"; the value is spelling-validated). In production,
  `Config::validate()` refuses the boot when staff_allowed_ips
  contains 0.0.0.0/0 or ::/0, when cookie_secure is false, or when
  public_base_url is loopback — each with a named message. Dev
  behaviour unchanged (the key is documented in config.toml with
  its dev value). This register entry is the fix's workbook home
  (no config workbook exists). Proof: configuration unit tests 7/7
  (two new); a production copy of the live config exits 101 at
  boot naming all three postures; a production config with the
  postures closed boots and answers healthz 200.
- **RP-04** /takeout/done: the handler loads the order via the
  session-stored order ID (the pay pages' ownership notion) and
  renders the confirmation only when the query pickup number is
  that order's own; the page now shows the order's item lines and
  total. Unknown/foreign numbers redirect to /takeout with the
  generic not-found flash. Workbook: WORKBOOK_TAKEOUT TO-17/TO-18.
  Suite: takeout 26/0.
- **RP-05** Dine-in pending expiry (decides WORKBOOK_BILLING
  OPEN-2): the 5-minute sweeper now also fails dine-in pending
  payments older than 30 minutes on non-closed sessions,
  releasing the M3 reservation; the session stays frozen and
  collectable. Workbook: B-23. Suite: billing 31/0 (B-23 green).
- Regression pass (serial): printing 20/0, billing 31/0, takeout
  26/0, counter_entry 20/0, printer_settings 9/0 (CloudPRNT sim
  38/0 inside), locking 14/0, tax 7/0, staff 30/0;
  `scripts/check.sh` ALL CHECKS PASSED (after cargo fmt).
  One transient failure diagnosed, not papered over: the first
  printer_settings run failed its sim baseline "exactly one TCP
  capture" check because a counter-entry-suite kitchen ticket
  (order #1379, left pending with no printer listening) flushed
  over TCP inside the sim's snapshot window — cross-suite
  residue, pre-existing, unrelated to this batch's diff; the
  clean re-run passed 38/0. Suites NOT run in this batch:
  dine_in, cms, options (no changed surface).

## Batch 2a record (2026-11-22, implemented, UNCOMMITTED — owner's review pending)

- **RP-06** Token eviction (security S3-03): the QR entry now
  stores the scanned token's SHA-256 fingerprint in the phone
  binding beside the table session ID; `table_context` and
  the bill page's `bill_context` refuse when the table is
  inactive or the fingerprint no longer matches the table's
  stored hash. Regeneration therefore evicts already-bound
  phones at their next request; the table's open session,
  orders and bill are untouched, and a scan of the new QR
  rejoins the same sitting. Deactivation refuses bound
  phones for as long as it lasts; reactivation restores
  them (the token never changed). Bindings made before
  RP-06 carry no fingerprint and resolve as unbound — a
  one-time re-scan per phone at deploy. Workbook:
  WORKBOOK_DINE_IN DI-24/DI-25. Suites: dine_in 40/0
  (DI-24/DI-25 green), billing 31/0. (First dine_in run
  failed DI-24/DI-25 because the suite does not restart
  the app and was still testing the pre-RP-06 binary;
  after restart_app the same suite passed 40/0 — process
  lesson recorded, no assertion changed.)
- **RP-07** CloudPRNT gate throttle (security S3-04): a
  dedicated instance in auth_throttle, keyed by
  (canonical MAC, effective source IP) plus a per-IP
  counter. 10 pair failures inside 10 minutes — or 30
  from one address — lock the pair/address for 5
  minutes; the controller's gate answers 429 BEFORE
  auth_gate runs (before the Argon2 verify for
  page-stored credentials). Only failures are recorded;
  a success clears both counters for the source, so a
  correctly configured printer can never be locked out
  by its own traffic. Numbers documented in
  docs/CLOUDPRNT.md. Workbook: WORKBOOK_PRINTING P-29,
  WORKBOOK_PRINTER_SETTINGS PS-10. Tests: auth_throttle
  unit tests 5/5 (pair lock, MAC-spelling key sharing,
  success reset, IP lock, lock expiry); printer_settings
  suite 11/0 with PS-10 green and the sim at 38/0 on the
  clean re-run; printing 20/0.
- **RP-12** Shutdown watch: `run_worker` and `run_sweeper`
  now take the watch receiver like the other supervised
  tasks — idle sleeps are interruptible, a pass in flight
  (including a printer send) always finishes, and both
  log a "stopped" line. No behaviour change while
  running. Proof: check.sh ALL CHECKS PASSED; timed
  SIGTERM on the running app — 20.18 s to exit before
  the fix (two 10 s drain aborts, measured on the
  pre-fix binary), 0.056 s after, with "print worker
  stopped" / "prepay sweeper stopped" in the same
  millisecond as SHUTTING DOWN and no abort warnings.
  The printing suite against the RP-12 binary stopped
  at 11/9 for an unrelated, diagnosed cause (RP-17
  below); its worker-path sections that ran before the
  cause bit (P-01/P-02/P-03/P-06) passed on the new
  binary, and the full suite had passed 20/0 on the
  RP-07 binary an hour earlier.
- **RP-13** Backup tooling: scripts/backup_db.sh
  pg_dumps restaurant_order to
  ~/backups/restaurant-order/<timestamp>.sql (outside
  the repo), restores it into a scratch database and
  compares every public table's row count, failing
  loudly if the proof fails; the scratch is dropped
  either way. Retention/schedule stay the operator's
  policy (no policy invented). First run PROVEN:
  restaurant_order-20261122-134242.sql (25.8 MB), all
  25 tables matching (staff 75, orders 1427, payments
  636, print_jobs 1923). One line added to
  docs/HARDWARE.md's deploy notes. No app code change.
- **New finding RP-17** (registered above): during the
  RP-12 printing run, every section that creates a
  table failed with empty IDs. Proven cause, not the
  batch's changes: /admin/tables renders 1,049,358
  bytes (794 tables × ~1.26 KB of per-row forms) —
  782 bytes over the CSRF middleware's 1 MiB
  MAX_HTML_BYTES — so the page is served with ZERO
  injected CSRF tokens (the middleware's WARN-logged
  fallback), and create_table's token extraction comes
  up empty. The same suite passed 20/0 an hour earlier;
  the crossing is dev-data growth (the carried
  dev-residue question), roughly one table row past
  the cap. The defect is real regardless of the suite:
  in a browser, every form on the tables page is
  currently dead. NOT fixed in this batch (outside its
  four fixes): options are paginating the tables list,
  raising the cap, or making the fallback loud; the
  dev-residue wipe is already the owner's open call.
- Regression pass (serial): dine_in 40/0, billing 31/0,
  printing 20/0 (RP-07 run) then 11/9 on the RP-12
  binary (RP-17 cause, above), printer_settings 11/0
  (sim 38/0). One transient failure diagnosed, not
  papered over: the first printer_settings run's sim
  baseline failed its capture-count check because
  kitchen jobs from the BILLING suite (orders
  #1420–#1433, tables T1B6…T1B11) flushed over TCP
  inside the sim's snapshot window — capture inspection
  named every extra ticket; the clean re-run passed
  38/0. Suites NOT run in this batch: takeout, cms,
  options, counter_entry, locking, tax, staff (no
  changed surface; billing + dine_in cover the shared
  session code, printing + printer_settings the gate).
- Remaining from Batch 2: RP-08, RP-09, RP-10, RP-11
  (owner's wire-vs-remove call still open), RP-14,
  RP-15, RP-16 — for the next batch.

## Batch 2b record (2026-11-22, implemented, UNCOMMITTED — owner's review pending)

- **RP-17** Tables pagination: the tables list now follows
  the admin's shared pager (staff_per_page = 20, the
  items/orders/billing pattern): a paged repository query
  (ORDER BY label, id LIMIT/OFFSET), the shared Pager on
  the template, and every row action (rename, regenerate,
  activate/deactivate) carries its page through the POST
  and returns to it; create keeps its page-1 landing
  because its one-time token rides the flash there. At
  the current 794 dev tables: page 1 renders 39,805 bytes
  (was 1,049,358) with 62 CSRF tokens injected, 40 pages,
  last page likewise token-carrying. Workbook:
  WORKBOOK_DINE_IN DI-26. Suites: dine_in 45/0 (DI-26
  proves size, tokens, pager, own-page rendering and a
  row action from page 38 returning to page 38).
- **RP-08** Orders board payment state (staff F-2): the
  board gains a Payment column; takeout rows carry a
  badge — "Prepaid" (KOMOJU, in the board's public-status
  badge style) or "Pay at pickup"; dine-in rows show no
  badge. The repository already selected payment_method;
  the board query now returns it and the view maps it.
  Workbook: WORKBOOK_TAKEOUT TO-19. Suites: takeout 29/0
  (TO-19 captures the suite's prepay order at the stub,
  lands it placed, and asserts both badges on their own
  rows).
- **RP-09** Orders board refresh (staff F-3): the board
  opts in via data-board-refresh="30"; a poller in
  admin.js reloads the page every 30 s ONLY while the
  tab is visible, no form carries the multiple-click
  guard's data-submitting mark, and focus is not inside
  a form control — otherwise it defers to the next
  cycle, so a staff action in progress is never
  interrupted. Filters ride the URL, so a reload keeps
  the current view. Workbook: WORKBOOK_DINE_IN DI-27.
  Suites: dine_in 45/0 (DI-27 asserts the marker and the
  three defer conditions in the served script). The
  live in-browser reload timing itself is UNVERIFIED
  (no browser rig in this batch) — the defer logic is
  code-proven and suite-asserted, not observed firing.
- **RP-10** Counter-entry line edit (staff F-5): each
  register cart line gains a quantity form and a Remove
  form (hidden while the session is frozen), posting to
  the new POST /admin/counter-entry/line. The handler
  keeps the register's conventions — order_update gate,
  owner resolution, the frozen-session refusal with the
  same wording as Discard — and writes through the
  customer cart's own set_quantity (owner predicate,
  cap 20, quantity 0 deletes the line). Workbook:
  WORKBOOK_COUNTER_ENTRY CE-16. Suites: counter_entry
  22/0 (quantity edit applies, remove deletes only its
  line, placement contains exactly the edited lines).
- **RP-14** Receipt completeness (platform P2 + P3):
  migration 22 adds shop_profile.invoice_registration_
  number (blank default), taken only after backup
  restaurant_order-20261122-135213.sql was restore-proven
  by scripts/backup_db.sh. The receipt header (both
  renderers, one shared layout in escpos.rs) prints the
  profile's address lines, phone and 登録番号 under the
  shop name, each only when set — an unconfigured shop's
  receipt is byte-identical to before (the pre-existing
  ESC/POS byte pin passes UNCHANGED). 8% item lines
  carry ※ and the footnote ※は軽減税率対象です prints
  when any 8% line exists; お預かり prints ahead of
  お釣り when a cash payment recorded a tendered amount
  (the billing render now sums captured payments'
  tendered_yen). The profile form gains the optional
  field, validated at save as blank or T + 13 digits.
  Workbook: WORKBOOK_PRINTING P-30, WORKBOOK_CMS C-17.
  Suites: printing 23/0, cms 21/0, billing 31/0. New
  byte pins: the full-profile ESC/POS receipt is pinned
  byte-for-byte; the StarPRNT side asserts the same
  content in SJIS. (P-30's first two runs failed on the
  CHECK, not the code: the fake printer restarts its
  connection numbering when P-12 restarts it, so a
  count-based capture window can never grow — the
  receipt overwrote conn_0005 with the correct content,
  proven by capture inspection; the check now finds its
  capture by the registration line, which no other
  receipt carries. No assertion was weakened.)
- **RP-15/RP-16** Contrast (visual F-01/F-02): the five
  small-informational-text rules the audit named move
  from --muted (3.15:1 on paper) to --muted-strong
  (6.52:1) — design.css .product-card.rating, .tax-note,
  .card-tax-note, .line-qty and style.css .cart-tax-row;
  the staff .primary-button background and border move
  from --accent (white on it: 3.64:1) to --accent-dark
  (5.69:1). The customer surface is unaffected (its
  .customer-body.primary-button override already passed
  at 7.79:1). Nothing else was restyled. Proof is the
  grep-level before/after in the batch report; no suite
  covers CSS.
- Gate and regressions: scripts/check.sh ALL CHECKS
  PASSED (fmt, build, 83 app unit tests including both
  new receipt pins, 7 configuration tests, clippy).
  Suites run serially: dine_in 45/0, takeout 29/0,
  counter_entry 22/0, printing 23/0, cms 21/0, billing
  31/0, staff 30/0. Migration 22 applied at restart;
  siblings :3000 (200) and :3100 (404, its normal root)
  verified after the restart; dev admin permissions
  still {order_update, settings}; the shop profile was
  restored to its pre-suite values (Sakura Diner,
  address/phone/registration blank) after the suites.
- Remaining from Batch 2: RP-11 only (app_role
  wire-vs-remove — the owner's call, untouched). Batch 3
  (the P3 sweep) remains.

### Batch 2c — tablet billing money display (owner request, 2026-11-22)
The billing Summary now leads with a money panel (workbook B-24): the
Total as a large bold figure (2.1rem/800), and the Change — whenever one
is due — on its own gold-tinted panel at hero size labelled "Change to
return", so the two figures can never be confused. The live readout in
the counter-payment form uses the same panel while the tendered amount
is typed and gained aria-live (closing visual F-03); the method select
and tendered input are tablet-sized (52px, 1.2rem). Detail rows (state,
tax classes, Paid, Tendered, Remaining) remain in the table below.
Files: views/staff/pages/billing_detail.html, views/assets/css/admin.css
(--gold-tint token added), docs/WORKBOOK_BILLING.md (B-21 revised, B-24
added), scripts/test_billing.sh (B-21 check follows the new markup;
B-24 added). Billing suite: 32 passed, 0 failed. Live proof: DEMO-A's
closed bill renders Total ￥5,000 in the hero and Change ￥5,000 on the
panel. Uncommitted, as part of the programme tree.

## Batch 3a record (2026-11-22, implemented, UNCOMMITTED — owner's review pending)

P3 sweep, customer + visual half (audit: customer.md C-03…C-14,
visual.md F-04…F-13; F-03 was already closed by Batch 2c). All 20
items landed at full scope; notes where the landing differs from
the audit text are inline.

- **C-03** htmx failure toast localised: the dine-in and takeout
  layouts stamp the toast region with the session language's
  strings (`data-error-message` from the new UiText
  `connection_error`, `data-close-label`); app.js's
  `showErrorToast` reads them, keeping the Japanese literals as
  fallback. Workbook DI-31 — code-proven only: the toast fires
  on htmx transport errors, which the suites cannot inject.
- **C-04** QR-entry errors localised: `entry()` passes the
  session language to its error pages, and the token-conflict
  branch renders through the chrome error page like every
  other customer refusal. Workbook DI-31 (with C-03).
- **C-05** Language toggle returns to the current page: both
  layouts carry a hidden `next` field that app.js fills with
  `location.pathname`; the server validates it through
  `toggle_return` — exactly `/` or a path under the front's own
  prefixes (dine-in: /menu /item /cart /orders /bill /info;
  takeout: /takeout /info), anything else falls back to the
  front's home. Workbook DI-28 / TO-20. Suites prove the
  return, the off-site fallback, and the cross-front fallback.
- **C-06** Takeout item-not-found unified on the dine-in
  pattern: the styled chrome refusal with HTTP 404 (was bare
  text). Workbook TO-23.
- **C-07** Refusal page is no longer a dead end: it names the
  shop and offers exits (top page, takeout front). Refusal
  paths render through `error_response_chrome`, which loads
  the real profile name; the synchronous `error_response`
  kept for 500 paths and the router fallback still shows the
  config name. Workbook DI-32.
- **C-08** Info-page back link follows the visitor's front:
  a bound phone returns to /menu ("Back to the menu"),
  everyone else to /takeout ("Back to the takeout menu"),
  localised both ways. Workbook CMS C-18. CMS suite 21/0.
- **C-09** Takeout item page filters option groups with no
  active values, like dine-in. Workbook TO-24 (the fixture's
  value is deactivated by direct UPDATE — no admin toggle
  exists for a value's active flag).
- **C-10** Customer status pages auto-refresh: orders, bill,
  and a found takeout status carry `data-page-refresh="30"`;
  the app.js poller mirrors the staff board's discipline
  (RP-09: visible only, never while a form is submitting or
  focus sits in a form control) and adds one stricter rule —
  any typing or change in any form defers refresh for the
  rest of the page view, so a half-typed bill request is
  never lost. The takeout status page re-runs its lookup
  form instead of reloading (its result exists only as a
  POST response). Workbook DI-29 / TO-21. The live reload
  timing is UNVERIFIED (no browser rig), as with RP-09.
- **C-11** Menu search matches both languages: menu cards
  carry `search_name` (Japanese name + English name) as the
  search key in both modes; menu.js is unchanged. Workbook
  DI-30.
- **C-13** Tax-class note derived from the rate: `tax_note()`
  maps 8 to the reduced-rate note and 10 to the standard-rate
  note; any other rate renders no class note at all (and the
  menu card / item page omit the empty note cleanly), so a
  future third class cannot be silently mislabelled.
  Workbook TX-09. Tax suite 7/0.
- **C-14 / S3-06 (takeout half)** `?error=` reflection closed:
  the takeout item and pay pages take their message from the
  one-shot session flash (the dine-in bill pattern); pay_start
  and pay_return flash a localised app-generated message and
  redirect to the plain pay URL. A crafted `?error=` now
  renders nowhere. Workbook TO-22. The takeout cart never had
  a `?error=` producer (its error is internal-only) — no
  change needed there.
- **F-04 remainder** Touch targets: `.round-add` 36px → 44px;
  item steppers get real aria-labels from UiText ("Decrease
  quantity" / 「数量を減らす」, "Increase quantity" /
  「数量を増やす」) instead of the bare symbols; `.lang-button`
  gains min-height 40px; phone nav links padded to ≥40px.
- **F-05** Combobox ARIA: each combobox listbox gets a unique
  id wired as the input's `aria-controls`; options carry ids
  and arrow-key navigation maintains
  `aria-activedescendant` (cleared on render and close).
- **F-06** Small-screen admin tables keep their semantics:
  all 20 admin tables are wrapped in `.table-scroll`, and the
  ≤860px sideways scroll moved from `display:block` on the
  table to the wrapper. The audit's optional right-edge fade
  was not added.
- **F-07** Skip-to-content link on the customer layouts
  (localised) and the staff layout; every layout's `<main>`
  and the bare-layout pages carry `id="main-content"`.
- **F-08** Token drift closed: `--line-strong` joins the
  admin `:root` and replaces all 14 `#c9c2b6` literals; the
  sidebar and nav-open `#1f2a26` become `var(--side)`.
- **F-09** Dead EC CSS removed, census-proven (every class
  grep-checked against all templates, JS, and Rust first):
  design.css 1078 → 695 lines (agent-pick, steps, chat family
  + its two keyframes, lightbox, ratings, star-input, and the
  `@media print` block for the nonexistent `.receipt`);
  admin.css 2565 → 2256 lines (packing family + its print
  block, shipment-box, admin-reply / admin-review / admin-tag
  / tag families, admin-refund-form). Live traps preserved:
  the `.product-grid:not(.chat-result …)` rules, `.cart-bar`,
  and `@keyframes toast-in`. One historical comment still
  mentions `.admin-refund-form` as EC provenance prose.
- **F-10** Both customer carts use the system's `.empty-state`
  panel for the empty branch (a back-to-menu link already
  followed each).
- **F-12** Cart bar safe area: `.cart-bar-inner` padding and
  the body compensation both add
  `env(safe-area-inset-bottom, 0px)`. Device verification
  outstanding, as the audit already flagged.
- **F-13** The active language button carries
  `aria-current="true"` in both customer layouts.

Suites: dine_in 54/0 (new DI-28…DI-32), takeout 36/0 (new
TO-20…TO-24), billing 32/0, staff 30/0, cms 21/0, options
19/0, tax 7/0; scripts/check.sh ALL CHECKS PASSED (fmt,
clippy, cargo test, doc, audit). One suite-authoring lesson
recorded: DI-25's table deactivation rotates the QR token
(RP-06), so end-of-suite customer checks cannot rejoin with
the setup token — the DI-28 block mints its own table and
binds a fresh jar instead. Working tree after this batch:
102 changed paths over HEAD f1de55b (cumulative with Batches
1–2c; 98 tracked files, +2369/−959). Siblings verified after
the restart: :3000 → 200, :3100 → 404. Batch 3b (staff /
security / platform P3 half) remains.

## Batch 3b record (2026-11-22, implemented, UNCOMMITTED — owner's review pending)

Batch 3b closed the staff / security / platform half of the
P3 sweep (audit files: staff.md F-6…F-11, security.md
S3-05/07/08/09, platform.md P-31…P-35), plus item 19 added
by the owner mid-run (call-staff on the customer orders
page). Workbook first for every behaviour change: CE-17,
S-23…S-27, PS-11, PS-12, B-25, B-26, DI-33, and P-31…P-35
in the printing workbook. Pre-migration backup
restaurant_order-20261122-152901.sql restore-proven (all 25
table counts matched) before migration 23.

- **F-6 / CE-17** Register add landing: a successful
  counter-entry add redirects to the register with
  `&added=<line id>#current-order`; the cart section carries
  the anchor, the just-added (or merged-into) row is
  highlighted in the gold tint, and focus moves to the cart.
  The workbook states honestly that the round-trip itself is
  unchanged (one full server-rendered load each way) — only
  the landing changed.
- **F-7 / S-23** Table QR: the created/regenerated table's
  URL flash now also renders inline on the tables list as a
  server-side SVG QR (the `qrcode` crate was already a
  dependency) with a link to a print-friendly sheet at
  GET /admin/tables/qr; opening the sheet consumes the
  flash. Print CSS hides the admin chrome. The flash now
  lives in the staff session until the sheet is opened or
  another table action overwrites it (stated trade-off).
- **F-8 / S-24** Dedicated audit log page at /admin/audit
  (sidebar, all signed-in staff): ILIKE substring filter on
  action/target, shared pager at staff_per_page; the
  dashboard's latest-10 now shares the row constructor.
- **F-9 / S-25** Combobox empty state in English; the three
  JS yen escapes aligned to the server's full-width ￥.
- **F-10 / S-26** Items list name search: server-side `q`
  (ILIKE over Japanese + English names, LIKE metacharacters
  escaped), carried by the pager alongside the category.
- **F-11 / S-27** htmx script include removed from the
  STAFF layout only, after verifying zero hx- attributes in
  views/staff/** and zero htmx usage in admin.js. The
  customer surface is untouched.
- **S3-05 / PS-11** Per-station CloudPRNT credentials
  (migration 23): kitchen and counter each have their own
  username + credential on the printer settings page and in
  the gate — the gate resolves the station from the MAC
  first and verifies against that station's pair; the
  shared pair remains the fallback for stations without
  their own. Clearing a station username clears its pair
  completely. Live-proven with a six-expectation probe
  (isolation both ways, fallback, Argon2id storage, clean
  clear). Residual, documented in PS-11 and
  docs/CLOUDPRNT.md: impersonation fully closes only once
  BOTH stations carry their own pair.
- **S3-07 / B-25** The webhook crash window is closed by
  sweeper reconciliation (the smaller option; the ledger
  write stays put): every sweeper tick first re-checks
  KOMOJU pendings older than 30 minutes that still carry a
  hosted session id, through the existing recheck path,
  before the fail passes run — their status predicates then
  skip anything the recheck captured.
- **S3-08 / B-26** Re-starting a pending KOMOJU payment now
  reuses the live hosted session (the session state fetch
  learned to return its URL) instead of minting a second
  one; expired/cancelled/failed sessions and fetch failures
  fall through to minting exactly as before. The stub's GET
  session answer gained session_url to mirror the real API.
- **S3-09 + P-31** Order cancel: the frozen/closed-bill
  check moved INSIDE the cancel transaction (locked session
  read), and the cancellation kitchen tickets are inserted
  in the same transaction via the print service's new in-tx
  queue function — the post-commit queue that could be lost
  silently is gone.
- **P-32** The staff orders page shows in-flight
  (pending/claimed) print jobs alongside the failed list.
- **P-33** Ticket text encoding: characters Shift_JIS
  cannot represent now print as ・ in BOTH renderers instead
  of the literal &#…; entity text (the converter's
  fallback); mappable text is byte-identical (existing byte
  pins untouched, one new pin for the placeholder path).
- **P-34** TCP print honesty is in the log wording: "sent
  to … over TCP (delivery unconfirmed)". The job status
  string 'printed' is unchanged (state machine untouched);
  no admin UI text claimed delivery for TCP jobs.
- **P-35** Log routing: the print worker now runs inside a
  `surface = "printer"` span, so its events land in
  printer_app.log (live-proven: zero worker lines in the
  customer log after the restart, 44 TCP outcome lines in
  the printer log). The worker supervisor's own
  restart/panic lines remain in the customer log (general
  infrastructure). Retention pruning is scoped to the app's
  own four log names and their rotations (live A/B proof: a
  planted 40-day-old foreign file survived a restart's
  prune pass while an ancient own-pattern file was
  deleted). Legacy logs/app.log.* rotations sit outside the
  scope deliberately — owner's call if they should go.
- **PS-12** Config validation: printer format/channel
  strings from config.toml are validated at load; a typo
  fails startup naming the bad value (unit-pinned).
  Per-station config ports added (kitchen_printer_port /
  counter_printer_port, falling back to the shared port).
- **Drawer note** (docs/HARDWARE.md): on CloudPRNT the
  drawer kick rides the receipt, so the drawer opens on the
  printer's next poll cycle — possibly minutes late; hold
  the cash until the receipt prints and the drawer opens.
- **Dev scripts**: docker-compose.yml requires
  POSTGRES_PASSWORD from the environment (no default);
  run.sh now fails loudly, naming the :5432 collision with
  agentic-db, when Postgres never becomes ready.
- **Item 19 / DI-33** (owner-requested): the customer
  orders page carries the same call-staff block as the menu
  and item pages (button, or the waiting state while a call
  is open), computed on every render so the page's C-10
  auto-refresh keeps it correct. Suite DI-33 added.

Suites: printing 23/0, printer_settings 11/0 (CloudPRNT sim
38/0 inside), billing 32/0, staff 30/0, dine_in 56/0 (54 +
the two new DI-33 checks), takeout 36/0, counter_entry
22/0, cms 21/0, locking 14/0, tax 7/0, options 19/0;
scripts/check.sh ALL CHECKS PASSED (fmt, clippy, doc,
audit); unit tests 93 passed / 0 failed.

One suite repair, no app change: locking LK-09's table
half had been failing since RP-17 (Batch 2b) — the suite
fetched rename form tickets from page 1 of the
now-paginated tables list, while a fresh table sorts to a
later page (930 dev tables). The suite now computes the
table's page from its label rank; the app flow itself was
verified sound by the same run.

Working tree after this batch: 128 changed paths over HEAD
f1de55b (cumulative with Batches 1–3a; 119 tracked files,
+3767/−1159, plus untracked migration 23, the audit/QR
sources and templates). Siblings verified after every
restart: :3000 → 200, :3100 → 404.

### Remaining items after Batch 3b (updated)

- **RP-11** `app_role` wire-vs-remove: STILL the owner's
  call (recommendation: remove). Not implemented.
- **S3-05 residual**: stations without their own CloudPRNT
  pair still share the shared pair; full impersonation
  closure needs both stations on their own pairs (owner /
  shop setup decision, documented in PS-11).
- **Legacy log rotations** (logs/app.log.*) sit outside
  the retention scope — owner's call.
- Real-printer behaviour (Star MCP31LB units) and the
  counter Place-button mid-flight disabled state remain
  UNPROVEN — no physical printers exist; unchanged.
- The dev-residue wipe (930 suite tables and similar)
  remains the owner's open call.
- The whole tree (Batches 1–3b) remains UNCOMMITTED,
  awaiting the owner's review.


## Visual Pass (2026-11-22, after Batch 3b, UNCOMMITTED)

The rendered-UI verification the earlier rig crashes had blocked, run in a
real Chromium (Playwright on sagar, contained venv + locally extracted
libraries; the app was driven, not curled). Full report and 31 screenshots:
the review workspace's `review-1122/visual-pass-report.md` and
`review-1122/visual-pass/`.

- **Staff-call flow is now live-proven in a browser**, end to end: orders
  page button (item 19) -> tap -> customer waiting pill -> board lists the
  call with its "On my way" action -> resolve -> board and customer both
  clear. The menu-page entry point was exercised the same way.
- **The counter Place-button mid-flight disabled state is PROVEN** (route
  delayed 3s; the button read disabled mid-flight and renders in its
  greyed tone; the order then placed normally). This supersedes the
  "remain UNPROVEN" line in the remaining-items list above.
- **Billing money panel verified by eye** at tablet and desktop: Total
  hero dominant, Change on its own gold panel (DEMO-A: 5,000 / 5,000);
  the live readout on a throwaway bill shows "Change to return: 500"
  in the same panel as the tendered amount is typed. No payment was
  recorded; DEMO-A/DEMO-B untouched.
- **QR print sheet verified** in screen and print media: print hides all
  admin chrome - label, QR, instruction, URL only. (/admin/tables/qr
  serves the sheet only in the session that just created/regenerated
  the table; otherwise it lands on the list - by design.)
- **Veto fixes** (design veto granted by Basnet 2026-11-22;
  presentation layer only, both in asset files the programme already
  modified, tree still 128 paths, uncommitted):
  - VF-1: at the stacked breakpoint (<=860px, the staff tablet) the
    admin sidebar now starts COLLAPSED when the browser has no stored
    preference - before, ~1,950px of navigation preceded the content
    on every staff page. Stored choices still win; desktop unchanged.
    views/assets/js/admin.js. Suites after: staff 30/0, dine_in 56/0.
  - VF-2: while collapsed, the main column gains top room so page
    headings clear the floating Open-menu button (it overlapped the
    H1). views/assets/css/admin.css. Measured: button bottom 46px,
    H1 top 60px.
- Report-only: a faint label-column tint overhang under the billing
  summary's last row (cosmetic). Investigated and cleared: the desktop
  board's root scrollWidth excess is the by-design .table-scroll
  region, not page overflow.
- Still unproven: real MCP31LB printer behaviour; on-device safe-area
  (F-12); the 30s auto-refreshes were not re-observed firing in this
  pass. All throwaway visual-pass data was deleted and verified zero.
