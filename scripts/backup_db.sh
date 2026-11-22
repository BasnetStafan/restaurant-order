#!/bin/bash
# Database backup for restaurant_order (RP-13).
#
# pg_dumps the database to a timestamped file OUTSIDE
# the repo (~/backups/restaurant-order/), then PROVES
# the dump: it is restored into a scratch database and
# every public table's row count is compared against
# the live database. The script fails loudly (non-zero
# exit, BACKUP NOT PROVEN) when any step fails; the
# scratch database is dropped either way. The dump file
# is kept either way — an unproven dump is still the
# best copy available — but only a proven one prints
# the success line.
#
# How long dumps are kept, and how often this runs, is
# the operator's policy; the script takes one backup.
# The database lives in the agentic-db container (the
# same access path as scripts/lib.sh's db()).
set -euo pipefail

CONTAINER=agentic-db
DB_USER=agentic
DB_NAME=restaurant_order
SCRATCH=restaurant_order_backup_proof
DEST_DIR="$HOME/backups/restaurant-order"
TS=$(date +%Y%m%d-%H%M%S)
DEST="$DEST_DIR/${DB_NAME}-${TS}.sql"

psql_db() { # db sql
  docker exec "$CONTAINER" psql -U "$DB_USER" -d "$1" -t -A -c "$2"
}

SCRATCH_CREATED=0
cleanup_scratch() {
  if [ "$SCRATCH_CREATED" = "1" ]; then
    docker exec "$CONTAINER" psql -U "$DB_USER" -d "$DB_NAME" -q -c "DROP DATABASE IF EXISTS $SCRATCH" >/dev/null 2>&1 || true
  fi
}
trap cleanup_scratch EXIT

fail() {
  echo "backup_db: ERROR: $1" >&2
  echo "backup_db: BACKUP NOT PROVEN — do not rely on $DEST" >&2
  exit 1
}

mkdir -p "$DEST_DIR"

echo "backup_db: dumping $DB_NAME -> $DEST"
if ! docker exec "$CONTAINER" pg_dump -U "$DB_USER" -d "$DB_NAME" > "$DEST"; then
  rm -f "$DEST"
  fail "pg_dump failed (partial file removed)"
fi
[ -s "$DEST" ] || fail "dump file is empty"
grep -q "PostgreSQL database dump" "$DEST" || fail "dump file lacks the pg_dump header"

echo "backup_db: restoring into scratch database $SCRATCH"
# A leftover scratch from a crashed run is dropped
# first: the name is reserved for this proof.
docker exec "$CONTAINER" psql -U "$DB_USER" -d "$DB_NAME" -q -c "DROP DATABASE IF EXISTS $SCRATCH" >/dev/null
docker exec "$CONTAINER" psql -U "$DB_USER" -d "$DB_NAME" -q -c "CREATE DATABASE $SCRATCH" >/dev/null
SCRATCH_CREATED=1
if ! docker exec -i "$CONTAINER" psql -U "$DB_USER" -d "$SCRATCH" -q -v ON_ERROR_STOP=1 < "$DEST" > /tmp/backup_db_restore.log 2>&1; then
  tail -5 /tmp/backup_db_restore.log >&2
  fail "restore into the scratch database failed"
fi

echo "backup_db: comparing row counts (live vs restored)"
TABLES=$(psql_db "$DB_NAME" "SELECT tablename FROM pg_tables WHERE schemaname = 'public' ORDER BY 1")
[ -n "$TABLES" ] || fail "no tables found in $DB_NAME"
MISMATCH=0
for t in $TABLES; do
  A=$(psql_db "$DB_NAME" "SELECT count(*) FROM \"$t\"")
  B=$(psql_db "$SCRATCH" "SELECT count(*) FROM \"$t\"")
  if [ "$A" = "$B" ]; then
    printf '  %-28s %s\n' "$t" "$A"
  else
    printf '  %-28s live=%s restored=%s  MISMATCH\n' "$t" "$A" "$B"
    MISMATCH=1
  fi
done
[ "$MISMATCH" = "0" ] || fail "row counts differ between the live database and the restored dump"

echo "backup_db: PROVEN — $DEST restores cleanly and every table count matches"
ls -la "$DEST"
