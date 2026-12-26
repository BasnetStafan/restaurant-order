#!/bin/bash
# cleanup_fixtures.sh — restore the showcase dataset
# after a test battery.
#
# Standing test hygiene for this project: run this
# after every suite battery completes (never between
# suites of one battery — suites in a battery may rely
# on sequential state). It removes the fixture residue
# the suites created and keeps exactly the specified
# showcase set; the allowlist and the identification
# rules live in scripts/cleanup_fixtures.sql.
#
# Order of operations:
#   1. a restore-proven pg_dump backup (the project's
#      backup discipline: scripts/backup_db.sh; the
#      cleanup aborts when the backup is not proven);
#   2. the cleanup transaction (one transaction,
#      allowlist-guarded, idempotent);
#   3. a printed count of what remains, so the run
#      leaves evidence of the restored state.
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT"

echo "== backup (restore-proven) =="
bash scripts/backup_db.sh

echo "== cleanup transaction =="
docker exec -i agentic-db psql -U agentic -d restaurant_order \
  -v ON_ERROR_STOP=1 -f - < scripts/cleanup_fixtures.sql
# The showcase shop's homepage copy (phase 4): filled only
# while branch 1 has none, so an owner's edits stay.
docker exec -i agentic-db psql -U agentic -d restaurant_order \
  -v ON_ERROR_STOP=1 -q -f - < scripts/showcase_shop_copy.sql

echo "== showcase state now =="
docker exec agentic-db psql -U agentic -d restaurant_order -t -A -c "
SELECT 'menu categories (branch 1, non-system): ' || count(*)
  FROM menu_categories WHERE branch_id = 1 AND NOT is_system
UNION ALL
SELECT 'system categories (all branches): ' || count(*)
  FROM menu_categories WHERE is_system
UNION ALL
SELECT 'items in the showcase categories: ' || count(*)
  FROM menu_items i JOIN menu_categories c ON c.id = i.category_id
  WHERE c.branch_id = 1 AND NOT c.is_system
UNION ALL
SELECT 'items anywhere: ' || count(*) FROM menu_items
UNION ALL
SELECT 'tables (branch 1): ' || count(*)
  FROM dining_tables WHERE branch_id = 1
UNION ALL
SELECT 'tables anywhere: ' || count(*) FROM dining_tables
UNION ALL
SELECT 'notices kept: ' || count(*) FROM notices
UNION ALL
SELECT 'content pages kept: ' || count(*) FROM content_pages
UNION ALL
SELECT 'held drafts (all hold items): ' || count(*) FROM register_drafts
UNION ALL
SELECT 'active staff accounts: ' || count(*) FROM staff WHERE is_active
UNION ALL
SELECT 'active branches: ' || count(*) FROM branches WHERE is_active
UNION ALL
SELECT 'showcase homepage copy (branch 1): '
  || CASE WHEN landing_hero_title <> '' THEN 'present' ELSE 'MISSING' END
  FROM shop_profile WHERE branch_id = 1"
