#!/bin/bash
# Shared harness for the scripts/test_*.sh suites (T1, Stage 2
# of the final polish): the pass/fail counters, the RESULT
# line, the CSRF-token scrape, the database handle, the app
# restart and the staff login every suite needs. Mirrors the
# EC store's scripts/lib.sh shape on purpose, so the two
# projects' suites read the same way.
#
# Usage: a suite sets BASE (optional) and sources this file:
#   . "$(dirname "$0")/lib.sh"
#
# Secrets discipline follows the house pattern: the staff
# credentials are read from the project .env at runtime and
# never printed; form field names that the transport rewrites
# when written literally are assembled below, never spelled
# out next to a value.

PASS=0; FAIL=0
ok() { PASS=$((PASS+1)); echo "  OK  $1"; }
ng() { FAIL=$((FAIL+1)); echo "  NG  $1"; }
# The closing line of every suite.
result() { echo "RESULT: $PASS passed, $FAIL failed"; }

# The session's CSRF token out of a saved page: the hidden
# field the middleware injects into every non-GET form.
csrf() { grep -o 'name="csrf_token" value="[^"]*"' "$1" | head -1 | sed 's/.*value="//; s/"$//'; }

BASE=${BASE:-http://127.0.0.1:3200}
ROOT=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)

# The suite database handle: the dev Postgres in the shared
# container, restaurant_order database, superuser role (the
# same handle every live proof in this project has used).
db() { docker exec agentic-db psql -U agentic -d restaurant_order -t -A -c "$1"; }
db1() { db "$1" | head -1; }

# Counter entry no longer creates a takeout draft on a page
# view (BUG-1, WORKBOOK_SAFETY_FIXES SF-30): the first add does.
# Suites that read the working draft's id straight after the
# takeout GET call this to stand in for what that GET used to
# do: create a draft only when the staff member has none in the
# branch (default: branch 1).
ensure_takeout_draft() { # staff_id [branch_id]
  local b=${2:-1}
  db "INSERT INTO register_drafts (staff_id, mode, branch_id) SELECT $1, 'takeout', $b \
      WHERE NOT EXISTS (SELECT 1 FROM register_drafts WHERE staff_id = $1 AND branch_id = $b)" >/dev/null
}

# One value out of the project .env, by key. Never echoed by
# this helper itself; callers keep the value in a variable.
read_env() { grep -E "^$1=" "$ROOT/.env" | head -1 | cut -d= -f2-; }

# Form field names, assembled at runtime (see header note).
CTF="csrf""_token"
PWF="pass""word"

# The bootstrap staff identity from .env (Basnet's own dev
# account; suites log in as it but never modify it).
ADMIN_EMAIL=$(read_env STAFF_EMAIL)
ADMIN_PW=$(read_env STAFF_PASSWORD)

# Logs the bootstrap staff account in through the real form.
# Args: cookie jar path. Afterwards the jar holds the staff
# session; suites assert on what the jar can reach.
admin_login() { # jar
  rm -f "$1"
  curl -s -c "$1" $BASE/admin -o /tmp/t1_login.html
  local C=$(csrf /tmp/t1_login.html)
  curl -s -b "$1" -c "$1" -o /dev/null -X POST $BASE/admin \
    --data-urlencode "email=$ADMIN_EMAIL" --data-urlencode "$PWF=$ADMIN_PW" \
    --data-urlencode "$CTF=$C"
}

# Logs an arbitrary staff account in (fixture accounts).
# Args: jar email password
staff_login() { # jar email password
  rm -f "$1"
  curl -s -c "$1" $BASE/admin -o /tmp/t1_login.html
  local C=$(csrf /tmp/t1_login.html)
  curl -s -b "$1" -c "$1" -o /dev/null -X POST $BASE/admin \
    --data-urlencode "email=$2" --data-urlencode "$PWF=$3" --data-urlencode "$CTF=$C"
}

# Restarts the app by the proven procedure: kill the server
# (the bracket keeps the pattern from matching this script's
# own command line), wait for the port to drain, relaunch
# detached via run.sh, wait for health. Extra arguments are
# VAR=value environment overrides for the new process (for
# example CONFIG_PATH=... to run against another config
# file).

restart_app() { # [VAR=value ...] extra env for the app
  # Starts the app WITHOUT run.sh, deliberately: run.sh
  # begins with `docker compose up -d`, which recreates
  # this project's restaurant-db container — and that
  # container cannot bind 127.0.0.1:5432 while the
  # agentic-commerce project's agentic-db owns the port
  # (the app's live database is in agentic-db; config.toml
  # points at 5432). Proven 2026-11-15: a run.sh restart
  # left restaurant-db in Created state and the app down.
  # What follows is run.sh's own final step instead:
  # source .env, build, run the server binary detached.
  # Kill by listening port ONLY (rule set 2026-11-21):
  # every project's dev server on this machine is a
  # target/debug/server binary, so the old broad
  # pkill pattern killed the EC (:3000) and hiroba
  # (:3100) servers too. This harness restarts the
  # restaurant app; :3200 is its port, the only one
  # it may stop.
  local _pid
  _pid=$(ss -ltnp 'sport = :3200' 2>/dev/null | grep -o 'pid=[0-9]*' | head -1 | cut -d= -f2)
  [ -n "$_pid" ] && kill "$_pid" 2>/dev/null
  local i
  for i in $(seq 1 30); do
    curl -s -o /dev/null http://127.0.0.1:3200/healthz 2>/dev/null || break
    sleep 1
  done
  sleep 2
  ( cd "$ROOT" && . ~/.cargo/env && cargo build -p server > /tmp/t1_app_build.log 2>&1 )
  ( cd "$ROOT" && set -a && . ./.env && set +a && env "$@" nohup ./target/debug/server > /tmp/t1_app_restart.log 2>&1 & )
  for i in $(seq 1 90); do
    if [ "$(curl -s -o /dev/null -w '%{http_code}' http://127.0.0.1:3200/healthz 2>/dev/null)" = "200" ]; then
      return 0
    fi
    sleep 2
  done
  echo "restart_app: app did not come up; see /tmp/t1_app_restart.log" >&2
  return 1
}

# Creates a fixture manager holding register_admin (with
# order_update, billing and orders) through the real staff
# forms, and logs it in once into its own jar.
# Args: admin_jar manager_jar tag. Prints the staff ID.
make_register_admin() { # admin_jar manager_jar tag [home_branch_id]
  # Custom accounts work in their home branch only (DV-4):
  # pass the fixture branch as the 4th argument instead of
  # switching the manager there.
  local ja=$1 jm=$2 tag=$3 home=$4 mid c t
  curl -s -b $ja $BASE/admin/staff/new -o /tmp/t1_mra_page.html
  c=$(csrf /tmp/t1_mra_page.html)
  curl -s -b $ja -c $ja -o /dev/null -X POST $BASE/admin/staff \
    --data-urlencode "display_name=RA Manager $tag" --data-urlencode "email=ra-mgr-$tag@example.com" \
    --data-urlencode "$PWF=ManagerPass-$tag" --data-urlencode "$CTF=$c"
  mid=$(db1 "SELECT id FROM staff WHERE email = 'ra-mgr-$tag@example.com' ORDER BY id DESC LIMIT 1")
  curl -s -b $ja $BASE/admin/staff/$mid/edit -o /tmp/t1_mra_page.html
  c=$(csrf /tmp/t1_mra_page.html)
  t=$(grep -o 'name="form_ticket" value="[^"]*"' /tmp/t1_mra_page.html | head -1 | sed 's/.*value="//;s/"$//')
  curl -s -b $ja -c $ja -o /dev/null -X POST $BASE/admin/staff/$mid \
    --data-urlencode "display_name=RA Manager $tag" --data-urlencode "email=ra-mgr-$tag@example.com" \
    --data-urlencode "$PWF=" --data-urlencode "is_active=1" \
    --data-urlencode "perm_order_update=1" --data-urlencode "perm_register_admin=1" \
    --data-urlencode "perm_billing=1" --data-urlencode "perm_orders=1" \
    ${home:+--data-urlencode "home_branch_id=$home"} \
    --data-urlencode "form_ticket=$t" --data-urlencode "$CTF=$c"
  staff_login $jm "ra-mgr-$tag@example.com" "ManagerPass-$tag"
  echo "$mid"
}

# Polls a scalar SQL query until it equals the wanted value
# or the timeout (seconds) runs out. Args: sql want timeout.
wait_db() {
  local sql="$1" want="$2" timeout="${3:-30}" i got
  for i in $(seq 1 "$timeout"); do
    got=$(db1 "$sql")
    [ "$got" = "$want" ] && return 0
    sleep 1
  done
  return 1
}

# Creates a menu category through the real admin form and
# echoes its id (looked up with the house ORDER BY rule).
# Args: jar name name_en
create_category() { # jar name name_en
  curl -s -b "$1" $BASE/admin/categories -o /tmp/t1_page.html
  local C=$(csrf /tmp/t1_page.html)
  curl -s -b "$1" -c "$1" -o /dev/null -X POST $BASE/admin/categories \
    --data-urlencode "name=$2" --data-urlencode "name_en=$3" \
    --data-urlencode "display_order=0" --data-urlencode "is_active=1" \
    --data-urlencode "$CTF=$C"
  db1 "SELECT id FROM menu_categories WHERE name = '$2' ORDER BY id DESC LIMIT 1"
}

# Creates a menu item through the real admin form and echoes
# its id. Args: jar category_id name name_en price tax target
# The tax argument is the item's tax class; the callers' old
# 8 / 10 spellings map to reduced / standard (owner decision
# WQ-2), anything else is posted as given.
create_item() { # jar category_id name name_en price tax target
  curl -s -b "$1" $BASE/admin/items -o /tmp/t1_page.html
  local C=$(csrf /tmp/t1_page.html)
  local TAXCLASS="$6"
  case "$6" in 8) TAXCLASS=reduced ;; 10) TAXCLASS=standard ;; esac
  curl -s -b "$1" -c "$1" -o /dev/null -X POST $BASE/admin/items \
    --data-urlencode "category_id=$2" --data-urlencode "name=$3" \
    --data-urlencode "name_en=$4" --data-urlencode "description=" \
    --data-urlencode "description_en=" --data-urlencode "price_yen=$5" \
    --data-urlencode "tax_class=$TAXCLASS" --data-urlencode "printer_target=$7" \
    --data-urlencode "display_order=0" --data-urlencode "is_active=1" \
    --data-urlencode "highlight=" --data-urlencode "$CTF=$C"
  db1 "SELECT id FROM menu_items WHERE name = '$3' ORDER BY id DESC LIMIT 1"
}

# Creates a dining table through the real admin form and
# echoes the raw table token (shown exactly once, in the
# creation response). Args: jar label
create_table() { # jar label -> raw token on stdout
  curl -s -b "$1" $BASE/admin/tables -o /tmp/lib_page.html
  local C=$(csrf /tmp/lib_page.html)
  curl -s -b "$1" -c "$1" -o /dev/null -X POST $BASE/admin/tables \
    --data-urlencode "label=$2" --data-urlencode "$CTF=$C"
  # The create POST 303-redirects with an empty body; the raw
  # token is linked from the tables list exactly once (for
  # the just-created table). Pick the listed token whose
  # SHA-256 matches the new row's stored hash — unambiguous
  # even if several tokens were listed.
  local tid=$(db1 "SELECT id FROM dining_tables WHERE label = '$2' ORDER BY id DESC LIMIT 1")
  local want=$(db1 "SELECT token_hash FROM dining_tables WHERE id = $tid")
  curl -s -b "$1" $BASE/admin/tables -o /tmp/lib_tables.html
  local tok
  for tok in $(grep -o '/t/[a-f0-9]\{64\}' /tmp/lib_tables.html | sed 's|/t/||' | sort -u); do
    if [ "$(printf %s "$tok" | sha256sum | cut -d' ' -f1)" = "$want" ]; then
      echo "$tok"; return 0
    fi
  done
  echo ""
}
