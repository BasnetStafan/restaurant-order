#!/bin/bash
# provision.sh — create a clean installation database
# (release audit B7, WORKBOOK_OPERABLE_RELEASE OR-14).
#
#   scripts/provision.sh <dbname>   create <dbname> and provision it
#   scripts/provision.sh --proof    provision a scratch database, check
#                                   its counts, then drop it
#
# A clean installation holds every migration, one owner
# account (from STAFF_EMAIL/STAFF_PASSWORD in .env), branch
# 1 with its shop profile and printer settings, and no menu,
# tables or orders. Production starts from such a database,
# never from the development one (which is full of suite
# fixtures).
#
# This is the dev path: the database server is the
# agentic-db container and the server binary is the local
# build (SERVER_BIN overrides it, e.g. a release bundle's
# bin/server). On a production host the same server step
# runs after the database is created with psql; see
# docs/OPERATIONS.md.
#
# PROVISION_CONFIG and PROVISION_ENV_FILE (default config.toml and
# .env in the repository) point it at another installation's
# settings and secrets, e.g. a staging rehearsal with its own
# database roles (docs/DEPLOY_VPS.md). The settings file's
# [database] name is replaced by <dbname> either way.
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT"
CONTAINER=${PROVISION_CONTAINER:-agentic-db}
SUPERUSER=${PROVISION_SUPERUSER:-agentic}
CONFIG_SRC=${PROVISION_CONFIG:-config.toml}
ENV_FILE=${PROVISION_ENV_FILE:-./.env}
OWNER=$(sed -n '/^\[database\]/,/^\[/{s/^user *= *"\([^"]*\)".*/\1/p}' "$CONFIG_SRC" | head -1)
SERVER_BIN=${SERVER_BIN:-}
if [ -z "$SERVER_BIN" ]; then
  if [ -x target/release/server ]; then SERVER_BIN=target/release/server; else SERVER_BIN=target/debug/server; fi
fi

usage() { sed -n '2,9p' "$0" | sed 's/^# \{0,1\}//'; exit 2; }
[ $# -eq 1 ] || usage
PROOF=0
case "$1" in
  --proof) PROOF=1; DB="restaurant_order_provision_proof" ;;
  -*) usage ;;
  *) DB="$1" ;;
esac
[[ "$DB" =~ ^[a-z_][a-z0-9_]*$ ]] || { echo "provision: database name must be lower-case letters, digits and _" >&2; exit 2; }
[ "$DB" != "restaurant_order" ] || { echo "provision: refusing to touch the development database" >&2; exit 2; }
[ -x "$SERVER_BIN" ] || { echo "provision: no server binary at $SERVER_BIN (build first)" >&2; exit 2; }
[ -n "$OWNER" ] || { echo "provision: could not read [database] user from $CONFIG_SRC" >&2; exit 2; }

su_psql() { docker exec "$CONTAINER" psql -U "$SUPERUSER" -d postgres -v ON_ERROR_STOP=1 -q -t -A -c "$1"; }
db_psql() { docker exec "$CONTAINER" psql -U "$SUPERUSER" -d "$DB" -t -A -c "$1"; }

TMPCFG=$(mktemp --suffix=.toml)
cleanup() {
  rm -f "$TMPCFG"
  if [ "$PROOF" = "1" ]; then su_psql "DROP DATABASE IF EXISTS $DB" >/dev/null 2>&1 || true; fi
}
trap cleanup EXIT

if [ "$(su_psql "SELECT count(*) FROM pg_database WHERE datname = '$DB'")" != "0" ]; then
  if [ "$PROOF" = "1" ]; then
    su_psql "DROP DATABASE $DB" >/dev/null
  else
    echo "provision: database $DB already exists; running --provision on it (idempotent)"
  fi
fi
if [ "$(su_psql "SELECT count(*) FROM pg_database WHERE datname = '$DB'")" = "0" ]; then
  echo "provision: creating database $DB (owner $OWNER)"
  su_psql "CREATE DATABASE $DB OWNER $OWNER" >/dev/null
fi

# The config with only [database] name changed.
awk -v db="$DB" '
  /^\[/ { section = $0 }
  section == "[database]" && /^name *=/ { print "name = \"" db "\""; next }
  { print }
' "$CONFIG_SRC" > "$TMPCFG"

echo "provision: running $SERVER_BIN --provision"
( set -a && . "$ENV_FILE" && set +a && CONFIG_PATH="$TMPCFG" "$SERVER_BIN" --provision )

if [ "$PROOF" = "1" ]; then
  echo "provision: proof counts"
  FAIL=0
  check() { # label sql expected
    local got
    got=$(db_psql "$2")
    if [ "$got" = "$3" ]; then printf '  OK  %-26s %s\n' "$1" "$got"; else printf '  NG  %-26s %s (expected %s)\n' "$1" "$got" "$3"; FAIL=1; fi
  }
  check "staff accounts" "SELECT count(*) FROM staff" 1
  check "owner holds settings" "SELECT count(*) FROM staff WHERE is_active AND 'settings' = ANY(permissions)" 1
  check "branches" "SELECT count(*) FROM branches" 1
  check "menu items" "SELECT count(*) FROM menu_items" 0
  check "tables" "SELECT count(*) FROM dining_tables" 0
  check "orders" "SELECT count(*) FROM orders" 0
  check "printer settings" "SELECT count(*) FROM printer_settings" 1
  check "shop profiles" "SELECT count(*) FROM shop_profile" 1
  check "pending migrations" "SELECT count(*) FROM _sqlx_migrations WHERE NOT success" 0
  echo "provision: second run must apply nothing"
  SECOND=$( set -a && . "$ENV_FILE" && set +a && CONFIG_PATH="$TMPCFG" "$SERVER_BIN" --provision 2>/dev/null )
  echo "$SECOND" | sed 's/^/  /'
  echo "$SECOND" | grep -q '^provision: 0 migration(s) applied now' && echo "$SECOND" | grep -q 'staff accounts 1,' \
    && echo "  OK  idempotent second run" || { echo "  NG  second run"; FAIL=1; }
  [ "$FAIL" = "0" ] && echo "provision: PROOF PASSED (scratch database dropped)" || { echo "provision: PROOF FAILED" >&2; exit 1; }
fi
