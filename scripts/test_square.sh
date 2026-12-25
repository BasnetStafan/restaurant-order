#!/bin/bash
# Square Terminal payments (workbook:
# docs/workbooks/WORKBOOK_SQUARE_PAYMENTS.md, checks
# SQ-01..SQ-11). Runs against a local stub Square
# (scripts/square_stub.py): no Square account, no network.
# The suite restarts the app twice: once with the stub
# configuration, once clean at the end.
BASE=http://127.0.0.1:3200
STUB=http://127.0.0.1:8931
. "$(dirname "$0")/lib.sh"

RUN=$(date +%Y%m%d-%H%M%S)
JA=/tmp/t1_sq_admin.txt

spost() { # jar url referrer-page [data args...]
  local jar=$1 url=$2 ref=$3; shift 3
  curl -s -b "$jar" "$BASE$ref" -o /tmp/t1_sq_spage.html
  local C=$(csrf /tmp/t1_sq_spage.html)
  curl -s -b "$jar" -c "$jar" -o /tmp/t1_sq_sresp.html -w '%{http_code}' -X POST "$BASE$url" "$@" --data-urlencode "$CTF=$C"
}
cpost() { # jar url referrer-page [data args...]
  local jar=$1 url=$2 ref=$3; shift 3
  curl -s -b "$jar" "$BASE$ref" -o /tmp/t1_sq_cpage.html
  local C=$(csrf /tmp/t1_sq_cpage.html)
  curl -s -b "$jar" -c "$jar" -o /tmp/t1_sq_cresp.html -w '%{http_code}' -X POST "$BASE$url" "$@" --data-urlencode "$CTF=$C"
}
CUR_SID=""
new_session() { # label jarfile
  local TOKEN_X=$(create_table $JA "$1")
  curl -s -c $2 -o /dev/null $BASE/t/$TOKEN_X
  local TID=$(db1 "SELECT id FROM dining_tables WHERE label = '$1' ORDER BY id DESC LIMIT 1")
  CUR_SID=$(db1 "SELECT id FROM table_sessions WHERE table_id = $TID ORDER BY id DESC LIMIT 1")
}
add_order() { # jar item qty
  cpost $1 "/item/$2/add" "/item/$2" --data-urlencode "quantity=$3" >/dev/null
  cpost $1 /order /cart >/dev/null
}
request_bill() { cpost $1 /bill/request /bill >/dev/null; }
session_status() { db1 "SELECT status FROM table_sessions WHERE id = $CUR_SID"; }
sq_payment() { db1 "SELECT id FROM payments WHERE table_session_id = $CUR_SID AND method = 'square' ORDER BY id DESC LIMIT 1"; }
sq_field() { db1 "SELECT $1 FROM payments WHERE id = $2"; }
start_square() { # amount ("" = whole balance)
  spost $JA "/admin/billing/$CUR_SID/square" "/admin/billing/$CUR_SID" --data-urlencode "amount_yen=$1" >/dev/null
}
stub() { curl -s -X POST "$STUB/_control/$1" >/dev/null; }

echo "== setup"
restart_app > /tmp/t1_sq_restart_pre.log 2>&1
admin_login $JA
CAT=$(create_category $JA "SQ Cat $RUN" "SQ Cat $RUN")
IA=$(create_item $JA "$CAT" "SQ ItemA $RUN" "SQ ItemA $RUN" 800 10 kitchen)
IB=$(create_item $JA "$CAT" "SQ ItemB $RUN" "SQ ItemB $RUN" 500 10 kitchen)
[ -n "$IA" ] && [ -n "$IB" ] && ok "setup items created" || ng "setup items created"

echo "== SQ-01: unconfigured, the bill page offers no Square"
J=/tmp/t1_sq_s1.txt; new_session "SQ1-$RUN" $J
add_order $J $IA 1; request_bill $J
curl -s -b $JA $BASE/admin/billing/$CUR_SID -o /tmp/t1_sq_bill1.html
if ! grep -q "/square" /tmp/t1_sq_bill1.html && grep -q "counter-payment-form" /tmp/t1_sq_bill1.html; then
  ok "SQ-01 no Square form while unconfigured; pay panel normal"
else ng "SQ-01 unconfigured bill page"; fi

echo "== stub up, app restarted against it"
pkill -f "square_stub" 2>/dev/null; sleep 1
nohup python3 "$(dirname "$0")/square_stub.py" stub-sig-key 8931 "sq$RUN" > /tmp/t1_sq_stub.log 2>&1 &
sleep 1
curl -s $STUB/_control/state | grep -q checkouts && ok "stub answering" || ng "stub answering"
curl -s -X POST $STUB/_control/webhook_url -H 'Content-Type: application/json' \
  -d '{"url": "http://127.0.0.1:3200/square/webhook"}' >/dev/null
restart_app SQUARE_ACCESS_TOKEN=stub-token SQUARE_LOCATION_ID=stub-loc \
  SQUARE_DEVICE_ID=stub-dev SQUARE_API_BASE=http://127.0.0.1:8931 \
  SQUARE_WEBHOOK_SIGNATURE_KEY=stub-sig-key \
  SQUARE_WEBHOOK_URL=http://127.0.0.1:3200/square/webhook > /tmp/t1_sq_restart.log 2>&1
curl -s -o /dev/null -w '%{http_code}' http://127.0.0.1:3200/healthz | grep -q 200 \
  && ok "app healthy against the stub" || ng "app healthy against the stub"
admin_login $JA

echo "== SQ-02: happy path, settled by the signed webhook"
start_square ""
PID=$(sq_payment); CHK=$(sq_field square_checkout_id $PID)
curl -s -b $JA $BASE/admin/billing/$CUR_SID -o /tmp/t1_sq_bill2.html
if [ "$(sq_field status $PID)" = "pending" ] && [ -n "$CHK" ] && grep -q "square-waiting" /tmp/t1_sq_bill2.html; then
  ok "SQ-02a payment pending, checkout attached, waiting panel shown"
else ng "SQ-02a start (status $(sq_field status $PID), checkout $CHK)"; fi
stub "complete/$CHK"
if [ "$(sq_field status $PID)" = "captured" ] && [ "$(sq_field square_payment_id $PID)" = "sq$RUN-pay-${CHK##*-}" ] \
   && [ "$(session_status)" = "closed" ] \
   && [ "$(db1 "SELECT count(*) FROM print_jobs WHERE table_session_id = $CUR_SID AND kind = 'receipt'")" -ge 1 ]; then
  ok "SQ-02b webhook settled the payment, closed the session, queued the receipt"
else ng "SQ-02b settle (status $(sq_field status $PID), session $(session_status))"; fi
SQ02_SID=$CUR_SID; SQ02_PID=$PID

echo "== SQ-03: a lost webhook heals through the status poll"
J=/tmp/t1_sq_s3.txt; new_session "SQ3-$RUN" $J
add_order $J $IB 1; request_bill $J
start_square ""
PID=$(sq_payment); CHK=$(sq_field square_checkout_id $PID)
stub "complete/$CHK?webhook=0"
curl -s -b $JA -o /dev/null "$BASE/admin/billing/$CUR_SID/square/status"
if [ "$(sq_field status $PID)" = "captured" ] && [ "$(session_status)" = "closed" ]; then
  ok "SQ-03 poll re-read the checkout and settled"
else ng "SQ-03 poll healing (status $(sq_field status $PID))"; fi

echo "== SQ-04: a forged webhook settles nothing"
J=/tmp/t1_sq_s4.txt; new_session "SQ4-$RUN" $J
add_order $J $IA 1; request_bill $J
start_square ""
PID=$(sq_payment); CHK=$(sq_field square_checkout_id $PID)
CODE=$(curl -s -o /dev/null -w '%{http_code}' -X POST $BASE/square/webhook \
  -H 'Content-Type: application/json' -H 'x-square-hmacsha256-signature: forged' \
  -d "{\"type\": \"terminal.checkout.updated\", \"event_id\": \"evt-forged\", \"data\": {\"object\": {\"checkout\": {\"id\": \"$CHK\"}}}}")
if [ "$CODE" = "403" ] && [ "$(sq_field status $PID)" = "pending" ]; then
  ok "SQ-04 forged signature refused (403), payment untouched"
else ng "SQ-04 forged webhook (code $CODE, status $(sq_field status $PID))"; fi
stub "complete/$CHK"
[ "$(sq_field status $PID)" = "captured" ] && ok "SQ-04b the genuine webhook still settles" || ng "SQ-04b genuine settle"

echo "== SQ-05: a replayed event settles once"
J=/tmp/t1_sq_s5.txt; new_session "SQ5-$RUN" $J
add_order $J $IB 1; request_bill $J
start_square ""
PID=$(sq_payment); CHK=$(sq_field square_checkout_id $PID)
stub "complete/$CHK?webhook=0"
stub "replay/$CHK"
stub "replay/$CHK"
if [ "$(sq_field status $PID)" = "captured" ] \
   && [ "$(db1 "SELECT count(*) FROM payments WHERE table_session_id = $CUR_SID AND status = 'captured'")" = "1" ] \
   && [ "$(db1 "SELECT COALESCE(SUM(amount_yen),0) FROM payments WHERE table_session_id = $CUR_SID AND status = 'captured'")" = "500" ]; then
  ok "SQ-05 replay deduped; captured exactly once (500)"
else ng "SQ-05 replay (status $(sq_field status $PID))"; fi

echo "== SQ-06: a wrong amount alerts and settles nothing"
J=/tmp/t1_sq_s6.txt; new_session "SQ6-$RUN" $J
add_order $J $IA 1; request_bill $J
start_square ""
PID=$(sq_payment); CHK=$(sq_field square_checkout_id $PID)
stub "amount/$CHK/900"
stub "complete/$CHK"
if [ "$(sq_field status $PID)" = "pending" ] \
   && [ "$(db1 "SELECT count(*) FROM payment_alerts WHERE payment_id = $PID AND reason = 'amount_mismatch'")" = "1" ] \
   && [ "$(session_status)" = "bill_requested" ]; then
  ok "SQ-06 amount mismatch raised an alert; nothing settled"
else ng "SQ-06 wrong amount (status $(sq_field status $PID))"; fi
spost $JA "/admin/billing/$CUR_SID/square/$PID/cancel" "/admin/billing/$CUR_SID" >/dev/null
[ "$(sq_field status $PID)" = "cancelled" ] && ok "SQ-06b the alerted payment can still be cancelled" || ng "SQ-06b cancel after alert"

echo "== SQ-07: staff cancel returns the pay panel"
J=/tmp/t1_sq_s7.txt; new_session "SQ7-$RUN" $J
add_order $J $IB 1; request_bill $J
start_square ""
PID=$(sq_payment); CHK=$(sq_field square_checkout_id $PID)
spost $JA "/admin/billing/$CUR_SID/square/$PID/cancel" "/admin/billing/$CUR_SID" >/dev/null
curl -s -b $JA $BASE/admin/billing/$CUR_SID -o /tmp/t1_sq_bill7.html
STUBSTATE=$(curl -s $STUB/_control/state)
if [ "$(sq_field status $PID)" = "cancelled" ] && grep -q "counter-payment-form" /tmp/t1_sq_bill7.html \
   && echo "$STUBSTATE" | grep -q '"status": "CANCELED"'; then
  ok "SQ-07 cancel reached the terminal; pay panel back"
else ng "SQ-07 cancel (status $(sq_field status $PID))"; fi

echo "== SQ-08: a second start cannot promise the same yen"
J=/tmp/t1_sq_s8.txt; new_session "SQ8-$RUN" $J
add_order $J $IA 1; request_bill $J
start_square ""
start_square ""
if [ "$(db1 "SELECT count(*) FROM payments WHERE table_session_id = $CUR_SID AND method = 'square' AND status = 'pending'")" = "1" ]; then
  ok "SQ-08 exactly one pending Square payment after two starts"
else ng "SQ-08 double start"; fi
PID=$(sq_payment)
spost $JA "/admin/billing/$CUR_SID/square/$PID/cancel" "/admin/billing/$CUR_SID" >/dev/null

echo "== SQ-09: part Square, part cash"
J=/tmp/t1_sq_s9.txt; new_session "SQ9-$RUN" $J
add_order $J $IA 1; add_order $J $IB 1; request_bill $J
start_square "800"
PID=$(sq_payment); CHK=$(sq_field square_checkout_id $PID)
stub "complete/$CHK"
MID=$(session_status)
spost $JA "/admin/billing/$CUR_SID/pay" "/admin/billing/$CUR_SID" \
  --data-urlencode "method=cash" --data-urlencode "tendered_yen=500" >/dev/null
if [ "$MID" = "bill_requested" ] && [ "$(session_status)" = "closed" ]; then
  ok "SQ-09 square part settled, cash closed the bill"
else ng "SQ-09 split payment (mid $MID, end $(session_status))"; fi
SQ09_SID=$CUR_SID; SQ09_PID=$PID

echo "== SQ-10: a Square refund goes back through Square"
OI=$(db1 "SELECT oi.id FROM order_items oi JOIN orders o ON o.id = oi.order_id WHERE o.table_session_id = $SQ02_SID ORDER BY oi.id LIMIT 1")
spost $JA "/admin/billing/$SQ02_SID/refund" "/admin/billing/$SQ02_SID" \
  --data-urlencode "payment_id=$SQ02_PID" --data-urlencode "reason=suite refund" \
  --data-urlencode "qty_$OI=1" >/dev/null
RID=$(db1 "SELECT id FROM refunds WHERE payment_id = $SQ02_PID ORDER BY id DESC LIMIT 1")
RSTATUS=$(db1 "SELECT provider_status FROM refunds WHERE id = $RID")
RSQ=$(db1 "SELECT square_refund_id FROM refunds WHERE id = $RID")
STUBSTATE=$(curl -s $STUB/_control/state)
if [ "$RSTATUS" = "PENDING" ] && [ -n "$RSQ" ] && echo "$STUBSTATE" | grep -q '"amount": 800'; then
  ok "SQ-10 refund accepted by Square and recorded with its refund id"
else ng "SQ-10 refund (status $RSTATUS, square id $RSQ)"; fi

echo "== SQ-11: a refused Square refund records nothing"
stub "refund_mode/reject"
OI=$(db1 "SELECT oi.id FROM order_items oi JOIN orders o ON o.id = oi.order_id WHERE o.table_session_id = $SQ09_SID ORDER BY oi.id LIMIT 1")
BEFORE=$(db1 "SELECT count(*) FROM refunds WHERE payment_id = $SQ09_PID")
spost $JA "/admin/billing/$SQ09_SID/refund" "/admin/billing/$SQ09_SID" \
  --data-urlencode "payment_id=$SQ09_PID" --data-urlencode "reason=suite refund reject" \
  --data-urlencode "qty_$OI=1" >/dev/null
AFTER=$(db1 "SELECT count(*) FROM refunds WHERE payment_id = $SQ09_PID")
AUDIT=$(db1 "SELECT count(*) FROM staff_audit_logs WHERE action = 'refund.square_failed'")
stub "refund_mode/ok"
if [ "$BEFORE" = "$AFTER" ] && [ "$AUDIT" -ge 1 ]; then
  ok "SQ-11 refused refund left no refund row; the attempt is audited"
else ng "SQ-11 refused refund (rows $BEFORE -> $AFTER, audit $AUDIT)"; fi

echo "== cleanup"
restart_app > /tmp/t1_sq_restart_clean.log 2>&1
for SID in $(db "SELECT s.id FROM table_sessions s JOIN dining_tables t ON t.id = s.table_id WHERE t.label LIKE 'SQ%-$RUN'"); do
  db "DELETE FROM print_jobs WHERE table_session_id = $SID OR order_id IN (SELECT id FROM orders WHERE table_session_id = $SID)" >/dev/null
  db "DELETE FROM refund_items WHERE refund_id IN (SELECT id FROM refunds WHERE table_session_id = $SID)" >/dev/null
  db "DELETE FROM refunds WHERE table_session_id = $SID" >/dev/null
  db "DELETE FROM payment_alerts WHERE payment_id IN (SELECT id FROM payments WHERE table_session_id = $SID)" >/dev/null
  db "DELETE FROM payments WHERE table_session_id = $SID" >/dev/null
  db "DELETE FROM order_items WHERE order_id IN (SELECT id FROM orders WHERE table_session_id = $SID)" >/dev/null
  db "DELETE FROM orders WHERE table_session_id = $SID" >/dev/null
  db "DELETE FROM table_sessions WHERE id = $SID" >/dev/null
done
db "DELETE FROM dining_tables WHERE label LIKE 'SQ%-$RUN'" >/dev/null
db "DELETE FROM menu_items WHERE id IN ($IA, $IB)" >/dev/null
db "DELETE FROM menu_categories WHERE id = $CAT" >/dev/null
pkill -f "square_stub" 2>/dev/null
result
