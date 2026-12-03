# Workbook — Full Verification Programme (Expected Results / Functional Test / HTMX Residue)

Date opened: 2026-12-03 · Base: HEAD `4cf5623` · Grounding record:
`postback-audit/REPORT.md` (96-POST inventory + classifications),
WORKBOOK_HTMX.md, WORKBOOK_POSTBACK.md (Batch 1+2 shipped),
WORKBOOK_UI_UPGRADE.md. Nothing in those records is re-litigated here;
the KEEP list stands.

## The three phases, in order

1. **Expected Results Doc** —
   `~/workspace/restaurant-platform-programme/expected-results/EXPECTED-RESULTS.md`:
   every route/page (staff + customer + auth + machine), the flow it
   serves, every button/form/JS interaction, expected HTTP
   status/response for success AND refusal, and its HTMX status.
   Ambiguous or apparently-wrong behaviour is marked SUSPECT, not
   blessed.
2. **Build & Functional Test** — cargo check/test via check.sh, the
   full suite battery at baseline, plus a real-browser pass over the
   pages/interactions the suites do not reach (390/768/1024 +
   desktop, EN+JA on bilingual surfaces). Broken items are reported
   first; presentation/interaction breakage is fixed in scope;
   money-rule, permission-model and schema questions are reported
   as named owner decisions, never improvised.
3. **HTMX Audit & Refactor** — only NEW candidates not previously
   classified, plus heavy vanilla JS surfaced by Phase 2. Converted
   flows keep the identical no-JS full path; every conversion (or
   small logical group) is re-tested before moving on.

## Baselines (must hold at every phase sign-off)

Suites: billing 42/0, counter_entry 22/0, register 20/0,
kitchen 22/0, tamper 101/0, branches 37/0, cms 21/0,
dashboard 52/0, dine_in 56/0, i18n 10/0, locking 14/0, menu 37/0,
options 19/0, printer_settings 38/0, printing 23/0, rbac 136/0,
reskin 45/0, staff 34/0, stock 31/0, takeout 36/0, tax 7/0.
check.sh: fmt/clippy/unit tests clean; the two standing W12
cargo-audit advisories (url RUSTSEC-2026-0592, cookie
RUSTSEC-2026-0594) are pre-existing and out of scope.

## Discipline

- Restarts only via scripts/lib.sh restart_app (port-scoped :3200);
  :3200=200 and EC :3000=200 verified after each.
- pg_dump backup (outside the repo, restore-proven) before any
  DB-touching step beyond suite runs.
- No login hand-probes around suite runs (shared in-memory
  throttle); batteries pipe-free, detached-with-log, sequential.
- After every battery: scripts/cleanup_fixtures.sh; showcase state
  verified (8 categories / 43 items / Table-1..Table-18).
- Money paths: presentation only; totals suite-proven identical.
- Self-review pass over every diff before phase sign-off.
- End state: everything UNCOMMITTED on `4cf5623`.

## Phase results

_(filled per phase as the programme runs)_
## Phase 1 — Expected Results Doc (done 2026-12-03)

Written: `expected-results/EXPECTED-RESULTS.md` in the programme
workspace. Coverage: 68 GET pages (52 staff, 16 customer), 94 human
POSTs (78 staff, 16 customer), 4 machine contracts (health,
KOMOJU webhook, CloudPRNT poll/fetch/confirm, assets), 12 global
contracts (auth, CSRF, error backstop, 404s, permission refusals,
money/tax display, in-flight disabling, poll behaviour, body caps,
login throttles, bilingual catalogues), and the full vanilla-JS
behaviour inventory (admin.js / app.js / menu.js) with the no-JS
expectation for each behaviour.

HTMX status is recorded as the post-conversion state (Batch 1+2
shipped): FRAG / FULL-KEEP / NAV / EXT per route. 10 points the
record could not settle are marked SUSPECT S1..S10 in the doc
(plain image-upload answer, unbound-session customer pages,
item-page add HX behaviour, branch set_active OOB shell refresh,
edit-page delete landings, closing-fragment current-date,
board-fragment day behaviour, plain menu-card add landing,
register item page reachability, healthz 503 half) — Phase 2
settles each against the live app.

## Phase 2 — Build & Functional Test (completed 2026-12-03, closing pass)

check.sh: fmt --check clean, clippy clean, unit tests 115 + 8
passed, doc clean; cargo audit shows only the two standing W12
advisories (url RUSTSEC-2026-0592, cookie RUSTSEC-2026-0594),
pre-existing and out of scope.

Full battery at baseline, run twice (before and after the Phase 3
conversions landed in the binary): billing 42/0, branches 37/0,
cms 21/0, counter_entry 22/0, dashboard 52/0, dine_in 56/0,
i18n 10/0, kitchen 22/0, locking 14/0, menu 37/0, options 19/0,
printer_settings rc=0, printing 23/0, rbac 136/0, register 20/0,
reskin 45/0, staff 34/0, stock 31/0, takeout 36/0, tamper 101/0,
tax 7/0.

Suite defect found and fixed in this phase: test_takeout.sh
predicted the next pickup number as the day's MAX, but the app
issues numbers per branch as count-of-today + 1
(order_repository::count_todays_takeout); after fixture cleanup
deletes the day's orders the count drops while the surviving max
does not, so the prediction failed (takeout 35/1). The suite now
predicts with the app's own scope and formula (branch 1):
takeout 36/0. Test-side only; no app behaviour changed.

Browser pass (Playwright, real Chromium): staff sweep over all
52 staff GET pages (200s; register cash/closing answer the
established 403 in-shell gate refusal for an account without
register_admin — verified in-shell, naming the gate); customer
dine-in flow end to end; widths 390/768/1024 + desktop with no
horizontal overflow and no page errors; JA staff + customer
surfaces render and refresh correctly. The audit-export
"failure" in the raw log is a harness artefact (a CSV download
cannot be navigated to as a page); the export itself is
suite-covered.

SUSPECT settlements (EXPECTED-RESULTS.md S1..S10):
- S1 OWNER DECISION (open): the plain (no-JS) image upload is
  refused 403 by design of the CSRF layer — multipart bodies are
  never read there; uploads must carry the token as the
  x-csrf-token header, which only the JS paths send. The HX
  upload works (verified in a real browser: the image block
  swaps with the new image). The refusal is the styled bilingual
  page, never a raw error. The CSV import's plain post is
  refused the same way; its fetch bridge is the working path.
  Options: (a) accept uploads as JS-required and pin this
  answer in the expected-results doc; (b) fund a CSRF-layer
  change (multipart-aware token extraction) as its own
  reviewed piece of work. Not improvised here: the change
  belongs to the security layer, not the presentation layer.
- S2 settled: an unbound /menu renders the refusal page and
  offers no ordering forms (browser-verified).
- S3 settled: the item-page add form is plain by recorded
  choice; a plain add lands on /menu. No HX path exists there.
- S4 settled: branch set_active refreshes the shell switcher
  out of band, no navigation (browser-verified).
- S5 settled: notice/page delete from the edit page lands on
  the list with its notice (browser-verified).
- S6 settled by code inspection: is_current is consumed only
  by the closing PAGE template (banner + form section); the
  summary/history fragments carry no current-dependent field,
  so building fragments with the requested date as current
  cannot misrender them. Deviation 4 is harmless.
- S7 settled: HX GET on /admin/orders, /admin/kitchen and
  /admin/service all answer fragments (browser-verified); the
  leftovers strip renders when earlier-day leftovers exist.
- S8 settled: a plain (no-JS) menu-card add lands on /menu
  (browser-verified).
- S9 settled: GET /admin/counter-entry/item/{id} is reachable
  and used by the small-screen flow; its add round-trips to
  the register with the new line marked just-added in the
  slip (browser-verified on a session-free table; the earlier
  ambiguous probe had used a table whose session was frozen
  by a bill request, which correctly refuses).
- S10 settled as far as possible live: /healthz answers 200
  with the DB up; the 503 half remains code-verified only
  (exercising it would mean stopping the database).

## Phase 3 — HTMX Residue (completed 2026-12-03, closing pass)

New candidates converted (the postback audit KEEP list stands;
nothing on it was touched):

1. Customer orders page auto-refresh: the 30-second refresh
   used to reload the whole page. The rounds region is now a
   fragment (new part views/customer/parts/orders_rounds.html,
   OrdersRoundsTemplate built from the page template); the
   page's refresh machinery swaps #orders-rounds via htmx and
   the page itself never reloads. The placed banner and the
   staff-call block stay outside the region.
2. Customer bill page auto-refresh: same conversion — GET
   /bill with HX-Request answers the bill-body fragment into
   #customer-bill-body instead of a full reload every 30 s.
3. Lost-binding guard for both: an HX refresh whose table
   binding is gone answers hx-redirect (new hx_navigate
   helper) so the browser navigates in full to the page,
   which renders the proper refusal — a whole page is never
   swapped into a fragment region.
4. app.js refresh machinery gained the data-refresh-url /
   data-refresh-target branch; the existing guards (hidden
   tab, typed input, in-flight submit, focus in a form) apply
   unchanged.

Completion fix recorded: the conversion initially did not
compile — OrdersRoundsTemplate::from_page clones the rounds,
and RoundView did not derive Clone (its members are all
Clone; RoundStep already derived it). #[derive(Clone)] on
RoundView completes it; no behaviour change.

The remaining in-tree changes are cargo fmt normalization and
clippy allow annotations on pre-existing large-error helpers;
fmt --check and clippy are clean on the final tree.

Re-tests for the conversions: the full battery above (second
run) at baseline with the conversions in the binary; browser
proof — card add updates the cart badge/bar with zero
navigation; the orders refresh swaps the rounds region with
the page marker surviving (no reload), in EN and JA; the bill
refresh swaps the bill body the same way; HX GET /orders and
/bill answer fragments; unbound HX requests answer
hx-redirect to the page's own address; the no-JS paths are
unchanged (plain GETs render the full pages; plain adds keep
their recorded landings).

Deliberately left: the takeout status page keeps its
data-refresh-resubmit pattern (its result exists only as a
POST response — a fragment answer would need the lookup
re-issued as GET state, a behaviour change, not a residue
conversion). S1 stands as the open owner decision above.

## Close-out state

cleanup_fixtures.sh ran after the final battery (restore-proven
backup first): showcase state verified — 8 menu categories,
43 items, Table-1..Table-18 (18 tables). App :3200 = 200,
EC :3000 = 200, /healthz = 200. Everything UNCOMMITTED on
4cf5623 (19 modified files + this workbook +
views/customer/parts/orders_rounds.html).

## Owner decision — S1 (2026-12-03)

Basnet decided: uploads are accepted as JS-required. The plain (no-JS)
multipart upload answer (styled bilingual 403 from the CSRF layer)
stands as the pinned behaviour; no CSRF-layer change is commissioned.
The HX upload path remains the supported upload route (browser-verified).
