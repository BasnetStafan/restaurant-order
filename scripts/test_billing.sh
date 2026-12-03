#!/bin/bash
# Billing & payments (workbook: docs/WORKBOOK_BILLING.md,
# checks B-01..B-21). KOMOJU is the local stub at the HTTP
# boundary throughout; the real provider stays a manual
# workbook row. Expected failures against the current code
# are the audit baselines: B-02 (M6 freeze), B-10 (M3
# pending reservation), B-15 (M1 capture-after-cancel),
# B-16 (M2 duplicate pendings), B-17 (M8 zero-yen bill),
# B-20 (M3 counter over-collection) — recorded in
# RESTAURANT_TEST_RESULTS.md; never weaken the suite to
# hide them.
#
# This suite owns the app lifecycle (the EC test_payments
# pattern): stub up, app restarted against it, normal
# configuration restored on exit.
BASE=http://127.0.0.1:3200
. "$(dirname "$0")/lib.sh"

RUN=$(date +%Y%m%d-%H%M%S)
STUB=http://127.0.0.1:18098
JA=/tmp/t1_b_admin.txt

fuser -k 18098/tcp 2>/dev/null; sleep 1
python3 "$ROOT/scripts/komoju_stub.py" > /tmp/t1_stub_b.log 2>&1 &
STUB_PID=$!
cleanup() {
  kill $STUB_PID 2>/dev/null
  restart_app >/dev/null 2>&1
}
trap cleanup EXIT
write_stub_config
restart_app "CONFIG_PATH=/tmp/t1_config_stub.toml" || { echo "app did not restart against the stub"; exit 1; }

spost() { # jar url referrer-page [data args...]
  local jar=$1 url=$2 ref=$3; shift 3
  curl -s -b "$jar" "$BASE$ref" -o /tmp/t1_b_spage.html
  local C=$(csrf /tmp/t1_b_spage.html)
  curl -s -b "$jar" -c "$jar" -o /tmp/t1_b_sresp.html -w '%{http_code}' -X POST "$BASE$url" "$@" --data-urlencode "$CTF=$C"
}
cpost() { # jar url referrer-page [data args...]
  local jar=$1 url=$2 ref=$3; shift 3
  curl -s -b "$jar" "$BASE$ref" -o /tmp/t1_b_cpage.html
  local C=$(csrf /tmp/t1_b_cpage.html)
  curl -s -b "$jar" -c "$jar" -o /tmp/t1_b_cresp.html -w '%{http_code}' -X POST "$BASE$url" "$@" --data-urlencode "$CTF=$C"
}
amount_on_page() { sed 's/,//g' "$1" | grep -q "$2"; }
CUR_SID=""; CUR_OID=""; PAYROW=""; PAYKOMOJU=""
new_session() { # label jarfile
  local TOKEN_X=$(create_table $JA "$1")
  curl -s -c $2 -o /dev/null $BASE/t/$TOKEN_X
  local TID=$(db1 "SELECT id FROM dining_tables WHERE label = '$1' ORDER BY id DESC LIMIT 1")
  CUR_SID=$(db1 "SELECT id FROM table_sessions WHERE table_id = $TID ORDER BY id DESC LIMIT 1")
}
add_order() { # jar item qty
  cpost $1 "/item/$2/add" "/item/$2" --data-urlencode "quantity=$3" >/dev/null
  cpost $1 /order /cart >/dev/null
  CUR_OID=$(db1 "SELECT id FROM orders WHERE table_session_id = $CUR_SID ORDER BY id DESC LIMIT 1")
}
stub_payment_id() { # provider session id -> provider payment id
  # The create-session response carries no payment id (true
  # of real KOMOJU too): the payment id is learned from the
  # session GET, exactly where the app itself learns it.
  curl -s "$STUB/api/v1/sessions/$1" | python3 -c 'import json,sys; print(json.load(sys.stdin)["payment"]["id"])' 2>/dev/null
}
phone_pay() { # jar amount("" = full remaining)
  # The form's amount_yen is Option<i64>: an empty string
  # fails extraction and no payment starts. "Full remaining"
  # is signalled by the field's ABSENCE (the handler then
  # uses the remaining balance) — so omit it entirely.
  if [ -n "$2" ]; then
    cpost $1 /bill/pay /bill --data-urlencode "amount_yen=$2" >/dev/null
  else
    cpost $1 /bill/pay /bill >/dev/null
  fi
  PAYROW=$(db1 "SELECT id FROM payments WHERE table_session_id = $CUR_SID AND status = 'pending' ORDER BY id DESC LIMIT 1")
  local KSES=$(db1 "SELECT komoju_session_id FROM payments WHERE id = $PAYROW")
  PAYKOMOJU=$(stub_payment_id "$KSES")
}
capture_return() { # jar
  curl -s -X POST $STUB/__capture/$PAYKOMOJU >/dev/null
  curl -s -b $1 -o /dev/null "$BASE/bill/return?payment=$PAYROW"
}
captured_sum() { db1 "SELECT COALESCE(sum(amount_yen),0) FROM payments WHERE table_session_id = $CUR_SID AND status = 'captured'"; }
receipt_jobs() { db1 "SELECT count(*) FROM print_jobs WHERE table_session_id = $CUR_SID AND kind = 'receipt'"; }
session_status() { db1 "SELECT status FROM table_sessions WHERE id = $CUR_SID"; }
pending_count() { db1 "SELECT count(*) FROM payments WHERE table_session_id = $CUR_SID AND status = 'pending'"; }

echo "== setup"
admin_login $JA
CAT=$(create_category $JA "T1 Billing $RUN" "T1 Billing $RUN")
BA=$(create_item $JA "$CAT" "T1 BillA $RUN" "T1 BillA EN $RUN" 800 10 kitchen)
BB=$(create_item $JA "$CAT" "T1 BillB $RUN" "T1 BillB EN $RUN" 500 10 kitchen)
[ -n "$BA" ] && [ -n "$BB" ] && ok "setup items created" || ng "setup items created"

echo "== B-19: paying before any bill exists is refused"
J=/tmp/t1_b_s0.txt; new_session "T1B0-$RUN" $J
add_order $J $BA 1
cpost $J /bill/pay /bill --data-urlencode "amount_yen=100" >/dev/null
[ "$(db1 "SELECT count(*) FROM payments WHERE table_session_id = $CUR_SID")" = "0" ] \
  && ok "B-19 no payment starts before a bill" || ng "B-19 no payment starts before a bill"
spost $JA "/admin/billing/$CUR_SID/start" "/admin/billing/$CUR_SID" >/dev/null
spost $JA "/admin/billing/$CUR_SID/pay" "/admin/billing/$CUR_SID" \
  --data-urlencode "method=cash" --data-urlencode "tendered_yen=800" >/dev/null

echo "== B-01/B-02/B-03: freeze, post-freeze cancel, unlock"
J=/tmp/t1_b_s1.txt; new_session "T1B1-$RUN" $J
add_order $J $BA 1; O_A=$CUR_OID
add_order $J $BB 1; O_B=$CUR_OID
cpost $J /bill/request /bill >/dev/null
curl -s -b $JA $BASE/admin/billing/$CUR_SID -o /tmp/t1_b_detail.html
if [ "$(session_status)" = "bill_requested" ] && amount_on_page /tmp/t1_b_detail.html 1300; then
  ok "B-01 bill requested; the bill is the sum of served rounds (1300)"
else ng "B-01 bill requested with total 1300 (session $(session_status))"; fi
spost $JA "/admin/orders/$O_B/cancel" "/admin/orders" --data-urlencode "reason=T1 freeze probe" >/dev/null
[ "$(db1 "SELECT status FROM orders WHERE id = $O_B")" = "placed" ] \
  && ok "B-02 cancelling a billed order is refused while frozen" \
  || ng "B-02 cancelling a billed order is refused while frozen [M6]"
spost $JA "/admin/billing/$CUR_SID/unlock" "/admin/billing/$CUR_SID" >/dev/null
spost $JA "/admin/orders/$O_B/cancel" "/admin/orders" --data-urlencode "reason=T1 after unlock" >/dev/null
add_order $J $BB 1
if [ "$(session_status)" = "open" ] && [ "$(db1 "SELECT status FROM orders WHERE id = $O_B")" = "cancelled" ] && [ -n "$CUR_OID" ]; then
  ok "B-03 unlock reopens the session, the cancel lands, the guest can order again"
else ng "B-03 unlock reopens, cancel lands, ordering works"; fi
cpost $J /bill/request /bill >/dev/null
spost $JA "/admin/billing/$CUR_SID/pay" "/admin/billing/$CUR_SID" \
  --data-urlencode "method=cash" --data-urlencode "tendered_yen=1300" >/dev/null
if [ "$(session_status)" = "closed" ] && [ "$(receipt_jobs)" = "1" ]; then
  ok "B-03 re-frozen bill (800 + new 500) settles with one receipt"
else ng "B-03 re-frozen bill settles (session $(session_status), receipts $(receipt_jobs))"; fi

echo "== B-04: counter cash, change, exactly-once close"
J=/tmp/t1_b_s2.txt; new_session "T1B2-$RUN" $J
add_order $J $BA 1; add_order $J $BB 1
spost $JA "/admin/billing/$CUR_SID/start" "/admin/billing/$CUR_SID" >/dev/null
spost $JA "/admin/billing/$CUR_SID/pay" "/admin/billing/$CUR_SID" \
  --data-urlencode "method=cash" --data-urlencode "tendered_yen=2000" >/dev/null
PAY=$(db1 "SELECT amount_yen || '/' || tendered_yen || '/' || change_yen || '/' || status FROM payments WHERE table_session_id = $CUR_SID ORDER BY id DESC LIMIT 1")
if [ "$PAY" = "1300/2000/700/captured" ] && [ "$(session_status)" = "closed" ] && [ "$(receipt_jobs)" = "1" ]; then
  ok "B-04 cash settles 1300 with 700 change, session closed, one receipt"
else ng "B-04 cash settlement (payment $PAY, session $(session_status), receipts $(receipt_jobs))"; fi
spost $JA "/admin/billing/$CUR_SID/pay" "/admin/billing/$CUR_SID" \
  --data-urlencode "method=cash" --data-urlencode "tendered_yen=1300" >/dev/null
[ "$(db1 "SELECT count(*) FROM payments WHERE table_session_id = $CUR_SID")" = "1" ] && [ "$(receipt_jobs)" = "1" ] \
  && ok "B-04 a second settlement records nothing more" || ng "B-04 a second settlement records nothing more"

echo "== B-21: the change is shown on screen"
J=/tmp/t1_b_s2b.txt; new_session "T1B21-$RUN" $J
add_order $J $BA 1; add_order $J $BB 1
spost $JA "/admin/billing/$CUR_SID/start" "/admin/billing/$CUR_SID" >/dev/null
curl -s -b $JA $BASE/admin/billing/$CUR_SID -o /tmp/t1_b_detail21.html
if grep -q "data-change-readout" /tmp/t1_b_detail21.html && grep -q 'data-collect-yen="1300"' /tmp/t1_b_detail21.html; then
  ok "B-21 the payment form carries the live change readout (collect 1300)"
else ng "B-21 the payment form carries the live change readout"; fi
C=$(csrf /tmp/t1_b_detail21.html)
curl -s -b $JA -D /tmp/t1_b_headers21.txt -o /dev/null -X POST "$BASE/admin/billing/$CUR_SID/pay" \
  --data-urlencode "method=cash" --data-urlencode "tendered_yen=2000" --data-urlencode "$CTF=$C"
LOC=$(grep -i "^location:" /tmp/t1_b_headers21.txt)
if echo "$LOC" | grep -q "notice=" && echo "$LOC" | grep -q "Change" && echo "$LOC" | grep -q "700"; then
  ok "B-21 the pay redirect carries the change notice (700)"
else ng "B-21 the pay redirect carries the change notice [$LOC]"; fi
curl -s -b $JA "$BASE$(echo "$LOC" | sed 's/^[Ll]ocation: //' | tr -d '\r')" -o /tmp/t1_b_notice21.html
if grep -q "Change to return:" /tmp/t1_b_notice21.html && grep -q "Tendered" /tmp/t1_b_notice21.html && grep -q "700" /tmp/t1_b_notice21.html && grep -q "<th>Tendered</th>" /tmp/t1_b_notice21.html && grep -q "billing-change" /tmp/t1_b_notice21.html; then
  ok "B-21 the reloaded billing page displays the change to return (notice + payment record + money panel)"
else ng "B-21 the reloaded billing page displays the change to return"; fi
echo "== B-24: tablet money display"
if grep -q "billing-hero-amount" /tmp/t1_b_notice21.html && grep -q "billing-change" /tmp/t1_b_notice21.html && grep -q "billing-change" /tmp/t1_b_detail21.html && grep -q "billing-hero-amount" /tmp/t1_b_detail21.html; then
  ok "B-24 the money panel carries the total and change at hero size, live readout included"
else ng "B-24 the money panel carries the total and change at hero size"; fi

echo "== B-05: counter external card"
J=/tmp/t1_b_s3.txt; new_session "T1B3-$RUN" $J
add_order $J $BA 1; add_order $J $BB 1
spost $JA "/admin/billing/$CUR_SID/start" "/admin/billing/$CUR_SID" >/dev/null
spost $JA "/admin/billing/$CUR_SID/pay" "/admin/billing/$CUR_SID" --data-urlencode "method=card_external" >/dev/null
PAY=$(db1 "SELECT amount_yen || '/' || COALESCE(tendered_yen::text,'NULL') || '/' || COALESCE(change_yen::text,'NULL') || '/' || status FROM payments WHERE table_session_id = $CUR_SID ORDER BY id DESC LIMIT 1")
if [ "$PAY" = "1300/NULL/0/captured" ] || [ "$PAY" = "1300/NULL/NULL/captured" ]; then
  [ "$(session_status)" = "closed" ] && ok "B-05 card settles the full remaining with no tendered/change" || ng "B-05 card settles (session $(session_status))"
else ng "B-05 card settlement (payment $PAY)"; fi

echo "== B-06: tendered below the bill"
J=/tmp/t1_b_s4.txt; new_session "T1B4-$RUN" $J
add_order $J $BA 1; add_order $J $BB 1
spost $JA "/admin/billing/$CUR_SID/start" "/admin/billing/$CUR_SID" >/dev/null
spost $JA "/admin/billing/$CUR_SID/pay" "/admin/billing/$CUR_SID" \
  --data-urlencode "method=cash" --data-urlencode "tendered_yen=1000" >/dev/null
if [ "$(db1 "SELECT count(*) FROM payments WHERE table_session_id = $CUR_SID")" = "0" ] && [ "$(session_status)" = "bill_requested" ]; then
  ok "B-06 short tender refused, nothing recorded, bill still open"
else ng "B-06 short tender refused"; fi
spost $JA "/admin/billing/$CUR_SID/pay" "/admin/billing/$CUR_SID" \
  --data-urlencode "method=cash" --data-urlencode "tendered_yen=1300" >/dev/null
[ "$(session_status)" = "closed" ] && ok "B-06 exact tender then settles" || ng "B-06 exact tender then settles"

echo "== B-07/B-08/B-09: split phone payments, close once, replay"
J=/tmp/t1_b_s5.txt; new_session "T1B5-$RUN" $J
add_order $J $BA 1; add_order $J $BB 1
cpost $J /bill/request /bill >/dev/null
phone_pay $J 500; capture_return $J
curl -s -b $J $BASE/bill -o /tmp/t1_b_billpage.html
if [ "$(session_status)" = "bill_requested" ] && [ "$(captured_sum)" = "500" ] && [ "$(receipt_jobs)" = "0" ] \
   && amount_on_page /tmp/t1_b_billpage.html 500 && amount_on_page /tmp/t1_b_billpage.html 800; then
  ok "B-07 part 1 captured; bill shows 500 paid / 800 remaining; no receipt yet"
else ng "B-07 part 1 (session $(session_status), captured $(captured_sum), receipts $(receipt_jobs))"; fi
phone_pay $J ""; capture_return $J
if [ "$(session_status)" = "closed" ] && [ "$(captured_sum)" = "1300" ] && [ "$(receipt_jobs)" = "1" ]; then
  ok "B-08 part 2 closes the session exactly once, one receipt"
else ng "B-08 part 2 (session $(session_status), captured $(captured_sum), receipts $(receipt_jobs))"; fi
printf '{"id":"%s","status":"captured","total":800,"amount":800,"currency":"JPY","external_order_num":"%s","session_id":"%s"}' \
  "$PAYKOMOJU" "$PAYROW" "$(db1 "SELECT komoju_session_id FROM payments WHERE id = $PAYROW")" > /tmp/t1_b_pay2.json
C1=$(python3 "$ROOT/scripts/komoju_webhook.py" "evt-t1-replay-a-$RUN" /tmp/t1_b_pay2.json)
C2=$(python3 "$ROOT/scripts/komoju_webhook.py" "evt-t1-replay-b-$RUN" /tmp/t1_b_pay2.json)
if [ "$C1" = "200" ] && [ "$C2" = "200" ] && [ "$(captured_sum)" = "1300" ] && [ "$(receipt_jobs)" = "1" ]; then
  ok "B-09 redelivered captures change nothing (one capture effect, one receipt)"
else ng "B-09 replay discipline (codes $C1/$C2, captured $(captured_sum), receipts $(receipt_jobs))"; fi

echo "== B-10: a second full-balance start while one is pending (M3 probe)"
J=/tmp/t1_b_s6.txt; new_session "T1B6-$RUN" $J
add_order $J $BA 1; add_order $J $BB 1
cpost $J /bill/request /bill >/dev/null
phone_pay $J ""
cpost $J /bill/pay /bill >/dev/null
NP=$(pending_count)
[ "$NP" = "1" ] && ok "B-10 the second full-balance start is refused or reuses the pending payment" \
  || ng "B-10 two live pendings for the full balance ($NP) [M3]"

echo "== B-20: a pending phone payment vs the counter (M3 probe)"
J=/tmp/t1_b_s7.txt; new_session "T1B7-$RUN" $J
add_order $J $BA 1; add_order $J $BB 1
cpost $J /bill/request /bill >/dev/null
phone_pay $J 500
spost $JA "/admin/billing/$CUR_SID/pay" "/admin/billing/$CUR_SID" \
  --data-urlencode "method=cash" --data-urlencode "tendered_yen=1300" >/dev/null
CS=$(captured_sum)
[ "$CS" -le 800 ] && ok "B-20 counter cannot collect money a pending phone payment covers" \
  || ng "B-20 counter collected $CS while 500 was pending [M3]"

echo "== B-11..B-13: webhook discipline, mismatch, recovery"
J=/tmp/t1_b_s8.txt; new_session "T1B8-$RUN" $J
add_order $J $BA 1; add_order $J $BB 1
cpost $J /bill/request /bill >/dev/null
phone_pay $J ""
KSES=$(db1 "SELECT komoju_session_id FROM payments WHERE id = $PAYROW")
printf '{"id":"%s","status":"captured","total":1300,"amount":1300,"currency":"JPY","external_order_num":"%s","session_id":"%s"}' \
  "$PAYKOMOJU" "$PAYROW" "$KSES" > /tmp/t1_b_pay.json
CODE=$(python3 "$ROOT/scripts/komoju_webhook.py" "evt-t1-badsig-$RUN" /tmp/t1_b_pay.json bad)
if [ "$CODE" = "400" ] && [ "$(db1 "SELECT status FROM payments WHERE id = $PAYROW")" = "pending" ] \
   && [ "$(db1 "SELECT count(*) FROM webhook_events WHERE event_id = 'evt-t1-badsig-$RUN'")" = "0" ]; then
  ok "B-11 bad signature refused (400), payment untouched, nothing recorded"
else ng "B-11 bad signature refused (got $CODE)"; fi
printf '{"id":"stubpay_unknown","status":"captured","total":100,"amount":100,"currency":"JPY","external_order_num":"999999999","session_id":"stubses_unknown"}' > /tmp/t1_b_pay_unknown.json
CODE=$(python3 "$ROOT/scripts/komoju_webhook.py" "evt-t1-orphan-$RUN" /tmp/t1_b_pay_unknown.json)
[ "$CODE" = "200" ] && ok "B-12 unknown payment acknowledged and ignored (200)" || ng "B-12 unknown payment ack (got $CODE)"
curl -s -X POST $STUB/__capture_mismatch/$PAYKOMOJU >/dev/null
curl -s -b $J -o /dev/null "$BASE/bill/return?payment=$PAYROW"
if [ "$(db1 "SELECT status FROM payments WHERE id = $PAYROW")" = "failed" ] && [ "$(session_status)" = "bill_requested" ] && [ "$(captured_sum)" = "0" ]; then
  ok "B-13 amount mismatch fails the payment, closes nothing"
else ng "B-13 amount mismatch handling"; fi
phone_pay $J ""; capture_return $J
if [ "$(session_status)" = "closed" ] && [ "$(captured_sum)" = "1300" ] && [ "$(receipt_jobs)" = "1" ]; then
  ok "B-13 a fresh payment after a mismatch settles the bill"
else ng "B-13 recovery after mismatch"; fi

echo "== B-14/B-15/B-16: takeout prepay — happy path, M1, M2"
takeout_prepay() { # jar phone -> sets OIDP PROW PSES PKOM
  curl -s -c $1 $BASE/takeout -o /dev/null
  cpost $1 "/takeout/item/$BA/add" "/takeout/item/$BA" --data-urlencode "quantity=1" >/dev/null
  cpost $1 /takeout/checkout /takeout/cart \
    --data-urlencode "name=T1 BillGuest $RUN" --data-urlencode "phone=$2" --data-urlencode "payment_method=komoju" >/dev/null
  OIDP=$(db1 "SELECT id FROM orders WHERE kind = 'takeout' AND customer_phone = '$2' ORDER BY id DESC LIMIT 1")
  # pay_start is the POST (the GET only renders the pay page).
  cpost $1 "/takeout/pay/$OIDP" "/takeout/pay/$OIDP" >/dev/null
  PROW=$(db1 "SELECT id FROM payments WHERE order_id = $OIDP ORDER BY id DESC LIMIT 1")
  PSES=$(db1 "SELECT komoju_session_id FROM payments WHERE id = $PROW")
  PKOM=$(stub_payment_id "$PSES")
}
JT2=/tmp/t1_b_to.txt
takeout_prepay $JT2 09066667777
printf '{"id":"%s","status":"captured","total":800,"amount":800,"currency":"JPY","external_order_num":"%s","session_id":"%s"}' \
  "$PKOM" "$PROW" "$PSES" > /tmp/t1_b_pay4.json
curl -s -X POST $STUB/__capture/$PKOM >/dev/null
python3 "$ROOT/scripts/komoju_webhook.py" "evt-t1-b14-$RUN" /tmp/t1_b_pay4.json >/dev/null
OST=$(db1 "SELECT status FROM orders WHERE id = $OIDP")
NJ=$(db1 "SELECT count(*) FROM print_jobs WHERE order_id = $OIDP")
PST=$(db1 "SELECT status FROM payments WHERE id = $PROW")
if [ "$OST" = "placed" ] && [ "$NJ" -ge 1 ] && [ "$PST" = "captured" ]; then
  ok "B-14 capture flips the prepay order to placed and queues its tickets"
else ng "B-14 prepay happy path (order $OST, payment $PST, jobs $NJ)"; fi

JT3=/tmp/t1_b_to3.txt
takeout_prepay $JT3 09077778888
cpost $JT3 "/takeout/pay/$OIDP" "/takeout/pay/$OIDP" >/dev/null
NP=$(db1 "SELECT count(*) FROM payments WHERE order_id = $OIDP AND status = 'pending'")
[ "$NP" = "1" ] && ok "B-16 a second hosted-payment start reuses the pending payment" \
  || ng "B-16 second start created $NP pending payments for one order [M2]"

JT4=/tmp/t1_b_to4.txt
takeout_prepay $JT4 09088889999
spost $JA "/admin/orders/$OIDP/cancel" "/admin/orders" --data-urlencode "reason=T1 M1 probe" >/dev/null
printf '{"id":"%s","status":"captured","total":800,"amount":800,"currency":"JPY","external_order_num":"%s","session_id":"%s"}' \
  "$PKOM" "$PROW" "$PSES" > /tmp/t1_b_pay3.json
curl -s -X POST $STUB/__capture/$PKOM >/dev/null
python3 "$ROOT/scripts/komoju_webhook.py" "evt-t1-m1-$RUN" /tmp/t1_b_pay3.json >/dev/null
OST=$(db1 "SELECT status FROM orders WHERE id = $OIDP")
PST=$(db1 "SELECT status FROM payments WHERE id = $PROW")
NJ=$(db1 "SELECT count(*) FROM print_jobs WHERE order_id = $OIDP")
if [ "$OST" = "cancelled" ] && [ "$PST" != "captured" ] && [ "$NJ" = "0" ]; then
  ok "B-15 capture after cancel is refused; order stays cancelled; no tickets"
else ng "B-15 capture after cancel (order $OST, payment $PST, jobs $NJ) [M1]"; fi

echo "== B-17: a zero-yen bill (M8 probe; affordance per OPEN-1)"
BZ=$(create_item $JA "$CAT" "T1 BillZero $RUN" "T1 BillZero EN $RUN" 0 10 kitchen)
J=/tmp/t1_b_s9.txt; new_session "T1B9-$RUN" $J
if [ -n "$BZ" ]; then
  add_order $J $BZ 1
  cpost $J /bill/request /bill >/dev/null
  spost $JA "/admin/billing/$CUR_SID/pay" "/admin/billing/$CUR_SID" \
    --data-urlencode "method=cash" --data-urlencode "tendered_yen=0" >/dev/null
  NPAY=$(db1 "SELECT count(*) FROM payments WHERE table_session_id = $CUR_SID")
  if [ "$(session_status)" = "closed" ] && [ "$NPAY" = "0" ]; then
    ok "B-17 zero-yen bill closed explicitly with no payment row"
  else ng "B-17 zero-yen bill can be closed (session $(session_status), payments $NPAY) [M8]"; fi
else
  ng "B-17 a zero-yen item could not be registered for the probe [M8]"
fi

echo "== B-18: pay at the register"
J=/tmp/t1_b_s10.txt; new_session "T1B10-$RUN" $J
add_order $J $BA 1; add_order $J $BB 1
cpost $J /bill/request /bill >/dev/null
cpost $J /bill/pay-at-register /bill >/dev/null
REG=$(db1 "SELECT register_pay_at IS NOT NULL FROM table_sessions WHERE id = $CUR_SID")
curl -s -b $JA $BASE/admin/billing/$CUR_SID -o /tmp/t1_b_detail10.html
spost $JA "/admin/billing/$CUR_SID/pay" "/admin/billing/$CUR_SID" \
  --data-urlencode "method=cash" --data-urlencode "tendered_yen=1300" >/dev/null
if [ "$REG" = "t" ] && [ "$(session_status)" = "closed" ] && [ "$(receipt_jobs)" = "1" ]; then
  ok "B-18 register intent recorded; counter settlement closes with one receipt"
else ng "B-18 pay at register (intent $REG, session $(session_status), receipts $(receipt_jobs))"; fi

echo "== B-22: reprint the receipt from the billing page"
curl -s -b $JA $BASE/admin/billing/$CUR_SID -o /tmp/t1_b_detail22.html
if grep -q "Reprint receipt" /tmp/t1_b_detail22.html; then
  ok "B-22 the closed billing page offers Reprint receipt"
else ng "B-22 the closed billing page offers Reprint receipt"; fi
spost $JA "/admin/billing/$CUR_SID/reprint-receipt" "/admin/billing/$CUR_SID" >/dev/null
if [ "$(receipt_jobs)" = "2" ] && [ "$(db1 "SELECT kind FROM print_jobs WHERE table_session_id = $CUR_SID ORDER BY id DESC LIMIT 1")" = "receipt" ]; then
  ok "B-22 Reprint receipt queues a second receipt-kind job for the session"
else ng "B-22 Reprint receipt queues a receipt job (receipts: $(receipt_jobs))"; fi

echo "== B-23: a stale dine-in pending payment expires and frees the bill"
J=/tmp/t1_b_s11.txt; new_session "T1B11-$RUN" $J
add_order $J $BA 1; add_order $J $BB 1
cpost $J /bill/request /bill >/dev/null
phone_pay $J 500
db1 "UPDATE payments SET created_at = now() - interval '31 minutes' WHERE id = $PAYROW" >/dev/null
restart_app "CONFIG_PATH=/tmp/t1_config_stub.toml" >/dev/null 2>&1
wait_db "SELECT status FROM payments WHERE id = $PAYROW" failed 25 >/dev/null
PST=$(db1 "SELECT status FROM payments WHERE id = $PAYROW")
spost $JA "/admin/billing/$CUR_SID/pay" "/admin/billing/$CUR_SID" \
  --data-urlencode "method=cash" --data-urlencode "tendered_yen=1300" >/dev/null
if [ "$PST" = "failed" ] && [ "$(captured_sum)" = "1300" ] && [ "$(session_status)" = "closed" ]; then
  ok "B-23 stale pending failed by the sweeper; the counter settles the full bill"
else ng "B-23 stale pending expiry (payment $PST, captured $(captured_sum), session $(session_status))"; fi


echo "== B-24: the billing floor tiles are the default view; the list is one toggle away"
curl -s -b $JA $BASE/admin/billing -o /tmp/t1_b_tiles.html
grep -q 'billing-view-toggle' /tmp/t1_b_tiles.html && ok "B-24 billing shows the view toggle" || ng "B-24 billing shows the view toggle"
grep -q 'billing-tiles' /tmp/t1_b_tiles.html && ok "B-24 tiles are the default billing view" || ng "B-24 tiles are the default billing view"
grep -q 'tile-bill' /tmp/t1_b_tiles.html && ok "B-24 a bill-requested tile renders" || ng "B-24 a bill-requested tile renders"
curl -s -b $JA "$BASE/admin/billing?view=list" -o /tmp/t1_b_list.html
grep -q 'sp-billing' /tmp/t1_b_list.html && ok "B-24 the list view still renders" || ng "B-24 the list view still renders"
grep -q 'billing-tiles' /tmp/t1_b_list.html && ng "B-24 the list view carries no tiles" || ok "B-24 the list view carries no tiles"
curl -s -b $JA -H "HX-Request: true" "$BASE/admin/billing?view=tiles" -o /tmp/t1_b_tiles_frag.html
grep -q 'billing-tiles' /tmp/t1_b_tiles_frag.html && ok "B-24 the tiles fragment swaps in" || ng "B-24 the tiles fragment swaps in"

echo "== B-25: the floor tile order saves and drives the tile sequence"
IDS=$(db1 "SELECT string_agg(id::text, ',' ORDER BY floor_order, label, id) FROM dining_tables WHERE branch_id = 1 AND is_active")
REV=$(echo "$IDS" | awk -F, '{for(i=NF;i>=1;i--) printf "%s%s", $i, (i>1?",":"")}')
CODE=$(spost $JA "/admin/billing/tiles/reorder" "/admin/billing" --data-urlencode "order=$REV")
FIRST=$(db1 "SELECT id FROM dining_tables WHERE branch_id = 1 AND is_active ORDER BY floor_order, label, id LIMIT 1")
LASTID=$(echo "$IDS" | awk -F, '{print $NF}')
{ [ "$CODE" = "200" ] && [ "$FIRST" = "$LASTID" ]; } \
  && ok "B-25 a reversed tile order saves and the floor reads it back" \
  || ng "B-25 tile reorder (code $CODE, first $FIRST want $LASTID)"
CODE=$(spost $JA "/admin/billing/tiles/reorder" "/admin/billing" --data-urlencode "order=$IDS")
[ "$CODE" = "200" ] && ok "B-25 the original order restores" || ng "B-25 restore order (code $CODE)"
CODE=$(spost $JA "/admin/billing/tiles/reorder" "/admin/billing" --data-urlencode "order=999999")
{ [ "$CODE" = "400" ] || [ "$CODE" = "422" ]; } && ok "B-25 an unknown table in the order is refused" || ng "B-25 unknown table refused (code $CODE)"
grep -q '<html' /tmp/t1_b_tiles_frag.html && ng "B-24 the tiles fragment is a fragment" || ok "B-24 the tiles fragment is a fragment"

result
[ "$FAIL" = "0" ]
