#!/bin/bash
# Release tool checks (WORKBOOK_OPERABLE_RELEASE OR-20..OR-27):
# deploy.sh installing beside the live release, and backup_db.sh
# proving a dump while the database is being written to.
#
# Self-contained: deploy.sh runs against a temporary directory with
# stand-ins for the server binary, systemctl and the health check;
# backup_db.sh runs against its own scratch database. The app, its
# database and /opt are never touched.
#
# RELEASE_TOOLS_DIR points it at another copy of the two scripts.
set -u
ROOT=$(cd "$(dirname "$0")/.." && pwd)
TOOLS=${RELEASE_TOOLS_DIR:-$ROOT/scripts}
CONTAINER=${BACKUP_CONTAINER:-agentic-db}
SUPER=${BACKUP_DB_USER:-agentic}
DB=release_tools_test_$$
W=$(mktemp -d)
WRITER=""
PASS=0; FAIL=0
ok() { PASS=$((PASS+1)); echo "  OK  $1"; }
ng() { FAIL=$((FAIL+1)); echo "  NG  $1"; }
su_psql() { docker exec -i "$CONTAINER" psql -qtA -U "$SUPER" "$@"; }
cleanup() {
  [ -z "$WRITER" ] || kill "$WRITER" 2>/dev/null
  su_psql -d postgres -c "DROP DATABASE IF EXISTS ${DB}_backup_proof WITH (FORCE)" \
    -c "DROP DATABASE IF EXISTS $DB WITH (FORCE)" >/dev/null 2>&1
  rm -rf "$W"
}
trap cleanup EXIT

# --- deploy.sh ---
mkdir -p "$W/bin" "$W/opt" "$W/in"
printf '#!/bin/sh\necho "backup_db: PROVEN — /dump.sql restores cleanly and every table count matches"\n' > "$W/bin/backup"
printf '#!/bin/sh\nexit 0\n' > "$W/bin/systemctl"
printf '#!/bin/sh\nprintf %%s "$(cat "%s/health")"\n' "$W" > "$W/bin/curl"
printf '#!/bin/sh\nexit 0\n' > "$W/bin/sleep"
chmod +x "$W/bin/"*
: > "$W/env"
bundle() { # dir marker
  mkdir -p "$1/bin" "$1/assets"
  printf '#!/bin/sh\necho "provision: 0 migration(s) applied now"\n' > "$1/bin/server"
  chmod +x "$1/bin/server"
  echo "$2" > "$1/assets/marker"; echo "commit $2" > "$1/VERSION"
}
deploy() { # bundle health-status -> exit code; output in $W/out
  echo "$2" > "$W/health"
  PATH="$W/bin:$PATH" DEPLOY_ROOT=${DROOT:-$W/opt} DEPLOY_ENV_FILE="$W/env" DEPLOY_BACKUP_CMD="$W/bin/backup" \
    "$TOOLS/deploy.sh" "$1" > "$W/out" 2>&1
}
live() { cat "$W/opt/current/assets/marker" 2>/dev/null; }

echo "== deploy.sh"
bundle "$W/in/timuru-aaa" first
deploy "$W/in/timuru-aaa" 200; RC=$?
[ "$RC" = 0 ] && [ "$(live)" = first ] && [ "$(readlink -f "$W/opt/current")" = "$W/opt/timuru-aaa" ] \
  && ok "OR-20 a new release installs under its own name and goes live" || ng "OR-20 first install (exit $RC, live $(live))"

RUNNING=$(readlink -f "$W/opt/current")
bundle "$W/in/timuru-aaa" second
deploy "$W/in/timuru-aaa" 200; RC=$?
[ "$RC" = 0 ] && [ "$(live)" = second ] && [ "$(cat "$RUNNING/assets/marker" 2>/dev/null)" = first ] \
  && [ "$(readlink -f "$W/opt/current")" != "$RUNNING" ] \
  && ok "OR-21 a second build with the live release's name goes live beside it; the running release's files are untouched" \
  || ng "OR-21 same-name redeploy (exit $RC, live $(live), old release now holds: $(cat "$RUNNING/assets/marker" 2>/dev/null))"

RUNNING=$(readlink -f "$W/opt/current")
bundle "$W/in/timuru-aaa" broken
deploy "$W/in/timuru-aaa" 500; RC=$?
ROLLBACK=$(sed -n 's/^  \(ln -sfn .*\) && systemctl.*/\1/p' "$W/out")
[ -n "$ROLLBACK" ] && eval "$ROLLBACK"
[ "$RC" != 0 ] && [ "$(live)" = second ] && [ "$(readlink -f "$W/opt/current")" = "$RUNNING" ] \
  && ok "OR-22 when that build fails its health check, the printed rollback brings the earlier build back" \
  || ng "OR-22 rollback (exit $RC, after rollback live is $(live))"

deploy "$W/opt/current" 500; RC=$?
[ "$RC" != 0 ] && [ "$(live)" = second ] && ! grep -q "ln -sfn" "$W/out" && grep -q "already the live release" "$W/out" \
  && ok "OR-23 deploying the live release itself changes no files and says there is no earlier release to return to" \
  || ng "OR-23 deploying the live release itself (exit $RC, live $(live))"

ln -s "$W/opt" "$W/optlink"
DROOT=$W/optlink deploy "$W/opt/current" 200; RC=$?
[ "$RC" = 0 ] && [ "$(live)" = second ] \
  && ok "OR-24 the same through a symlinked install root: the bundle survives" || ng "OR-24 symlinked root (exit $RC, live $(live))"

# --- backup_db.sh, in local mode through stand-ins for psql and
# pg_dump that run the container's own tools ---
echo "== backup_db.sh"
su_psql -d postgres -c "CREATE DATABASE $DB" || { ng "scratch database"; echo "RESULT: $PASS passed, $FAIL failed"; exit 1; }
su_psql -d "$DB" -c "CREATE TABLE busy (id bigint GENERATED ALWAYS AS IDENTITY, at timestamptz DEFAULT now())" \
  -c "CREATE TABLE \"Kept_rows\" (n int)" -c "INSERT INTO \"Kept_rows\" SELECT generate_series(1, 7)" \
  -c "INSERT INTO busy (at) SELECT now() FROM generate_series(1, 500)"
printf '#!/bin/sh\nexec docker exec -i %s psql "$@"\n' "$CONTAINER" > "$W/bin/psql"
cat > "$W/bin/pg_dump" <<P
#!/bin/sh
if [ -e "$W/lossy" ]; then docker exec -i $CONTAINER pg_dump "\$@" | awk '/^COPY public."Kept_rows"/ { print; getline; next } { print }'
else exec docker exec -i $CONTAINER pg_dump "\$@"; fi
P
chmod +x "$W/bin/psql" "$W/bin/pg_dump"
backup() { # mode
  PATH="$W/bin:$PATH" BACKUP_PSQL_MODE=$1 BACKUP_CONTAINER=$CONTAINER BACKUP_DB_USER=$SUPER BACKUP_DB_NAME=$DB \
    BACKUP_DEST_DIR="$W/dumps" "$TOOLS/backup_db.sh" > "$W/out" 2>&1
}
# stand-in sleep must not turn the writer into a busy loop: \watch paces it
docker exec -i "$CONTAINER" psql -q -U "$SUPER" -d "$DB" >/dev/null 2>&1 \
  < <(printf 'INSERT INTO busy DEFAULT VALUES \\watch 0.02\n'; exec tail -f /dev/null --pid=$$) &
WRITER=$!
for MODE in docker local; do
  /bin/sleep 0.3
  N0=$(su_psql -d "$DB" -c "SELECT count(*) FROM busy"); backup $MODE; RC=$?
  N1=$(su_psql -d "$DB" -c "SELECT count(*) FROM busy")
  [ "$N1" -gt "$N0" ] && [ "$RC" = 0 ] && grep -q "backup_db: PROVEN" "$W/out" && grep -Eq "Kept_rows +7$" "$W/out" \
    && ok "OR-25 ($MODE) a backup taken while rows are being written ($N0 -> $N1) is PROVEN" \
    || ng "OR-25 ($MODE) backup under writes ($N0 -> $N1, exit $RC): $(grep -E 'MISMATCH|ERROR' "$W/out" | tr -s ' ' | tr '\n' ';')"
done
touch "$W/lossy"; backup local; RC=$?
[ "$RC" != 0 ] && grep -q "BACKUP NOT PROVEN" "$W/out" && grep -Eq "Kept_rows.*restored=6.*MISMATCH" "$W/out" \
  && ok "OR-26 a dump that lost one row is still NOT PROVEN, naming the table" || ng "OR-26 lossy dump (exit $RC)"
[ "$(su_psql -d "$DB" -c "SELECT count(*) FROM pg_stat_activity WHERE datname = '$DB' AND state LIKE 'idle in transaction%'")" = 0 ] \
  && [ "$(su_psql -d postgres -c "SELECT count(*) FROM pg_database WHERE datname = '${DB}_backup_proof'")" = 0 ] \
  && ok "OR-26 no open transaction or scratch database is left behind" || ng "OR-26 leftovers"

REAL=$DB; DB=no_such_database; backup docker; RC=$?; DB=$REAL
[ "$RC" != 0 ] && grep -q "BACKUP NOT PROVEN" "$W/out" && ! ls "$W/dumps/no_such"* >/dev/null 2>&1 \
  && ok "OR-27 an unreachable database is NOT PROVEN and leaves no dump file" || ng "OR-27 unreachable database (exit $RC)"

echo "RESULT: $PASS passed, $FAIL failed"
[ "$FAIL" = 0 ]
