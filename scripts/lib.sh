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
# The closing line of every suite. It first checks the branch-1
# guard (below): a suite that wrote to branch 1 fails.
result() {
  branch1_guard_check
  echo "RESULT: $PASS passed, $FAIL failed"
}

# The session's CSRF token out of a saved page: the hidden
# field the middleware injects into every non-GET form.
csrf() { grep -o 'name="csrf_token" value="[^"]*"' "$1" | head -1 | sed 's/.*value="//; s/"$//'; }

# What sending an order carries besides the token: the total the page
# showed (CF-D3). Without it the app asks to confirm again and places
# nothing. Prints curl arguments for /order and /takeout/checkout, and
# nothing for any other address, so a suite's post helper can always
# append $(order_confirm "$url" PAGE).
order_confirm() { # url saved-page
  local total
  case "$1" in /order|/takeout/checkout) ;; *) return 0 ;; esac
  total=$(grep -o 'name="confirmed_total" value="[^"]*"' "$2" | head -1 | sed 's/.*value="//; s/"$//')
  [ -n "$total" ] && echo "--data-urlencode confirmed_total=$total"
  return 0
}

BASE=${BASE:-http://127.0.0.1:3200}
ROOT=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)

# The suite database handle: the dev Postgres in the shared
# container, restaurant_order database, superuser role (the
# same handle every live proof in this project has used).
# DB_CONTAINER names another container (test_rollover.sh runs
# against its own, whose clock it can move).
db() { docker exec "${DB_CONTAINER:-agentic-db}" psql -U agentic -d restaurant_order -t -A -c "$1"; }
db1() { db "$1" | head -1; }
# The business date of a timestamp in one branch, as SQL: the
# app's rule (the branch's business_day_start, JST). Suites date
# by this, never by the calendar date. biz_today prints today's.
biz_date_of() { # timestamp-sql branch_id
  echo "((($1) AT TIME ZONE 'Asia/Tokyo') - COALESCE((SELECT business_day_start FROM shop_profile WHERE branch_id = $2), '00:00'::time)::interval)::date"
}
biz_today() { db1 "SELECT $(biz_date_of 'now()' "$1")"; }
# A captured ticket as one line: the kitchen slip wraps dish names
# (KS-01), so a name is looked for with its line breaks as spaces.
cap_text() { tr '\n' ' ' < "$1"; }
cap_find() { # text -> the first capture in $CAP that contains it
  local f
  for f in "$CAP"/conn_*.txt; do
    [ -f "$f" ] && cap_text "$f" | grep -qF -- "$1" && { echo "$f"; return 0; }
  done
  return 1
}
cap_matches() { # text -> how many captures in $CAP contain it
  local f n=0
  for f in "$CAP"/conn_*.txt; do
    [ -f "$f" ] && cap_text "$f" | grep -qF -- "$1" && n=$((n + 1))
  done
  echo $n
}
# The kitchen slip draws its dish and note lines (KS-11): they are
# pictures in a capture, compared with what the app draws for the
# same lines. cap_plain is the slip's printer text without them.
# The receipt's and the bill slip's item rows are pictures too
# (RW-01): `item COLUMNS NAME QUANTITY AMOUNT`.
cap_drawn() { # capture dish|note line... -> 0 when these exact lines are drawn there
  local f=${1%.txt}; f=${f%.bin}; shift
  local tool=${SLIP_LINES:-$ROOT/target/debug/examples/slip_lines}
  [ -x "$tool" ] || (cd "$ROOT" && cargo build -q -p app --example slip_lines) || return 2
  "$tool" "$@" | python3 -c '
import sys
size, rows = (bytes.fromhex(part) for part in sys.stdin.read().split())
data = open(sys.argv[1], "rb").read()
escpos, star = b"\x1dv0\x00" + size + rows, b"\x1b\x1dS\x01" + size + b"\x00" + rows
sys.exit(0 if escpos in data or star in data else 1)' "$f.bin"
}
cap_plain() { # capture -> its text, pictures removed
  local f=${1%.txt}
  python3 -c '
import sys
data, out, i = open(sys.argv[1], "rb").read(), b"", 0
while i < len(data):
    for head, gap in ((b"\x1dv0\x00", 0), (b"\x1b\x1dS\x01", 1)):
        if data.startswith(head, i):
            wide, high = (int.from_bytes(data[i + 4 + n:i + 6 + n], "little") for n in (0, 2))
            i += 8 + gap + wide * high
            break
    else:
        out += data[i:i + 1]
        i += 1
sys.stdout.write(out.decode("shift_jis", "replace"))' "${f%.bin}.bin"
}

# Counter entry no longer creates a takeout draft on a page
# view (BUG-1, WORKBOOK_SAFETY_FIXES SF-30): the first add does.
# Suites that read the working draft's id straight after the
# takeout GET call this to stand in for what that GET used to
# do: create a draft only when the staff member has none in the
# branch (default: the suite branch).
ensure_takeout_draft() { # staff_id [branch_id]
  local b=${2:-${SUITE_BID:-1}}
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

# --- Suites never write to branch 1 (owner rule 2026-12-26) ---
#
# Branch 1 is the showcase shop. A suite runs against its own
# throwaway branch: admin_login creates it on first use (one per
# suite run, named "Suite <suite> <timestamp>", so fixture cleanup
# deactivates it), and switches the admin session into it. Then
# everything the admin creates (categories, items, tables, bills,
# closings) is born there, and so is every guest flow on those
# tables. Takeout guests enter it through takeout_enter. Fixture
# accounts are homed there with home_branch_id=$SUITE_BID.
#
# The guard: lib.sh fingerprints branch 1's records when a suite
# starts, and result() fails the suite if they changed.
SUITE_BID=""; SUITE_CODE=""
SUITE_NAME=$(basename "${0:-suite}" .sh)

# Branch 1's writable footprint: row counts and highest ids of
# what a suite could create or change there.
branch1_fingerprint() {
  db1 "SELECT concat_ws('|',
    (SELECT count(*) || ':' || coalesce(max(id), 0) FROM orders WHERE branch_id = 1),
    (SELECT count(*) || ':' || coalesce(max(id), 0) FROM payments WHERE branch_id = 1),
    (SELECT count(*) || ':' || coalesce(max(id), 0) FROM refunds WHERE branch_id = 1),
    (SELECT count(*) || ':' || coalesce(max(id), 0) FROM register_closings WHERE branch_id = 1),
    (SELECT count(*) || ':' || coalesce(max(id), 0) FROM cash_movements WHERE branch_id = 1),
    (SELECT count(*) || ':' || coalesce(max(id), 0) FROM table_sessions WHERE branch_id = 1),
    (SELECT count(*) || ':' || coalesce(max(id), 0) FROM dining_tables WHERE branch_id = 1),
    (SELECT count(*) || ':' || coalesce(max(id), 0) FROM menu_items WHERE branch_id = 1),
    (SELECT count(*) || ':' || coalesce(max(id), 0) FROM menu_categories WHERE branch_id = 1),
    (SELECT md5(row(p.*)::text) FROM printer_settings p WHERE branch_id = 1),
    (SELECT md5(row(s.*)::text) FROM shop_profile s WHERE branch_id = 1),
    (SELECT count(*) || ':' || coalesce(max(id), 0) FROM print_jobs WHERE branch_id = 1),
    (SELECT md5(coalesce(string_agg(business_date || '=' || last_number, ',' ORDER BY business_date), '')) FROM pickup_sequences WHERE branch_id = 1),
    (SELECT 'active-home-1:' || count(*) FROM staff WHERE home_branch_id = 1 AND is_active),
    (SELECT 'admin-home:' || home_branch_id FROM staff WHERE lower(email) = lower('$ADMIN_EMAIL')))"
}
B1_FP_START=$(branch1_fingerprint 2>/dev/null)
branch1_guard_check() {
  [ -n "$B1_FP_START" ] || return 0
  local now=$(branch1_fingerprint 2>/dev/null)
  if [ "$now" != "$B1_FP_START" ]; then
    ng "GUARD branch 1 was written to by this suite (before $B1_FP_START, after $now)"
  fi
}

# One self-contained form post for the setup below (the suites
# each define their own spost). Args: jar url referrer [data...]
_lib_post() {
  local J=$1 U=$2 R=$3; shift 3
  curl -s -b "$J" "$BASE$R" -o /tmp/t1_lib_ref.html
  local C=$(csrf /tmp/t1_lib_ref.html)
  curl -s -b "$J" -c "$J" -o /dev/null -w '%{http_code}' -X POST "$BASE$U" \
    -H "Referer: $BASE$R" "$@" --data-urlencode "$CTF=$C"
}

# Creates this run's throwaway branch once (through the real
# branch form, so it gets its printer settings, shop profile copy
# and takeout code), then switches the jar's session into it.
suite_branch_use() { # admin_jar
  if [ -z "$SUITE_BID" ]; then
    local name="Suite $SUITE_NAME $(date +%Y%m%d-%H%M%S)"
    _lib_post "$1" /admin/branches /admin/branches/new \
      --data-urlencode "name=$name" --data-urlencode "name_en=$name" \
      --data-urlencode "address=1-1 Suite" --data-urlencode "phone=03-0000-0000" \
      --data-urlencode "display_order=90" >/dev/null
    SUITE_BID=$(db1 "SELECT id FROM branches WHERE name = '$name' ORDER BY id DESC LIMIT 1")
    SUITE_CODE=$(db1 "SELECT public_code FROM branches WHERE id = ${SUITE_BID:-0}")
    if [ -z "$SUITE_BID" ] || [ "$SUITE_BID" = "1" ]; then
      echo "lib.sh: could not create the suite branch; refusing to run against branch 1" >&2
      exit 2
    fi
    # Its printers are the suite stub (scripts/fake_printer.py on
    # 127.0.0.1:9100), never a real printer: both stations TCP,
    # ESC/POS, so tickets queue and print as in a configured shop.
    db "UPDATE printer_settings SET kitchen_channel = 'tcp', kitchen_host = '127.0.0.1', kitchen_port = 9100, kitchen_format = 'escpos', counter_channel = 'tcp', counter_host = '127.0.0.1', counter_port = 9100, counter_format = 'escpos' WHERE branch_id = $SUITE_BID" >/dev/null
    # Takeout ships switched off (first-release scope); the suites
    # exercise it on their own throwaway branch, never branch 1.
    db "UPDATE shop_profile SET takeout_enabled = true WHERE branch_id = $SUITE_BID" >/dev/null
    export SUITE_BID SUITE_CODE
  fi
  _lib_post "$1" /admin/branch /admin --data-urlencode "branch_id=$SUITE_BID" >/dev/null
}

# Posts the suite branch's shop settings form through the real page
# (form ticket and CSRF from the page), every field carrying its stored
# value unless overridden: shop_form_post jar [field=value ...]. A value
# of __omit__ leaves the field out of the post (an old form). The takeout
# section is sent only when the caller names takeout_field. Writes the
# answer to /tmp/t1_shop_resp.html and echoes the HTTP status.
shop_form_post() {
  local J=$1; shift
  curl -s -b "$J" -c "$J" "$BASE/admin/content/shop" -o /tmp/t1_shop_form.html
  local C T k
  C=$(csrf /tmp/t1_shop_form.html)
  T=$(grep -o 'name="form_ticket" value="[^"]*"' /tmp/t1_shop_form.html | head -1 | sed 's/.*value="//;s/"$//')
  declare -A F
  for k in shop_name phone address opening_hours invoice_registration_number invoice_issuer_name; do
    F[$k]=$(db "SELECT $k FROM shop_profile WHERE branch_id = $SUITE_BID")
  done
  F[business_day_start]=$(db1 "SELECT to_char(business_day_start, 'HH24:MI') FROM shop_profile WHERE branch_id = $SUITE_BID")
  local kv
  for kv in "$@"; do F[${kv%%=*}]="${kv#*=}"; done
  local ARGS=()
  for k in "${!F[@]}"; do
    [ "${F[$k]}" = "__omit__" ] && continue
    ARGS+=(--data-urlencode "$k=${F[$k]}")
  done
  curl -s -b "$J" -c "$J" -o /tmp/t1_shop_resp.html -w '%{http_code}' -X POST "$BASE/admin/content/shop" \
    "${ARGS[@]}" --data-urlencode "form_ticket=$T" --data-urlencode "$CTF=$C"
}

# Sets FIXHOME to the suite-branch home field for an account
# edit post. An edit without the field re-homes the account to
# the default branch (branch 1), so fixture edits must carry it.
# Empty for the bootstrap admin's own account (never re-homed by
# a suite) and when the caller's arguments already name a home.
fixture_home() { # staff_id [the caller's data args...]
  FIXHOME=()
  local id=$1; shift
  case "$*" in *home_branch_id=*) return ;; esac
  [ "$id" = "$(db1 "SELECT id FROM staff WHERE lower(email) = lower('$ADMIN_EMAIL')")" ] && return
  FIXHOME=(--data-urlencode "home_branch_id=$SUITE_BID")
}

# Starts a FRESH guest session (the jar is emptied, as a plain
# `curl -c jar` did) whose takeout branch is the suite branch
# (the branch's takeout link, DV-5). Call it where a suite used
# to open /takeout with a new jar.
takeout_enter() { # guest_jar
  rm -f "$1"
  curl -s -b "$1" -c "$1" -o /dev/null "$BASE/takeout/b/$SUITE_CODE"
}

# The admin account's interface language (owner rule: en while
# suites run, ja once the runs are finished).
admin_lang() { # en|ja
  db "UPDATE staff SET lang = '$1' WHERE lower(email) = lower('$ADMIN_EMAIL')" >/dev/null
}

# Logs the bootstrap staff account in through the real form.
# Args: cookie jar path. Afterwards the jar holds the staff
# session, working in this run's throwaway branch; suites
# assert on what the jar can reach.
admin_login() { # jar
  rm -f "$1"
  curl -s -c "$1" $BASE/admin -o /tmp/t1_login.html
  local C=$(csrf /tmp/t1_login.html)
  curl -s -b "$1" -c "$1" -o /dev/null -X POST $BASE/admin \
    --data-urlencode "email=$ADMIN_EMAIL" --data-urlencode "$PWF=$ADMIN_PW" \
    --data-urlencode "$CTF=$C"
  suite_branch_use "$1"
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
  # Default home: this run's suite branch (never branch 1).
  local ja=$1 jm=$2 tag=$3 home=${4:-$SUITE_BID} mid c t
  curl -s -b $ja $BASE/admin/staff/new -o /tmp/t1_mra_page.html
  c=$(csrf /tmp/t1_mra_page.html)
  curl -s -b $ja -c $ja -o /dev/null -X POST $BASE/admin/staff --data-urlencode "home_branch_id=$SUITE_BID" \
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
# Stands for staff making the next party's QR while the suite keeps
# its token: a paid bill retires the QR (WORKBOOK_QR_PER_PARTY).
qr_reissue() { # token
  db "UPDATE dining_tables SET qr_retired_at = NULL WHERE token_hash = '$(printf %s "$1" | sha256sum | cut -d' ' -f1)'" >/dev/null
}
# A table's token replaced under its guests (staff cannot: Print QR is
# off while they sit there), as regenerate-all does. Prints the new one.
qr_swap() { # table id -> raw token
  local t; t=$(od -An -tx1 -N32 /dev/urandom | tr -d ' \n')
  db "UPDATE dining_tables SET token_hash = '$(printf %s "$t" | sha256sum | cut -d' ' -f1)', qr_retired_at = NULL WHERE id = $1" >/dev/null
  echo "$t"
}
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
