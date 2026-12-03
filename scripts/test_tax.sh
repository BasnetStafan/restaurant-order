#!/bin/bash
# Tax-calculation audit (workbook: docs/WORKBOOK_TAX.md,
# checks TX-01..TX-08). Every expected figure is
# hand-computed from the OQ-1 rule — floor of the class
# total × rate / (100 + rate), once per class — never
# echoed from the app.
BASE=http://127.0.0.1:3200
. "$(dirname "$0")/lib.sh"

RUN=$(date +%Y%m%d-%H%M%S)
ROOT=$(cd "$(dirname "$0")/.." && pwd)
CAP=/tmp/t1_tx_cap_$RUN
mkdir -p "$CAP"
python3 "$ROOT/scripts/fake_printer.py" "$CAP" > /tmp/t1_tx_fp_$RUN.log 2>&1 &
FPID=$!
trap 'kill $FPID 2>/dev/null' EXIT

JA=/tmp/t1_tx_admin.txt
JC=/tmp/t1_tx_customer.txt

spost() { # jar url referrer-page [data args...]
  local jar=$1 url=$2 ref=$3; shift 3
  curl -s -b "$jar" "$BASE$ref" -o /tmp/t1_tx_spage.html
  local C=$(csrf /tmp/t1_tx_spage.html)
  curl -s -b "$jar" -c "$jar" -o /tmp/t1_tx_sresp.html -w '%{http_code}' -X POST "$BASE$url" "$@" --data-urlencode "$CTF=$C"
}
cpost() { # jar url referrer-page [data args...]
  local jar=$1 url=$2 ref=$3; shift 3
  curl -s -b "$jar" "$BASE$ref" -o /tmp/t1_tx_cpage.html
  local C=$(csrf /tmp/t1_tx_cpage.html)
  curl -s -b "$jar" -c "$jar" -o /tmp/t1_tx_cresp.html -w '%{http_code}' -X POST "$BASE$url" "$@" --data-urlencode "$CTF=$C"
}
cap_count() { ls "$CAP"/conn_*.txt 2>/dev/null | wc -l; }
wait_new_cap() { # previous_count -> newest capture text file once count grows
  local prev=$1 i=0
  while [ $i -lt 30 ]; do
    if [ "$(cap_count)" -gt "$prev" ]; then ls -t "$CAP"/conn_*.txt | head -1; return 0; fi
    sleep 1; i=$((i+1))
  done
  return 1
}
tax_rows_present() { # file class_subtotal tax class_subtotal tax (customer pages, Japanese)
  grep -q "$2" "$1" && grep -q "内消費税 $3" "$1" && grep -q "$4" "$1" && grep -q "内消費税 $5" "$1"
}
staff_tax_rows_present() { # file — the staff billing page is English
  grep -q "￥500" "$1" && grep -q "tax included: ￥37" "$1" && grep -q "￥5,100" "$1" && grep -q "tax included: ￥463" "$1"
}

echo "== setup"
admin_login $JA
CAT=$(create_category $JA "TX Cat $RUN" "TX Cat $RUN")
IA=$(create_item $JA "$CAT" "TX Eight $RUN" "TX Eight" 500 8 kitchen)
IB=$(create_item $JA "$CAT" "TX Ten $RUN" "TX Ten" 5100 10 kitchen)
IC=$(create_item $JA "$CAT" "TX TenYen $RUN" "TX TenYen" 10 8 kitchen)
ID=$(create_item $JA "$CAT" "TX OneYen $RUN" "TX OneYen" 1 10 kitchen)
[ -n "$IA" ] && [ -n "$IB" ] && [ -n "$IC" ] && [ -n "$ID" ] && ok "fixtures ready" || ng "fixtures ready"

basket_session() { # table_label [cart_out] -> echoes session id; basket A+B placed
  local token=$(create_table $JA "$1")
  curl -s -c $JC -o /dev/null $BASE/t/$token
  cpost $JC "/item/$IA/add" "/item/$IA" --data-urlencode "quantity=1" >/dev/null
  cpost $JC "/item/$IB/add" "/item/$IB" --data-urlencode "quantity=1" >/dev/null
  [ -n "$2" ] && curl -s -b $JC $BASE/cart -o "$2"
  cpost $JC /order /cart >/dev/null
  db1 "SELECT id FROM table_sessions WHERE table_id = (SELECT id FROM dining_tables WHERE label = '$1') ORDER BY id DESC LIMIT 1"
}

echo "== TX-01/02/03: cart rows + customer bill + staff billing (mixed basket)"
SID=$(basket_session "TX-T1-$RUN" /tmp/t1_tx_cart.html)
curl -s -b $JC $BASE/bill -o /tmp/t1_tx_custbill.html
curl -s -b $JA $BASE/admin/billing/$SID -o /tmp/t1_tx_staffbill.html
ALL=1
for f in /tmp/t1_tx_cart.html /tmp/t1_tx_custbill.html; do
  tax_rows_present $f "￥500" "￥37" "￥5,100" "￥463" || ALL=0
done
staff_tax_rows_present /tmp/t1_tx_staffbill.html || ALL=0
grep -q "￥5,600" /tmp/t1_tx_custbill.html || ALL=0
if [ "$ALL" = "1" ]; then
  ok "TX-01/02/03 cart, customer bill and staff billing all show 8% ￥500/￥37 and 10% ￥5,100/￥463, total ￥5,600"
else ng "TX-01/02/03 mixed basket figures"; fi

echo "== TX-08: freeze stores and shows the same figures"
spost $JA "/admin/billing/$SID/start" "/admin/billing/$SID" >/dev/null
FROZEN=$(db1 "SELECT frozen_tax_json FROM table_sessions WHERE id = $SID")
curl -s -b $JC $BASE/bill -o /tmp/t1_tx_frozenbill.html
curl -s -b $JA $BASE/admin/billing/$SID -o /tmp/t1_tx_frozenstaff.html
ALL=1
echo "$FROZEN" | grep -q '"gross":500' || ALL=0
echo "$FROZEN" | grep -q '"rate":8,"tax":37' || ALL=0
echo "$FROZEN" | grep -q '"gross":5100' || ALL=0
echo "$FROZEN" | grep -q '"rate":10,"tax":463' || ALL=0
tax_rows_present /tmp/t1_tx_frozenbill.html "￥500" "￥37" "￥5,100" "￥463" || ALL=0
staff_tax_rows_present /tmp/t1_tx_frozenstaff.html || ALL=0
if [ "$ALL" = "1" ]; then
  ok "TX-08 frozen_tax_json (v2) stores gross/rate/tax 500/8/37 and 5100/10/463 and both frozen views show them"
else ng "TX-08 frozen bill (json=$FROZEN)"; fi

echo "== TX-06: ESC/POS receipt bytes"
BEFORE=$(cap_count)
spost $JA "/admin/billing/$SID/pay" "/admin/billing/$SID" \
  --data-urlencode "method=cash" --data-urlencode "tendered_yen=5600" >/dev/null
NEWCAP=$(wait_new_cap $BEFORE)
if [ -n "$NEWCAP" ] && grep -q "領収書" "$NEWCAP" \
   && grep -q "8%対象" "$NEWCAP" && grep -q "内消費税 ￥37" "$NEWCAP" \
   && grep -q "10%対象" "$NEWCAP" && grep -q "内消費税 ￥463" "$NEWCAP" \
   && grep -q "￥5,600" "$NEWCAP"; then
  ok "TX-06 ESC/POS receipt shows 8%対象/￥37, 10%対象/￥463, 合計 ￥5,600"
else ng "TX-06 ESC/POS receipt (cap=$NEWCAP)"; fi

echo "== TX-04/05: per-class beats per-item; the ¥1 edge"
T2TOKEN=$(create_table $JA "TX-T2-$RUN")
curl -s -c $JC -o /dev/null $BASE/t/$T2TOKEN
cpost $JC "/item/$IC/add" "/item/$IC" --data-urlencode "quantity=3" >/dev/null
cpost $JC "/item/$ID/add" "/item/$ID" --data-urlencode "quantity=1" >/dev/null
curl -s -b $JC $BASE/cart -o /tmp/t1_tx_cart2.html
curl -s -b $JC $BASE/item/$IC -o /tmp/t1_tx_item10.html
if grep -q "￥30" /tmp/t1_tx_cart2.html && grep -q "内消費税 ￥2" /tmp/t1_tx_cart2.html \
   && grep -q "内消費税 ￥0" /tmp/t1_tx_cart2.html && grep -q "￥31" /tmp/t1_tx_cart2.html; then
  ok "TX-04/05 cart: 8% class ￥30 → ￥2 (per-class, not 0 per item), 10% class ￥1 → ￥0, total ￥31"
else ng "TX-04/05 disagreement basket"; fi
if grep -q "内消費税" /tmp/t1_tx_item10.html && grep -q "￥0" /tmp/t1_tx_item10.html; then
  ok "TX-04 the ¥10 item's own page keeps its single-item figure ￥0"
else ng "TX-04 item page figure"; fi

echo "== TX-07: StarPRNT receipt bytes (format switched on the setup page)"
# The strip below keeps tables+billing (W2): TX-07's own basket
# and billing steps run as this account after the format switch.
AID=$(db1 "SELECT id FROM staff WHERE email = '$ADMIN_EMAIL'")
ADMIN_PERMS_SAVED=$(db1 "SELECT permissions::text FROM staff WHERE id = $AID")
[ -n "$ADMIN_PERMS_SAVED" ] || ADMIN_PERMS_SAVED='{}'
curl -s -b $JA $BASE/admin/staff/$AID/edit -o /tmp/t1_tx_form.html
C=$(csrf /tmp/t1_tx_form.html)
GT=$(grep -o 'name="form_ticket" value="[^"]*"' /tmp/t1_tx_form.html | head -1 | sed 's/.*value="//;s/"$//')
curl -s -b $JA -c $JA -o /dev/null -X POST $BASE/admin/staff/$AID \
  --data-urlencode "display_name=$(db1 "SELECT display_name FROM staff WHERE id = $AID")" \
  --data-urlencode "email=$ADMIN_EMAIL" --data-urlencode "$PWF=" --data-urlencode "is_active=1" \
  --data-urlencode "perm_settings=1" --data-urlencode "perm_tables=1" --data-urlencode "perm_billing=1" \
  --data-urlencode "form_ticket=$GT" --data-urlencode "$CTF=$C"
curl -s -b $JA $BASE/admin/printers -o /tmp/t1_tx_form.html
C=$(csrf /tmp/t1_tx_form.html)
PT=$(grep -o 'name="form_ticket" value="[^"]*"' /tmp/t1_tx_form.html | head -1 | sed 's/.*value="//;s/"$//')
curl -s -b $JA -c $JA -o /dev/null -X POST $BASE/admin/printers \
  --data-urlencode "kitchen_channel=tcp" --data-urlencode "kitchen_host=127.0.0.1" \
  --data-urlencode "kitchen_port=9100" --data-urlencode "kitchen_mac=" --data-urlencode "kitchen_format=escpos" \
  --data-urlencode "counter_channel=tcp" --data-urlencode "counter_host=127.0.0.1" \
  --data-urlencode "counter_port=9100" --data-urlencode "counter_mac=" --data-urlencode "counter_format=starprnt" \
  --data-urlencode "cloudprnt_username=" --data-urlencode "cloudprnt_credential=" \
  --data-urlencode "form_ticket=$PT" --data-urlencode "$CTF=$C"
SID3=$(basket_session "TX-T3-$RUN")
spost $JA "/admin/billing/$SID3/start" "/admin/billing/$SID3" >/dev/null
BEFORE=$(cap_count)
spost $JA "/admin/billing/$SID3/pay" "/admin/billing/$SID3" \
  --data-urlencode "method=cash" --data-urlencode "tendered_yen=5600" >/dev/null
NEWCAP=$(wait_new_cap $BEFORE)
db "UPDATE printer_settings SET counter_format = NULL WHERE id = 1" >/dev/null
db "UPDATE staff SET permissions = '$ADMIN_PERMS_SAVED' WHERE id = $AID" >/dev/null
if [ -n "$NEWCAP" ] && grep -q "領収書" "$NEWCAP" \
   && grep -q "内消費税 ￥37" "$NEWCAP" && grep -q "内消費税 ￥463" "$NEWCAP" \
   && grep -q "￥5,600" "$NEWCAP"; then
  ok "TX-07 StarPRNT receipt shows the same ￥37 / ￥463 / ￥5,600 figures"
else ng "TX-07 StarPRNT receipt (cap=$NEWCAP)"; fi

result
