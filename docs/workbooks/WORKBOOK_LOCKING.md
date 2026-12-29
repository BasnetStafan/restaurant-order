# Workbook — Lost-update guards (form tickets)

The two-tab lost-update guard, ported from agentic-commerce
(b7200b9) per docs/LOCKING_INVENTORY.md: every guarded edit
form carries a one-time ticket; the session keeps the
ticket's scope + the record's `updated_at` stamp
server-side; the save's UPDATE carries the stamp in its
WHERE (CAS). A stale or replayed ticket is refused with
the shared explanation and the first save's values stay
stored. `updated_at` never travels in the form.

For each surface below, "two tabs" = two renders in one
session (two tickets at the same stamp); tab 2 saves first,
tab 1's save must then be refused. "Two sessions" = the
same across two signed-in staff sessions.

| ID | Check | Expected |
|----|-------|----------|
| LK-01 | Menu item edit, two tabs | Tab 1's stale save refused (the form comes back with the explanation and the typed text; until 2026-12-29 a redirect to ?stale=1); the stored item still holds tab 2's values |
| LK-02 | Menu item edit, two sessions | Session A's stale save refused; stored values are session B's |
| LK-03 | Menu item edit, replayed ticket | The same ticket submitted twice: first save lands, the replay is refused and changes nothing |
| LK-04 | Menu item edit, fresh save after a refusal | The reloaded edit page's new ticket saves successfully |
| LK-05 | Shop profile, two tabs | Stale save refused; stored profile keeps tab 2's values |
| LK-06 | Staff account edit, two tabs | Stale save refused (re-rendered from current values with the explanation); stored account keeps tab 2's values, including its permission set |
| LK-07 | Printer settings, two tabs | Stale save refused (page re-rendered from current values with the explanation); stored settings keep tab 2's values |
| LK-08 | Order advance (by construction) | Two advances naming the same expected status: the first lands, the second is refused as a conflict — no ticket involved |
| LK-09 | Category edit + table rename, two tabs | Same refusal shape on both surfaces |
| LK-10 | Toggle invalidation | An item edit form left open across a sold-out toggle refuses its next save (the toggle moved the stamp) |
| LK-11 | Option group edit, two tabs | Same refusal shape: tab 1's stale save refused, the stored group keeps tab 2's values |
| LK-12 | Notice edit, two tabs | Same refusal shape: tab 1's stale save refused, the stored notice keeps tab 2's values |
| LK-13 | Content page edit, two tabs | Same refusal shape: tab 1's stale save refused, the stored page keeps tab 2's values |

Suite: scripts/test_locking.sh.
