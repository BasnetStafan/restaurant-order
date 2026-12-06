#!/bin/bash
# Billing & payments (workbook: docs/WORKBOOK_BILLING.md,
# checks B-01..B-25; docs/workbooks/WORKBOOK_SPEC_ALIGNMENT.md
# Phase 1, SA-18-01..09). Every payment is taken at the
# register by staff (spec M7); there is no online payment.
# A check marked [DV-nn] is an expected failure against the
# current code, tracked in the spec's deviation list; never
# weaken the suite to hide it.
BASE=http://127.0.0.1:3200
. "$(dirname "$0")/lib.sh"

RUN=$(date +%Y%m%d-%H%M%S)
JA=/tmp/t1_b_admin.txt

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
CUR_SID=""; CUR_OID=""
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
captured_sum() { db1 "SELECT COALESCE(sum(amount_yen),0) FROM payments WHERE table_session_id = $CUR_SID AND status = 'captured'"; }
receipt_jobs() { db1 "SELECT count(*) FROM print_jobs WHERE table_session_id = $CUR_SID AND kind = 'receipt'"; }
session_status() { db1 "SELECT status FROM table_sessions WHERE id = $CUR_SID"; }
drawer_kick() { # 1 when the session's receipt job carries the drawer kick (cash among the payments)
  db1 "SELECT count(*) FROM payments WHERE table_session_id = $CUR_SID AND status = 'captured' AND method = 'cash'"
}

echo "== setup"
admin_login $JA
CAT=$(create_category $JA "T1 Billing $RUN" "T1 Billing $RUN")
BA=$(create_item $JA "$CAT" "T1 BillA $RUN" "T1 BillA EN $RUN" 800 10 kitchen)
BB=$(create_item $JA "$CAT" "T1 BillB $RUN" "T1 BillB EN $RUN" 500 10 kitchen)
[ -n "$BA" ] && [ -n "$BB" ] && ok "setup items created" || ng "setup items created"

echo "== SA-18-02: the phone payment endpoints are gone"
J=/tmp/t1_b_s0.txt; new_session "T1B0-$RUN" $J
add_order $J $BA 1
cpost $J /bill/request /bill >/dev/null
CODE=$(cpost $J /bill/pay /bill --data-urlencode "amount_yen=100")
CODE2=$(curl -s -b $J -o /dev/null -w '%{http_code}' "$BASE/bill/return?payment=1")
if [ "$CODE" = "404" ] && [ "$CODE2" = "404" ] && [ "$(db1 "SELECT count(*) FROM payments WHERE table_session_id = $CUR_SID")" = "0" ]; then
  ok "SA-18-02 POST /bill/pay and GET /bill/return answer 404; no payment row"
else ng "SA-18-02 phone payment endpoints (pay $CODE, return $CODE2)"; fi
echo "== SA-18-01: the bill page offers only paying at the register"
curl -s -b $J $BASE/bill -o /tmp/t1_b_billpage0.html
if grep -q 'action="/bill/pay-at-register"' /tmp/t1_b_billpage0.html && ! grep -q 'action="/bill/pay"' /tmp/t1_b_billpage0.html \
   && ! grep -q 'name="amount_yen"' /tmp/t1_b_billpage0.html; then
  ok "SA-18-01 the bill page shows Pay at register and no pay-by-phone control"
else ng "SA-18-01 the bill page shows only Pay at register"; fi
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

echo "== SA-18-07: split at the counter, cash then card [DV-20]"
J=/tmp/t1_b_s5.txt; new_session "T1B5-$RUN" $J
add_order $J $BA 1; add_order $J $BB 1
cpost $J /bill/request /bill >/dev/null
spost $JA "/admin/billing/$CUR_SID/pay" "/admin/billing/$CUR_SID" \
  --data-urlencode "method=cash" --data-urlencode "amount_yen=500" --data-urlencode "tendered_yen=500" >/dev/null
CS1=$(captured_sum); ST1=$(session_status)
spost $JA "/admin/billing/$CUR_SID/pay" "/admin/billing/$CUR_SID" \
  --data-urlencode "method=card_external" --data-urlencode "amount_yen=800" >/dev/null
NPAY=$(db1 "SELECT count(*) FROM payments WHERE table_session_id = $CUR_SID AND status = 'captured'")
if [ "$CS1" = "500" ] && [ "$ST1" = "bill_requested" ] && [ "$NPAY" = "2" ] && [ "$(captured_sum)" = "1300" ] \
   && [ "$(session_status)" = "closed" ] && [ "$(receipt_jobs)" = "1" ] && [ "$(drawer_kick)" -ge 1 ]; then
  ok "SA-18-07 cash 500 then card 800 closes the bill once, one receipt, drawer kick"
else ng "SA-18-07 counter split (after cash: captured $CS1, session $ST1; payments $NPAY, captured $(captured_sum), session $(session_status)) [DV-20]"; fi
spost $JA "/admin/billing/$CUR_SID/pay" "/admin/billing/$CUR_SID" \
  --data-urlencode "method=card_external" >/dev/null

echo "== SA-18-08: nothing is recorded beyond the bill"
spost $JA "/admin/billing/$CUR_SID/pay" "/admin/billing/$CUR_SID" \
  --data-urlencode "method=cash" --data-urlencode "tendered_yen=5000" >/dev/null
[ "$(captured_sum)" = "1300" ] && [ "$(receipt_jobs)" = "1" ] \
  && ok "SA-18-08 a payment on a settled bill is refused; captured stays 1300" \
  || ng "SA-18-08 over-payment refused (captured $(captured_sum), receipts $(receipt_jobs))"

echo "== SA-18-09: unlock is allowed before payment and refused after"
J=/tmp/t1_b_s6.txt; new_session "T1B6-$RUN" $J
add_order $J $BA 1
cpost $J /bill/request /bill >/dev/null
spost $JA "/admin/billing/$CUR_SID/unlock" "/admin/billing/$CUR_SID" >/dev/null
ST_A=$(session_status)
cpost $J /bill/request /bill >/dev/null
spost $JA "/admin/billing/$CUR_SID/pay" "/admin/billing/$CUR_SID" \
  --data-urlencode "method=cash" --data-urlencode "tendered_yen=800" >/dev/null
spost $JA "/admin/billing/$CUR_SID/unlock" "/admin/billing/$CUR_SID" >/dev/null
if [ "$ST_A" = "open" ] && [ "$(session_status)" = "closed" ] && [ "$(captured_sum)" = "800" ]; then
  ok "SA-18-09 unlock reopens an unpaid bill; a paid bill stays closed"
else ng "SA-18-09 unlock rule (before: $ST_A, after: $(session_status))"; fi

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
