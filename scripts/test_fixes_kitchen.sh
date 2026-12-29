#!/bin/bash
# Kitchen and floor fixes of 2026-12-29 (WORKBOOK_CAMPAIGN_FIXES,
# section 4). What only a screen can show (the double tap itself,
# KITCHEN-B6, B7, B8, L-B3, TAKEOUT-B13) is proven in a browser; the
# kitchen slip's lines (KS-QTY) in unit tests and test_printing.sh.
BASE=http://127.0.0.1:3200
. "$(dirname "$0")/lib.sh"

RUN=$(date +%Y%m%d-%H%M%S)
W=/tmp/t1_fxk
JA=${W}_admin.txt; JK=${W}_kitchen.txt; JS=${W}_service.txt; JO=${W}_other.txt; JG=${W}_guest.txt
FIXPW=$(printf "KiFix%s" "Pass-2026x")

get() { curl -s -b "$1" "$BASE$2" -o ${W}_page.html; } # jar path
shows() { grep -qF -- "$1" ${W}_page.html; }
answers() { grep -qF -- "$1" ${W}_resp.html; }
post() { # hx|plain jar url page [data args...] -> code; the answer is in _resp.html
  local how=$1 jar=$2 url=$3 ref=$4; shift 4
  local h=(); [ "$how" = "hx" ] && h=(-H 'HX-Request: true')
  curl -s -b "$jar" "$BASE$ref" -o ${W}_form.html
  curl -s -b "$jar" -c "$jar" -o ${W}_resp.html -w '%{http_code}' "${h[@]}" -X POST "$BASE$url" "$@" \
    --data-urlencode "$CTF=$(csrf ${W}_form.html)"
}
step() { # jar order from to ret
  post hx "$1" "/admin/orders/$2/advance" "/admin" --data-urlencode "from=$3" --data-urlencode "to=$4" --data-urlencode "ret=$5" >/dev/null
}
account() { # name role branch jar -> logged in
  curl -s -b $JA $BASE/admin/staff/new -o ${W}_form.html
  curl -s -b $JA -c $JA -o /dev/null -X POST $BASE/admin/staff --data-urlencode "home_branch_id=$3" \
    --data-urlencode "display_name=$1" --data-urlencode "email=$1-$RUN@example.com" --data-urlencode "$PWF=$FIXPW" \
    --data-urlencode "role=$2" --data-urlencode "$CTF=$(csrf ${W}_form.html)"
  [ -n "$4" ] && staff_login "$4" "$1-$RUN@example.com" "$FIXPW"
}
status_of() { db1 "SELECT status FROM orders WHERE id = $1"; }
steps_of() { db1 "SELECT count(*) FROM order_status_events WHERE order_id = $1 AND from_status IS NOT NULL"; }
dish() { # order target name name_en
  db "INSERT INTO order_items (order_id, name, name_en, unit_price_yen, quantity, tax_rate, line_total_yen, printer_target)
      VALUES ($1, '$3', $4, 500, 1, 10, 500, '$2')" >/dev/null
}
dinein() { # status target age -> order id
  local id=$(db1 "INSERT INTO orders (kind, table_session_id, status, total_yen, branch_id, created_at)
    VALUES ('dine_in', $SID, '$1', 500, $SUITE_BID, now() - interval '$3') RETURNING id")
  dish "$id" "$2" "焼きそば $RUN" "'Fried noodles $RUN'"; echo "$id"
}
NUM=0
takeout() { # status target -> sets TKO
  NUM=$((NUM + 1))
  TKO=$(db1 "INSERT INTO orders (kind, status, total_yen, branch_id, pickup_number, customer_name, customer_phone, payment_method)
    VALUES ('takeout', '$1', 1000, $SUITE_BID, 'FXK$NUM-${RUN#*-}', 'Fixk', '0900000000$NUM', 'pickup') RETURNING id")
  dish "$TKO" "$2" "弁当 $RUN" "'Lunch box $RUN'"
}
card_of() { python3 - "$1" "$2" <<'P'
import re, sys
html = open(sys.argv[1], encoding="utf-8").read()
for card in re.split(r'(?=<li class="rail-card)', html)[1:]:
    if f'<span class="rail-id">#{sys.argv[2]}</span>' in card:
        print(card.replace("\n", " "))
P
}

echo "== setup"
admin_login $JA
TOKEN=$(create_table $JA "FXK-$RUN")
curl -s -c $JG -o /dev/null $BASE/t/$TOKEN
SID=$(db1 "SELECT s.id FROM table_sessions s JOIN dining_tables t ON t.id = s.table_id WHERE t.label = 'FXK-$RUN' ORDER BY s.id DESC LIMIT 1")
account fxk-kitchen kitchen $SUITE_BID $JK
account fxk-service service $SUITE_BID $JS
[ -n "$SID" ] && [ -n "$(db1 "SELECT id FROM staff WHERE email = 'fxk-service-$RUN@example.com'")" ] \
  && ok "setup: table, visit, kitchen and service accounts" || ng "setup (visit $SID)"

echo "== One tap, one step"
O=$(dinein placed kitchen "1 minute")
get $JK /admin/kitchen
grep -qF "data-advance=\"$O:placed\"" ${W}_page.html && shows 'name="from" value="placed"' \
  && ok "CF-KITCHEN-B1 the kitchen's button says which order and status it is for" || ng "CF-KITCHEN-B1 button"
step $JK $O placed cooking kitchen; S1=$(status_of $O)
step $JK $O placed cooking kitchen
[ "$S1" = "cooking" ] && [ "$(steps_of $O)" = "1" ] && answers "is already Cooking. Nothing was changed." && ! answers "to Cooking" \
  && ok "CF-KITCHEN-B1b a second post of the same button writes nothing and says the order is already Cooking" \
  || ng "CF-KITCHEN-B1b (first $S1, steps $(steps_of $O))"
O=$(dinein placed kitchen "1 minute")
step $JA $O placed cooking ""; step $JA $O cooking served ""
[ "$(status_of $O)" = "cooking" ] && answers "a moment ago" \
  && ok "CF-KITCHEN-B2 a second step straight after the first is refused: Cooking, not Served" || ng "CF-KITCHEN-B2 (status $(status_of $O))"
sleep 1; step $JA $O cooking served ""
[ "$(status_of $O)" = "served" ] && ok "CF-KITCHEN-B2 a second later the same step is a decision, and works" || ng "CF-KITCHEN-B2 later step (status $(status_of $O))"

echo "== Refused cancel"
O=$(dinein ready kitchen "1 minute")
C1=$(post hx $JK "/admin/orders/$O/cancel" /admin --data-urlencode "reason=x" --data-urlencode "ret=kitchen")
answers "is already Ready, so it was not cancelled" && answers 'class="kds-columns"'; R1=$?
C2=$(post hx $JA "/admin/orders/$O/cancel" /admin --data-urlencode "reason=too late")
tr -d '\n' < ${W}_resp.html | grep -q 'id="board"' && card_of ${W}_resp.html $O | grep -q 'data-refusal>[^<]*is already Ready, so it was not cancelled'; R2=$?
C3=$(post plain $JA "/admin/orders/$O/cancel" /admin --data-urlencode "reason=x")
[ "$C1$C2$C3" = "200200403" ] && [ "$R1$R2" = "00" ] && [ "$(status_of $O)" = "ready" ] \
  && ok "CF-KITCHEN-B3 a cancel that comes too late redraws the kitchen display and the board with the reason" \
  || ng "CF-KITCHEN-B3 (codes $C1 $C2 $C3, kitchen $R1, board $R2, status $(status_of $O))"

echo "== Orders with nothing for the kitchen"
O=$(dinein placed counter "1 minute"); OLD=$(dinein placed counter "3 days"); MIX=$(dinein placed kitchen "1 minute"); dish $MIX counter "コーラ" "'Cola'"
get $JS /admin/service; grep -q "/admin/orders/$O/advance" ${W}_page.html; A1=$?
shows "From the counter"; A2=$?
grep -q "/admin/orders/$OLD/advance" ${W}_page.html && shows "Leftovers from earlier days"; A3=$?
grep -q "/admin/orders/$MIX/advance" ${W}_page.html; A4=$?
get $JK /admin/kitchen; grep -q "/admin/orders/$O/" ${W}_page.html; A5=$?
step $JS $O placed served service; step $JS $OLD placed served service; step $JS $MIX placed served service
[ "$A1$A2$A3$A4$A5" = "00011" ] && [ "$(status_of $O)$(status_of $OLD)$(status_of $MIX)" = "servedservedplaced" ] \
  && ok "CF-KITCHEN-B4 a drinks-only order is on Service from placement (an old one too) and is served there; one with a kitchen line is not" \
  || ng "CF-KITCHEN-B4 (service $A1, chip $A2, old $A3, mixed $A4, kitchen $A5; $(status_of $O) $(status_of $OLD) $(status_of $MIX))"
takeout placed counter
step $JS $TKO placed ready service
[ "$(status_of $TKO)" = "ready" ] && ok "CF-KITCHEN-B4c service marks a drinks-only takeout order ready" || ng "CF-KITCHEN-B4c (status $(status_of $TKO))"

echo "== Pickup payment"
KITTY=$TKO; sleep 1
post hx $JS "/admin/orders/$KITTY/advance" /admin --data-urlencode "from=ready" --data-urlencode "to=picked_up" --data-urlencode "ret=service" \
  --data-urlencode "method=cash" --data-urlencode "tendered_yen=300" >/dev/null
answers 'data-refusal' && answers 'name="tendered_yen" value="300"'; R1=$?
sleep 1
C=$(post hx $JA "/admin/orders/$KITTY/advance" /admin --data-urlencode "from=ready" --data-urlencode "to=picked_up" \
  --data-urlencode "method=cash" --data-urlencode "tendered_yen=12.5")
card_of ${W}_resp.html $KITTY | grep -q 'data-refusal.*is not an amount.*name="tendered_yen" value="12.5"'; R2=$?
[ "$R1$R2$C" = "00200" ] && [ "$(status_of $KITTY)" = "ready" ] \
  && ok "CF-TAKEOUT-B8 a short or unreadable amount is refused at the order, the typed amount kept" \
  || ng "CF-TAKEOUT-B8 (service $R1, board $R2, code $C, status $(status_of $KITTY))"
takeout placed kitchen; UNPAID=$TKO
takeout placed kitchen
db "INSERT INTO payments (order_id, method, status, amount_yen, branch_id) VALUES ($TKO, 'cash', 'captured', 1000, $SUITE_BID)" >/dev/null
get $JA "/admin/orders?kind=takeout"
card_of ${W}_page.html $TKO | grep -q "<dd>Paid</dd>" && card_of ${W}_page.html $UNPAID | grep -q "<dd>Pay at pickup</dd>" \
  && ok "CF-TAKEOUT-B2 a paid takeout order reads Paid, an unpaid one Pay at pickup" || ng "CF-TAKEOUT-B2 payment labels"

echo "== Service: names and times"
db "UPDATE staff SET lang = 'en' WHERE email = 'fxk-service-$RUN@example.com'" >/dev/null
LATE=$(dinein cooking kitchen "3 hours"); dish $LATE kitchen "最後 $RUN" "'Served last'"; FRESH=$(dinein cooking kitchen "1 minute")
step $JS $FRESH cooking served service; step $JS $LATE cooking served service
tr -d '\n' < ${W}_resp.html | grep -o '<ul class="admin-served-list">.*' | grep -o '<li>[^/]*</strong>[^<]*' | head -1 > ${W}_first.txt
HM=$(db1 "SELECT to_char(created_at AT TIME ZONE 'Asia/Tokyo', 'HH24:MI') FROM order_status_events WHERE order_id = $LATE AND to_status = 'served'")
grep -F "Served last" ${W}_first.txt | grep -qF "(served $HM)" && ok "CF-KITCHEN-B10 Just served shows the time of serving, the last served first" || ng "CF-KITCHEN-B10 ($(cat ${W}_first.txt); want $HM)"
answers "Fried noodles $RUN" && ! answers "焼きそば $RUN" \
  && ok "CF-KITCHEN-B11 Service uses English dish names on an English account" || ng "CF-KITCHEN-B11 dish names"

echo "== Presets, tabs and what an action brings back"
db "INSERT INTO orders (kind, table_session_id, status, total_yen, branch_id, created_at)
    SELECT 'dine_in', $SID, CASE WHEN n <= 3 THEN 'ready' ELSE 'served' END, 500, $SUITE_BID, now()
    FROM generate_series(1, 28) n ORDER BY n" >/dev/null
OLDEST=$(db1 "SELECT min(id) FROM orders WHERE branch_id = $SUITE_BID AND status = 'ready' AND created_at > now() - interval '1 minute' AND kind = 'dine_in' AND id > $FRESH")
WANT=$(db1 "SELECT count(*) FROM orders o WHERE o.branch_id = $SUITE_BID AND o.created_at > now() - interval '2 days' AND (o.status = 'ready' OR (o.kind = 'dine_in' AND o.status = 'cooking')
  OR (o.status IN ('placed','cooking') AND NOT EXISTS (SELECT 1 FROM order_items i WHERE i.order_id = o.id AND i.printer_target = 'kitchen')))")
get $JA "/admin/orders?preset=service"
N=$(grep -o 'data-board-tab-button="all"[^>]*>[^<]*' ${W}_page.html | grep -o '([0-9]*)' | tr -d '()')
[ -n "$(card_of ${W}_page.html $OLDEST)" ] && [ "$N" = "$WANT" ] && [ "$(grep -c 'data-status="served"' ${W}_page.html)" = "0" ] \
  && ok "CF-KITCHEN-B5 the Service preset lists the oldest order to serve on page 1 and counts only its own ($N)" \
  || ng "CF-KITCHEN-B5 (count $N want $WANT, oldest $OLDEST listed: $([ -n "$(card_of ${W}_page.html $OLDEST)" ] && echo yes || echo no))"
cp $JA $JO; printf '127.0.0.1\tFALSE\t/admin\tFALSE\t0\tboard_preset\tkitchen\n' >> $JO
get $JO /admin/orders
shows 'data-board-preset="kitchen" aria-pressed="true"' && ! shows 'data-status="served"' \
  && ok "CF-KITCHEN-B5 the preset last chosen on the device is applied by the first render" || ng "CF-KITCHEN-B5 remembered preset"
O=$(dinein placed kitchen "1 minute")
C=$(post hx $JA "/admin/orders/$O/priority" /admin --data-urlencode "priority=urgent" --data-urlencode "f_q=$O" \
  --data-urlencode "f_preset=kitchen" --data-urlencode "f_tab=inflight" --data-urlencode "f_kind=dine_in")
grep -o '<div id="board" hx-get="[^"]*"' ${W}_resp.html > ${W}_poll.txt
R=0; for part in "q=$O" "preset=kitchen" "tab=inflight" "kind=dine_in"; do grep -qF "$part" ${W}_poll.txt || R=1; done
[ "$R" = "0" ] && [ "$(grep -o 'data-board-row' ${W}_resp.html | wc -l)" = "1" ] && answers 'name="f_q"' \
  && ok "CF-KITCHEN-B9 an action brings back the same search, preset, tab and filter" || ng "CF-KITCHEN-B9 ($(cat ${W}_poll.txt))"
post hx $JA "/admin/orders/$O/advance" /admin --data-urlencode "from=cooking" --data-urlencode "to=ready" \
  --data-urlencode "f_page=2" --data-urlencode "f_preset=all" >/dev/null
grep -q 'id="board" hx-get="[^"]*page=2"' ${W}_resp.html && answers "is already Placed" \
  && ok "CF-KITCHEN-B9 a refusal keeps page 2" || ng "CF-KITCHEN-B9 refusal page"

echo "== Kitchen printer warning"
get $JK /admin/kitchen; shows "kds-print-alert"; R0=$?
J=$(db1 "INSERT INTO print_jobs (target, kind, status, branch_id, attempts, last_error) VALUES ('kitchen', 'kitchen', 'failed', $SUITE_BID, 8, 'FXK') RETURNING id")
get $JK /admin/kitchen; shows "1 kitchen slip did not print today"; R1=$?
db "UPDATE print_jobs SET dismissed_at = now() WHERE id = $J" >/dev/null
get $JK /admin/kitchen; shows "did not print today"; R2=$?
[ "$R0$R1$R2" = "101" ] && ok "CF-KDS-PRINT the kitchen display warns while a kitchen slip has not printed" || ng "CF-KDS-PRINT ($R0 $R1 $R2)"

echo "== Who can do this"
NAME2="Suite fxk other $RUN"
post plain $JA /admin/branches /admin/branches/new --data-urlencode "name=$NAME2" --data-urlencode "name_en=$NAME2" \
  --data-urlencode "address=1-1 Suite" --data-urlencode "phone=03-0000-0000" --data-urlencode "display_order=91" >/dev/null
BID2=$(db1 "SELECT id FROM branches WHERE name = '$NAME2'")
account 00fxk-far-cashier cashier "$BID2" ""
account 00fxk-near-cashier cashier "$SUITE_BID" ""
get $JK /admin/billing
shows "00fxk-near-cashier-$RUN@example.com" && ! shows "00fxk-far-cashier-$RUN@example.com" \
  && ok "CF-KITCHEN-B13 the refusal page names accounts of this branch only" || ng "CF-KITCHEN-B13 holders"

echo "== cleanup"
db "UPDATE staff SET is_active = false WHERE email LIKE '%fxk-%-$RUN@example.com'" >/dev/null
db "UPDATE orders SET status = 'cancelled' WHERE branch_id = $SUITE_BID AND status IN ('placed', 'cooking', 'ready')" >/dev/null
post plain $JA "/admin/branches/$BID2/active" "/admin/branches/$BID2/edit" --data-urlencode "active=0" >/dev/null
result
[ "$FAIL" = "0" ]
