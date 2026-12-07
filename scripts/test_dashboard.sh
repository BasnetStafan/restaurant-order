#!/usr/bin/env bash
# Dashboard & analytics suite (W4). Builds a dedicated "DASH Annex"
# branch with the hand-computed fixture from
# docs/workbooks/WORKBOOK_DASHBOARD.md and asserts the dashboard's
# figures, the reports-permission gate, branch isolation, and the JA
# rendering. The branch is deactivated at the end.
set -u
cd "$(dirname "$0")/.."
. scripts/lib.sh

RUN=$(date +%Y%m%d-%H%M%S)

JA=/tmp/t_dash_admin.jar
JN=/tmp/t_dash_noperm.jar
D=/tmp/t_dash.html
Y='￥'
rm -f $JA $JN
admin_login $JA

spost() { # JAR PATH REFERRER [data args...]
  local jar=$1 path=$2 ref=$3; shift 3
  curl -s -b "$jar" "$BASE$ref" -o /tmp/t_dash_spage.html
  local C=$(csrf /tmp/t_dash_spage.html)
  local T=$(grep -o 'name="form_ticket" value="[^"]*"' /tmp/t_dash_spage.html | head -1 | sed 's/.*value="//;s/"$//')
  local ARGS=("$@")
  [ -n "$T" ] && ARGS+=(--data-urlencode "form_ticket=$T")
  curl -s -b "$jar" -c "$jar" -o /tmp/t_dash_sresp.html -w '%{http_code}' -X POST "$BASE$path" "${ARGS[@]}" --data-urlencode "$CTF=$C"
}
switch_branch() { spost "$1" /admin/branch /admin --data-urlencode "branch_id=$2" >/dev/null; }
has() { grep -qF "$2" $1 && ok "$3" || ng "$3"; }

echo "== setup: DASH Annex branch with the workbook fixture"
CODE=$(spost $JA /admin/branches /admin/branches/new \
  --data-urlencode "name=DASH Annex" --data-urlencode "name_en=DASH Annex" \
  --data-urlencode "address=" --data-urlencode "phone=" --data-urlencode "display_order=90")
[ "$CODE" = "303" ] && ok "setup: branch created" || ng "setup: branch created ($CODE)"
BID=$(db1 "SELECT id FROM branches WHERE name = 'DASH Annex' ORDER BY id DESC LIMIT 1")
[ -n "$BID" ] && ok "setup: branch id $BID" || ng "setup: branch id"
db "UPDATE shop_profile SET business_day_start = '00:00' WHERE branch_id = $BID" >/dev/null
switch_branch $JA $BID

CATX=$(create_category $JA "DASH Cat X" "DASH Cat X")
CATY=$(create_category $JA "DASH Cat Y" "DASH Cat Y")
IA=$(create_item $JA $CATX "DASH Item A" "DASH Item A" 1000 10 kitchen)
IB=$(create_item $JA $CATX "DASH Item B" "DASH Item B" 2000 10 kitchen)
IC=$(create_item $JA $CATY "DASH Item C" "DASH Item C" 500 8 kitchen)
[ -n "$IA" ] && [ -n "$IB" ] && [ -n "$IC" ] \
  && ok "setup: categories and items created" || ng "setup: categories and items created"

for t in 1 2 3 4; do create_table $JA "DASH-T$t-$RUN" >/dev/null; done
T1=$(db1 "SELECT id FROM dining_tables WHERE label = 'DASH-T1-$RUN' AND branch_id = $BID")
T3=$(db1 "SELECT id FROM dining_tables WHERE label = 'DASH-T3-$RUN' AND branch_id = $BID")
T2=$(db1 "SELECT id FROM dining_tables WHERE label = 'DASH-T2-$RUN' AND branch_id = $BID")
db "INSERT INTO table_sessions (table_id, branch_id, status, opened_at) VALUES
  ($T1, $BID, 'open', now() - interval '30 minutes'),
  ($T2, $BID, 'open', now() - interval '30 minutes'),
  ($T3, $BID, 'open', now() - interval '4 hours')" >/dev/null
S1=$(db1 "SELECT id FROM table_sessions WHERE table_id = $T1 ORDER BY id DESC LIMIT 1")
S2=$(db1 "SELECT id FROM table_sessions WHERE table_id = $T2 ORDER BY id DESC LIMIT 1")

JST_TODAY=$(TZ=Asia/Tokyo date +%F)
JST_M1=$(TZ=Asia/Tokyo date -d "$JST_TODAY -1 day" +%F)
JST_M20=$(TZ=Asia/Tokyo date -d "$JST_TODAY -20 days" +%F)

ins_order() { # SESSION_ID_OR_EMPTY KIND STATUS TOTAL DATE -> id
  if [ -n "$1" ]; then
    db1 "INSERT INTO orders (kind, table_session_id, status, total_yen, bill_discount_yen, created_at, branch_id)
         VALUES ('$2', $1, '$3', $4, 0, (('$5'::date + time '12:00') AT TIME ZONE 'Asia/Tokyo'), $BID) RETURNING id"
  else
    db1 "INSERT INTO orders (kind, status, total_yen, bill_discount_yen, created_at, branch_id)
         VALUES ('$2', '$3', $4, 0, (('$5'::date + time '12:00') AT TIME ZONE 'Asia/Tokyo'), $BID) RETURNING id"
  fi
}
ins_item() { # ORDER_ID ITEM_ID NAME PRICE QTY RATE
  db "INSERT INTO order_items (order_id, item_id, name, name_en, unit_price_yen, quantity, tax_rate, line_total_yen, printer_target, discount_yen)
      VALUES ($1, $2, '$3', '$3', $4, $5, $6, $(( $4 * $5 )), 'kitchen', 0)" >/dev/null
}

O9=$(ins_order "" takeout served 2000 $JST_M20);  ins_item $O9 $IB "DASH Item B" 2000 1 10
O8=$(ins_order "" takeout served 3000 $JST_M1);   ins_item $O8 $IA "DASH Item A" 1000 3 10
O1=$(ins_order $S1 dine_in served 4000 $JST_TODAY)
ins_item $O1 $IA "DASH Item A" 1000 2 10; ins_item $O1 $IB "DASH Item B" 2000 1 10
O2=$(ins_order "" takeout placed 1500 $JST_TODAY)
ins_item $O2 $IA "DASH Item A" 1000 1 10; ins_item $O2 $IC "DASH Item C" 500 1 8
O3=$(ins_order $S1 dine_in cooking 2000 $JST_TODAY); ins_item $O3 $IB "DASH Item B" 2000 1 10
O4=$(ins_order "" takeout ready 500 $JST_TODAY);     ins_item $O4 $IC "DASH Item C" 500 1 8
O5=$(ins_order "" dine_in cancelled 10000 $JST_TODAY); ins_item $O5 $IB "DASH Item B" 2000 5 10
O6=$(ins_order "" takeout picked_up 1000 $JST_TODAY);  ins_item $O6 $IA "DASH Item A" 1000 1 10
O7=$(ins_order "" takeout awaiting_payment 500 $JST_TODAY); ins_item $O7 $IC "DASH Item C" 500 1 8

P1=$(db1 "INSERT INTO payments (table_session_id, method, amount_yen, status, branch_id)
          VALUES ($S1, 'cash', 6000, 'captured', $BID) RETURNING id")
db1 "INSERT INTO payments (order_id, method, amount_yen, status, branch_id)
     VALUES ($O6, 'komoju', 4000, 'captured', $BID) RETURNING id" >/dev/null
ADMIN_ID=$(db1 "SELECT id FROM staff WHERE email = '$ADMIN_EMAIL'")
db "INSERT INTO refunds (payment_id, table_session_id, kind, amount_yen, reason, business_date, staff_id, branch_id)
    VALUES ($P1, $S1, 'return', 1500, 'DASH fixture', '$JST_TODAY', $ADMIN_ID, $BID)" >/dev/null
db "INSERT INTO print_jobs (target, kind, status, branch_id, last_error) VALUES
    ('kitchen', 'kitchen', 'failed', $BID, 'DASH fixture'),
    ('kitchen', 'kitchen', 'failed', $BID, 'DASH fixture')" >/dev/null
db "INSERT INTO staff_calls (table_session_id, created_at) VALUES ($S2, now() - interval '10 minutes')" >/dev/null
ok "setup: fixture seeded (orders $O1..$O7, backdated $O8/$O9)"

echo "== DASH-01..02: page and headline figures"
CODE=$(curl -s -b $JA -o $D -w '%{http_code}' $BASE/admin/dashboard)
[ "$CODE" = "200" ] && ok "DASH-01 dashboard renders for the admin (200)" || ng "DASH-01 dashboard renders ($CODE)"
has $D "stat-value\">${Y}9,500<" "DASH-02 gross is 9,500"
has $D "stat-value\">${Y}8,000<" "DASH-02 net is 8,000"
has $D "stat-value\">${Y}1,500<" "DASH-02 refunds are 1,500"
has $D "stat-value\">6<" "DASH-02 order count is 6"
has $D "stat-value\">${Y}1,583<" "DASH-02 AOV is 1,583 (9500/6 floor)"
has $D "stat-value\">${Y}10,000<" "DASH-02 payments received are 10,000"

echo "== DASH-03: status chips"
has $D 'dash-chip-count">1</span><span class="dash-chip-label">Pending' "DASH-03 pending 1"
has $D 'dash-chip-count">1</span><span class="dash-chip-label">Preparing' "DASH-03 preparing 1"
has $D 'dash-chip-count">1</span><span class="dash-chip-label">Ready' "DASH-03 ready 1"
has $D 'dash-chip-count">2</span><span class="dash-chip-label">Completed' "DASH-03 completed 2"
has $D 'dash-chip-count">1</span><span class="dash-chip-label">Cancelled' "DASH-03 cancelled 1"
if ! grep -q 'dash-chip-label">Awaiting payment' $D; then
  ok "SA-18-10 the dashboard has no awaiting-payment chip (an old awaiting order is in the fixture)"
else ng "SA-18-10 the dashboard still shows an awaiting-payment chip"; fi
curl -s -b $JA $BASE/admin/orders -o /tmp/t_dash_board.html
if ! grep -q 'alert-banner\|payment-alerts' /tmp/t_dash_board.html; then
  ok "SA-18-10 the orders board has no payment-alerts panel"
else ng "SA-18-10 the orders board still carries a payment-alerts panel"; fi

echo "== DASH-04: payment methods"
DN=/tmp/t_dash_norm.html
tr -d '\n' < $D | sed 's/>[[:space:]]*</></g' > $DN
has $DN "<td>Cash</td><td class=\"num\">${Y}6,000</td><td class=\"num\">1</td>" "DASH-04 cash 6,000 x1"
has $DN "<td>KOMOJU</td><td class=\"num\">${Y}4,000</td><td class=\"num\">1</td>" "DASH-04 komoju 4,000 x1"
PC=$(grep -bo '<td>Cash</td>' $DN | head -1 | cut -d: -f1)
PK=$(grep -bo '<td>KOMOJU</td>' $DN | head -1 | cut -d: -f1)
[ -n "$PC" ] && [ -n "$PK" ] && [ "$PC" -lt "$PK" ] \
  && ok "DASH-04 methods sorted by amount (cash first)" || ng "DASH-04 methods sorted by amount (cash first)"

echo "== DASH-05: chart and comparison"
[ "$(grep -o 'dash-chart-bar' $D | wc -l)" = "14" ] && ok "DASH-05 chart has 14 bars" || ng "DASH-05 chart has 14 bars"
has $D "${Y}11,000" "DASH-05 last-14 total is 11,000"
has $D "${Y}2,000" "DASH-05 previous-14 total is 2,000"
has $D "+450.0%" "DASH-05 comparison is +450.0%"

echo "== DASH-06: popular items and categories"
has $D "<td>DASH Item A</td><td class=\"num\">4</td><td class=\"num\">${Y}4,000</td>" "DASH-06 today A 4 units 4,000"
has $D "<td>DASH Item B</td><td class=\"num\">2</td><td class=\"num\">${Y}4,000</td>" "DASH-06 today B 2 units 4,000"
has $D "<td>DASH Item C</td><td class=\"num\">3</td><td class=\"num\">${Y}1,500</td>" "DASH-06 today C 3 units 1,500"
has $D "<td>DASH Cat X</td><td class=\"num\">6</td><td class=\"num\">${Y}8,000</td>" "DASH-06 today cat X 6 units 8,000"
has $D "<td>DASH Cat Y</td><td class=\"num\">3</td><td class=\"num\">${Y}1,500</td>" "DASH-06 today cat Y 3 units 1,500"
has $D "<td>DASH Item A</td><td class=\"num\">7</td><td class=\"num\">${Y}7,000</td>" "DASH-06 7-day A 7 units 7,000"
has $D "<td>DASH Cat X</td><td class=\"num\">9</td><td class=\"num\">${Y}11,000</td>" "DASH-06 7-day cat X 9 units 11,000"

echo "== DASH-07: occupancy"
has $D 'dash-chip-count">3 / 4<' "DASH-07 3 of 4 tables occupied"
has $D "Tables occupied (75%)" "DASH-07 occupancy 75%"
has $D 'dash-chip-count">3</span><span class="dash-chip-label">Active sessions' "DASH-07 3 active sessions"

echo "== DASH-08: recent orders"
[ "$(grep -o ">#[0-9]*</a>" $D | wc -l)" = "9" ] && ok "DASH-08 recent list has 9 rows" || ng "DASH-08 recent list has 9 rows"
P7=$(grep -bo ">#$O7<" $D | head -1 | cut -d: -f1)
P6=$(grep -bo ">#$O6<" $D | head -1 | cut -d: -f1)
[ -n "$P7" ] && [ -n "$P6" ] && [ "$P7" -lt "$P6" ] \
  && ok "DASH-08 newest order (O7) is listed first" || ng "DASH-08 newest order (O7) is listed first"

echo "== DASH-09: alerts"
has $D 'dash-alert-count">2<' "DASH-09 failed print jobs alert counts 2"
has $D "Failed print jobs" "DASH-09 failed print jobs alert present"
has $D 'dash-alert-count">1<' "DASH-09 an alert counts 1"
has $D "Open staff calls" "DASH-09 staff call alert present"
has $D "Sessions open over 3 hours" "DASH-09 long-open alert present"
has $D "DASH-T3-$RUN" "DASH-09 long-open alert names table DASH-T3"
has $D "Yesterday was not closed" "DASH-09 unclosed-yesterday alert present"

echo "== DASH-10: reports gate"
CODE=$(spost $JA /admin/staff /admin/staff/new \
  --data-urlencode "display_name=DASH NoPerm" \
  --data-urlencode "email=dash-noperm-$RUN@example.com" \
  --data-urlencode "password=dash-noperm-pass-123" --data-urlencode "password_confirmation=dash-noperm-pass-123")
[ "$CODE" = "303" ] && ok "DASH-10 no-permission staff created" || ng "DASH-10 no-permission staff created ($CODE)"
staff_login $JN dash-noperm-$RUN@example.com "dash-noperm-pass-123"
CODE=$(curl -s -b $JN -o /tmp/t_dash_noperm.html -w '%{http_code}' $BASE/admin/dashboard)
[ "$CODE" = "403" ] && ok "DASH-10 dashboard is 403 without the reports permission" || ng "DASH-10 dashboard is 403 without reports ($CODE)"
curl -s -b $JN $BASE/admin -o /tmp/t_dash_noperm_home.html
grep -q '/admin/dashboard' /tmp/t_dash_noperm_home.html \
  && ng "DASH-10 no dashboard entry point without reports" || ok "DASH-10 no dashboard entry point without reports"
curl -s -b $JA $BASE/admin -o /tmp/t_dash_admin_home.html
grep -q '/admin/dashboard' /tmp/t_dash_admin_home.html \
  && ok "DASH-10 admin home links the dashboard" || ng "DASH-10 admin home links the dashboard"

echo "== DASH-11: branch isolation"
switch_branch $JA 1
curl -s -b $JA $BASE/admin/dashboard -o /tmp/t_dash_main.html
grep -q 'DASH Item A' /tmp/t_dash_main.html \
  && ng "DASH-11 annex items absent on the Main dashboard" || ok "DASH-11 annex items absent on the Main dashboard"
grep -qF "stat-value\">${Y}9,500<" /tmp/t_dash_main.html \
  && ng "DASH-11 annex gross absent on the Main dashboard" || ok "DASH-11 annex gross absent on the Main dashboard"

echo "== DASH-12: Japanese rendering"
switch_branch $JA $BID
spost $JA /admin/lang /admin/dashboard --data-urlencode "lang=ja" >/dev/null
curl -s -b $JA $BASE/admin/dashboard -o /tmp/t_dash_ja.html
has /tmp/t_dash_ja.html "ダッシュボード" "DASH-12 JA title renders"
has /tmp/t_dash_ja.html "総売上" "DASH-12 JA gross label renders"
spost $JA /admin/lang /admin/dashboard --data-urlencode "lang=en" >/dev/null

echo "== SA-1-07: the dashboard's today figures equal the Day report (DV-1)"
for BR in $BID 1; do
  switch_branch $JA $BR
  curl -s -b $JA $BASE/admin/dashboard | tr -d '\n' > /tmp/t_dash_sa17.html
  curl -s -b $JA $BASE/admin/reports | tr -d '\n' > /tmp/t_rep_sa17.html
  card() { sed -E "s/.*>$2<\/p>[^<]*<p class=\"admin-stat-value\">([^<]*)<.*/\1/" $1 | tr -cd '0-9-'; }
  DG=$(card /tmp/t_dash_sa17.html "Gross sales"); DN=$(card /tmp/t_dash_sa17.html "Net sales")
  RG=$(card /tmp/t_rep_sa17.html "Gross sales"); RN=$(card /tmp/t_rep_sa17.html "Net sales")
  DC=$(grep -oE 'Today: <strong>[^<]*' /tmp/t_dash_sa17.html | head -1 | tr -cd '0-9-')
  if [ -n "$DN" ] && [ "$DG" = "$RG" ] && [ "$DN" = "$RN" ] && [ "$DC" = "$RN" ]; then
    ok "SA-1-07 branch $BR: dashboard gross ¥$DG / net ¥$DN / chart today ¥$DC equal the Day report"
  else ng "SA-1-07 branch $BR (dashboard gross $DG net $DN chart $DC; report gross $RG net $RN)"; fi
done
switch_branch $JA $BID

echo "== SA-6-05: a call from before the day start expires at rollover (DV-6)"
CALL5=$(db1 "SELECT id FROM staff_calls WHERE table_session_id = $S2 AND resolved_at IS NULL ORDER BY id DESC LIMIT 1")
db "UPDATE staff_calls SET created_at = now() - interval '2 days' WHERE id = ${CALL5:-0}" >/dev/null
"$ROOT/scripts/day_rollover.sh" >/tmp/t_dash_rollover.txt 2>&1
curl -s -b $JA $BASE/admin/dashboard -o /tmp/t_dash_sa65.html
NEXP=$(db1 "SELECT count(*) FROM staff_audit_logs WHERE action = 'call.expire' AND target_type = 'staff_call' AND target_id = ${CALL5:-0} AND staff_id IS NULL")
if [ -n "$CALL5" ] && [ "$(db1 "SELECT resolved_at IS NOT NULL FROM staff_calls WHERE id = $CALL5")" = "t" ] \
   && [ "$NEXP" = "1" ] && ! grep -qF "Open staff calls" /tmp/t_dash_sa65.html; then
  ok "SA-6-05 yesterday's call is resolved by the rollover, gone from the dashboard, audited call.expire"
else ng "SA-6-05 call expiry (call $CALL5 audit $NEXP)"; fi

echo "== cleanup: deactivate the suite branch"
switch_branch $JA 1
spost $JA "/admin/branches/$BID/active" "/admin/branches/$BID/edit" --data-urlencode "active=0" >/dev/null
[ "$(db1 "SELECT is_active FROM branches WHERE id = $BID")" = "f" ] \
  && ok "cleanup: suite branch deactivated" || ng "cleanup: suite branch deactivated"

result
