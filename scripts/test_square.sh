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
spostL() { # as spost, then loads the page it redirects to (the refusal notice)
  local jar=$1 url=$2 ref=$3; shift 3
  curl -s -b "$jar" "$BASE$ref" -o /tmp/t1_sq_spage.html
  local C=$(csrf /tmp/t1_sq_spage.html)
  local LOC=$(curl -s -b "$jar" -c "$jar" -o /dev/null -w '%{redirect_url}' -X POST "$BASE$url" "$@" --data-urlencode "$CTF=$C")
  if [ -n "$LOC" ]; then curl -s -b "$jar" "$LOC" -o /tmp/t1_sq_sresp.html; else : > /tmp/t1_sq_sresp.html; fi
}
cpost() { # jar url referrer-page [data args...]
  local jar=$1 url=$2 ref=$3; shift 3
  curl -s -b "$jar" "$BASE$ref" -o /tmp/t1_sq_cpage.html
  local C=$(csrf /tmp/t1_sq_cpage.html)
  curl -s -b "$jar" -c "$jar" -o /tmp/t1_sq_cresp.html -w '%{http_code}' -X POST "$BASE$url" "$@" --data-urlencode "$CTF=$C" $(order_confirm "$url" /tmp/t1_sq_cpage.html)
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
[ "$(db1 "SELECT count(*) FILTER (WHERE o.status IN ('placed','cooking','ready')) || ' ' || count(*) FILTER (WHERE o.status = 'served') || ' ' || bool_and(t.qr_retired_at IS NOT NULL) FROM orders o JOIN table_sessions s ON s.id = o.table_session_id JOIN dining_tables t ON t.id = s.table_id WHERE s.id = $CUR_SID")" = "0 1 true" ] \
  && ok "QP-11 a Square payment that completes the bill serves its order and stops the table's QR" || ng "QP-11 Square close"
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

# --- Phase 5 (WORKBOOK_SQUARE_SAFETY) ---
CHECK_FLOOR=$(db1 "SELECT COALESCE(max(id), 0) FROM register_closings")
TODAY_B=$(db1 "SELECT ((now() AT TIME ZONE 'Asia/Tokyo') - COALESCE((SELECT business_day_start FROM shop_profile WHERE branch_id = $SUITE_BID), '00:00'::time)::interval)::date")
CLOSES_BEFORE=$(db1 "SELECT count(*) FROM register_closings WHERE branch_id = $SUITE_BID AND business_date = '$TODAY_B' AND kind = 'close'")
alerts_of() { db1 "SELECT count(*) FROM payment_alerts WHERE payment_id = $1 AND reason = '$2' AND status = 'open'"; }
wait_for() { # sql expected seconds
  local i=0
  while [ $i -lt $3 ]; do [ "$(db1 "$1")" = "$2" ] && return 0; sleep 2; i=$((i + 2)); done
  return 1
}

echo "== SQ-12 (SQS-01/02): counter payment respects a pending checkout"
J=/tmp/t1_sq_s12.txt; new_session "SQ12-$RUN" $J
add_order $J $IA 1; add_order $J $IB 1; request_bill $J
start_square ""
PID=$(sq_payment)
spost $JA "/admin/billing/$CUR_SID/pay" "/admin/billing/$CUR_SID" \
  --data-urlencode "method=cash" --data-urlencode "tendered_yen=1300" >/dev/null
CASH=$(db1 "SELECT count(*) FROM payments WHERE table_session_id = $CUR_SID AND method = 'cash'")
if [ "$CASH" = "0" ] && [ "$(session_status)" = "bill_requested" ]; then
  ok "SQS-01 cash for the whole bill is refused while ¥1,300 is pending on the terminal"
else ng "SQS-01 pending guard (cash rows $CASH, session $(session_status))"; fi
spost $JA "/admin/billing/$CUR_SID/square/$PID/cancel" "/admin/billing/$CUR_SID" >/dev/null
start_square "800"
PID=$(sq_payment); CHK=$(sq_field square_checkout_id $PID)
spost $JA "/admin/billing/$CUR_SID/pay" "/admin/billing/$CUR_SID" \
  --data-urlencode "method=cash" --data-urlencode "tendered_yen=500" --data-urlencode "amount_yen=500" >/dev/null
MID=$(session_status)
stub "complete/$CHK"
if [ "$(db1 "SELECT count(*) FROM payments WHERE table_session_id = $CUR_SID AND method = 'cash' AND amount_yen = 500")" = "1" ] \
   && [ "$MID" = "bill_requested" ] && [ "$(session_status)" = "closed" ]; then
  ok "SQS-02 ¥500 cash beside an ¥800 pending checkout is taken; the checkout then closes the bill"
else ng "SQS-02 split with pending (mid $MID, end $(session_status))"; fi

echo "== SQ-13 (SQS-03): a capture on a bill already settled raises one alert"
J=/tmp/t1_sq_s13.txt; new_session "SQ13-$RUN" $J
add_order $J $IB 1; request_bill $J
start_square ""
PID=$(sq_payment); CHK=$(sq_field square_checkout_id $PID)
db "UPDATE table_sessions SET status = 'closed' WHERE id = $CUR_SID" >/dev/null
stub "complete/$CHK"
stub "replay/$CHK"
if [ "$(sq_field status $PID)" = "captured" ] && [ "$(alerts_of $PID capture_on_closed_bill)" = "1" ]; then
  ok "SQS-03 the capture is recorded and exactly one capture_on_closed_bill alert is open"
else ng "SQS-03 closed-bill capture (status $(sq_field status $PID), alerts $(alerts_of $PID capture_on_closed_bill))"; fi
curl -s -b $JA $BASE/admin/billing/$CUR_SID -o /tmp/t1_sq_bill13.html
curl -s -b $JA $BASE/admin/dashboard -o /tmp/t1_sq_dash13.html
grep -q 'class="admin-section pay-alerts"' /tmp/t1_sq_bill13.html && grep -q "#$PID " /tmp/t1_sq_bill13.html \
   && grep -q 'Square payments to check' /tmp/t1_sq_dash13.html \
  && ok "SQS-19 the bill page lists the open alert; the dashboard counts it" \
  || ng "SQS-19 alert visibility"
SQ13_SID=$CUR_SID
AID=$(db1 "SELECT id FROM payment_alerts WHERE payment_id = $PID AND reason = 'capture_on_closed_bill' AND status = 'open'")
grep -q "/alerts/$AID/resolve" /tmp/t1_sq_bill13.html || ng "SQS-19b no Mark-as-checked form for alert $AID"
spost $JA "/admin/billing/$SQ13_SID/alerts/$AID/resolve" "/admin/billing/$SQ13_SID" >/dev/null
curl -s -b $JA $BASE/admin/billing/$SQ13_SID -o /tmp/t1_sq_bill13b.html
if [ "$(db1 "SELECT status || ':' || (resolved_by IS NOT NULL) || ':' || (resolved_at IS NOT NULL) FROM payment_alerts WHERE id = $AID")" = "resolved:true:true" ] \
   && [ "$(db1 "SELECT count(*) FROM staff_audit_logs WHERE action = 'payment_alert.resolve' AND detail LIKE 'payment alert #$AID %'")" = "1" ] \
   && ! grep -q 'class="admin-section pay-alerts"' /tmp/t1_sq_bill13b.html; then
  ok "SQS-19b a register admin marks the alert checked: kept with who and when, audited, gone from the bill"
else ng "SQS-19b resolve ($(db1 "SELECT status FROM payment_alerts WHERE id = $AID"))"; fi

echo "== SQ-14 (SQS-18): a repeated mismatch keeps one alert"
J=/tmp/t1_sq_s14.txt; new_session "SQ14-$RUN" $J
add_order $J $IA 1; request_bill $J
start_square ""
PID=$(sq_payment); CHK=$(sq_field square_checkout_id $PID)
stub "amount/$CHK/950"
stub "complete/$CHK?webhook=0"
curl -s -b $JA -o /dev/null "$BASE/admin/billing/$CUR_SID/square/status"
curl -s -b $JA -o /dev/null "$BASE/admin/billing/$CUR_SID/square/status"
curl -s -b $JA -o /dev/null "$BASE/admin/billing/$CUR_SID/square/status"
[ "$(alerts_of $PID amount_mismatch)" = "1" ] && [ "$(sq_field status $PID)" = "pending" ] \
  && ok "SQS-18 three polls of a mismatched checkout leave exactly one open alert" \
  || ng "SQS-18 dedupe ($(alerts_of $PID amount_mismatch) alerts)"
SQ14_SID=$CUR_SID; SQ14_PID=$PID

echo "== SQ-15 (SQS-11): Z-close refused while a checkout is pending"
# Safety: the close is attempted only while its blocker is in
# place, so a regression can never close branch 1's real day.
if [ "$(sq_field status $SQ14_PID)" = "pending" ]; then
  spostL $JA "/admin/register/closing/close" "/admin/register/closing" \
    --data-urlencode "business_date=$TODAY_B" --data-urlencode "counted_total=0" \
    --data-urlencode "open_bills_checked=1" >/dev/null
fi
CLOSES=$(db1 "SELECT count(*) FROM register_closings WHERE branch_id = $SUITE_BID AND business_date = '$TODAY_B' AND kind = 'close'")
if [ "$CLOSES" = "$CLOSES_BEFORE" ] && grep -q "payment #$SQ14_PID" /tmp/t1_sq_sresp.html; then
  ok "SQS-11 the close is refused and names the pending Square payment"
else ng "SQS-11 close with pending (closes $CLOSES_BEFORE -> $CLOSES)"; fi
spost $JA "/admin/billing/$SQ14_SID/square/$SQ14_PID/cancel" "/admin/billing/$SQ14_SID" >/dev/null

echo "== SQ-16 (SQS-04): two identical partial returns are two Square refunds"
J=/tmp/t1_sq_s16.txt; new_session "SQ16-$RUN" $J
add_order $J $IA 3; request_bill $J
start_square ""
PID=$(sq_payment); CHK=$(sq_field square_checkout_id $PID)
stub "complete/$CHK"
OI=$(db1 "SELECT oi.id FROM order_items oi JOIN orders o ON o.id = oi.order_id WHERE o.table_session_id = $CUR_SID ORDER BY oi.id LIMIT 1")
for n in 1 2; do
  spost $JA "/admin/billing/$CUR_SID/refund" "/admin/billing/$CUR_SID" \
    --data-urlencode "payment_id=$PID" --data-urlencode "reason=SQS-04 $n" --data-urlencode "qty_$OI=1" >/dev/null
done
NREF=$(db1 "SELECT count(*) FROM refunds WHERE payment_id = $PID")
NSQ=$(db1 "SELECT count(DISTINCT square_refund_id) FROM refunds WHERE payment_id = $PID")
NKEYS=$(curl -s $STUB/_control/state | python3 -c "import sys,json; d=json.load(sys.stdin); print(len({r['idempotency_key'] for r in d['refunds'].values() if r['payment_id']=='$(sq_field square_payment_id $PID)'}))")
STUBN=$(curl -s $STUB/_control/state | python3 -c "import sys,json; d=json.load(sys.stdin); print(len([r for r in d['refunds'].values() if r['payment_id']=='$(sq_field square_payment_id $PID)']))")
if [ "$NREF" = "2" ] && [ "$NSQ" = "2" ] && [ "$NKEYS" = "2" ] && [ "$STUBN" = "2" ]; then
  ok "SQS-04 two returns of one unit: two refund rows, two keys, two refunds at Square"
else ng "SQS-04 repeat return (rows $NREF, square ids $NSQ, keys $NKEYS, stub $STUBN)"; fi
SQ16_SID=$CUR_SID; SQ16_PID=$PID; SQ16_OI=$OI

echo "== SQ-17 (SQS-07/08): refund status follow-up"
R1=$(db1 "SELECT square_refund_id FROM refunds WHERE payment_id = $SQ16_PID ORDER BY id LIMIT 1")
R2=$(db1 "SELECT square_refund_id FROM refunds WHERE payment_id = $SQ16_PID ORDER BY id DESC LIMIT 1")
stub "refund_status/$R1/COMPLETED"
stub "refund_status/$R2/FAILED"
reqstatus() { db1 "SELECT square_status FROM square_refund_requests WHERE square_refund_id = '$1'"; }
if [ "$(reqstatus $R1)" = "COMPLETED" ]; then
  ok "SQS-07 a refund.updated webhook moves the refund to COMPLETED"
else ng "SQS-07 refund COMPLETED ($(reqstatus $R1))"; fi
curl -s -b $JA $BASE/admin/billing/$SQ16_SID -o /tmp/t1_sq_bill17.html
if [ "$(reqstatus $R2)" = "FAILED" ] && [ "$(alerts_of $SQ16_PID refund_failed)" = "1" ] \
   && grep -q 'not completed by Square' /tmp/t1_sq_bill17.html; then
  ok "SQS-08 a FAILED refund is recorded, raises one refund_failed alert, and is tagged on the bill"
else ng "SQS-08 refund FAILED ($(reqstatus $R2), alerts $(alerts_of $SQ16_PID refund_failed))"; fi
[ "$(db1 "SELECT count(*) FROM refunds WHERE payment_id = $SQ16_PID")" = "2" ] \
  && ok "SQS-07 the ledger rows were never rewritten (still 2, append-only)" || ng "SQS-07 ledger rows changed"

echo "== SQ-18 (SQS-06/12): an unanswered refund stays SENDING, blocks Z, then settles"
# The sweep runs every 30 s from the app's start and settles what hangs:
# start right after one, so the checks below all fall before the next.
APP_AGE=$(ps -o etimes= -p "$(fuser "${BASE##*:}/tcp" 2>/dev/null | awk '{print $1}')" | tr -d ' ')
sleep $(((32 - ${APP_AGE:-2} % 30) % 30))
stub "refund_mode/hang"
T0=$(date +%s)
spostL $JA "/admin/billing/$SQ16_SID/refund" "/admin/billing/$SQ16_SID" \
  --data-urlencode "payment_id=$SQ16_PID" --data-urlencode "reason=SQS-06" --data-urlencode "qty_$SQ16_OI=1" >/dev/null
T1=$(date +%s)
stub "refund_mode/ok"
RS=$(db1 "SELECT id FROM square_refund_requests WHERE payment_id = $SQ16_PID AND reason = 'SQS-06'")
ST=$(db1 "SELECT status FROM square_refund_requests WHERE id = ${RS:-0}")
LEDGER=$(db1 "SELECT count(*) FROM refunds WHERE payment_id = $SQ16_PID")
if [ -n "$RS" ] && [ "$ST" = "SENDING" ] && [ "$LEDGER" = "2" ] && [ $((T1 - T0)) -le 13 ] && grep -q 'being confirmed with Square' /tmp/t1_sq_sresp.html; then
  ok "SQS-06 the request returned in $((T1 - T0)) s; the request is recorded as SENDING, nothing in the ledger yet, staff are told"
else ng "SQS-06 hang (request $RS, status $ST, ledger $LEDGER, took $((T1 - T0)) s)"; fi
curl -s -b $JA $BASE/admin/billing/$SQ16_SID -o /tmp/t1_sq_bill18.html
spost $JA "/admin/billing/$SQ16_SID/refund" "/admin/billing/$SQ16_SID" \
  --data-urlencode "payment_id=$SQ16_PID" --data-urlencode "reason=SQS-06b over" --data-urlencode "qty_$SQ16_OI=1" >/dev/null
[ "$(db1 "SELECT count(*) FROM square_refund_requests WHERE payment_id = $SQ16_PID AND reason = 'SQS-06b over'")" = "0" ] \
   && grep -q 'being confirmed with Square' /tmp/t1_sq_bill18.html \
  && ok "SQS-06b the held unit cannot be returned again while Square answers; the bill shows it as being confirmed" \
  || ng "SQS-06b reservation"
if [ "$ST" = "SENDING" ]; then
  spostL $JA "/admin/register/closing/close" "/admin/register/closing" \
    --data-urlencode "business_date=$TODAY_B" --data-urlencode "counted_total=0" \
    --data-urlencode "open_bills_checked=1" >/dev/null
fi
CLOSES=$(db1 "SELECT count(*) FROM register_closings WHERE branch_id = $SUITE_BID AND business_date = '$TODAY_B' AND kind = 'close'")
[ "$CLOSES" = "$CLOSES_BEFORE" ] && grep -q 'still being confirmed' /tmp/t1_sq_sresp.html \
  && ok "SQS-12 the close is refused while a Square refund is SENDING" \
  || ng "SQS-12 close with SENDING (closes $CLOSES_BEFORE -> $CLOSES)"
if wait_for "SELECT status FROM square_refund_requests WHERE id = ${RS:-0}" ACCEPTED 45 \
   && [ "$(db1 "SELECT count(*) FROM refunds r JOIN square_refund_requests q ON q.refund_id = r.id WHERE q.id = $RS AND r.square_refund_id = q.square_refund_id")" = "1" ]; then
  ok "SQS-06 the sweep re-sent the same key; the ledger row is written once, with Square's refund id"
else ng "SQS-06 sweep ($(db1 "SELECT status FROM square_refund_requests WHERE id = ${RS:-0}"))"; fi
STUBN=$(curl -s $STUB/_control/state | python3 -c "import sys,json; d=json.load(sys.stdin); print(len([r for r in d['refunds'].values() if r['payment_id']=='$(sq_field square_payment_id $SQ16_PID)']))")
[ "$STUBN" = "3" ] && ok "SQS-06 the retry made no second refund at Square (3 in all)" || ng "SQS-06 stub refunds $STUBN"

echo "== SQ-19 (SQS-09/10): void with Square money"
spostL $JA "/admin/billing/$SQ09_SID/void" "/admin/billing/$SQ09_SID" --data-urlencode "reason=SQS-09" >/dev/null
if [ -z "$(db1 "SELECT voided_at FROM table_sessions WHERE id = $SQ09_SID")" ] \
   && [ "$(db1 "SELECT count(*) FROM refunds WHERE table_session_id = $SQ09_SID AND kind = 'void'")" = "0" ] \
   && grep -q 'not fully refunded' /tmp/t1_sq_sresp.html; then
  ok "SQS-09 a bill with an unrefunded Square payment cannot be voided"
else ng "SQS-09 void refused"; fi
spost $JA "/admin/billing/$SQ02_SID/void" "/admin/billing/$SQ02_SID" --data-urlencode "reason=SQS-10" >/dev/null
[ -n "$(db1 "SELECT voided_at FROM table_sessions WHERE id = $SQ02_SID")" ] \
  && ok "SQS-10 a bill whose Square payment is fully refunded can be voided" \
  || ng "SQS-10 void after full refund"

echo "== SQ-20 (SQS-15/16): checkout create refused, and unanswered"
J=/tmp/t1_sq_s20.txt; new_session "SQ20-$RUN" $J
add_order $J $IB 1; request_bill $J
stub "checkout_mode/refuse"
start_square ""
PID=$(sq_payment)
[ "$(sq_field status $PID)" = "failed" ] && ok "SQS-15 a refused create marks the payment failed" || ng "SQS-15 refused create ($(sq_field status $PID))"
stub "checkout_mode/hang"
T0=$(date +%s); start_square ""; T1=$(date +%s)
stub "checkout_mode/ok"
PID=$(sq_payment)
if [ "$(sq_field status $PID)" = "pending" ] && [ -z "$(sq_field square_checkout_id $PID)" ] && [ $((T1 - T0)) -le 13 ]; then
  ok "SQS-16 an unanswered create leaves a pending row with no checkout id (returned in $((T1 - T0)) s)"
else ng "SQS-16 hang create (status $(sq_field status $PID), checkout '$(sq_field square_checkout_id $PID)')"; fi
N1=$(curl -s $STUB/_control/state | python3 -c "import sys,json; print(len(json.load(sys.stdin)['checkouts']))")
curl -s -b $JA -o /dev/null "$BASE/admin/billing/$CUR_SID/square/status"
N2=$(curl -s $STUB/_control/state | python3 -c "import sys,json; print(len(json.load(sys.stdin)['checkouts']))")
CHK=$(sq_field square_checkout_id $PID)
stub "complete/$CHK"
if [ -n "$CHK" ] && [ "$N1" = "$N2" ] && [ "$(sq_field status $PID)" = "captured" ] && [ "$(session_status)" = "closed" ]; then
  ok "SQS-16 the poll re-sent the same create, attached the checkout, and its completion closed the bill"
else ng "SQS-16 attach (checkout '$CHK', status $(sq_field status $PID))"; fi

echo "== SQ-22 (SQS-21): the checkout is made but its id cannot be saved"
J=/tmp/t1_sq_s22.txt; new_session "SQ22-$RUN" $J
add_order $J $IB 1; request_bill $J
# The save is made to fail for this one bill only.
sqs21_off() { db "DROP TRIGGER IF EXISTS sqs21_block ON payments; DROP FUNCTION IF EXISTS sqs21_block();" >/dev/null 2>&1; }
trap sqs21_off EXIT
db "CREATE OR REPLACE FUNCTION sqs21_block() RETURNS trigger LANGUAGE plpgsql AS 'BEGIN RAISE EXCEPTION ''sqs21''; END'; CREATE TRIGGER sqs21_block BEFORE UPDATE OF square_checkout_id ON payments FOR EACH ROW WHEN (NEW.table_session_id = $CUR_SID) EXECUTE FUNCTION sqs21_block();" >/dev/null
start_square ""
PID=$(sq_payment); ST=$(sq_field status $PID)
curl -s -b $JA $BASE/admin/billing/$CUR_SID -o /tmp/t1_sq_bill22.html
start_square ""
NROWS=$(db1 "SELECT count(*) FROM payments WHERE table_session_id = $CUR_SID")
if [ "$ST" = "pending" ] && [ -z "$(sq_field square_checkout_id $PID)" ] && grep -q "square-waiting" /tmp/t1_sq_bill22.html && [ "$NROWS" = "1" ]; then
  ok "SQS-21 the payment stays pending with the waiting panel; a second start is refused"
else ng "SQS-21 unsaved checkout id (status $ST, payment rows $NROWS)"; fi
sqs21_off
curl -s -b $JA -o /dev/null "$BASE/admin/billing/$CUR_SID/square/status"
CHK=$(sq_field square_checkout_id $PID)
[ -n "$CHK" ] && stub "complete/$CHK"
if [ -n "$CHK" ] && [ "$(sq_field status $PID)" = "captured" ] && [ "$(session_status)" = "closed" ] \
   && [ "$(db1 "SELECT count(*) FROM payments WHERE table_session_id = $CUR_SID AND status = 'captured'")" = "1" ]; then
  ok "SQS-21 the next poll attached the checkout; its completion settled the bill once"
else ng "SQS-21 recovery (checkout '$CHK', status $(sq_field status $PID))"; fi

echo "== SQ-21 (SQS-13): Square in the day's figures"
spost $JA "/admin/register/closing/check" "/admin/register/closing" \
  --data-urlencode "business_date=$TODAY_B" --data-urlencode "counted_total=0" >/dev/null
SQSALES=$(db1 "SELECT square_sales_yen FROM register_closings WHERE branch_id = $SUITE_BID AND business_date = '$TODAY_B' AND kind = 'check' ORDER BY id DESC LIMIT 1")
LIVE=$(db1 "SELECT COALESCE(SUM(amount_yen),0) FROM payments WHERE branch_id = $SUITE_BID AND method = 'square' AND status = 'captured' AND ((updated_at AT TIME ZONE 'Asia/Tokyo') - COALESCE((SELECT business_day_start FROM shop_profile WHERE branch_id = $SUITE_BID), '00:00'::time)::interval)::date = '$TODAY_B'")
curl -s -b $JA "$BASE/admin/register/closing" -o /tmp/t1_sq_closing.html
if [ -n "$SQSALES" ] && [ "$SQSALES" = "$LIVE" ] && [ "$SQSALES" -gt 0 ] && grep -q 'Card (Square) sales' /tmp/t1_sq_closing.html; then
  ok "SQS-13 the X check records Square sales ($SQSALES, equal to today's captures) and the closing page shows the row"
else ng "SQS-13 Square in X (check $SQSALES, live $LIVE)"; fi
CLOSES=$(db1 "SELECT count(*) FROM register_closings WHERE branch_id = $SUITE_BID AND business_date = '$TODAY_B' AND kind = 'close'")
[ "$CLOSES" = "$CLOSES_BEFORE" ] && ok "safety: no Z-close was recorded for branch 1 by this suite" || ng "safety: a Z-close row appeared ($CLOSES_BEFORE -> $CLOSES)"

echo "== cleanup"
restart_app > /tmp/t1_sq_restart_clean.log 2>&1
for SID in $(db "SELECT s.id FROM table_sessions s JOIN dining_tables t ON t.id = s.table_id WHERE t.label LIKE 'SQ%-$RUN'"); do
  db "DELETE FROM print_jobs WHERE table_session_id = $SID OR order_id IN (SELECT id FROM orders WHERE table_session_id = $SID)" >/dev/null
  db "DELETE FROM square_refund_requests WHERE table_session_id = $SID" >/dev/null
  db "DELETE FROM refund_items WHERE refund_id IN (SELECT id FROM refunds WHERE table_session_id = $SID)" >/dev/null
  db "DELETE FROM refunds WHERE table_session_id = $SID" >/dev/null
  db "DELETE FROM payment_alerts WHERE payment_id IN (SELECT id FROM payments WHERE table_session_id = $SID)" >/dev/null
  db "DELETE FROM payments WHERE table_session_id = $SID" >/dev/null
  db "DELETE FROM order_items WHERE order_id IN (SELECT id FROM orders WHERE table_session_id = $SID)" >/dev/null
  db "DELETE FROM orders WHERE table_session_id = $SID" >/dev/null
  db "DELETE FROM table_sessions WHERE id = $SID" >/dev/null
done
db "DELETE FROM dining_tables WHERE label LIKE 'SQ%-$RUN'" >/dev/null
db "DELETE FROM register_closings WHERE id > $CHECK_FLOOR AND branch_id = $SUITE_BID AND kind = 'check'" >/dev/null
db "DELETE FROM menu_items WHERE id IN ($IA, $IB)" >/dev/null
db "DELETE FROM menu_categories WHERE id = $CAT" >/dev/null
pkill -f "square_stub" 2>/dev/null
result
