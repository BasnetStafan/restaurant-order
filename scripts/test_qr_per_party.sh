#!/bin/bash
# A paid table clears itself and its QR stops; one QR per party
# (workbook: docs/workbooks/WORKBOOK_QR_PER_PARTY.md, QP-01..QP-14
# and PQ-01..PQ-08; QP-11 is in test_square.sh, the printed slip in
# test_printing.sh).
BASE=${BASE:-http://127.0.0.1:3200}
. "$(dirname "$0")/lib.sh"

RUN=$(date +%Y%m%d-%H%M%S)
W=$(mktemp -d /tmp/t1_qp.XXXXXX); trap 'rm -rf "$W"' EXIT
JA=$W/admin.txt; JM=$W/manager.txt

post() { # jar url referrer-page [data args...] -> status; body in $W/resp.html
  local jar=$1 url=$2 ref=$3; shift 3
  curl -s -b "$jar" -c "$jar" "$BASE$ref" -o $W/page.html
  curl -s -b "$jar" -c "$jar" -o $W/resp.html -w '%{http_code}' -X POST "$BASE$url" "$@" \
    --data-urlencode "$CTF=$(csrf $W/page.html)" $(order_confirm "$url" $W/page.html)
}
check() { if eval "$2"; then ok "$1"; else ng "$1${3:+ ($(eval "echo \"$3\""))}"; fi; }
get() { curl -s -b $JA "$BASE$1" -o "$2"; }
tid() { db1 "SELECT id FROM dining_tables WHERE label = '$1' AND branch_id = $SUITE_BID"; }
live() { db1 "SELECT id FROM table_sessions WHERE table_id = $1 AND status <> 'closed'"; }
visits() { db1 "SELECT count(*) FROM table_sessions WHERE table_id = $1"; }
retired() { db1 "SELECT qr_retired_at IS NOT NULL FROM dining_tables WHERE id = $1"; }
scan() { curl -s -b "$2" -c "$2" -o $W/scan.html -w '%{http_code} %{redirect_url}' "$BASE/t/$1" | sed "s#$BASE##"; } # token jar
order() { post "$1" "/item/$2/add" "/item/$2" --data-urlencode "quantity=1" >/dev/null; post "$1" /order /cart >/dev/null; db1 "SELECT max(id) FROM orders WHERE branch_id = $SUITE_BID"; }
status() { db1 "SELECT string_agg(status, ' ' ORDER BY id) FROM orders WHERE table_session_id = $1"; }
start() { post $JA "/admin/billing/$1/start" "/admin/billing/$1" >/dev/null; }
pay() { post $JA "/admin/billing/$1/pay" "/admin/billing/$1" --data-urlencode "method=cash" --data-urlencode "tendered_yen=10000" "${@:2}" >/dev/null; }
new_qr() { # table id -> the new token, from the page the button leads to
  post $JA "/admin/tables/$1/regenerate" /admin/billing >/dev/null; get /admin/tables $W/tables.html
  grep -o '/t/[a-f0-9]\{64\}' $W/tables.html | head -1 | sed 's|/t/||'
}

echo "== setup: tables A and B"
admin_login $JA
CAT=$(create_category $JA "QP $RUN" "QP $RUN")
ITEM=$(create_item $JA "$CAT" "QP Curry $RUN" "QP Curry EN $RUN" 1100 10 kitchen)
ZERO=$(create_item $JA "$CAT" "QP Water $RUN" "QP Water EN $RUN" 0 10 kitchen)
QA=$(create_table $JA "QPA-$RUN"); A=$(tid "QPA-$RUN")
QB=$(create_table $JA "QPB-$RUN"); B=$(tid "QPB-$RUN")
scan $QA $W/a >/dev/null; SA=$(live $A)
O1=$(order $W/a $ITEM); O2=$(order $W/a $ITEM); O3=$(order $W/a $ITEM); O4=$(order $W/a $ITEM)
scan $QB $W/b >/dev/null; SB=$(live $B); OB=$(order $W/b $ITEM)
post $W/a /call-staff /orders --data-urlencode "reason=water" >/dev/null
adv() { post $JA "/admin/orders/$1/advance" /admin/kitchen --data-urlencode "to=$2" --data-urlencode "ret=kitchen" >/dev/null; }
adv $O2 cooking; adv $O3 cooking; adv $O3 ready
post $JA "/admin/orders/$O4/cancel" /admin/orders --data-urlencode "reason=qp" >/dev/null
check "setup: placed, cooking, ready, cancelled, and a call" '[ "$(status $SA)" = "placed cooking ready cancelled" ] && [ "$(db1 "SELECT count(*) FROM staff_calls WHERE table_session_id = $SA AND resolved_at IS NULL")" = 1 ]' '$(status $SA)'
start $SA

echo "== QP-01: a part payment changes nothing"
pay $SA --data-urlencode "amount_yen=1000"
check "QP-01 orders, call and QR unchanged" '[ "$(status $SA)" = "placed cooking ready cancelled" ] && [ "$(retired $A)" = f ] && [ "$(live $A)" = "$SA" ] && [ "$(db1 "SELECT count(*) FROM staff_calls WHERE table_session_id = $SA AND resolved_at IS NULL")" = 1 ]'

echo "== QP-13: deleting the table while its bill is being worked on"
db "UPDATE dining_tables SET is_active = false WHERE id = $A" >/dev/null
db "BEGIN; SELECT 1 FROM table_sessions WHERE id = $SA FOR UPDATE; SELECT pg_sleep(3); COMMIT" >/dev/null & HOLD=$!
sleep 1; T0=$(date +%s); CODE=$(post $JA "/admin/tables/$A/delete" /admin/tables); T1=$(date +%s); wait $HOLD
check "QP-13 refused at once, not waiting for the payment" '[ "$CODE" = 200 ] && [ $((T1 - T0)) -le 1 ] && [ "$(db1 "SELECT deleted_at IS NULL FROM dining_tables WHERE id = $A")" = t ]' '$CODE after $((T1 - T0)) s'
db "UPDATE dining_tables SET is_active = true WHERE id = $A" >/dev/null

echo "== QP-02..QP-05: the rest is paid"
pay $SA
check "QP-02 waiting orders are served, the cancelled one is not" '[ "$(status $SA)" = "served served served cancelled" ] && [ -z "$(live $A)" ]' '$(status $SA)'
EV=$(db1 "SELECT string_agg(from_status || ':' || (staff_id IS NOT NULL), ' ' ORDER BY order_id) FROM order_status_events WHERE to_status = 'served' AND order_id IN ($O1, $O2, $O3, $O4)")
check "QP-02 one served event each, by the cashier" '[ "$EV" = "placed:true cooking:true ready:true" ]' '$EV'
get /admin/kitchen $W/k.html; get /admin/service $W/s.html; get /admin/orders $W/o.html
check "QP-03 gone from Kitchen, Service and the Orders board; the call is resolved" \
  '! grep -q "/admin/orders/\($O1\|$O2\|$O3\)/advance" $W/k.html $W/s.html $W/o.html && ! grep -q "svc-table-label\">[^<]*QPA-$RUN" $W/s.html && grep -q "/admin/orders/$OB/advance" $W/k.html && [ "$(db1 "SELECT count(*) FROM staff_calls WHERE table_session_id = $SA AND resolved_at IS NULL")" = 0 ]'
V0=$(visits $A)
scan $QA $W/new >/dev/null; cp $W/scan.html $W/s1.html; scan $QA $W/a >/dev/null
check "QP-04 the paid QR opens nothing, for a new phone and the paid one (JA)" 'grep -q "このQRコードはお会計が済んだため" $W/s1.html && grep -q "このQRコードはお会計が済んだため" $W/scan.html && [ "$(visits $A)" = "$V0" ]'
post $W/new /lang /menu --data-urlencode "lang=en" >/dev/null; scan $QA $W/new >/dev/null
check "QP-04 the same in English" 'grep -q "The bill for this QR code has been paid" $W/scan.html'
get "/admin/billing?view=tiles" $W/tiles.html; get /admin/tables $W/tables.html
tr -d '\n' < $W/tables.html | grep -o "<tr id=\"table-row-$A\".*" | sed 's/<\/tr>.*//' > $W/row.html
check "QP-05 Billing floor and Tables say a new QR is needed, with a button" \
  'grep -q "/admin/tables/$A/regenerate" $W/tiles.html && ! grep -q "/admin/tables/$B/regenerate" $W/tiles.html && grep -q "New QR needed" $W/tiles.html && grep -q "New QR needed.*Print QR" $W/row.html && ! grep -q "/regenerate\"[^>]*hx-confirm" $W/row.html'
make_register_admin $JA $JM "qp-$RUN" >/dev/null
curl -s -b $JM "$BASE/admin/billing?view=tiles" -o $W/mt.html
check "QP-12 without the tables permission: the mark, no button" 'grep -q "New QR needed" $W/mt.html && ! grep -q "/admin/tables/$A/regenerate" $W/mt.html'

echo "== QP-09: staff can still order for the table"
post $JA /admin/counter-entry/item/$ITEM/add "/admin/counter-entry/item/$ITEM?mode=dine_in&table_id=$A" --data-urlencode "mode=dine_in" --data-urlencode "table_id=$A" --data-urlencode "quantity=1" >/dev/null
post $JA /admin/counter-entry/place "/admin/counter-entry?mode=dine_in&table_id=$A" --data-urlencode "mode=dine_in" --data-urlencode "table_id=$A" >/dev/null
SS=$(live $A); check "QP-09 a counter order opens a visit" '[ -n "$SS" ] && [ "$(status ${SS:-0})" = placed ]' 'visit $SS: $(status ${SS:-0})'
scan $QA $W/new >/dev/null
check "QP-09 the old QR does not join it" '[ "$(db1 "SELECT count(*) FROM table_session_phones WHERE table_session_id = ${SS:-0}")" = 0 ]'
start ${SS:-0}; pay ${SS:-0}

echo "== QP-06, QP-07: the next party"
Q2=$(new_qr $A); R1=$(scan "$Q2" $W/p2); S2=$(live $A)
check "QP-06 the new QR opens a visit; the mark is gone" '[ -n "$Q2" ] && [ "$Q2" != "$QA" ] && [ "$R1" = "303 /menu" ] && [ -n "$S2" ] && [ "$(retired $A)" = f ]' '$R1'
scan $QA $W/a >/dev/null
check "QP-06 the first party's QR stays dead" 'grep -q "このQRコードは無効です" $W/scan.html && [ "$(db1 "SELECT count(*) FROM table_session_phones WHERE table_session_id = ${S2:-0}")" = 1 ]'
curl -s -b $W/a -c $W/a $BASE/menu -o $W/menu.html
R3=$(post $W/a "/item/$ITEM/add" /menu --data-urlencode "quantity=1")
check "QP-06 the first party's phone still sees its paid visit and can add nothing" 'grep -q "お会計が完了しました" $W/menu.html && [ "$(db1 "SELECT count(*) FROM cart_lines WHERE table_session_id IN ($SA, ${S2:-0})")" = 0 ]' '$R3'
order $W/p2 $ITEM >/dev/null; start $S2; pay $S2
check "QP-07 the second party pays: its QR stops, its order is served" '[ "$(retired $A)" = t ] && [ "$(status $S2)" = served ]'
check "QP-08 table B kept its visit, order and QR" '[ "$(live $B)" = "$SB" ] && [ "$(status $SB)" = placed ] && [ "$(retired $B)" = f ]'

echo "== QP-10: a zero-yen bill"
Q3=$(new_qr $A); rm -f $W/p3; scan "$Q3" $W/p3 >/dev/null; S3=$(live $A); order $W/p3 $ZERO >/dev/null; start $S3
post $JA "/admin/billing/$S3/pay" "/admin/billing/$S3" --data-urlencode "method=cash" --data-urlencode "tendered_yen=0" >/dev/null
check "QP-10 closes, serves and stops the QR" '[ "$(status $S3)" = served ] && [ "$(retired $A)" = t ] && [ "$(db1 "SELECT count(*) FROM payments WHERE table_session_id = $S3")" = 0 ]' '$(status $S3)'

echo "== PQ: Print QR in one click"
hx() { post $JA "/admin/tables/$1/regenerate" "$2" -H 'HX-Request: true' -H 'HX-Current-URL: x' "${@:3}"; } # table page [data...]; body in resp.html
jobs() { db1 "SELECT count(*) FROM print_jobs WHERE branch_id = $SUITE_BID AND kind = 'table_qr'"; }
hash() { db1 "SELECT token_hash FROM dining_tables WHERE id = $1"; }
printer() { db "INSERT INTO printer_settings (id, branch_id, kitchen_channel, kitchen_host, kitchen_port, kitchen_format, counter_channel, counter_host, counter_port, counter_format) VALUES ((SELECT max(id) + 1 FROM printer_settings), $SUITE_BID, 'tcp', '', 9100, 'escpos', 'tcp', '$1', 9100, 'escpos') ON CONFLICT (branch_id) DO UPDATE SET counter_channel = 'tcp', counter_host = EXCLUDED.counter_host, counter_port = 9100, counter_format = 'escpos'" >/dev/null; }
create_table $JA "QPC-$RUN" >/dev/null; C=$(tid "QPC-$RUN")
printer 127.0.0.1; AM=$(db1 "SELECT max(id) FROM staff_audit_logs"); N0=$(jobs); H0=$(hash $C)
get /admin/tables $W/tables.html; get "/admin/billing?view=tiles" $W/tiles.html
row() { tr -d '\n' < $W/tables.html | grep -o "<tr id=\"table-row-$1\".*" | sed 's/<\/tr>.*//'; }
check "PQ-01, PQ-04 a free row has the button, on a row with guests it is off; neither asks" '! row $C | grep -q "disabled>Print QR" && row $C | grep -q ">Print QR" && row $B | grep -q "disabled>Print QR" && ! row $B | grep -q "/regenerate\"[^>]*hx-confirm"'
check "PQ-02, PQ-04 Billing: a button on every free tile, none on a table with guests" 'grep -q "/admin/tables/$C/regenerate" $W/tiles.html && grep -q "/admin/tables/$A/regenerate" $W/tiles.html && ! grep -q "/admin/tables/$B/regenerate" $W/tiles.html'
hx $C /admin/tables >/dev/null
check "PQ-01 Tables: a new QR and one slip, with a message naming the table" '[ "$(jobs)" = $((N0 + 1)) ] && [ "$(hash $C)" != "$H0" ] && grep -q "new QR for QPC-$RUN was sent" $W/resp.html && grep -q "table-row-$C" $W/resp.html && ! grep -q data-focus-panel $W/resp.html'
H1=$(hash $C); hx $C /admin/billing --data-urlencode "from=billing" >/dev/null
check "PQ-02 Billing: the same, answered with the floor" '[ "$(jobs)" = $((N0 + 2)) ] && [ "$(hash $C)" != "$H1" ] && grep -q "new QR for QPC-$RUN was sent" $W/resp.html && grep -q "data-tile-grid" $W/resp.html'
AUD=$(db1 "SELECT string_agg(action || ':' || coalesce(detail, ''), ' ' ORDER BY id) FROM staff_audit_logs WHERE id > $AM AND action ~ '^tables?[.]'")
check "PQ-08 the audit log: one row for the QR and one for the slip, each time" '[ "$AUD" = "table.token_regenerate: tables.print_qr:1 to counter table.token_regenerate: tables.print_qr:1 to counter" ]' '$AUD'
HB=$(hash $B); N1=$(jobs)
hx $B /admin/tables >/dev/null; cp $W/resp.html $W/r1.html
hx $B /admin/billing --data-urlencode "from=billing" >/dev/null
check "PQ-05 a post for a table with guests: refused on both pages, their QR kept, no slip" '[ "$(hash $B)" = "$HB" ] && [ "$(jobs)" = "$N1" ] && grep -q "Guests are at QPB-$RUN" $W/r1.html && grep -q "Guests are at QPB-$RUN" $W/resp.html'
printer ""; H2=$(hash $C); curl -s -b $JA $BASE/admin/billing -o $W/page.html
curl -s -b $JA -c $JA -D $W/head.txt -o /dev/null -X POST "$BASE/admin/tables/$C/regenerate" -H 'HX-Request: true' --data-urlencode "from=billing" --data-urlencode "$CTF=$(csrf $W/page.html)"
get "/admin/tables?unprinted=1" $W/tables.html
check "PQ-06 no printer: the QR is made and Tables shows it with the reason; no slip" 'grep -qi "^hx-redirect: /admin/tables?unprinted=1" $W/head.txt && [ "$(hash $C)" != "$H2" ] && [ "$(jobs)" = "$N1" ] && grep -q "could not be sent to the receipt printer" $W/tables.html && grep -q "table-qr-panel" $W/tables.html'
H3=$(hash $C); curl -s -b $JM $BASE/admin/billing -o $W/page.html
R7=$(curl -s -b $JM -o /dev/null -w '%{http_code}' -X POST "$BASE/admin/tables/$C/regenerate" --data-urlencode "$CTF=$(csrf $W/page.html)")
check "PQ-07 without the tables permission a direct post is refused" '[ "$R7" = 403 ] && [ "$(hash $C)" = "$H3" ]' '$R7'
db "DELETE FROM print_jobs WHERE branch_id = $SUITE_BID AND kind = 'table_qr'" >/dev/null

echo "== QP-14: the money"
M=$(db1 "SELECT concat_ws(' ', (SELECT sum(amount_yen) FROM payments WHERE table_session_id = $SA AND status = 'captured'), (SELECT sum(total_yen) FROM orders WHERE table_session_id = $SA AND status = 'served'), (SELECT count(DISTINCT sales_at) FROM orders WHERE table_session_id = $SA AND status = 'served'))")
check "QP-14 paid equals the bill, dated once" '[ "$M" = "3300 3300 1" ]' '$M'

result
