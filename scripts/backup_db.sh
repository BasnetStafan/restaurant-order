#!/bin/bash
# Database backup for restaurant_order (RP-13; release audit B6).
#
# pg_dumps the database to a timestamped file OUTSIDE
# the repo, then PROVES the dump: it is restored into a
# scratch database and every public table's row count is
# compared against the live database. The script fails
# loudly (non-zero exit, BACKUP NOT PROVEN) when any step
# fails; the scratch database is dropped either way. The
# dump file is kept either way (an unproven dump is still
# the best copy available) but only a proven one prints
# the success line.
#
# With no settings below, behaviour is exactly the dev
# discipline: the agentic-db container, database
# restaurant_order, dumps in ~/backups/restaurant-order/,
# nothing deleted. Settings (environment variables):
#
#   BACKUP_PSQL_MODE      docker (default) | local. local uses pg_dump
#                         and psql on the PATH with PGHOST/PGPORT/
#                         PGPASSWORD (a production host).
#   BACKUP_CONTAINER      docker mode container (default agentic-db)
#   BACKUP_DB_USER        role for dump, restore and counts (default
#                         agentic); it needs CREATEDB for the proof
#   BACKUP_DB_NAME        database (default restaurant_order)
#   BACKUP_DEST_DIR       destination (default ~/backups/restaurant-order)
#   BACKUP_UPLOADS_DIR    when set, uploaded photos are archived beside
#                         the dump as <db>-<ts>-uploads.tar.gz
#   BACKUP_RETENTION_DAYS when set, after the new backup is PROVEN,
#                         dumps and photo archives of this database
#                         older than this many days are deleted from
#                         the destination (nothing else is touched)
#   BACKUP_COPY_TO        when set, after PROVEN, the dump and archive
#                         are copied there with rsync (an off-machine
#                         target such as user@host:/srv/backups/); a
#                         failed copy exits non-zero after the proof
set -euo pipefail

MODE=${BACKUP_PSQL_MODE:-docker}
CONTAINER=${BACKUP_CONTAINER:-agentic-db}
DB_USER=${BACKUP_DB_USER:-agentic}
DB_NAME=${BACKUP_DB_NAME:-restaurant_order}
DEST_DIR=${BACKUP_DEST_DIR:-$HOME/backups/restaurant-order}
UPLOADS_DIR=${BACKUP_UPLOADS_DIR:-}
RETENTION_DAYS=${BACKUP_RETENTION_DAYS:-}
COPY_TO=${BACKUP_COPY_TO:-}
SCRATCH=${DB_NAME}_backup_proof
TS=$(date +%Y%m%d-%H%M%S)
DEST="$DEST_DIR/${DB_NAME}-${TS}.sql"
ARCHIVE="$DEST_DIR/${DB_NAME}-${TS}-uploads.tar.gz"
RESTORE_LOG=$(mktemp)

case "$MODE" in docker|local) ;; *) echo "backup_db: BACKUP_PSQL_MODE must be docker or local" >&2; exit 2 ;; esac
[[ "$DB_NAME" =~ ^[A-Za-z_][A-Za-z0-9_]*$ ]] || { echo "backup_db: unsafe database name" >&2; exit 2; }
if [ -n "$RETENTION_DAYS" ] && ! [[ "$RETENTION_DAYS" =~ ^[1-9][0-9]*$ ]]; then
  echo "backup_db: BACKUP_RETENTION_DAYS must be a whole number of days (1 or more)" >&2; exit 2
fi

# The database tools, by mode. stdin is passed through.
run_psql() { # db [psql args...]
  local db=$1; shift
  if [ "$MODE" = docker ]; then docker exec -i "$CONTAINER" psql -U "$DB_USER" -d "$db" "$@"
  else psql -U "$DB_USER" -d "$db" "$@"; fi
}
run_dump() {
  if [ "$MODE" = docker ]; then docker exec "$CONTAINER" pg_dump -U "$DB_USER" -d "$DB_NAME"
  else pg_dump -U "$DB_USER" -d "$DB_NAME"; fi
}
psql_db() { # db sql
  run_psql "$1" -t -A -c "$2"
}

SCRATCH_CREATED=0
cleanup() {
  if [ "$SCRATCH_CREATED" = "1" ]; then
    run_psql "$DB_NAME" -q -c "DROP DATABASE IF EXISTS $SCRATCH" >/dev/null 2>&1 || true
  fi
  rm -f "$RESTORE_LOG"
}
trap cleanup EXIT

fail() {
  echo "backup_db: ERROR: $1" >&2
  echo "backup_db: BACKUP NOT PROVEN — do not rely on $DEST" >&2
  exit 1
}

mkdir -p "$DEST_DIR"

echo "backup_db: dumping $DB_NAME -> $DEST"
if ! run_dump > "$DEST"; then
  rm -f "$DEST"
  fail "pg_dump failed (partial file removed)"
fi
[ -s "$DEST" ] || fail "dump file is empty"
grep -q "PostgreSQL database dump" "$DEST" || fail "dump file lacks the pg_dump header"

if [ -n "$UPLOADS_DIR" ]; then
  [ -d "$UPLOADS_DIR" ] || fail "BACKUP_UPLOADS_DIR ($UPLOADS_DIR) is not a directory"
  echo "backup_db: archiving uploaded photos -> $ARCHIVE"
  tar -C "$UPLOADS_DIR" -czf "$ARCHIVE" . || fail "photo archive failed"
  tar -tzf "$ARCHIVE" > /dev/null || fail "photo archive does not read back"
fi

echo "backup_db: restoring into scratch database $SCRATCH"
# A leftover scratch from a crashed run is dropped
# first: the name is reserved for this proof.
run_psql "$DB_NAME" -q -c "DROP DATABASE IF EXISTS $SCRATCH" >/dev/null 2>"$RESTORE_LOG" \
  || { cat "$RESTORE_LOG" >&2; fail "could not drop a leftover scratch database"; }
run_psql "$DB_NAME" -q -c "CREATE DATABASE $SCRATCH" >/dev/null 2>"$RESTORE_LOG" \
  || { cat "$RESTORE_LOG" >&2; fail "could not create the scratch database (the role needs CREATEDB)"; }
SCRATCH_CREATED=1
if ! run_psql "$SCRATCH" -q -v ON_ERROR_STOP=1 < "$DEST" > "$RESTORE_LOG" 2>&1; then
  tail -5 "$RESTORE_LOG" >&2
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
[ -z "$UPLOADS_DIR" ] || ls -la "$ARCHIVE"

# Only after PROVEN: retention, then the off-machine copy.
if [ -n "$RETENTION_DAYS" ]; then
  echo "backup_db: retention: deleting $DB_NAME backups older than $RETENTION_DAYS days in $DEST_DIR"
  find "$DEST_DIR" -maxdepth 1 -type f \
    \( -name "${DB_NAME}-[0-9]*-[0-9]*.sql" -o -name "${DB_NAME}-[0-9]*-[0-9]*-uploads.tar.gz" \) \
    -mtime "+$((RETENTION_DAYS - 1))" ! -newer "$DEST" ! -samefile "$DEST" -print -delete \
    | sed 's/^/  deleted /'
fi

if [ -n "$COPY_TO" ]; then
  echo "backup_db: copying to $COPY_TO"
  FILES=("$DEST")
  [ -z "$UPLOADS_DIR" ] || FILES+=("$ARCHIVE")
  rsync -a "${FILES[@]}" "$COPY_TO" || { echo "backup_db: ERROR: copy to $COPY_TO failed (the local backup is PROVEN)" >&2; exit 1; }
  echo "backup_db: copied"
fi
