# Workbook — Postback Conversion (Batch 1 + Batch 2)

Date opened: 2026-12-03 · Base: HEAD `e491526` · Spec: the postback audit
(`postback-audit/REPORT.md` in the programme workspace) — its inventory,
classifications, fragment targets and risk notes govern this build.

## Rules for every conversion

1. **Duality**: an HX request gets a fragment answer; a plain (no-JS)
   request keeps byte-for-byte the current PRG behaviour — same redirect,
   same destination, same flash semantics.
2. **State preservation**: a swap must not lose scroll (beyond the swapped
   region's own), the active tab/mode, an unrelated form's draft, or focus.
3. **Money paths change presentation only.** Billing and counter-entry
   totals must be suite-proven identical: test_billing 42/0,
   test_counter_entry 22/0, test_register 20/0 baselines hold.
4. **Bilingual**: any new user-facing string goes through the staff /
   customer text catalogues (EN + JA). No new hard-coded prose.
5. Anything that turns out to need a money-rule, permission-model or
   schema-semantics decision STOPS and is reported as a named owner
   decision. No migration is expected; if one proves necessary, stop.
6. The audit's KEEP list stays untouched (login/logout, password change,
   branch switch, language switches, closing close/Z, bill void/refund,
   register hold/discard, import upload, all NAV posts, KOMOJU posts).

## Batch 1 — expected results

| # | Conversion | Expected HX result | Expected plain result |
|---|---|---|---|
| B1-01 | `POST /admin/calls/{id}/resolve` via board `back()` | Board/KDS/service fragment with the call gone; cross-branch refusal answers the fragment with an error line (never a full 404 page swapped into the board) | Unchanged: redirect to the originating screen; cross-branch stays 404 |
| B1-02 | Billing start → `#bill-body` fragment | Bill body swaps to the started state; no navigation | Unchanged redirect to the same bill |
| B1-03 | Billing unlock → `#bill-body` fragment | Bill body swaps to the unlocked state | Unchanged redirect |
| B1-04 | Pay "close session (nothing due)" form gains `hx-post` | Same `#bill-body` answer pay already gives | Unchanged |
| B1-05 | Reprint-receipt → flash-only | OOB `#hx-flash` confirmation; no region changes | Unchanged `?notice=` redirect |
| B1-06 | Closing print → flash-only | OOB `#hx-flash` confirmation | Unchanged `?notice=` redirect |
| B1-07..10 | Item options attach / detach / order / required → attached-rows fragment | The attached-rows region re-renders with the change + flash; the attach picker stays usable | Unchanged redirect to the item options page |
| B1-11..12 | Option value create / delete → values-list fragment | Values list re-renders; create form resets for the next value | Unchanged `?saved=1` redirect |
| B1-13 | Quick-register → `#items-rows` swap | Rows region re-renders incl. the new item; quick-register form resets | Unchanged `?quick=1` redirect |
| B1-14..15 | Tables rename / set_active → per-row swap | The one table row re-renders | Unchanged redirect to the list |
| B1-16 | Sessions revoke → row removal | The session row disappears from the list region | Unchanged redirect to the sessions page |
| B1-17 | Customer call-staff → toast | Toast confirmation; the customer stays on the current page (menu, item or orders) | Unchanged redirect (no-JS customers still land on the menu, as today) |
| B1-18 | Dine-in cart line update → lines+totals fragment | Cart lines + totals swap; quantity steppers stay in place | Unchanged redirect to /cart |
| B1-19 | Takeout cart line update → lines+totals fragment | Same, on the takeout cart | Unchanged redirect to /takeout/cart |

## Batch 2 — expected results

### Edit-form family (one shared pattern, nine pages)
Item update, category update, option-group update, branch update, staff
update, shop settings, notice update, page update, printer settings.

- HX success: the form region re-renders from the saved state — including
  the FRESH optimistic-locking ticket — plus an OOB saved flash. Scroll
  position and the unsaved-changes guard state must be consistent after
  the swap (a just-saved form is not "dirty").
- HX refusal (validation / stale ticket): the same region re-renders with
  the submitted values and the error lines — semantically identical to
  today's full-page re-render.
- Plain: unchanged `?saved=1` redirect / full-page refusal render.

### Single items

| # | Conversion | Expected result |
|---|---|---|
| B2-01 | Item image upload → image-block fragment | HX multipart post answers the image block (+ OOB flash); refusals swap the block with its error line; no `document.write` anywhere after this build |
| B2-02 | Item image remove → image-block fragment | Same block, placeholder state |
| B2-03 | Stock adjust from item edit page → stock-block fragment | The edit page gets its own stock block; the items-list behaviour of the shared endpoint is unchanged |
| B2-04 | Categories bulk-save → sheet-region swap | Sheet re-renders saved; scroll preserved by the swap-in-place |
| B2-05 | Bulk preview → preview-region swap | Preview region renders from submitted values, semantics identical |
| B2-06 | Bulk apply → workspace swap | Workspace re-renders in the done state |
| B2-07 | Import apply → preview-region swap | Preview region renders the applied/refused state |
| B2-08 | Tables create → list-region swap + form reset | New table appears in the list; create form clears. The one-time table URL flash still surfaces (as an OOB/region element, not lost) |
| B2-09 | Tables regenerate → per-row swap | Row re-renders; the confirm still warns the printed QR sheet is invalidated; the one-time URL flash still surfaces |
| B2-10 | Branch set_active → region swap + OOB shell refresh | The header branch switcher contents update in the same answer (OOB), or the item is reported as deviated with the reason |
| B2-11 | Notices delete → list-region swap | Notices list region created; row gone after swap |
| B2-12 | Pages delete → list-region swap | Same, for pages |
| B2-13 | Register place → fresh-workspace swap | HX place answers a freshly built register workspace (new slip + refreshed action bar + held-strip counts + tax-context state) + OOB "placed" flash; proven against the counter-entry suite's totals; plain post keeps the redirect to the fresh register URL |
| B2-14 | Closing check → summary + history swap | Check result line swaps in place; the checks history updates out-of-band; the denomination form is untouched. Close/Z stays full-page |
| B2-15 | Customer bill request → bill-body swap | Bill page state flips open → requested in place |
| B2-16 | Customer bill pay-at-register → bill-body swap | Same region |
| B2-17 | Takeout status lookup → result-region swap | Lookup result renders in its region; no page repaint |

## Verification plan

- Suites (pipe-free, detached-with-log, sequential): the full battery at
  baseline; extended where a converted flow lacks coverage (billing,
  counter-entry, register, kitchen, menu/options, tables, staff sessions,
  dine-in, takeout); test_tamper extended for any new fragment-endpoint
  behaviour.
- Browser (Playwright on sagar): per converted flow, the HX path performs
  ZERO full-page navigations (navigation counter), the visible outcome is
  asserted, state preservation checked; the plain path is re-driven for
  the money-adjacent flows (billing start, counter-entry place). Widths
  390/768/1024 + desktop regression; customer flows in EN + JA.
- Self-review of the final diff before reporting.

## Outcomes

All Batch 1 and Batch 2 items were built as specified. Per-item notes:

- **B1 (all 19 rows)**: done. The two money-adjacent plain paths
  (billing start, counter-entry place) are covered by the suites'
  non-HX posts at baseline totals and were re-driven in the browser
  checks below.
- **B2 edit-form family + singles**: done, including the closing
  CHECK conversion, the counter-entry place conversion (both slip
  forms), the stock-adjust dual-behaviour fix (edit page now swaps
  its stock block; the list keeps its row behaviour), and the image
  upload's document.write replacement (the upload form now posts
  via htmx with multipart encoding; the document.write bridge in
  admin.js remains only for the KEEP import upload).
- **Deviations (deliberate, recorded)**:
  1. Quick-register: after a successful HX save the quick form is
     cleared client-side (an `htmx:afterRequest` hook in admin.js).
     The plain path keeps the typed rows on its redirect landing;
     the HX behaviour is the better one and is noted here rather
     than matched literally.
  2. Content edit pages (notice/page): the delete form on the edit
     page stays a plain submit — its outcome is leaving the page,
     which is navigation by nature (the list-page deletes ARE
     converted).
  3. Customer call-staff: the swapped block is a small dedicated
     fragment template duplicating the 8-line inline block on the
     three customer pages (the pages keep their inline copy for the
     full-page render; the fragment carries the OOB marker).
  4. Closing check passes the requested date as the "current" date
     when building fragments (fragments render no
     current-date-dependent content; harmless).
- **Defect found by browser verification and fixed**: the closing
  CHECK button swaps into `#closing-summary`, but the handler's
  refusal answers were flash-only — htmx emptied the summary region
  on a refusal (e.g. no counted amount entered). Refusals now
  rebuild the summary fragment and carry the refusal line
  out-of-band, like the success answer. Re-verified in the browser:
  refusal and success both swap in place with zero navigations.
  The same pattern was audited everywhere else: the only other
  flash-only answers (receipt reprint, closing print) sit on
  `hx-swap="none"` forms and are correct.
- **Incident during the build**: the staff edit page's form
  fragment was left empty by a faulty template extraction, which
  silently removed the form (and its form ticket) from the page.
  The suites caught it (LK-06). The page and fragment were rebuilt
  in full from the pre-build templates; test_locking and test_staff
  pass, and the browser check drives the rebuilt form end to end.
- **Pre-existing finding (not introduced, not fixed)**: the
  quick-register sheet's category selects have no blank option, so
  a browser submit always sends a category for all three rows and
  the service refuses the untouched rows ("Row 2: Name is
  required"). Both the plain and HX paths refuse identically;
  curl-driven suites never see it because they omit the untouched
  rows' fields entirely. Changing the row-skip rule or the select
  options is a behaviour decision for the owner.
- **Suites**: full battery at baseline — billing 42/0,
  counter_entry 22/0, register 20/0, kitchen 22/0, tamper 101/0,
  branches 37/0, cms 21/0, dashboard 52/0, dine_in 56/0, i18n 10/0,
  locking 14/0, menu 37/0, options 19/0, printer_settings 38/0,
  printing 23/0, rbac 136/0, reskin 42/0, staff 34/0, stock 31/0,
  takeout 36/0, tax 7/0. (An early battery run showed failures in
  counter_entry/register/printing/tax and one locking failure;
  the locking failure was the real defect above, and the rest
  were harness races between suite lifecycles — every suite was
  re-run cleanly to its baseline.)
- **Browser (Playwright, real Chromium)**: 26 checks passed across
  staff desktop, customer phone (390px) and a no-JS context: every
  converted flow asserted at zero main-frame navigations with its
  visible outcome (tables create/rename/set-active, quick-register,
  item save + stock adjust, categories bulk with scroll position
  preserved exactly, printers save, shop save, staff edit save,
  closing check refusal + success, dine-in cart line update,
  call-staff without leaving the menu, takeout line update with
  the checkout name/phone drafts preserved), plus the no-JS plain
  path landing on the full page with its saved notice. The closing
  check needed a register_admin account (the bootstrap admin
  intentionally has none — test_register's gate checks rely on
  that state).

## Standing test hygiene — cleanup after every battery

_(Basnet's rule, 2026-12-03: "Do the clean up after every
tests.")_

After every test battery completes, run
`scripts/cleanup_fixtures.sh`. It takes a restore-proven
pg_dump backup (scripts/backup_db.sh) and then applies
`scripts/cleanup_fixtures.sql`: one guarded transaction that
restores the showcase dataset — the allowlisted 8 menu
categories and their 43 items, Table-1..Table-18, and the
app-required system categories — and removes everything else
the suites created, dependents included, in foreign-key
order. Never run it between suites of the same battery.
The script is idempotent (a repeat run removes nothing) and
aborts if the allowlist does not match exactly 43 items /
8 categories / 18 tables in the live data.

Runs during this build: after the main battery + casualty
re-runs, removed 88 items / 40 categories / 128 tables /
122 sessions / 248 orders / 91 payments; the final run (after
the browser checks and the register re-runs) removed
19 items / 3 categories / 18 tables / 13 sessions /
15 orders / 9 payments; a confirmation run removed 0 of
everything. End state verified in the app: the billing
floor shows exactly Table-1..Table-18, the menus show only
the 43 showcase items.

## WORKBOOK_HTMX §2 drift — correction record

The postback audit found that WORKBOOK_HTMX §2's fragment table overstates
what shipped: sessions revoke, tables rename, item-options attach,
printers save and categories per-row save were listed with fragment
targets but ship as plain PRG; the printers row also names a "test print"
post that does not exist as a route or button. This workbook's Batch 1/2
items B1-07..10, B1-14..15, B1-16 and the Batch 2 edit-form family
(printers, categories) are the conversions that close that drift. The
original §2 text is NOT rewritten — this note is the correction record.

## Quick-register untouched-row rule (follow-up fix)

Finding (real-browser submit): the quick-register sheet's category
selects carry no blank option, so a browser submits a category value
for every row, including rows the operator never touched. The service
treated a row as blank only when name, price AND category were all
empty, so an untouched row failed validation ("Row N: Name is
required") and refused the whole save.

Rule now implemented in the shared service
(catalog_admin::quick_register_items), identical on the plain and
HX paths because both call the one service:

- a row with neither a name nor a price is an untouched row: it is
  skipped, and its category/tax values are ignored;
- a row with any content but no name (e.g. a price typed, the name
  forgotten) is half-filled: the whole save is refused with the
  row-specific message, and nothing is written;
- a named row with a missing or invalid price refuses as before;
- a sheet with no usable rows at all still refuses.

Coverage: RS-09B submits the real-browser shape (all three rows'
category fields sent, only row 1 filled) and asserts exactly one
item is created; RS-09C asserts a price-only row 2 refuses the save
with zero items written and the refusal naming row 2. A real-browser
check (Playwright) filled only row 1 on the Items page: the saved
item appeared in the rows fragment, no refusal showed, and the form
cleared after the save. Suites: test_reskin 45/0 (the RS-09 family
included), test_menu 37/0. After the battery, cleanup_fixtures ran
(restore-proven backup restaurant_order-20261203-211730.sql) and the
showcase state verified: 8 menu categories, 43 items, 18 tables.

Re-check 2026-12-06 (owner brief, Part B item 3): the rule above is
already in place (commit 4cf5623). A blank row is skipped whatever
its category, and a price without a name refuses the whole save
naming the row. RS-09B and RS-09C use the browser-shaped submit
(every row's category sent). test_reskin 45/0 on the Phase 3/4 tree;
no code changed.
