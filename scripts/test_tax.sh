#!/bin/bash
# Tax-calculation audit (workbook: docs/WORKBOOK_TAX.md,
# checks TX-01..TX-08; spec-alignment SA-2-08). Every
# expected figure is hand-computed from the OQ-1 rule —
# floor of the class total × rate / (100 + rate), once per
# class — never echoed from the app.
#
# Since DV-2 a table's phone orders are all eaten in, so
# every line is 10%: an 8% group on a table bill comes only
# from a register line toggled to takeout, which is how the
# mixed basket below is built. The per-class rounding edge
# (TX-04/05) runs on the takeout cart, where 8% and 10%
# still meet.
BASE=http://127.0.0.1:3200
. "$(dirname "$0")/lib.sh"

RUN=$(date +%Y%m%d-%H%M%S)
ROOT=$(cd "$(dirname "$0")/.." && pwd)
CAP=/tmp/t1_tx_cap_$RUN
mkdir -p "$CAP"
# Its own capture printer on its own port: the shared suite stub
# holds 9100, and the receipts must land in this suite's folder.
TXPORT=9107
python3 "$ROOT/scripts/fake_printer.py" "$CAP" $TXPORT > /tmp/t1_tx_fp_$RUN.log 2>&1 &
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
  curl -s -b "$jar" -c "$jar" -o /tmp/t1_tx_cresp.html -w '%{http_code}' -X POST "$BASE$url" "$@" --data-urlencode "$CTF=$C" $(order_confirm "$url" /tmp/t1_tx_cpage.html)
}
cap_count() { ls "$CAP"/conn_*.txt 2>/dev/null | wc -l; }
wait_receipt_cap() { # table_label -> the capture holding that table's receipt (found by content:
  # jobs left queued by other suites can reach the fake printer first)
  local i=0 f
  while [ $i -lt 30 ]; do
    f=$(grep -l "領収書" "$CAP"/conn_*.txt 2>/dev/null | xargs -r grep -l "テーブル $1" 2>/dev/null | head -1)
    if [ -n "$f" ]; then echo "$f"; return 0; fi
    sleep 1; i=$((i+1))
  done
  return 1
}
tax_rows_present() { # file class_subtotal tax class_subtotal tax (customer pages, Japanese)
  grep -q "$2" "$1" && grep -q "内消費税 $3" "$1" && grep -q "$4" "$1" && grep -q "内消費税 $5" "$1"
}
staff_tax_rows_present() { # file — the staff billing page is English
  # Read as shown: each figure sits in its own no-wrap span
  # (WORKBOOK_FIGURE_NOWRAP), so the spans are dropped first.
  local shown=/tmp/t1_tx_shown.html
  sed 's|<span class="fig">||g; s|</span>||g' "$1" > $shown
  grep -q "￥500" $shown && grep -q "tax included: ￥37" $shown && grep -q "￥5,600" $shown && grep -q "tax included: ￥509" $shown
}

echo "== setup"
admin_login $JA
db "UPDATE printer_settings SET kitchen_port = $TXPORT, counter_port = $TXPORT WHERE branch_id = $SUITE_BID" >/dev/null
CAT=$(create_category $JA "TX Cat $RUN" "TX Cat $RUN")
IA=$(create_item $JA "$CAT" "TX Eight $RUN" "TX Eight" 500 8 kitchen)
IB=$(create_item $JA "$CAT" "TX Ten $RUN" "TX Ten" 5100 10 kitchen)
IC=$(create_item $JA "$CAT" "TX TenYen $RUN" "TX TenYen" 10 8 kitchen)
ID=$(create_item $JA "$CAT" "TX OneYen $RUN" "TX OneYen" 1 10 kitchen)
[ -n "$IA" ] && [ -n "$IB" ] && [ -n "$IC" ] && [ -n "$ID" ] && ok "fixtures ready" || ng "fixtures ready"

basket_session() { # table_label [cart_out] -> echoes session id; phone basket A+B placed (both 10%)
  local token=$(create_table $JA "$1")
  curl -s -c $JC -o /dev/null $BASE/t/$token
  cpost $JC "/item/$IA/add" "/item/$IA" --data-urlencode "quantity=1" >/dev/null
  cpost $JC "/item/$IB/add" "/item/$IB" --data-urlencode "quantity=1" >/dev/null
  [ -n "$2" ] && curl -s -b $JC $BASE/cart -o "$2"
  cpost $JC /order /cart >/dev/null
  db1 "SELECT id FROM table_sessions WHERE table_id = (SELECT id FROM dining_tables WHERE label = '$1') ORDER BY id DESC LIMIT 1"
}
register_takeout_line() { # table_label — the register adds item A to the table, toggles it to takeout, places it
  local tid=$(db1 "SELECT id FROM dining_tables WHERE label = '$1' ORDER BY id DESC LIMIT 1")
  local sid=$(db1 "SELECT id FROM table_sessions WHERE table_id = $tid ORDER BY id DESC LIMIT 1")
  curl -s -b $JA "$BASE/admin/counter-entry?mode=dine_in&table_id=$tid" -o /dev/null
  spost $JA "/admin/counter-entry/item/$IA/add" "/admin/counter-entry/item/$IA?mode=dine_in&table_id=$tid" \
    --data-urlencode "mode=dine_in" --data-urlencode "table_id=$tid" --data-urlencode "quantity=1" >/dev/null
  local line=$(db1 "SELECT id FROM cart_lines WHERE table_session_id = $sid AND item_id = $IA ORDER BY id DESC LIMIT 1")
  spost $JA "/admin/counter-entry/line-tax-kind" "/admin/counter-entry?mode=dine_in&table_id=$tid" \
    --data-urlencode "mode=dine_in" --data-urlencode "table_id=$tid" \
    --data-urlencode "line_id=$line" --data-urlencode "tax_kind=takeout" >/dev/null
  spost $JA "/admin/counter-entry/place" "/admin/counter-entry?mode=dine_in&table_id=$tid" \
    --data-urlencode "mode=dine_in" --data-urlencode "table_id=$tid" >/dev/null
}

echo "== TX-01/02/03: cart rows + customer bill + staff billing (mixed basket)"
# Phone: A (￥500, reduced) + B (￥5,100, standard), both
# eaten in -> one 10% class ￥5,600, tax floor(5600×10/110)
# = ￥509. Register: A again, toggled to takeout -> 8% class
# ￥500, tax floor(500×8/108) = ￥37. Bill ￥6,100.
SID=$(basket_session "TX-T1-$RUN" /tmp/t1_tx_cart.html)
register_takeout_line "TX-T1-$RUN"
curl -s -b $JC $BASE/bill -o /tmp/t1_tx_custbill.html
curl -s -b $JA $BASE/admin/billing/$SID -o /tmp/t1_tx_staffbill.html
ALL=1
grep -q "10%対象" /tmp/t1_tx_cart.html && grep -q "内消費税 ￥509" /tmp/t1_tx_cart.html \
  && ! grep -q "8%対象" /tmp/t1_tx_cart.html || ALL=0
tax_rows_present /tmp/t1_tx_custbill.html "￥500" "￥37" "￥5,600" "￥509" || ALL=0
staff_tax_rows_present /tmp/t1_tx_staffbill.html || ALL=0
grep -q "￥6,100" /tmp/t1_tx_custbill.html || ALL=0
if [ "$ALL" = "1" ]; then
  ok "TX-01/02/03 phone cart is all 10% (￥5,600/￥509); bill and staff billing show 10% ￥5,600/￥509 and the register's takeout line at 8% ￥500/￥37, total ￥6,100"
else ng "TX-01/02/03 mixed basket figures"; fi

echo "== TX-08: freeze stores and shows the same figures"
spost $JA "/admin/billing/$SID/start" "/admin/billing/$SID" >/dev/null
FROZEN=$(db1 "SELECT frozen_tax_json FROM table_sessions WHERE id = $SID")
curl -s -b $JC $BASE/bill -o /tmp/t1_tx_frozenbill.html
curl -s -b $JA $BASE/admin/billing/$SID -o /tmp/t1_tx_frozenstaff.html
ALL=1
echo "$FROZEN" | grep -q '"gross":500' || ALL=0
echo "$FROZEN" | grep -q '"rate":8,"tax":37' || ALL=0
echo "$FROZEN" | grep -q '"gross":5600' || ALL=0
echo "$FROZEN" | grep -q '"rate":10,"tax":509' || ALL=0
tax_rows_present /tmp/t1_tx_frozenbill.html "￥500" "￥37" "￥5,600" "￥509" || ALL=0
staff_tax_rows_present /tmp/t1_tx_frozenstaff.html || ALL=0
if [ "$ALL" = "1" ]; then
  ok "TX-08 frozen_tax_json (v2) stores gross/rate/tax 500/8/37 and 5600/10/509 and both frozen views show them"
else ng "TX-08 frozen bill (json=$FROZEN)"; fi

echo "== TX-06: ESC/POS receipt bytes"
RECEIPT_TABLE="TX-T1-$RUN"
BEFORE=$(cap_count)
spost $JA "/admin/billing/$SID/pay" "/admin/billing/$SID" \
  --data-urlencode "method=cash" --data-urlencode "tendered_yen=6100" >/dev/null
NEWCAP=$(wait_receipt_cap "$RECEIPT_TABLE")
if [ -n "$NEWCAP" ] && grep -q "領収書" "$NEWCAP" \
   && grep -q "8%対象" "$NEWCAP" && grep -q "内消費税 ￥37" "$NEWCAP" \
   && grep -q "10%対象" "$NEWCAP" && grep -q "内消費税 ￥509" "$NEWCAP" \
   && cap_drawn "$NEWCAP" item 48 "TX Eight $RUN" "×1 ※" "￥500" && grep -q "※は軽減税率対象です" "$NEWCAP" \
   && grep -q "￥6,100" "$NEWCAP"; then
  ok "TX-06 ESC/POS receipt shows 8%対象/￥37 with ※, 10%対象/￥509, 合計 ￥6,100"
else ng "TX-06 ESC/POS receipt (cap=$NEWCAP)"; fi

echo "== TX-04/05: per-class beats per-item; the ¥1 edge (takeout cart)"
JT=/tmp/t1_tx_takeout.txt; rm -f $JT
takeout_enter $JT; curl -s -b $JT -c $JT -o /dev/null $BASE/takeout
cpost $JT "/takeout/item/$IC/add" "/takeout/item/$IC" --data-urlencode "quantity=3" >/dev/null
cpost $JT "/takeout/item/$ID/add" "/takeout/item/$ID" --data-urlencode "quantity=1" >/dev/null
curl -s -b $JT $BASE/takeout/cart -o /tmp/t1_tx_cart2.html
curl -s -b $JT $BASE/takeout/item/$IC -o /tmp/t1_tx_item10.html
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
# The role is saved and restored with the permissions: the
# stripping edit below saves the account as Custom (a role's
# bundle would override the ticked set), and an account left
# Custom loses its branch reach (DV-4).
ADMIN_PERMS_SAVED=$(db1 "SELECT permissions::text FROM staff WHERE id = $AID")
[ -n "$ADMIN_PERMS_SAVED" ] || ADMIN_PERMS_SAVED='{}'
ADMIN_ROLE_SAVED=$(db1 "SELECT coalesce(role, '') FROM staff WHERE id = $AID")
# The stripped (Custom) account loses its branch reach (DV-4) and
# works only in its home, so it is homed in the suite branch while
# stripped; the home is restored with the role.
ADMIN_HOME_SAVED=$(db1 "SELECT home_branch_id FROM staff WHERE id = $AID")
curl -s -b $JA $BASE/admin/staff/$AID/edit -o /tmp/t1_tx_form.html
C=$(csrf /tmp/t1_tx_form.html)
GT=$(grep -o 'name="form_ticket" value="[^"]*"' /tmp/t1_tx_form.html | head -1 | sed 's/.*value="//;s/"$//')
curl -s -b $JA -c $JA -o /dev/null -X POST $BASE/admin/staff/$AID --data-urlencode "home_branch_id=$SUITE_BID" \
  --data-urlencode "display_name=$(db1 "SELECT display_name FROM staff WHERE id = $AID")" \
  --data-urlencode "email=$ADMIN_EMAIL" --data-urlencode "$PWF=" --data-urlencode "is_active=1" \
  --data-urlencode "perm_settings=1" --data-urlencode "perm_tables=1" --data-urlencode "perm_billing=1" \
  --data-urlencode "form_ticket=$GT" --data-urlencode "$CTF=$C"
curl -s -b $JA $BASE/admin/printers -o /tmp/t1_tx_form.html
C=$(csrf /tmp/t1_tx_form.html)
PT=$(grep -o 'name="form_ticket" value="[^"]*"' /tmp/t1_tx_form.html | head -1 | sed 's/.*value="//;s/"$//')
curl -s -b $JA -c $JA -o /dev/null -X POST $BASE/admin/printers \
  --data-urlencode "kitchen_channel=tcp" --data-urlencode "kitchen_host=127.0.0.1" \
  --data-urlencode "kitchen_port=$TXPORT" --data-urlencode "kitchen_mac=" --data-urlencode "kitchen_format=escpos" \
  --data-urlencode "counter_channel=tcp" --data-urlencode "counter_host=127.0.0.1" \
  --data-urlencode "counter_port=$TXPORT" --data-urlencode "counter_mac=" --data-urlencode "counter_format=starprnt" \
  --data-urlencode "cloudprnt_username=" --data-urlencode "cloudprnt_credential=" \
  --data-urlencode "form_ticket=$PT" --data-urlencode "$CTF=$C"
# SA-2-08: a phone-only table bill — reduced A eaten in and
# standard B — is one 10% class ￥5,600 with ￥509 tax and
# no reduced-rate marker on the receipt.
SID3=$(basket_session "TX-T3-$RUN")
RECEIPT_TABLE="TX-T3-$RUN"
spost $JA "/admin/billing/$SID3/start" "/admin/billing/$SID3" >/dev/null
BEFORE=$(cap_count)
spost $JA "/admin/billing/$SID3/pay" "/admin/billing/$SID3" \
  --data-urlencode "method=cash" --data-urlencode "tendered_yen=5600" >/dev/null
NEWCAP=$(wait_receipt_cap "$RECEIPT_TABLE")
db "UPDATE printer_settings SET counter_format = NULL WHERE branch_id = $SUITE_BID" >/dev/null
db "UPDATE staff SET permissions = '$ADMIN_PERMS_SAVED', role = NULLIF('$ADMIN_ROLE_SAVED', ''), home_branch_id = $ADMIN_HOME_SAVED WHERE id = $AID" >/dev/null
if [ -n "$NEWCAP" ] && grep -q "領収書" "$NEWCAP" \
   && grep -q "10%対象" "$NEWCAP" && grep -q "内消費税 ￥509" "$NEWCAP" \
   && ! grep -q "8%対象" "$NEWCAP" && ! grep -q "※" "$NEWCAP" \
   && cap_drawn "$NEWCAP" item 46 "TX Eight $RUN" "×1" "￥500" \
   && grep -q "￥5,600" "$NEWCAP"; then
  ok "TX-07 / SA-2-08 StarPRNT receipt: one 10% class ￥5,600 / ￥509, no 8% class, no ※"
else ng "TX-07 / SA-2-08 StarPRNT receipt (cap=$NEWCAP)"; fi

result
