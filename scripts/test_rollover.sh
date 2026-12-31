#!/bin/bash
# The business-day boundary under a moved clock
# (workbook: docs/workbooks/WORKBOOK_ROLLOVER.md, RO-01..RO-20).
#
# Runs its own app (:3290) and its own Postgres container, both
# reading one shifted clock (libfaketime), from a copy of the dev
# database: the dev app, its database and the machine's clock are
# never touched. The branch's day start is a real 04:00 and the
# clock really stands at 23:59, 00:20, 03:59, 04:00 and 04:01.
#
#   scripts/test_rollover.sh          the branch starts its day at 04:00
#   CUTOFF=00:00 scripts/test_rollover.sh
#        the same checks on a midnight day start: they fail where the
#        Dec 31 incident happened, which shows they can.
#   APP_DIR=DIR   run another build's server and day_rollover
CLK=${CLK:-$HOME/.cache/ro-clock}
CUTOFF=${CUTOFF:-04:00}
PORT=${ROLLOVER_PORT:-3290}; PGPORT_=$((PORT + 10000))
export DB_CONTAINER=ro-rollover-pg-$PORT
BASE=http://127.0.0.1:$PORT
HERE=$(cd "$(dirname "$0")/.." && pwd)
W=$(mktemp -d /tmp/t1_ro.XXXXXX); mkdir -p "$W/clock"; echo +0 > "$W/clock/now"
APP_PID=
cleanup() { [ -n "$APP_PID" ] && kill "$APP_PID" 2>/dev/null; docker rm -f "$DB_CONTAINER" >/dev/null 2>&1; rm -rf "$W"; }
trap cleanup EXIT

# --- the clock library, once per machine (no root needed)
mkdir -p "$CLK/host" "$CLK/pg"
HOSTLIB=$(find "$CLK/host" -name libfaketime.so.1 | head -1)
if [ -z "$HOSTLIB" ]; then
  (cd "$CLK/host" && apt-get download libfaketime >/dev/null 2>&1 && dpkg-deb -x libfaketime*.deb x)
  HOSTLIB=$(find "$CLK/host" -name libfaketime.so.1 | head -1)
fi
[ -f "$CLK/pg/libfaketime.so.1" ] || docker run --rm -v "$CLK/pg:/out" postgres:16 bash -c \
  'apt-get update -qq && cd /tmp && apt-get download -qq libfaketime && dpkg-deb -x libfaketime*.deb x && cp x/usr/lib/x86_64-linux-gnu/faketime/libfaketime.so.1 /out/ && chmod 644 /out/*' >/dev/null 2>&1
[ -n "$HOSTLIB" ] && [ -f "$CLK/pg/libfaketime.so.1" ] || { echo "libfaketime could not be fetched" >&2; exit 2; }

# --- the database: a copy of dev, on the shifted clock
docker rm -f "$DB_CONTAINER" >/dev/null 2>&1
docker run -d --name "$DB_CONTAINER" -p 127.0.0.1:$PGPORT_:5432 -e POSTGRES_USER=agentic -e POSTGRES_HOST_AUTH_METHOD=trust \
  -v "$CLK/pg:/ft:ro" -v "$W/clock:/clock:ro" --tmpfs /var/lib/postgresql/data postgres:16 bash -c \
  'printf "#!/bin/bash\nexport LD_PRELOAD=/ft/libfaketime.so.1 FAKETIME_TIMESTAMP_FILE=/clock/now FAKETIME_NO_CACHE=1 FAKETIME_DONT_FAKE_MONOTONIC=1\nexec postgres \"\$@\"\n" > /usr/local/bin/pgclock; chmod 755 /usr/local/bin/pgclock; docker-ensure-initdb.sh && exec gosu postgres pgclock' >/dev/null
pgx() { docker exec -i "$DB_CONTAINER" psql -q -h 127.0.0.1 -U agentic "$@"; }
for _ in $(seq 60); do pgx -d postgres -c 'select 1' >/dev/null 2>&1 && break; sleep 0.5; done
docker exec agentic-db pg_dumpall -U agentic --roles-only | pgx -d postgres >/dev/null 2>&1
docker exec "$DB_CONTAINER" createdb -U agentic -O restaurant restaurant_order
docker exec agentic-db pg_dump -U agentic restaurant_order | pgx -d restaurant_order >/dev/null 2>"$W/restore.log"

. "$HERE/scripts/lib.sh"
admin_lang en

# --- the clock: D is a trading day a few days ahead, so the clock
# only ever moves forward from the copied data.
D=$(TZ=Asia/Tokyo date -d '+3 days' +%F); N=$(TZ=Asia/Tokyo date -d "$D +1 day" +%F)
at() { # date HH:MM[:SS]
  NOW="$1 $2"
  echo "+$(( $(TZ=Asia/Tokyo date -d "$1 $2" +%s) - $(date +%s) ))" > "$W/clock/now"
}
fake() { env LD_PRELOAD="$HOSTLIB" FAKETIME_TIMESTAMP_FILE="$W/clock/now" FAKETIME_NO_CACHE=1 FAKETIME_DONT_FAKE_MONOTONIC=1 "$@"; }
rollover() { (cd "$HERE" && set -a && . ./.env && set +a && CONFIG_PATH="$W/config.toml" fake "${APP_DIR:-./target/debug}/day_rollover" 2>/dev/null); }

at "$D" 23:50
sed -E "s/^port = 3200/port = $PORT/; s/^port = 5432/port = $PGPORT_/; s/127.0.0.1:3200/127.0.0.1:$PORT/" "$HERE/config.toml" > "$W/config.toml"
fuser "$PORT/tcp" >/dev/null 2>&1 && { echo "port $PORT is in use" >&2; exit 2; }
cd "$HERE"
( set -a; . ./.env; set +a; export CONFIG_PATH="$W/config.toml" LD_PRELOAD="$HOSTLIB" FAKETIME_TIMESTAMP_FILE="$W/clock/now" FAKETIME_NO_CACHE=1 FAKETIME_DONT_FAKE_MONOTONIC=1
  exec "${APP_DIR:-./target/debug}/server" >"$W/app.log" 2>&1 ) &
APP_PID=$!
for _ in $(seq 60); do [ "$(curl -s -o /dev/null -w '%{http_code}' $BASE/healthz)" = 200 ] && break; sleep 0.5; done
[ "$(curl -s -o /dev/null -w '%{http_code}' $BASE/healthz)" = 200 ] || { echo "the app did not start"; tail -n 5 "$W/app.log" | cut -c1-300; exit 2; }

RUN=$(date +%H%M%S); JA=$W/admin.txt
check() { if eval "$2"; then ok "$1"; else ng "$1${3:+ ($(eval "echo \"$3\""))}"; fi; }
post() { # jar url referrer-page [data args...] -> status; body in $W/resp.html
  local jar=$1 url=$2 ref=$3; shift 3
  curl -s -b "$jar" -c "$jar" "$BASE$ref" -o $W/page.html
  curl -s -b "$jar" -c "$jar" -o $W/resp.html -w '%{http_code}' -X POST "$BASE$url" "$@" \
    --data-urlencode "$CTF=$(csrf $W/page.html)" $(order_confirm "$url" $W/page.html)
}
get() { curl -s -b $JA "$BASE$1" -o "$2"; }
sid_of() { db1 "SELECT id FROM table_sessions WHERE table_id = (SELECT id FROM dining_tables WHERE label = '$1' AND branch_id = $SUITE_BID) ORDER BY id DESC LIMIT 1"; }
scan() { rm -f "$2"; curl -s -c "$2" -o /dev/null "$BASE/t/$1"; }       # token new-jar
order() { post "$1" "/item/$ITEM/add" "/item/$ITEM" --data-urlencode "quantity=$2" >/dev/null; post "$1" /order /cart >/dev/null; }
pay() { post $JA "/admin/billing/$1/start" "/admin/billing/$1" >/dev/null; post $JA "/admin/billing/$1/pay" "/admin/billing/$1" --data-urlencode "method=cash" --data-urlencode "tendered_yen=10000" >/dev/null; }
target() { # -> the business date the closing screen would close
  get /admin/register/closing $W/closing.html
  grep -o 'name="business_date" value="[^"]*"' $W/closing.html | head -1 | sed 's/.*value="//;s/"$//'
}
use_branch() { post $JA /admin/branch /admin --data-urlencode "branch_id=$1" >/dev/null; }
figures() { # date -> "orders gross net tax" of the day report
  get "/admin/reports?date=$1" $W/r.html; tr -d '\n' < $W/r.html > $W/report.html
  local s; s() { sed -E "s/.*>$1<\/p>[^<]*<p class=\"admin-stat-value\">([^<]*)<.*/\1/" $W/report.html | tr -cd '0-9-'; }
  local tax=$(sed -E 's/.*aria-label="Tax by rate"(.*)<\/section>.*/\1/' $W/report.html | sed -E 's/<\/tr>/\n/g' \
    | sed -nE 's/.*<td>([0-9]+)%<\/td>[^<]*<td class="num">([^<]*)<\/td>[^<]*<td class="num">([^<]*)<\/td>.*/\1:\2:\3/p' | tr -d '￥,' | paste -sd, -)
  echo "$(s 'Net sales') ${tax:-none}"
}
leftover() { # order id -> 1 when the kitchen shows it as a leftover
  get /admin/kitchen $W/kds.html
  tr -d '\n' < $W/kds.html | grep -o '<details class="kds-leftovers".*' | sed 's/<section class="kds-column.*//' | grep -c "/admin/orders/$1/"
}

echo "== $D 23:50: setup, day start $CUTOFF"
admin_login $JA
ok_clock=$(db1 "SELECT to_char(now() AT TIME ZONE 'Asia/Tokyo', 'YYYY-MM-DD HH24:MI')")
check "RO-00 app and database read the moved clock" '[ "$ok_clock" = "$D 23:50" ] && [ -n "$SUITE_BID" ]' '$ok_clock'
post $JA /admin/branches /admin/branches/new --data-urlencode "name=Suite RO2 $RUN" --data-urlencode "name_en=Suite RO2 $RUN" \
  --data-urlencode "address=1-1" --data-urlencode "phone=03-0000-0000" --data-urlencode "display_order=91" >/dev/null
BID2=$(db1 "SELECT id FROM branches WHERE name = 'Suite RO2 $RUN'")
db "UPDATE printer_settings SET kitchen_channel='tcp', kitchen_host='127.0.0.1', kitchen_port=9, counter_channel='tcp', counter_host='127.0.0.1', counter_port=9 WHERE branch_id IN ($SUITE_BID, ${BID2:-0})" >/dev/null
# The setting is saved as staff save it: through the shop form.
get /admin/content/shop $W/shop.html
post $JA /admin/content/shop /admin/content/shop --data-urlencode "shop_name=RO $RUN" --data-urlencode "phone=" --data-urlencode "address=" \
  --data-urlencode "opening_hours=" --data-urlencode "business_day_start=$CUTOFF" \
  --data-urlencode "form_ticket=$(grep -o 'name="form_ticket" value="[^"]*"' $W/shop.html | head -1 | sed 's/.*value="//;s/"$//')" >/dev/null
db "UPDATE shop_profile SET business_day_start = '$CUTOFF' WHERE branch_id = ${BID2:-0}; UPDATE shop_profile SET takeout_enabled = true WHERE branch_id = $SUITE_BID" >/dev/null
check "RO-00 the shop form stored the day start" '[ "$(db1 "SELECT to_char(business_day_start, '"'HH24:MI'"') FROM shop_profile WHERE branch_id = $SUITE_BID")" = "$CUTOFF" ]'
CAT=$(create_category $JA "RO $RUN" "RO $RUN")
ITEM=$(create_item $JA "$CAT" "RO Curry $RUN" "RO Curry EN $RUN" 1100 10 kitchen)
declare -A TOK; for t in A B C D E F G; do TOK[$t]=$(create_table $JA "RO-$t-$RUN"); done

echo "== $D 23:59"
at "$D" 23:59
check "RO-01 23:59: the closing screen is for $D" '[ "$(target)" = "$D" ]' '$(target)'
scan ${TOK[A]} $W/a; order $W/a 1; SA=$(sid_of RO-A-$RUN); pay $SA             # paid at 23:59
scan ${TOK[B]} $W/b; order $W/b 1; SB=$(sid_of RO-B-$RUN); pay $SB             # paid, comes back at 04:00
scan ${TOK[G]} $W/g; order $W/g 1; SG=$(sid_of RO-G-$RUN); pay $SG             # paid, comes back at 03:59
scan ${TOK[C]} $W/c; SC=$(sid_of RO-C-$RUN)                                     # a visit nobody orders on
scan ${TOK[D]} $W/d; order $W/d 1; SD=$(sid_of RO-D-$RUN)                       # a bill left open, with a call
OD=$(db1 "SELECT id FROM orders WHERE table_session_id = $SD")
post $W/d /call-staff /orders --data-urlencode "reason=water" >/dev/null
CALL=$(db1 "SELECT id FROM staff_calls WHERE table_session_id = $SD")
db "INSERT INTO register_drafts (staff_id, mode, branch_id) SELECT id, 'takeout', $SUITE_BID FROM staff WHERE lower(email) = lower('$ADMIN_EMAIL')" >/dev/null
DRAFT=$(db1 "SELECT max(id) FROM register_drafts WHERE branch_id = $SUITE_BID")
takeout_enter $W/t; post $W/t "/takeout/item/$ITEM/add" "/takeout/item/$ITEM" --data-urlencode "quantity=1" >/dev/null
CART=$(db1 "SELECT max(cart_key) FROM takeout_carts WHERE branch_id = $SUITE_BID")
check "setup: visits, open bill, call, held receipt, takeout cart" '[ -n "$SC" ] && [ -n "$OD" ] && [ -n "$CALL" ] && [ -n "$DRAFT" ] && [ -n "$CART" ]' 'visit $SC order $OD call $CALL draft $DRAFT cart $CART'
# What the rollover may clear, as one line: visit, call, held receipt, cart.
kept() { db1 "SELECT concat_ws(' ', (SELECT status FROM table_sessions WHERE id = $SC), (SELECT resolved_at IS NULL FROM staff_calls WHERE id = $CALL), (SELECT count(*) FROM register_drafts WHERE id = $DRAFT), (SELECT count(*) FROM cart_lines WHERE cart_key = '$CART'), (SELECT status FROM table_sessions WHERE id = $SD))"; }
returned() { db1 "SELECT returned_from IS NOT NULL FROM table_session_phones WHERE table_session_id = $(sid_of $1) ORDER BY id DESC LIMIT 1"; }

echo "== $N 00:20: the incident's moment"
at "$N" 00:20
check "RO-02 00:20: the closing screen is still for $D" '[ "$(target)" = "$D" ]' '$(target)'
LONG=$(date -d "$D" +'%A, %B %-d, %Y')
JAD="$(date -d "$D" +'%Y年%-m月%-d日')（$(LC_ALL=C date -d "$D" +%u | tr 1234567 '1234567' | sed 's/1/月/;s/2/火/;s/3/水/;s/4/木/;s/5/金/;s/6/土/;s/7/日/')）"
check "RO-03 the date being closed is a heading of its own, with the weekday (EN)" 'grep -q "class=\"closing-day-date\".*$LONG" $W/closing.html'
check "RO-03 the close question names it" 'grep -q "data-confirm=\"Close $LONG?\"" $W/closing.html'
check "RO-04 the page says midnight has passed and when the day changes" 'grep -q "the business day changes at 04:00" $W/closing.html'
post $JA /admin/lang /admin/register/closing --data-urlencode "lang=ja" >/dev/null; get /admin/register/closing $W/closing_ja.html
check "RO-03 the same in Japanese" 'grep -q "class=\"closing-day-date\".*$JAD" $W/closing_ja.html && grep -q "data-confirm=\"${JAD}の営業日を精算しますか？\"" $W/closing_ja.html' '$JAD'
post $JA /admin/lang /admin/register/closing --data-urlencode "lang=en" >/dev/null
post $JA /admin/register/cash/float /admin/register/cash --data-urlencode "amount_yen=5000" >/dev/null
FL=$(db1 "SELECT business_date FROM cash_movements WHERE branch_id = $SUITE_BID AND kind = 'float' ORDER BY id DESC LIMIT 1")
check "RO-05 a float set at 00:20 is $D's" '[ "$FL" = "$D" ]' '$FL'
scan ${TOK[E]} $W/e; order $W/e 2; SE=$(sid_of RO-E-$RUN); pay $SE
FD=$(figures $D); FN=$(figures $N)
check "RO-06 sales and tax: the 00:20 order and payment count to $D" '[ "$FD" = "5500 10:5500:500" ] && [ "$FN" = "0 none" ]' '$D: $FD, $N: $FN'
rollover > $W/roll.txt; K=$(kept)
check "RO-07 00:20: the rollover clears nothing of the evening" '[ "$K" = "open t 1 1 open" ]' '$K'
check "RO-08 00:20: last evening's open order is not a leftover" '[ "$(leftover $OD)" = 0 ]'
scan_again() { qr_reissue "$1"; curl -s -b "$2" -c "$2" -o /dev/null "$BASE/t/$1"; }
scan_again ${TOK[A]} $W/a
check "RO-09 00:20: a phone billed at 23:59 comes back as the same day's guest" '[ "$(sid_of RO-A-$RUN)" != "$SA" ] && [ "$(returned RO-A-$RUN)" = t ]'
# The incident itself, on the second branch: the owner closes at 00:20.
use_branch $BID2; T2=$(target)
post $JA /admin/register/closing/close /admin/register/closing --data-urlencode "business_date=$T2" --data-urlencode "counted_total=0" >/dev/null
Z2=$(db1 "SELECT string_agg(business_date::text, ',') FROM register_closings WHERE branch_id = $BID2 AND kind = 'close'")
check "RO-10 closing at 00:20 closes $D, the day that traded" '[ "$Z2" = "$D" ]' '$Z2'
use_branch $SUITE_BID

echo "== $N 03:59"
at "$N" 03:59
check "RO-11 03:59: the closing screen is still for $D" '[ "$(target)" = "$D" ]' '$(target)'
rollover > $W/roll.txt; K=$(kept)
check "RO-12 03:59: the rollover still clears nothing" '[ "$K" = "open t 1 1 open" ]' '$K'
scan_again ${TOK[G]} $W/g
check "RO-12 03:59: a phone billed at 23:59 is still the same day's guest" '[ "$(returned RO-G-$RUN)" = t ]'
post $JA /admin/register/closing/check /admin/register/closing --data-urlencode "business_date=$D" --data-urlencode "counted_total=10500" >/dev/null
Z=$(db1 "SELECT concat_ws(' ', float_yen, cash_sales_yen, gross_sales_yen, net_sales_yen, expected_yen, tax_rows::text) FROM register_closings WHERE branch_id = $SUITE_BID AND business_date = '$D' AND kind = 'check'")
check "RO-13 the register record of $D holds the float and all five sales" '[[ "$Z" = "5000 5500 5500 5500 10500 "*500* ]]' '$Z'
cp $W/page.html $W/stale.html

echo "== $N 04:00"
at "$N" 04:00
post_stale=$(curl -s -b $JA -c $JA -o /dev/null -w '%{redirect_url}' -X POST $BASE/admin/register/closing/close --data-urlencode "business_date=$D" \
  --data-urlencode "counted_total=10500" --data-urlencode "open_bills_checked=1" --data-urlencode "$CTF=$(csrf $W/stale.html)")
check "RO-14 a closing page opened before 04:00 closes nothing after it" '[ "$(db1 "SELECT count(*) FROM register_closings WHERE branch_id = $SUITE_BID AND kind = '"'close'"'")" = 0 ] && [[ "$post_stale" = *notice=* ]]' '$post_stale'
check "RO-15 04:00: the closing screen is for $N" '[ "$(target)" = "$N" ] && ! grep -q "closing-day-note" $W/closing.html' '$(target)'
rollover > $W/roll.txt; K=$(kept)
check "RO-16 04:00: the empty visit, call, held receipt and cart are cleared; the open bill stays" '[ "$K" = "closed f 0 0 open" ]' '$K'
check "RO-17 04:00: last evening's open order is now a leftover" '[ "$(leftover $OD)" = 1 ]'
scan_again ${TOK[B]} $W/b
check "RO-18 04:00: a phone billed the evening before is a new guest" '[ "$(sid_of RO-B-$RUN)" != "$SB" ] && [ "$(returned RO-B-$RUN)" = f ]'

echo "== $N 04:01"
at "$N" 04:01
check "RO-15 04:01: the closing screen is for $N" '[ "$(target)" = "$N" ]' '$(target)'
use_branch $BID2; post $JA /admin/register/cash/float /admin/register/cash --data-urlencode "amount_yen=3000" >/dev/null
F2=$(db1 "SELECT business_date FROM cash_movements WHERE branch_id = $BID2 AND kind = 'float' ORDER BY id DESC LIMIT 1")
check "RO-10 the register closed at 00:20 is open for $N" '[ "$F2" = "$N" ]' '$F2'
use_branch $SUITE_BID
scan ${TOK[F]} $W/f; order $W/f 1; pay $(sid_of RO-F-$RUN)
FD=$(figures $D); FN=$(figures $N)
check "RO-19 an order and payment at 04:01 count to $N; $D is unchanged" '[ "$FD" = "5500 10:5500:500" ] && [ "$FN" = "1100 10:1100:100" ]' '$D: $FD, $N: $FN'
get "/admin/audit/export?date=$D" $W/audit_d.csv; get "/admin/audit/export?date=$N" $W/audit_n.csv
AD=$(grep "RO\|register\|float" $W/audit_d.csv | grep -c " 00:20"); AN=$(grep -c " 00:20" $W/audit_n.csv)
check "RO-20 the audit log of $D holds what was done at 00:20, and $N's does not" '[ "$AD" -ge 1 ] && [ "$AN" = 0 ]' '$D: $AD, $N: $AN'

# The guard compares with the dev database's copy, which this suite owns.
result
