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
  curl -s -b "$jar" -c "$jar" -o /tmp/t1_b_cresp.html -w '%{http_code}' -X POST "$BASE$url" "$@" --data-urlencode "$CTF=$C" $(order_confirm "$url" /tmp/t1_b_cpage.html)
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
spost $JA "/admin/billing/$CUR_SID/unlock" "/admin/billing/$CUR_SID" --data-urlencode "reason=suite unlock" >/dev/null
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
spost $JA "/admin/billing/$CUR_SID/unlock" "/admin/billing/$CUR_SID" --data-urlencode "reason=suite unlock" >/dev/null
ST_A=$(session_status)
cpost $J /bill/request /bill >/dev/null
spost $JA "/admin/billing/$CUR_SID/pay" "/admin/billing/$CUR_SID" \
  --data-urlencode "method=cash" --data-urlencode "tendered_yen=800" >/dev/null
spost $JA "/admin/billing/$CUR_SID/unlock" "/admin/billing/$CUR_SID" --data-urlencode "reason=suite unlock" >/dev/null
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



serve() { # order id: placed -> cooking -> served
  spost $JA "/admin/orders/$1/advance" "/admin/orders" --data-urlencode "to=cooking" >/dev/null
  spost $JA "/admin/orders/$1/advance" "/admin/orders" --data-urlencode "to=served" >/dev/null
}

echo "== B-24: the billing floor tiles are the default view; the list is one toggle away"
# The suite's own bill-requested table, so the tile check does
# not lean on a session an earlier run left open.
J=/tmp/t1_b_b24.txt; new_session "T1B24-$RUN" $J
add_order $J $BA 1; serve $CUR_OID
cpost $J /bill/request /bill >/dev/null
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
IDS=$(db1 "SELECT string_agg(id::text, ',' ORDER BY floor_order, label, id) FROM dining_tables WHERE branch_id = $SUITE_BID AND is_active")
REV=$(echo "$IDS" | awk -F, '{for(i=NF;i>=1;i--) printf "%s%s", $i, (i>1?",":"")}')
CODE=$(spost $JA "/admin/billing/tiles/reorder" "/admin/billing" --data-urlencode "order=$REV")
FIRST=$(db1 "SELECT id FROM dining_tables WHERE branch_id = $SUITE_BID AND is_active ORDER BY floor_order, label, id LIMIT 1")
LASTID=$(echo "$IDS" | awk -F, '{print $NF}')
{ [ "$CODE" = "200" ] && [ "$FIRST" = "$LASTID" ]; } \
  && ok "B-25 a reversed tile order saves and the floor reads it back" \
  || ng "B-25 tile reorder (code $CODE, first $FIRST want $LASTID)"
CODE=$(spost $JA "/admin/billing/tiles/reorder" "/admin/billing" --data-urlencode "order=$IDS")
[ "$CODE" = "200" ] && ok "B-25 the original order restores" || ng "B-25 restore order (code $CODE)"
CODE=$(spost $JA "/admin/billing/tiles/reorder" "/admin/billing" --data-urlencode "order=999999")
{ [ "$CODE" = "400" ] || [ "$CODE" = "422" ]; } && ok "B-25 an unknown table in the order is refused" || ng "B-25 unknown table refused (code $CODE)"
grep -q '<html' /tmp/t1_b_tiles_frag.html && ng "B-24 the tiles fragment is a fragment" || ok "B-24 the tiles fragment is a fragment"

# --- Spec alignment Phase 3 (DV-1) and Phase 4 (DV-3, DV-20) ---
JRA=/tmp/t1_b_ra.txt
RAID=$(make_register_admin $JA $JRA "b-$RUN")
[ -n "$RAID" ] && ok "setup a register_admin manager for the comp and void checks" || ng "setup register_admin manager"
shares_sum() { db1 "SELECT COALESCE(sum(s.discount_yen),0) FROM order_discount_shares s JOIN orders o ON o.id = s.order_id WHERE o.table_session_id = $CUR_SID"; }
shares_rows() { db1 "SELECT count(*) FROM order_discount_shares s JOIN orders o ON o.id = s.order_id WHERE o.table_session_id = $CUR_SID"; }
frozen_total() { db1 "SELECT frozen_total_yen FROM table_sessions WHERE id = $CUR_SID"; }
drawer_jobs() { db1 "SELECT count(*) FROM print_jobs WHERE table_session_id = $CUR_SID AND kind = 'drawer'"; }
day_net() { # the Day report's net sales for today, in yen (the figure after "Net sales")
  curl -s -b $JA "$BASE/admin/reports" | tr -d '\n' \
    | sed -E 's/.*>Net sales<\/p>[^<]*<p class="admin-stat-value">([^<]*)<.*/\1/' | tr -cd '0-9-'
}

echo "== SA-1-04: a discount change before payment replaces the saved shares"
J=/tmp/t1_b_sa14.txt; new_session "T1BS14-$RUN" $J
add_order $J $BA 1; add_order $J $BB 1
cpost $J /bill/request /bill >/dev/null
spost $JA "/admin/billing/$CUR_SID/discount" "/admin/billing/$CUR_SID" \
  --data-urlencode "kind=yen" --data-urlencode "value=100" --data-urlencode "label=" >/dev/null
S1=$(shares_sum); R1=$(shares_rows)
spost $JA "/admin/billing/$CUR_SID/discount" "/admin/billing/$CUR_SID" \
  --data-urlencode "kind=percent" --data-urlencode "value=10" --data-urlencode "label=" >/dev/null
S2=$(shares_sum); OSUM=$(db1 "SELECT sum(bill_discount_yen) FROM orders WHERE table_session_id = $CUR_SID")
if [ "$S1" = "100" ] && [ "$R1" = "2" ] && [ "$S2" = "130" ] && [ "$OSUM" = "130" ] && [ "$(frozen_total)" = "1170" ]; then
  ok "SA-1-04 shares follow the discount: ¥100 split over 2 orders, then 10% -> ¥130; bill re-frozen at ¥1,170"
else ng "SA-1-04 shares replaced (yen: sum $S1 rows $R1; percent: sum $S2 orders $OSUM; frozen $(frozen_total))"; fi

echo "== SA-1-05: unlock deletes the shares; a re-request without a discount writes none"
spost $JA "/admin/billing/$CUR_SID/unlock" "/admin/billing/$CUR_SID" --data-urlencode "reason=suite unlock" >/dev/null
S3=$(shares_sum); O3=$(db1 "SELECT sum(bill_discount_yen) FROM orders WHERE table_session_id = $CUR_SID")
spost $JA "/admin/billing/$CUR_SID/discount" "/admin/billing/$CUR_SID" \
  --data-urlencode "kind=" --data-urlencode "value=" --data-urlencode "label=" >/dev/null
cpost $J /bill/request /bill >/dev/null
if [ "$S3" = "0" ] && [ "$O3" = "0" ] && [ "$(shares_rows)" = "0" ] && [ "$(frozen_total)" = "1300" ]; then
  ok "SA-1-05 unlock clears shares and order copies; re-request with no discount freezes ¥1,300 with no shares"
else ng "SA-1-05 unlock (after unlock: shares $S3 orders $O3; after re-request: rows $(shares_rows) frozen $(frozen_total))"; fi
spost $JA "/admin/billing/$CUR_SID/pay" "/admin/billing/$CUR_SID" \
  --data-urlencode "method=card_external" >/dev/null

echo "== SA-3-02 / SA-3-03 / SA-3-05: comp a served order (reason required; a frozen bill re-freezes)"
J=/tmp/t1_b_sa32.txt; new_session "T1BS32-$RUN" $J
add_order $J $BA 1; O_KEEP=$CUR_OID
add_order $J $BB 1; O_COMP=$CUR_OID
serve $O_COMP
cpost $J /bill/request /bill >/dev/null
spost $JA "/admin/billing/$CUR_SID/discount" "/admin/billing/$CUR_SID" \
  --data-urlencode "kind=percent" --data-urlencode "value=10" --data-urlencode "label=" >/dev/null
F0=$(frozen_total)
spost $JRA "/admin/billing/$CUR_SID/comp" "/admin/billing/$CUR_SID" \
  --data-urlencode "order_id=$O_COMP" --data-urlencode "reason=   " >/dev/null
ST_NR=$(db1 "SELECT status FROM orders WHERE id = $O_COMP")
[ "$ST_NR" = "served" ] && [ "$(frozen_total)" = "$F0" ] \
  && ok "SA-3-03 a comp without a reason is refused (order still served, bill unchanged)" \
  || ng "SA-3-03 comp without reason (status $ST_NR, frozen $(frozen_total))"
spost $JRA "/admin/billing/$CUR_SID/comp" "/admin/billing/$CUR_SID" \
  --data-urlencode "order_id=$O_COMP" --data-urlencode "reason=T1 comp $RUN" >/dev/null
AUD=$(db1 "SELECT count(*) FROM staff_audit_logs WHERE action = 'order.comp' AND target_id = $O_COMP")
if [ "$F0" = "1170" ] && [ "$(db1 "SELECT status FROM orders WHERE id = $O_COMP")" = "cancelled" ] && [ "$AUD" = "1" ]; then
  ok "SA-3-02 register_admin comps the served order with a reason: cancelled, audited order.comp"
else ng "SA-3-02 comp (frozen before $F0, status $(db1 "SELECT status FROM orders WHERE id = $O_COMP"), audit $AUD)"; fi
# 800 left at 10% off -> 720; the share now sits on the kept order only.
if [ "$(frozen_total)" = "720" ] && [ "$(shares_sum)" = "80" ] \
   && [ "$(db1 "SELECT COALESCE(sum(discount_yen),0) FROM order_discount_shares WHERE order_id = $O_COMP")" = "0" ]; then
  ok "SA-3-05 the frozen bill re-froze at ¥720 and the discount shares moved to the remaining order (¥80)"
else ng "SA-3-05 re-freeze after comp (frozen $(frozen_total), shares $(shares_sum))"; fi
spost $JA "/admin/billing/$CUR_SID/pay" "/admin/billing/$CUR_SID" \
  --data-urlencode "method=cash" --data-urlencode "tendered_yen=720" >/dev/null
[ "$(session_status)" = "closed" ] && [ "$(captured_sum)" = "720" ] \
  && ok "SA-3-05 the comped bill settles at the re-frozen ¥720" \
  || ng "SA-3-05 comped bill settles (session $(session_status), captured $(captured_sum))"

echo "== SA-3-04: a comp is refused once a payment exists"
J=/tmp/t1_b_sa34.txt; new_session "T1BS34-$RUN" $J
add_order $J $BA 1; O_P1=$CUR_OID
add_order $J $BB 1; O_P2=$CUR_OID
serve $O_P2
cpost $J /bill/request /bill >/dev/null
spost $JA "/admin/billing/$CUR_SID/pay" "/admin/billing/$CUR_SID" \
  --data-urlencode "method=card_external" --data-urlencode "amount_yen=300" >/dev/null
spost $JRA "/admin/billing/$CUR_SID/comp" "/admin/billing/$CUR_SID" \
  --data-urlencode "order_id=$O_P2" --data-urlencode "reason=T1 comp after pay $RUN" >/dev/null
[ "$(db1 "SELECT status FROM orders WHERE id = $O_P2")" = "served" ] && [ "$(frozen_total)" = "1300" ] \
  && ok "SA-3-04 comp after a ¥300 part payment is refused (order still served, bill ¥1,300)" \
  || ng "SA-3-04 comp after payment (status $(db1 "SELECT status FROM orders WHERE id = $O_P2"), frozen $(frozen_total))"

echo "== SA-20-02 / SA-20-04: a part leaves the bill open; unlock is then refused"
[ "$(captured_sum)" = "300" ] && [ "$(session_status)" = "bill_requested" ] && [ "$(receipt_jobs)" = "0" ] \
  && ok "SA-20-02 after a ¥300 part: ¥1,000 remains, still bill_requested, no receipt yet" \
  || ng "SA-20-02 part payment (captured $(captured_sum), session $(session_status), receipts $(receipt_jobs))"
curl -s -b $JA $BASE/admin/billing/$CUR_SID -o /tmp/t1_b_sa202.html
grep -q 'name="amount_yen" value="1000"' /tmp/t1_b_sa202.html \
  && ok "SA-20-02 the payment form pre-fills the ¥1,000 still due" \
  || ng "SA-20-02 payment form pre-fills the remaining balance"
spost $JA "/admin/billing/$CUR_SID/unlock" "/admin/billing/$CUR_SID" --data-urlencode "reason=suite unlock" >/dev/null
[ "$(session_status)" = "bill_requested" ] \
  && ok "SA-20-04 unlock after a part payment is refused" \
  || ng "SA-20-04 unlock refused after a part (session $(session_status))"
spost $JA "/admin/billing/$CUR_SID/pay" "/admin/billing/$CUR_SID" \
  --data-urlencode "method=card_external" >/dev/null
[ "$(session_status)" = "closed" ] && [ "$(captured_sum)" = "1300" ] && [ "$(receipt_jobs)" = "1" ] \
  && ok "SA-20-02 the last part (blank amount = the rest) closes the bill with one receipt" \
  || ng "SA-20-02 closing part (session $(session_status), captured $(captured_sum), receipts $(receipt_jobs))"

echo "== SA-20-01: cash ¥500 (tendered ¥1,000) then card ¥800; drawer on the cash part only (DQ-4-1)"
J=/tmp/t1_b_sa201.txt; new_session "T1BS201-$RUN" $J
add_order $J $BA 1; add_order $J $BB 1
cpost $J /bill/request /bill >/dev/null
spost $JA "/admin/billing/$CUR_SID/pay" "/admin/billing/$CUR_SID" \
  --data-urlencode "method=cash" --data-urlencode "amount_yen=500" --data-urlencode "tendered_yen=1000" >/dev/null
P1=$(db1 "SELECT amount_yen || '/' || tendered_yen || '/' || change_yen FROM payments WHERE table_session_id = $CUR_SID ORDER BY id LIMIT 1")
D1=$(drawer_jobs); ST1=$(session_status)
spost $JA "/admin/billing/$CUR_SID/pay" "/admin/billing/$CUR_SID" \
  --data-urlencode "method=card_external" --data-urlencode "amount_yen=800" >/dev/null
if [ "$P1" = "500/1000/500" ] && [ "$D1" = "1" ] && [ "$ST1" = "bill_requested" ] \
   && [ "$(drawer_jobs)" = "1" ] && [ "$(session_status)" = "closed" ] && [ "$(receipt_jobs)" = "1" ] && [ "$(captured_sum)" = "1300" ]; then
  ok "SA-20-01 cash part ¥500 (change ¥500) opens the drawer once; the card part closes with one receipt and no drawer job"
else ng "SA-20-01 split (cash part $P1, drawer after cash $D1 / end $(drawer_jobs), session $ST1 -> $(session_status), receipts $(receipt_jobs))"; fi

echo "== SA-1-09: a void after a discounted, paid bill"
J=/tmp/t1_b_sa19.txt; new_session "T1BS19-$RUN" $J
add_order $J $BA 1; add_order $J $BB 1
cpost $J /bill/request /bill >/dev/null
spost $JA "/admin/billing/$CUR_SID/discount" "/admin/billing/$CUR_SID" \
  --data-urlencode "kind=percent" --data-urlencode "value=10" --data-urlencode "label=" >/dev/null
spost $JA "/admin/billing/$CUR_SID/pay" "/admin/billing/$CUR_SID" \
  --data-urlencode "method=card_external" >/dev/null
N_BEFORE=$(day_net)
spost $JRA "/admin/billing/$CUR_SID/void" "/admin/billing/$CUR_SID" --data-urlencode "reason=T1 void $RUN" >/dev/null
N_AFTER=$(day_net)
ROWS=$(shares_rows)
if [ "$ROWS" = "2" ] && [ "$(db1 "SELECT count(*) FROM orders WHERE table_session_id = $CUR_SID AND status = 'voided'")" = "2" ]; then
  ok "SA-1-09 the voided orders keep their saved shares (2 rows)"
else ng "SA-1-09 shares kept on void (rows $ROWS)"; fi
DROP=$((N_BEFORE - N_AFTER))
[ "$DROP" = "1170" ] \
  && ok "SA-1-09 Day report net drops by the paid ¥1,170" \
  || ng "SA-1-09 Day report net drop on a same-day void (dropped $DROP, want 1170) [DV-22]"

echo "== SA-13-01: Bill started (staff) vs Bill requested (guest) (DV-13)"
J=/tmp/t1_b_s13a.txt; new_session "T1B13A-$RUN" $J
add_order $J $BA 1; SID_STAFF=$CUR_SID
spost $JA "/admin/billing/$SID_STAFF/start" "/admin/billing/$SID_STAFF" >/dev/null
J=/tmp/t1_b_s13b.txt; new_session "T1B13B-$RUN" $J
add_order $J $BA 1; SID_GUEST=$CUR_SID
cpost $J /bill/request /bill >/dev/null
curl -s -b $JA $BASE/admin/billing/$SID_STAFF | tr -d '\n' > /tmp/t1_b_13a.html
curl -s -b $JA $BASE/admin/billing/$SID_GUEST | tr -d '\n' > /tmp/t1_b_13b.html
curl -s -b $JA "$BASE/admin/billing?view=floor" | tr -d '\n' > /tmp/t1_b_13t.html
TILE_A=$(grep -o "T1B13A-$RUN.\{0,600\}" /tmp/t1_b_13t.html | head -1)
TILE_B=$(grep -o "T1B13B-$RUN.\{0,600\}" /tmp/t1_b_13t.html | head -1)
if [ -n "$(db1 "SELECT bill_started_by FROM table_sessions WHERE id = $SID_STAFF")" ] \
   && [ -z "$(db1 "SELECT bill_started_by FROM table_sessions WHERE id = $SID_GUEST")" ] \
   && grep -q "Bill started" /tmp/t1_b_13a.html && ! grep -q "Bill requested" /tmp/t1_b_13a.html \
   && grep -q "Bill requested" /tmp/t1_b_13b.html \
   && echo "$TILE_A" | grep -q "Bill started" && echo "$TILE_B" | grep -q "Bill requested"; then
  ok "SA-13-01 a staff start reads Bill started on the tile and the bill; a guest request still reads Bill requested"
else ng "SA-13-01 bill start labels (tile A '$(echo "$TILE_A" | grep -o 'Bill [a-z]*' | head -1)', tile B '$(echo "$TILE_B" | grep -o 'Bill [a-z]*' | head -1)')"; fi
curl -s -b /tmp/t1_b_s13b.txt $BASE/menu | tr -d '\n' > /tmp/t1_b_pd01.html
if grep -q '<section class="frozen-banner" role="status">' /tmp/t1_b_pd01.html && ! grep -q 'class="round-add"' /tmp/t1_b_pd01.html \
   && ! grep -q 'class="card-add-form"' /tmp/t1_b_pd01.html && grep -q 'data-menu-card' /tmp/t1_b_pd01.html; then
  ok "SA-PD-01 with the bill requested the menu shows the frozen banner and no add buttons"
else ng "SA-PD-01 frozen menu"; fi
grep -q 'hx-trigger="every 30s" data-poll hx-target="#billing-rows"' /tmp/t1_b_13t.html; POLL=$?
cpost /tmp/t1_b_s13b.txt /bill/pay-at-register /bill >/dev/null
curl -s -b $JA -H 'HX-Request: true' "$BASE/admin/billing?view=tiles" | tr -d '\n' > /tmp/t1_b_pd05.html
TILE_B=$(grep -o "T1B13B-$RUN.\{0,600\}" /tmp/t1_b_pd05.html | head -1)
if [ "$POLL" = "0" ] && echo "$TILE_B" | grep -q "Paying at register" && grep -q 'data-poll' /tmp/t1_b_pd05.html; then
  ok "SA-PD-05 after the guest picks the register, the polled tiles read Paying at register (30 s refresh)"
else ng "SA-PD-05 paying-at-register tile (poll $POLL)"; fi
spost $JA "/admin/billing/$SID_GUEST/unlock" "/admin/billing/$SID_GUEST" --data-urlencode "reason=suite unlock" >/dev/null
[ "$(db1 "SELECT (register_pay_at IS NULL AND register_pay_amount_yen IS NULL)::text FROM table_sessions WHERE id = $SID_GUEST")" = "true" ] \
  && ok "SA-PD-05 unlocking the bill clears the guest's pay-at-register choice" \
  || ng "SA-PD-05 unlock keeps register_pay_at"
spost $JA "/admin/billing/$SID_STAFF/unlock" "/admin/billing/$SID_STAFF" --data-urlencode "reason=suite unlock" >/dev/null
[ -z "$(db1 "SELECT bill_started_by FROM table_sessions WHERE id = $SID_STAFF")" ] \
  && ok "SA-13-01 unlocking clears who started the bill" || ng "SA-13-01 unlock keeps bill_started_by"

# --- UX Wave 1, Batch A (docs/workbooks/WORKBOOK_UX_WAVE1.md §5) ---
hxpost() { # jar url referrer-page [data args...] -> HX answer in /tmp/t1_b_hx.html
  local jar=$1 url=$2 ref=$3; shift 3
  curl -s -b "$jar" "$BASE$ref" -o /tmp/t1_b_hpage.html
  local C=$(csrf /tmp/t1_b_hpage.html)
  curl -s -b "$jar" -c "$jar" -H 'HX-Request: true' -o /tmp/t1_b_hx.html -w '%{http_code}' -X POST "$BASE$url" "$@" --data-urlencode "$CTF=$C"
}
card_of() { tr -d '\n' < /tmp/t1_b_hx.html | grep -o 'id="change-card-slot" hx-swap-oob="true"><div class="change-card[^"]*" data-change-card.\{0,500\}' | head -1; }
BW=$(create_item $JA "$CAT" "T1 BillW $RUN" "T1 BillW EN $RUN" 2754 10 kitchen)

echo "== UW1-44: S-12 cash ¥3,000 on ¥2,754 shows the change card with ¥246"
J=/tmp/t1_b_uw44.txt; new_session "T1BW44-$RUN" $J
add_order $J $BW 1
spost $JA "/admin/billing/$CUR_SID/start" "/admin/billing/$CUR_SID" >/dev/null
hxpost $JA "/admin/billing/$CUR_SID/pay" "/admin/billing/$CUR_SID" \
  --data-urlencode "method=cash" --data-urlencode "tendered_yen=3000" >/dev/null
CARD=$(card_of)
PAY=$(db1 "SELECT amount_yen || '/' || tendered_yen || '/' || change_yen FROM payments WHERE table_session_id = $CUR_SID ORDER BY id DESC LIMIT 1")
if [ "$PAY" = "2754/3000/246" ] && echo "$CARD" | grep -q 'role="status" aria-live="assertive"' \
   && echo "$CARD" | grep -q 'change-card-amount">￥246<' && echo "$CARD" | grep -q 'Tendered ￥3,000</span> · <span>Paid ￥2,754'; then
  ok "UW1-44 the pay answer holds the change card: ￥246, Tendered ￥3,000 · Paid ￥2,754 (payment $PAY)"
else ng "UW1-44 change card (payment $PAY, card: ${CARD:0:200})"; fi

echo "== UW1-45: S-12 card payment shows no change card"
J=/tmp/t1_b_uw45.txt; new_session "T1BW45-$RUN" $J
add_order $J $BW 1
spost $JA "/admin/billing/$CUR_SID/start" "/admin/billing/$CUR_SID" >/dev/null
hxpost $JA "/admin/billing/$CUR_SID/pay" "/admin/billing/$CUR_SID" --data-urlencode "method=card_external" >/dev/null
if [ "$(session_status)" = "closed" ] && ! grep -q 'data-change-card' /tmp/t1_b_hx.html; then
  ok "UW1-45 a card payment settles with no change card"
else ng "UW1-45 card payment (session $(session_status), card present $(grep -c data-change-card /tmp/t1_b_hx.html))"; fi

echo "== UW1-48: exact tender shows No change"
J=/tmp/t1_b_uw48.txt; new_session "T1BW48-$RUN" $J
add_order $J $BW 1
spost $JA "/admin/billing/$CUR_SID/start" "/admin/billing/$CUR_SID" >/dev/null
hxpost $JA "/admin/billing/$CUR_SID/pay" "/admin/billing/$CUR_SID" \
  --data-urlencode "method=cash" --data-urlencode "tendered_yen=2754" >/dev/null
CARD=$(card_of)
if echo "$CARD" | grep -q 'class="change-card is-none"' && echo "$CARD" | grep -q 'change-card-amount">No change<' \
   && echo "$CARD" | grep -q 'Tendered ￥2,754</span> · <span>Paid ￥2,754'; then
  ok "UW1-48 exact tender: the card reads No change (Tendered ￥2,754 · Paid ￥2,754)"
else ng "UW1-48 exact tender card (${CARD:0:200})"; fi

echo "== UW1-60: Void bill and Remove order carry the confirm sheet text, EN and JA"
J=/tmp/t1_b_uw60.txt; new_session "T1BW60-$RUN" $J
add_order $J $BA 1; serve $CUR_OID
cpost $J /bill/request /bill >/dev/null
uw60() { # lang title detail action -> 0 when the sheet carries title, consequence, action and tone
  curl -s -b $JRA "$BASE/admin/billing/$CUR_SID" | tr -d '\n' > /tmp/t1_b_uw60_$1.html
  grep -qF "$5=\"$2\" data-confirm-detail=\"$3\" data-confirm-action=\"$4\" data-confirm-tone=\"danger\"" /tmp/t1_b_uw60_$1.html
}
# Remove order is offered while the bill is unsettled; Void
# only once it is settled (WORKBOOK_SAFETY_FIXES SF-07).
uw60 en "Remove this order from the bill?" "The order is cancelled and the bill is recalculated." "Remove order" hx-confirm; EN60=$?
spost $JRA /admin/lang "/admin/billing/$CUR_SID" --data-urlencode "lang=ja" >/dev/null
uw60 ja "この注文を会計から除外しますか？" "注文は取消となり、会計が再計算されます。" "注文を除外" hx-confirm; JA60=$?
spost $JRA /admin/lang "/admin/billing/$CUR_SID" --data-urlencode "lang=en" >/dev/null
spost $JA "/admin/billing/$CUR_SID/pay" "/admin/billing/$CUR_SID" --data-urlencode "method=card_external" >/dev/null
uw60 en "Void this bill?" "Every payment is refunded in full and the bill&#39;s orders are voided." "Void bill" data-confirm; EN60V=$?
spost $JRA /admin/lang "/admin/billing/$CUR_SID" --data-urlencode "lang=ja" >/dev/null
uw60 ja "この会計を取り消しますか？" "すべての支払いが全額返金され、この会計の注文は無効になります。" "会計を取り消す" data-confirm; JA60V=$?
spost $JRA /admin/lang "/admin/billing/$CUR_SID" --data-urlencode "lang=en" >/dev/null
[ "$EN60" = "0" ] && [ "$JA60" = "0" ] && [ "$EN60V" = "0" ] && [ "$JA60V" = "0" ] \
  && ok "UW1-60 Remove order and Void bill render the sheet's title, consequence and action in EN and JA" \
  || ng "UW1-60 confirm sheet attributes (remove EN $EN60 JA $JA60, void EN $EN60V JA $JA60V)"

echo "== SF-02/SF-03: unlock needs a reason, which the audit keeps (WORKBOOK_SAFETY_FIXES)"
J=/tmp/t1_b_sf02.txt; new_session "T1BSF02-$RUN" $J
add_order $J $BA 1; serve $CUR_OID
cpost $J /bill/request /bill >/dev/null
spost $JA "/admin/billing/$CUR_SID/unlock" "/admin/billing/$CUR_SID" --data-urlencode "reason=  " >/dev/null
ST3=$(session_status)
spost $JA "/admin/billing/$CUR_SID/unlock" "/admin/billing/$CUR_SID" --data-urlencode "reason=wrong table" >/dev/null
ST2=$(session_status)
AUD=$(db1 "SELECT detail FROM staff_audit_logs WHERE action = 'billing.unlock' AND target_id = $CUR_SID ORDER BY id DESC LIMIT 1")
[ "$ST3" = "bill_requested" ] && ok "SF-03 an unlock with a blank reason is refused; the bill stays frozen" \
  || ng "SF-03 blank-reason unlock (status $ST3)"
[ "$ST2" = "open" ] && [ "$AUD" = "wrong table" ] \
  && ok "SF-02 unlock with a reason reopens the bill; billing.unlock audit detail is the reason" \
  || ng "SF-02 unlock with reason (status $ST2, audit '$AUD')"

echo "== SF-04..SF-07: a void applies only to a settled bill (WORKBOOK_SAFETY_FIXES)"
voids_of() { db1 "SELECT count(*) FROM refunds WHERE table_session_id = $CUR_SID AND kind = 'void'"; }
J=/tmp/t1_b_sf04.txt; new_session "T1BSF04-$RUN" $J
add_order $J $BA 1
curl -s -b $JRA "$BASE/admin/billing/$CUR_SID" -o /tmp/t1_b_sf07a.html
spost $JRA "/admin/billing/$CUR_SID/void" "/admin/billing/$CUR_SID" --data-urlencode "reason=SF04 $RUN" >/dev/null
[ "$(session_status)" = "open" ] && [ -z "$(db1 "SELECT voided_at FROM table_sessions WHERE id = $CUR_SID")" ] && [ "$(voids_of)" = "0" ] \
  && ok "SF-04 a void on an open bill is refused; no refund, not voided" \
  || ng "SF-04 open void (status $(session_status), voids $(voids_of))"
serve $CUR_OID
cpost $J /bill/request /bill >/dev/null
spost $JA "/admin/billing/$CUR_SID/start" "/admin/billing/$CUR_SID" >/dev/null
spost $JA "/admin/billing/$CUR_SID/pay" "/admin/billing/$CUR_SID" --data-urlencode "method=cash" --data-urlencode "amount_yen=300" --data-urlencode "tendered_yen=300" >/dev/null
curl -s -b $JRA "$BASE/admin/billing/$CUR_SID" -o /tmp/t1_b_sf07b.html
spost $JRA "/admin/billing/$CUR_SID/void" "/admin/billing/$CUR_SID" --data-urlencode "reason=SF05 $RUN" >/dev/null
[ "$(session_status)" = "bill_requested" ] && [ "$(voids_of)" = "0" ] \
  && ok "SF-05 a void on a bill-requested bill with a ¥300 part payment is refused; no refund" \
  || ng "SF-05 bill-requested void (status $(session_status), voids $(voids_of), captured $(captured_sum))"
spost $JA "/admin/billing/$CUR_SID/pay" "/admin/billing/$CUR_SID" --data-urlencode "method=card_external" >/dev/null
curl -s -b $JRA "$BASE/admin/billing/$CUR_SID" -o /tmp/t1_b_sf07c.html
if ! grep -q "/admin/billing/$CUR_SID/void" /tmp/t1_b_sf07a.html && ! grep -q "/admin/billing/$CUR_SID/void" /tmp/t1_b_sf07b.html \
   && grep -q "Only a settled bill can be voided" /tmp/t1_b_sf07a.html && grep -q "/admin/billing/$CUR_SID/void" /tmp/t1_b_sf07c.html; then
  ok "SF-07 the void form shows only on the settled bill; unsettled bills say how to correct them"
else ng "SF-07 void form visibility"; fi
spost $JRA "/admin/billing/$CUR_SID/void" "/admin/billing/$CUR_SID" --data-urlencode "reason=SF06 $RUN" >/dev/null
VOIDED=$(db1 "SELECT voided_at IS NOT NULL FROM table_sessions WHERE id = $CUR_SID")
N_ORD=$(db1 "SELECT count(*) FROM orders WHERE table_session_id = $CUR_SID")
cpost $J "/item/$BB/add" "/item/$BB" --data-urlencode "quantity=1" >/dev/null
cpost $J /order /cart >/dev/null
N_PAY=$(db1 "SELECT count(*) FROM payments WHERE table_session_id = $CUR_SID")
spost $JA "/admin/billing/$CUR_SID/pay" "/admin/billing/$CUR_SID" --data-urlencode "method=card_external" --data-urlencode "amount_yen=100" >/dev/null
if [ "$VOIDED" = "t" ] && [ "$(voids_of)" -ge "1" ] && [ "$(db1 "SELECT count(*) FROM orders WHERE table_session_id = $CUR_SID")" = "$N_ORD" ] \
   && [ "$(db1 "SELECT count(*) FROM payments WHERE table_session_id = $CUR_SID")" = "$N_PAY" ]; then
  ok "SF-06 the settled bill voids; afterwards no order and no payment lands in the voided session"
else ng "SF-06 voided session (voided $VOIDED, voids $(voids_of), orders $N_ORD -> $(db1 "SELECT count(*) FROM orders WHERE table_session_id = $CUR_SID"))"; fi

echo "== SF-08/SF-09: a return refunds the line's discounted share (WORKBOOK_SAFETY_FIXES)"
BK=$(create_item $JA "$CAT" "T1 BillK $RUN" "T1 BillK EN $RUN" 1000 10 kitchen)
J=/tmp/t1_b_sf08.txt; new_session "T1BSF08-$RUN" $J
add_order $J $BK 2; serve $CUR_OID
cpost $J /bill/request /bill >/dev/null
spost $JA "/admin/billing/$CUR_SID/discount" "/admin/billing/$CUR_SID" \
  --data-urlencode "kind=percent" --data-urlencode "value=50" --data-urlencode "label=" >/dev/null
spost $JA "/admin/billing/$CUR_SID/pay" "/admin/billing/$CUR_SID" --data-urlencode "method=card_external" >/dev/null
PAY8=$(db1 "SELECT id FROM payments WHERE table_session_id = $CUR_SID AND status = 'captured' ORDER BY id LIMIT 1")
LINE8=$(db1 "SELECT id FROM order_items WHERE order_id = $CUR_OID ORDER BY id LIMIT 1")
ret8() { spost $JRA "/admin/billing/$CUR_SID/refund" "/admin/billing/$CUR_SID" \
  --data-urlencode "payment_id=$PAY8" --data-urlencode "qty_$LINE8=1" --data-urlencode "reason=SF08 $RUN" >/dev/null; }
ret8
R1=$(db1 "SELECT amount_yen FROM refunds WHERE table_session_id = $CUR_SID AND kind = 'return' ORDER BY id LIMIT 1")
[ "$(captured_sum)" = "1000" ] && [ "$R1" = "500" ] \
  && ok "SF-08 2 x ¥1,000 at 50% off paid ¥1,000: returning one unit refunds ¥500 (not ¥1,000)" \
  || ng "SF-08 discounted return (paid $(captured_sum), refund '$R1')"
ret8
ret8
RS=$(db1 "SELECT count(*) || '/' || COALESCE(sum(amount_yen),0) FROM refunds WHERE table_session_id = $CUR_SID AND kind = 'return'")
[ "$RS" = "2/1000" ] \
  && ok "SF-09 the second unit refunds ¥500 (total ¥1,000 = paid); a third return is refused" \
  || ng "SF-09 return cap (count/sum $RS)"

echo "== SF-11: a return then a void is counted once (WORKBOOK_SAFETY_FIXES)"
sf11_figs() { # -> "report net|report 10% base:tax|closing net|closing returns"
  curl -s -b $JA "$BASE/admin/reports" | tr -d '\n' > /tmp/t1_b_sf11r.html
  curl -s -b $JA "$BASE/admin/register/closing" | tr -d '\n' > /tmp/t1_b_sf11c.html
  local net=$(sed -E 's/.*>Net sales<\/p>[^<]*<p class="admin-stat-value">([^<]*)<.*/\1/' /tmp/t1_b_sf11r.html | tr -cd '0-9-')
  local tax=$(sed -E 's/.*aria-label="Tax by rate"(.*)<\/section>.*/\1/' /tmp/t1_b_sf11r.html | sed -E 's/<\/tr>/\n/g' \
    | sed -nE 's/.*<td>10%<\/td>[^<]*<td class="num">([^<]*)<\/td>[^<]*<td class="num">([^<]*)<\/td>.*/\1:\2/p' | tr -d '￥,')
  local cnet=$(awk -v h='<td>Net sales</td><td class="num">' '{ i = index($0, h); if (i) { r = substr($0, i + length(h)); print substr(r, 1, index(r, "<") - 1) } }' /tmp/t1_b_sf11c.html | tr -cd '0-9-')
  local cret=$(awk -v h='<td>Refunds (all methods)</td><td class="num">' '{ i = index($0, h); if (i) { r = substr($0, i + length(h)); print substr(r, 1, index(r, "<") - 1) } }' /tmp/t1_b_sf11c.html | tr -cd '0-9-')
  echo "$net|$tax|$cnet|$cret"
}
F0=$(sf11_figs)
J=/tmp/t1_b_sf11.txt; new_session "T1BSF11-$RUN" $J
add_order $J $BA 1; add_order $J $BB 1; serve $CUR_OID
cpost $J /bill/request /bill >/dev/null
spost $JA "/admin/billing/$CUR_SID/pay" "/admin/billing/$CUR_SID" --data-urlencode "method=card_external" >/dev/null
PAY11=$(db1 "SELECT id FROM payments WHERE table_session_id = $CUR_SID AND status = 'captured' ORDER BY id LIMIT 1")
LINE11=$(db1 "SELECT id FROM order_items WHERE order_id = $CUR_OID ORDER BY id LIMIT 1")
spost $JRA "/admin/billing/$CUR_SID/refund" "/admin/billing/$CUR_SID" \
  --data-urlencode "payment_id=$PAY11" --data-urlencode "qty_$LINE11=1" --data-urlencode "reason=SF11 return $RUN" >/dev/null
spost $JRA "/admin/billing/$CUR_SID/void" "/admin/billing/$CUR_SID" --data-urlencode "reason=SF11 void $RUN" >/dev/null
OUT11=$(db "SELECT kind || ':' || amount_yen FROM refunds WHERE table_session_id = $CUR_SID ORDER BY id" | paste -sd, -)
F1=$(sf11_figs)
if [ "$OUT11" = "return:500,void:800" ] && [ "$F0" = "$F1" ] && [ -n "$(echo "$F0" | cut -d'|' -f1)" ]; then
  ok "SF-11 return ¥500 then void ¥800 of a ¥1,300 bill: report net, 10% tax and the closing's net and returns are unchanged ($F1)"
else ng "SF-11 return then void (refunds $OUT11; before $F0; after $F1)"; fi

echo "== SF-12/SF-13: no receipt for a voided bill; the formal amount is what was kept (WORKBOOK_SAFETY_FIXES)"
# SF-11's bill is voided and fully refunded.
FR0=$(db1 "SELECT count(*) FROM formal_receipts WHERE table_session_id = $CUR_SID")
JOB0=$(db1 "SELECT count(*) FROM print_jobs WHERE table_session_id = $CUR_SID AND kind IN ('formal_receipt', 'receipt')")
spost $JA "/admin/billing/$CUR_SID/formal-receipt" "/admin/billing/$CUR_SID" \
  --data-urlencode "recipient_name=SF12 $RUN" --data-urlencode "description=" >/dev/null
spost $JA "/admin/billing/$CUR_SID/reprint-receipt" "/admin/billing/$CUR_SID" >/dev/null
curl -s -b $JA "$BASE/admin/billing/$CUR_SID" -o /tmp/t1_b_sf12.html
if [ "$(db1 "SELECT count(*) FROM formal_receipts WHERE table_session_id = $CUR_SID")" = "$FR0" ] \
   && [ "$(db1 "SELECT count(*) FROM print_jobs WHERE table_session_id = $CUR_SID AND kind IN ('formal_receipt', 'receipt')")" = "$JOB0" ] \
   && ! grep -q "/admin/billing/$CUR_SID/formal-receipt" /tmp/t1_b_sf12.html \
   && ! grep -q "/admin/billing/$CUR_SID/reprint-receipt" /tmp/t1_b_sf12.html \
   && grep -q "This bill was voided, so no receipt can be issued" /tmp/t1_b_sf12.html; then
  ok "SF-12 a voided bill: formal receipt and receipt reprint refused (no record, no job); both buttons hidden"
else ng "SF-12 voided-bill receipts (formal $FR0 -> $(db1 "SELECT count(*) FROM formal_receipts WHERE table_session_id = $CUR_SID"))"; fi
J=/tmp/t1_b_sf13.txt; new_session "T1BSF13-$RUN" $J
add_order $J $BA 1; add_order $J $BB 1; serve $CUR_OID
cpost $J /bill/request /bill >/dev/null
spost $JA "/admin/billing/$CUR_SID/pay" "/admin/billing/$CUR_SID" --data-urlencode "method=card_external" >/dev/null
PAY13=$(db1 "SELECT id FROM payments WHERE table_session_id = $CUR_SID AND status = 'captured' ORDER BY id LIMIT 1")
LINE13=$(db1 "SELECT id FROM order_items WHERE order_id = $CUR_OID ORDER BY id LIMIT 1")
spost $JRA "/admin/billing/$CUR_SID/refund" "/admin/billing/$CUR_SID" \
  --data-urlencode "payment_id=$PAY13" --data-urlencode "qty_$LINE13=1" --data-urlencode "reason=SF13 return $RUN" >/dev/null
spost $JA "/admin/billing/$CUR_SID/formal-receipt" "/admin/billing/$CUR_SID" \
  --data-urlencode "recipient_name=SF13 $RUN" --data-urlencode "description=" >/dev/null
A13=$(db1 "SELECT amount_yen FROM formal_receipts WHERE table_session_id = $CUR_SID ORDER BY id DESC LIMIT 1")
[ "$A13" = "800" ] \
  && ok "SF-13 a ¥1,300 bill with a ¥500 return: the formal receipt is made out for the ¥800 kept" \
  || ng "SF-13 formal cap (amount '$A13')"

echo "== RS-20/RS-21: Square is deferred: no Square UI or route without credentials (WORKBOOK_RELEASE_SCOPE)"
J=/tmp/t1_b_rs.txt; new_session "T1BRS-$RUN" $J
add_order $J $BA 1
RSID=$CUR_SID
curl -s -b $JA "$BASE/admin/billing/$RSID" -o /tmp/t1_b_rs_open.html
spost $JA "/admin/billing/$RSID/start" "/admin/billing/$RSID" >/dev/null
spost $JA "/admin/billing/$RSID/pay" "/admin/billing/$RSID" --data-urlencode "method=cash" --data-urlencode "tendered_yen=1000" >/dev/null
curl -s -b $JA "$BASE/admin/billing/$RSID" -o /tmp/t1_b_rs_paid.html
SQ_HITS=""
for U in /admin/billing/$RSID /admin/billing /admin/dashboard /admin/register/cash /admin/register/closing /admin/reports \
         /admin/content/shop /admin/printers /admin/setup /admin/orders /admin/branches /admin/staff; do
  curl -s -b $JA "$BASE$U" -o /tmp/t1_b_rs_page.html
  grep -q -i 'square\|スクエア' /tmp/t1_b_rs_page.html && SQ_HITS="$SQ_HITS $U"
done
grep -q -i 'square\|スクエア' /tmp/t1_b_rs_open.html && SQ_HITS="$SQ_HITS open-bill"
[ -z "$SQ_HITS" ] \
  && ok "RS-20 with no Square credentials, the open and paid bill (refund forms), billing, dashboard, register, reports and settings pages show no Square text or form" \
  || ng "RS-20 Square text on:$SQ_HITS"
PAY0=$(db1 "SELECT count(*) FROM payments WHERE table_session_id = $RSID")
C1=$(curl -s -b $JA "$BASE/admin/billing/$RSID" -o /tmp/t1_b_rs_c.html; C=$(csrf /tmp/t1_b_rs_c.html); \
     curl -s -b $JA -o /dev/null -w '%{http_code}' -X POST "$BASE/admin/billing/$RSID/square" --data-urlencode "amount_yen=100" --data-urlencode "$CTF=$C")
C2=$(curl -s -b $JA -o /dev/null -w '%{http_code}' "$BASE/admin/billing/$RSID/square/status")
C3=$(C=$(csrf /tmp/t1_b_rs_c.html); curl -s -b $JA -o /dev/null -w '%{http_code}' -X POST "$BASE/admin/billing/$RSID/square/1/cancel" --data-urlencode "$CTF=$C")
C4=$(curl -s -o /dev/null -w '%{http_code}' -X POST "$BASE/square/webhook" -H 'Content-Type: application/json' --data '{}')
PAY1=$(db1 "SELECT count(*) FROM payments WHERE table_session_id = $RSID")
[ "$C1" = "404" ] && [ "$C2" = "404" ] && [ "$C3" = "404" ] && [ "$C4" = "404" ] && [ "$PAY0" = "$PAY1" ] \
  && ok "RS-21 the Square start, status and cancel routes and the webhook answer 404 without credentials; nothing is written" \
  || ng "RS-21 Square routes (start $C1, status $C2, cancel $C3, webhook $C4, payments $PAY0 -> $PAY1)"

result
[ "$FAIL" = "0" ]
