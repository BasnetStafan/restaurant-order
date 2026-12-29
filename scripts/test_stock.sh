#!/bin/bash
# Product stock (W6, workbook: docs/workbooks/WORKBOOK_STOCK.md,
# checks S-01..S-16). Expected results are hand-computed from
# the fixture counts below, never echoed from the app: stock
# never touches a price, a total, or a tax figure anywhere in
# this suite — the order totals asserted are the plain
# price x quantity sums.
#
# Fixture choreography (each item's count is independent):
#   SA (500): 5 -dine-in 2-> 3 -takeout 1-> 2 -register 1-> 1
#             -drain 1-> 0, then the S-04 refusals; S-12 sets
#             it to 3 with threshold 3 (low) for the admin
#             display checks.
#   SB (300): S-05 gate at 2 -> checkout -> 0; S-07 set 4,
#             dine-in 2, staff cancel -> back to 4; S-09 set
#             stays 4, dine-in 1, bill void -> back to 4.
#   SC (400): S-06 race at 1 -> 0; S-14 set 0 for the
#             sold-out display parity checks.
#   SD (200): untracked; S-11 adjustments walk it
#             NULL -> 10 -> 15 -> 11 -> 9 -> NULL; S-14
#             manual-flag parity.
#   SE (600): S-08 set 3, dine-in 1, served, comp -> stays
#             2; S-09 dine-in 1, served, bill void -> stays
#             1; S-15 set 5, dine-in 2, served, paid, item
#             return -> stays 3.
#   SF (350): S-16 register order with a custom line -> 5-1=4.
#   SG (450): created inside branch 2 for S-13 isolation.
BASE=http://127.0.0.1:3200
. "$(dirname "$0")/lib.sh"

RUN=$(date +%Y%m%d-%H%M%S)
JA=/tmp/t1_st_admin.txt
JM=/tmp/t1_st_manager.txt
JC=/tmp/t1_st_cust.txt
JC2=/tmp/t1_st_cust2.txt
JT=/tmp/t1_st_take.txt
JT2=/tmp/t1_st_take2.txt

spost() { # jar url referrer-page [data args...]
  local jar=$1 url=$2 ref=$3; shift 3
  curl -s -b "$jar" "$BASE$ref" -o /tmp/t1_st_spage.html
  local C=$(csrf /tmp/t1_st_spage.html)
  local T=$(grep -o 'name="form_ticket" value="[^"]*"' /tmp/t1_st_spage.html | head -1 | sed 's/.*value="//;s/"$//')
  local ARGS=("$@")
  [ -n "$T" ] && ARGS+=(--data-urlencode "form_ticket=$T")
  curl -s -b "$jar" -c "$jar" -o /tmp/t1_st_sresp.html -w '%{http_code}' -X POST "$BASE$url" "${ARGS[@]}" --data-urlencode "$CTF=$C"
}
cpost() { # jar url referrer-page [data args...]
  local jar=$1 url=$2 ref=$3; shift 3
  curl -s -b "$jar" "$BASE$ref" -o /tmp/t1_st_cpage.html
  local C=$(csrf /tmp/t1_st_cpage.html)
  curl -s -b "$jar" -c "$jar" -o /tmp/t1_st_cresp.html -w '%{http_code}' -X POST "$BASE$url" "$@" --data-urlencode "$CTF=$C" $(order_confirm "$url" /tmp/t1_st_cpage.html)
}
stock_of() { db1 "SELECT COALESCE(stock_quantity::text, 'NULL') FROM menu_items WHERE id = $1"; }
sale_sum() { db1 "SELECT COALESCE(sum(delta), 0) FROM stock_movements WHERE item_id = $1 AND kind = 'sale'"; }
restore_count() { db1 "SELECT count(*) FROM stock_movements WHERE order_id = $1 AND kind = 'restore'"; }
# One stock adjustment through the real endpoint; echoes the
# redirect Location so refusals (which ride ?error= / the
# editor's ?stock_error=) are assertable.
adjust() { # item_id action quantity reason [from]
  curl -s -b $JA $BASE/admin/items -o /tmp/t1_st_page.html
  local C=$(csrf /tmp/t1_st_page.html)
  curl -s -b $JA -c $JA -D - -o /dev/null -X POST $BASE/admin/items/$1/stock \
    --data-urlencode "action=$2" --data-urlencode "quantity=$3" \
    --data-urlencode "reason=$4" --data-urlencode "from=${5:-}" \
    --data-urlencode "$CTF=$C" | grep -i '^location:' | tr -d '\r' | awk '{print $2}'
}
set_stock() { adjust $1 set $2 "suite setup $RUN" >/dev/null; }
new_session() { # jar label -> echoes session id; sets TOKEN global
  TOKEN=$(create_table $JA "$2")
  curl -s -c "$1" -o /dev/null $BASE/t/$TOKEN
  db1 "SELECT s.id FROM table_sessions s JOIN dining_tables t ON t.id = s.table_id WHERE t.label = '$2' ORDER BY s.id DESC LIMIT 1"
}
takeout_checkout() { # jar phone
  cpost $1 /takeout/checkout /takeout/cart \
    --data-urlencode "name=ST Guest $RUN" --data-urlencode "phone=$2" \
    --data-urlencode "payment_method=pickup" >/dev/null
  db1 "SELECT id FROM orders WHERE kind = 'takeout' AND customer_phone = '$2' ORDER BY id DESC LIMIT 1"
}

echo "== setup: fixtures, a register_admin manager, stock levels"
admin_login $JA
CAT=$(create_category $JA "ST Cat $RUN" "ST Cat $RUN")
SA=$(create_item $JA "$CAT" "ST A $RUN" "ST A EN $RUN" 500 10 kitchen)
SB=$(create_item $JA "$CAT" "ST B $RUN" "ST B EN $RUN" 300 10 kitchen)
SC=$(create_item $JA "$CAT" "ST C $RUN" "ST C EN $RUN" 400 10 kitchen)
SD=$(create_item $JA "$CAT" "ST D $RUN" "ST D EN $RUN" 200 10 kitchen)
SE=$(create_item $JA "$CAT" "ST E $RUN" "ST E EN $RUN" 600 10 kitchen)
SF=$(create_item $JA "$CAT" "ST F $RUN" "ST F EN $RUN" 350 10 kitchen)
curl -s -b $JA $BASE/admin/staff/new -o /tmp/t1_st_page.html
C=$(csrf /tmp/t1_st_page.html)
curl -s -b $JA -c $JA -o /dev/null -X POST $BASE/admin/staff --data-urlencode "home_branch_id=$SUITE_BID" \
  --data-urlencode "display_name=ST Manager $RUN" --data-urlencode "email=st-mgr-$RUN@example.com" \
  --data-urlencode "$PWF=ManagerPass-$RUN" --data-urlencode "$CTF=$C"
MID=$(db1 "SELECT id FROM staff WHERE email = 'st-mgr-$RUN@example.com' ORDER BY id DESC LIMIT 1")
curl -s -b $JA $BASE/admin/staff/$MID/edit -o /tmp/t1_st_page.html
C=$(csrf /tmp/t1_st_page.html)
T=$(grep -o 'name="form_ticket" value="[^"]*"' /tmp/t1_st_page.html | head -1 | sed 's/.*value="//;s/"$//')
curl -s -b $JA -c $JA -o /dev/null -X POST $BASE/admin/staff/$MID --data-urlencode "home_branch_id=$SUITE_BID" \
  --data-urlencode "display_name=ST Manager $RUN" --data-urlencode "email=st-mgr-$RUN@example.com" \
  --data-urlencode "$PWF=" --data-urlencode "is_active=1" \
  --data-urlencode "perm_order_update=1" --data-urlencode "perm_register_admin=1" \
  --data-urlencode "perm_billing=1" --data-urlencode "perm_menu=1" \
  --data-urlencode "form_ticket=$T" --data-urlencode "$CTF=$C"
staff_login $JM "st-mgr-$RUN@example.com" "ManagerPass-$RUN"
set_stock $SA 5; set_stock $SB 2; set_stock $SC 1; set_stock $SE 3; set_stock $SF 5
if [ "$(stock_of $SA)" = "5" ] && [ "$(stock_of $SD)" = "NULL" ] && [ -n "$MID" ]; then
  ok "setup items created; SA tracked at 5, SD untracked, manager ready"
else ng "setup (SA=$(stock_of $SA) SD=$(stock_of $SD) MID=$MID)"; fi

echo "== S-01: dine-in placement decrements"
SID1=$(new_session $JC "ST1-$RUN")
cpost $JC "/item/$SA/add" "/item/$SA" --data-urlencode "quantity=2" >/dev/null
cpost $JC /order /cart >/dev/null
OID1=$(db1 "SELECT id FROM orders WHERE table_session_id = $SID1 ORDER BY id DESC LIMIT 1")
if [ "$(stock_of $SA)" = "3" ] && [ "$(sale_sum $SA)" = "-2" ]; then
  ok "S-01 dine-in order of 2 takes SA 5 -> 3, one sale movement of -2"
else ng "S-01 dine-in decrement (stock=$(stock_of $SA) salesum=$(sale_sum $SA))"; fi

echo "== S-02: takeout placement decrements"
takeout_enter $JT; curl -s -b $JT -c $JT -o /dev/null $BASE/takeout
cpost $JT "/takeout/item/$SA/add" "/takeout/item/$SA" --data-urlencode "quantity=1" >/dev/null
OID2=$(takeout_checkout $JT 09011110001)
if [ "$(stock_of $SA)" = "2" ] && [ "$(sale_sum $SA)" = "-3" ]; then
  ok "S-02 takeout order of 1 takes SA 3 -> 2"
else ng "S-02 takeout decrement (stock=$(stock_of $SA) salesum=$(sale_sum $SA))"; fi

echo "== S-03: register placement decrements"
curl -s -b $JM "$BASE/admin/counter-entry?mode=takeout" -o /dev/null
ensure_takeout_draft $MID
D3=$(db1 "SELECT id FROM register_drafts WHERE staff_id = $MID ORDER BY id DESC LIMIT 1")
spost $JM "/admin/counter-entry/item/$SA/add" "/admin/counter-entry?mode=takeout&draft_id=$D3" \
  --data-urlencode "mode=takeout" --data-urlencode "draft_id=$D3" --data-urlencode "quantity=1" >/dev/null
spost $JM "/admin/counter-entry/place" "/admin/counter-entry?mode=takeout&draft_id=$D3" \
  --data-urlencode "mode=takeout" --data-urlencode "draft_id=$D3" \
  --data-urlencode "name=ST Reg $RUN" --data-urlencode "phone=09011110002" >/dev/null
OID3=$(db1 "SELECT id FROM orders WHERE kind = 'takeout' AND entered_by_staff_id = $MID ORDER BY id DESC LIMIT 1")
if [ "$(stock_of $SA)" = "1" ] && [ "$(sale_sum $SA)" = "-4" ]; then
  ok "S-03 register order of 1 takes SA 2 -> 1"
else ng "S-03 register decrement (stock=$(stock_of $SA) salesum=$(sale_sum $SA))"; fi

echo "== S-04: at zero, every flow refuses"
takeout_enter $JT2; curl -s -b $JT2 -c $JT2 -o /dev/null $BASE/takeout
cpost $JT2 "/takeout/item/$SA/add" "/takeout/item/$SA" --data-urlencode "quantity=1" >/dev/null
OID4=$(takeout_checkout $JT2 09011110003)
[ "$(stock_of $SA)" = "0" ] && ok "setup SA drained to 0" || ng "setup SA drain (stock=$(stock_of $SA))"
SID4=$(new_session $JC2 "ST4-$RUN")
cpost $JC2 "/item/$SA/add" "/item/$SA" --data-urlencode "quantity=1" >/dev/null
LINES4=$(db1 "SELECT count(*) FROM cart_lines WHERE table_session_id = $SID4 AND item_id = $SA")
if [ "$LINES4" = "0" ] && grep -q "現在ご注文いただけません" /tmp/t1_st_cresp.html; then
  ok "S-04 dine-in add at 0 refused with the unavailable message, no cart line"
else ng "S-04 dine-in refusal (lines=$LINES4)"; fi
takeout_enter $JT; curl -s -b $JT -c $JT -o /dev/null $BASE/takeout
cpost $JT "/takeout/item/$SA/add" "/takeout/item/$SA" --data-urlencode "quantity=1" >/dev/null
if grep -q "現在ご注文いただけません" /tmp/t1_st_cresp.html; then
  ok "S-04 takeout add at 0 refused with the unavailable message"
else ng "S-04 takeout refusal"; fi
curl -s -b $JM "$BASE/admin/counter-entry?mode=takeout" -o /dev/null
ensure_takeout_draft $MID
D4=$(db1 "SELECT id FROM register_drafts WHERE staff_id = $MID ORDER BY id DESC LIMIT 1")
spost $JM "/admin/counter-entry/item/$SA/add" "/admin/counter-entry?mode=takeout&draft_id=$D4" \
  --data-urlencode "mode=takeout" --data-urlencode "draft_id=$D4" --data-urlencode "quantity=1" >/dev/null
LINES4R=$(db1 "SELECT count(*) FROM cart_lines WHERE draft_id = $D4 AND item_id = $SA")
if [ "$LINES4R" = "0" ] && [ "$(stock_of $SA)" = "0" ]; then
  ok "S-04 register add at 0 refused, no draft line, stock untouched"
else ng "S-04 register refusal (lines=$LINES4R stock=$(stock_of $SA))"; fi

echo "== S-05: the cart quantity gate"
takeout_enter $JT; curl -s -b $JT -c $JT -o /dev/null $BASE/takeout
cpost $JT "/takeout/item/$SB/add" "/takeout/item/$SB" --data-urlencode "quantity=2" >/dev/null
cpost $JT "/takeout/item/$SB/add" "/takeout/item/$SB" --data-urlencode "quantity=1" >/dev/null
GATE5=$(grep -c "現在ご注文いただけません" /tmp/t1_st_cresp.html)
OID5=$(takeout_checkout $JT 09011110005)
Q5=$(db1 "SELECT quantity FROM order_items WHERE order_id = $OID5 AND item_id = $SB")
if [ "$GATE5" -ge 1 ] && [ "$Q5" = "2" ] && [ "$(stock_of $SB)" = "0" ]; then
  ok "S-05 a third unit over stock 2 is refused at add; the cart's 2 place and take SB to 0"
else ng "S-05 cart gate (gate=$GATE5 qty=$Q5 stock=$(stock_of $SB))"; fi

echo "== S-06: two checkouts race for the last unit"
ORDWM6=$(db1 "SELECT COALESCE(max(id), 0) FROM orders")
takeout_enter $JT; curl -s -b $JT -c $JT -o /dev/null $BASE/takeout
cpost $JT "/takeout/item/$SC/add" "/takeout/item/$SC" --data-urlencode "quantity=1" >/dev/null
takeout_enter $JT2; curl -s -b $JT2 -c $JT2 -o /dev/null $BASE/takeout
cpost $JT2 "/takeout/item/$SC/add" "/takeout/item/$SC" --data-urlencode "quantity=1" >/dev/null
curl -s -b $JT $BASE/takeout/cart -o /tmp/t1_st_cart1.html; C1=$(csrf /tmp/t1_st_cart1.html)
curl -s -b $JT2 $BASE/takeout/cart -o /tmp/t1_st_cart2.html; C2=$(csrf /tmp/t1_st_cart2.html)
curl -s -b $JT -c $JT -o /dev/null -X POST $BASE/takeout/checkout \
  --data-urlencode "name=ST Race1 $RUN" --data-urlencode "phone=09077770001" \
  --data-urlencode "payment_method=pickup" --data-urlencode "$CTF=$C1" $(order_confirm /takeout/checkout /tmp/t1_st_cart1.html) &
P1=$!
curl -s -b $JT2 -c $JT2 -o /dev/null -X POST $BASE/takeout/checkout \
  --data-urlencode "name=ST Race2 $RUN" --data-urlencode "phone=09077770002" \
  --data-urlencode "payment_method=pickup" --data-urlencode "$CTF=$C2" $(order_confirm /takeout/checkout /tmp/t1_st_cart2.html) &
P2=$!
wait $P1 $P2
RACE_ORDERS=$(db1 "SELECT count(*) FROM orders WHERE id > $ORDWM6 AND customer_phone IN ('09077770001', '09077770002')")
if [ "$RACE_ORDERS" = "1" ] && [ "$(stock_of $SC)" = "0" ] && [ "$(sale_sum $SC)" = "-1" ]; then
  ok "S-06 exactly one racer wins the last unit; stock 0, never negative; one sale of -1"
else ng "S-06 race (orders=$RACE_ORDERS stock=$(stock_of $SC) salesum=$(sale_sum $SC))"; fi

echo "== S-07: staff cancel of an unserved order restores"
set_stock $SB 4
SID7=$(new_session $JC "ST7-$RUN")
cpost $JC "/item/$SB/add" "/item/$SB" --data-urlencode "quantity=2" >/dev/null
cpost $JC /order /cart >/dev/null
OID7=$(db1 "SELECT id FROM orders WHERE table_session_id = $SID7 ORDER BY id DESC LIMIT 1")
[ "$(stock_of $SB)" = "2" ] && ok "setup SB at 2 after placing 2" || ng "setup S-07 (stock=$(stock_of $SB))"
spost $JA "/admin/orders/$OID7/cancel" "/admin/orders" --data-urlencode "reason=ST cancel $RUN" >/dev/null
if [ "$(stock_of $SB)" = "4" ] && [ "$(restore_count $OID7)" = "1" ]; then
  ok "S-07 cancelling a placed order restores its 2 units with a restore movement"
else ng "S-07 restore on cancel (stock=$(stock_of $SB) restores=$(restore_count $OID7))"; fi

echo "== S-08 / SA-3-06: a comp after served does NOT restore"
SID8=$(new_session $JC "ST8-$RUN")
cpost $JC "/item/$SE/add" "/item/$SE" --data-urlencode "quantity=1" >/dev/null
cpost $JC /order /cart >/dev/null
OID8=$(db1 "SELECT id FROM orders WHERE table_session_id = $SID8 ORDER BY id DESC LIMIT 1")
spost $JA "/admin/orders/$OID8/advance" "/admin/orders" --data-urlencode "to=cooking" >/dev/null
spost $JA "/admin/orders/$OID8/advance" "/admin/orders" --data-urlencode "to=served" >/dev/null
# DV-3: a served order is no longer cancelled from the
# board; register_admin removes it from the bill (comp).
spost $JM "/admin/billing/$SID8/comp" "/admin/billing/$SID8" \
  --data-urlencode "order_id=$OID8" --data-urlencode "reason=ST served comp $RUN" >/dev/null
if [ "$(db1 "SELECT status FROM orders WHERE id = $OID8")" = "cancelled" ] \
   && [ "$(stock_of $SE)" = "2" ] && [ "$(restore_count $OID8)" = "0" ]; then
  ok "S-08 SA-3-06 comping a served order cancels it and keeps the decrement (the food was made)"
else ng "S-08 SA-3-06 comp without restore (status $(db1 "SELECT status FROM orders WHERE id = $OID8"), stock=$(stock_of $SE) restores=$(restore_count $OID8))"; fi

echo "== S-09: whole-bill void follows the same boundary"
SID9=$(new_session $JC "ST9-$RUN")
cpost $JC "/item/$SB/add" "/item/$SB" --data-urlencode "quantity=1" >/dev/null
cpost $JC /order /cart >/dev/null
OID9=$(db1 "SELECT id FROM orders WHERE table_session_id = $SID9 ORDER BY id DESC LIMIT 1")
spost $JM "/admin/billing/$SID9/start" "/admin/billing/$SID9" >/dev/null
# A void is for a settled bill (WORKBOOK_SAFETY_FIXES SF-04): settle first.
spost $JM "/admin/billing/$SID9/pay" "/admin/billing/$SID9" --data-urlencode "method=card_external" >/dev/null
spost $JM "/admin/billing/$SID9/void" "/admin/billing/$SID9" --data-urlencode "reason=ST void $RUN" >/dev/null
if [ "$(stock_of $SB)" = "4" ] && [ "$(restore_count $OID9)" = "1" ] \
   && [ "$(db1 "SELECT status FROM orders WHERE id = $OID9")" = "voided" ]; then
  ok "S-09 voiding a bill whose order is unserved restores its unit"
else ng "S-09 void unserved (stock=$(stock_of $SB) restores=$(restore_count $OID9))"; fi
SID9B=$(new_session $JC "ST9B-$RUN")
cpost $JC "/item/$SE/add" "/item/$SE" --data-urlencode "quantity=1" >/dev/null
cpost $JC /order /cart >/dev/null
OID9B=$(db1 "SELECT id FROM orders WHERE table_session_id = $SID9B ORDER BY id DESC LIMIT 1")
spost $JA "/admin/orders/$OID9B/advance" "/admin/orders" --data-urlencode "to=cooking" >/dev/null
spost $JA "/admin/orders/$OID9B/advance" "/admin/orders" --data-urlencode "to=served" >/dev/null
spost $JM "/admin/billing/$SID9B/start" "/admin/billing/$SID9B" >/dev/null
spost $JM "/admin/billing/$SID9B/pay" "/admin/billing/$SID9B" --data-urlencode "method=card_external" >/dev/null
spost $JM "/admin/billing/$SID9B/void" "/admin/billing/$SID9B" --data-urlencode "reason=ST void served $RUN" >/dev/null
if [ "$(stock_of $SE)" = "1" ] && [ "$(restore_count $OID9B)" = "0" ] \
   && [ "$(db1 "SELECT status FROM orders WHERE id = $OID9B")" = "voided" ]; then
  ok "S-09 voiding a bill whose order was served does NOT restore"
else ng "S-09 void served (stock=$(stock_of $SE) restores=$(restore_count $OID9B))"; fi

admin_login $JA
staff_login $JM "st-mgr-$RUN@example.com" "ManagerPass-$RUN"

echo "== S-11: adjustments — arithmetic, kinds, refusals, audit"
LOC=$(adjust $SD add 3 "too early $RUN")
[ "$(stock_of $SD)" = "NULL" ] && echo "$LOC" | grep -q "error=" \
  && ok "S-11 add on an untracked item is refused (set a level first)" \
  || ng "S-11 add untracked (loc=$LOC stock=$(stock_of $SD))"
LOC=$(adjust $SD set 10 "first count $RUN")
[ "$(stock_of $SD)" = "10" ] && [ "$LOC" = "/admin/items" ] \
  && ok "S-11 set starts tracking at 10 and returns to the list" \
  || ng "S-11 set (loc=$LOC stock=$(stock_of $SD))"
adjust $SD add 5 "delivery $RUN" >/dev/null
adjust $SD subtract 4 "recount $RUN" >/dev/null
adjust $SD waste 2 "dropped tray $RUN" >/dev/null
WASTE=$(db1 "SELECT delta FROM stock_movements WHERE item_id = $SD AND kind = 'waste' ORDER BY id DESC LIMIT 1")
if [ "$(stock_of $SD)" = "9" ] && [ "$WASTE" = "-2" ]; then
  ok "S-11 add 5, subtract 4, waste 2 walk the count 10 -> 15 -> 11 -> 9; waste has its own kind"
else ng "S-11 arithmetic (stock=$(stock_of $SD) waste=$WASTE)"; fi
LOC=$(adjust $SD subtract 99 "too many $RUN")
[ "$(stock_of $SD)" = "9" ] && echo "$LOC" | grep -q "error=" \
  && ok "S-11 subtracting more than the count is refused, count unchanged" \
  || ng "S-11 over-subtract (loc=$LOC stock=$(stock_of $SD))"
LOC=$(adjust $SD add 1 "")
[ "$(stock_of $SD)" = "9" ] && echo "$LOC" | grep -q "error=" \
  && ok "S-11 an adjustment without a reason is refused" \
  || ng "S-11 reason required (loc=$LOC stock=$(stock_of $SD))"
LOC=$(adjust $SD subtract 99 "editor probe $RUN" edit)
echo "$LOC" | grep -q "stock_error=" \
  && ok "S-11 a refusal from the editor's form returns to the editor with its banner" \
  || ng "S-11 editor redirect (loc=$LOC)"
adjust $SD stop 0 "no longer counted $RUN" >/dev/null
STOPNOTE=$(db1 "SELECT note FROM stock_movements WHERE item_id = $SD ORDER BY id DESC LIMIT 1")
AUDITS=$(db1 "SELECT count(*) FROM staff_audit_logs WHERE action = 'menu_item.stock_adjust' AND target_id = $SD")
if [ "$(stock_of $SD)" = "NULL" ] && echo "$STOPNOTE" | grep -q "stopped tracking at 9" && [ "$AUDITS" -ge 5 ]; then
  ok "S-11 stop tracking clears the count, the ledger note keeps the last level, every success is audited ($AUDITS)"
else ng "S-11 stop (stock=$(stock_of $SD) note=$STOPNOTE audits=$AUDITS)"; fi

echo "== S-12: low-stock threshold, list badge + filter, dashboard alert"
set_stock $SA 3
curl -s -b $JA $BASE/admin/items/$SA/edit -o /tmp/t1_st_page.html
C=$(csrf /tmp/t1_st_page.html)
T=$(grep -o 'name="form_ticket" value="[^"]*"' /tmp/t1_st_page.html | head -1 | sed 's/.*value="//;s/"$//')
CAT12=$(db1 "SELECT category_id FROM menu_items WHERE id = $SA")
curl -s -b $JA -c $JA -o /dev/null -X POST $BASE/admin/items/$SA \
  --data-urlencode "category_id=$CAT12" --data-urlencode "name=ST A $RUN" \
  --data-urlencode "name_en=ST A EN $RUN" --data-urlencode "description=" \
  --data-urlencode "description_en=" --data-urlencode "price_yen=500" \
  --data-urlencode "tax_class=standard" --data-urlencode "printer_target=kitchen" \
  --data-urlencode "display_order=0" --data-urlencode "is_active=1" \
  --data-urlencode "highlight=" --data-urlencode "low_stock_threshold=3" \
  --data-urlencode "form_ticket=$T" --data-urlencode "$CTF=$C"
[ "$(db1 "SELECT COALESCE(low_stock_threshold::text, 'NULL') FROM menu_items WHERE id = $SA")" = "3" ] \
  && ok "setup threshold 3 saved through the edit form" || ng "setup S-12 threshold"
curl -s -b $JA "$BASE/admin/items?q=ST+A+$RUN&stock=low" -o /tmp/t1_st_low.html
curl -s -b $JA "$BASE/admin/items?q=ST+A+$RUN&stock=out" -o /tmp/t1_st_out.html
curl -s -b $JA $BASE/admin/dashboard -o /tmp/t1_st_dash.html
if grep -q "menu-stock-low-badge" /tmp/t1_st_low.html && grep -q "/admin/items/$SA/edit" /tmp/t1_st_low.html \
   && ! grep -q "/admin/items/$SA/edit" /tmp/t1_st_out.html && grep -q "stock=low" /tmp/t1_st_dash.html; then
  ok "S-12 the low filter lists SA with the Low badge, the out filter excludes it, the dashboard alert links the low list"
else ng "S-12 low display (lowbadge=$(grep -c menu-stock-low-badge /tmp/t1_st_low.html) outhas=$(grep -c "ST A $RUN" /tmp/t1_st_out.html) dash=$(grep -c stock=low /tmp/t1_st_dash.html))"; fi

echo "== S-13: branch isolation"
CODE=$(spost $JA "/admin/branches" "/admin/branches/new" \
  --data-urlencode "name=ST Annex $RUN" --data-urlencode "name_en=ST Annex $RUN" \
  --data-urlencode "address=1-1 Annex" --data-urlencode "phone=03-0000-0000" \
  --data-urlencode "display_order=9")
BID=$(db1 "SELECT id FROM branches WHERE name = 'ST Annex $RUN'")
spost $JA "/admin/branch" "/admin" --data-urlencode "branch_id=$BID" >/dev/null
CATB=$(create_category $JA "ST CatB $RUN" "ST CatB $RUN")
SG=$(create_item $JA "$CATB" "ST G $RUN" "ST G EN $RUN" 450 10 kitchen)
set_stock $SG 7
SGMOVE=$(db1 "SELECT branch_id FROM stock_movements WHERE item_id = $SG ORDER BY id DESC LIMIT 1")
CODE13=$(curl -s -b $JA $BASE/admin/items -o /tmp/t1_st_page.html; C=$(csrf /tmp/t1_st_page.html); \
  curl -s -b $JA -o /dev/null -w '%{http_code}' -X POST $BASE/admin/items/$SA/stock \
  --data-urlencode "action=set" --data-urlencode "quantity=99" \
  --data-urlencode "reason=cross branch $RUN" --data-urlencode "$CTF=$C")
# The suite branch stands in for "main" (suites never write to branch 1).
MAINB=$SUITE_BID
spost $JA "/admin/branch" "/admin" --data-urlencode "branch_id=$MAINB" >/dev/null
if [ "$(db1 "SELECT branch_id FROM menu_items WHERE id = $SG")" = "$BID" ] && [ "$SGMOVE" = "$BID" ] \
   && [ "$CODE13" = "404" ] && [ "$(stock_of $SA)" = "3" ]; then
  ok "S-13 branch 2 has its own items and movements; adjusting a branch-1 item from branch 2 is a 404 and changes nothing"
else ng "S-13 isolation (sgbranch=$(db1 "SELECT branch_id FROM menu_items WHERE id = $SG") move=$SGMOVE code=$CODE13 sa=$(stock_of $SA))"; fi

echo "== S-14: sold-out display parity (stock 0 == manual flag)"
set_stock $SC 0
SID14=$(new_session $JC "ST14-$RUN")
curl -s -b $JC $BASE/item/$SC -o /tmp/t1_st_item_sc.html
curl -s -b $JC $BASE/item/$SD -o /tmp/t1_st_item_sd.html
takeout_enter $JT; curl -s -b $JT -c $JT -o /dev/null $BASE/takeout
curl -s -b $JT $BASE/takeout/item/$SC -o /tmp/t1_st_titem_sc.html
curl -s -b $JM "$BASE/admin/counter-entry?mode=takeout" -o /tmp/t1_st_reg.html
P1=0; grep -q 'sold-out-badge' /tmp/t1_st_item_sc.html && P1=1
P2=0; grep -q 'sold-out-badge' /tmp/t1_st_item_sd.html || P2=1
P3=0; grep -q 'register-tile-badge">Sold out' /tmp/t1_st_reg.html && P3=1
P4=0; grep -q "売り切れのため、現在ご注文いただけません" /tmp/t1_st_titem_sc.html && P4=1
if [ "$P1" = "1" ] && [ "$P2" = "1" ] && [ "$P3" = "1" ] && [ "$P4" = "1" ]; then
  ok "S-14 stock 0 shows the sold-out badge on the dine-in page, the sold-out note on the takeout page and the Sold out tile badge at the register; an untracked item shows none"
else ng "S-14 parity (sc=$P1 sd=$P2 reg=$P3 takeout=$P4)"; fi
spost $JA "/admin/items/$SD/sold-out" "/admin/items" --data-urlencode "sold_out=true" >/dev/null
curl -s -b $JC $BASE/item/$SD -o /tmp/t1_st_item_sd2.html
grep -q 'sold-out-badge' /tmp/t1_st_item_sd2.html \
  && ok "S-14 the manual flag on an untracked item shows the identical badge (one display rule)" \
  || ng "S-14 manual parity"
spost $JA "/admin/items/$SD/sold-out" "/admin/items" --data-urlencode "sold_out=false" >/dev/null

echo "== S-15: an item return (refund) never restores stock"
set_stock $SE 5
SID15=$(new_session $JC "ST15-$RUN")
cpost $JC "/item/$SE/add" "/item/$SE" --data-urlencode "quantity=2" >/dev/null
cpost $JC /order /cart >/dev/null
OID15=$(db1 "SELECT id FROM orders WHERE table_session_id = $SID15 ORDER BY id DESC LIMIT 1")
spost $JA "/admin/orders/$OID15/advance" "/admin/orders" --data-urlencode "to=cooking" >/dev/null
spost $JA "/admin/orders/$OID15/advance" "/admin/orders" --data-urlencode "to=served" >/dev/null
cpost $JC /bill/request /bill >/dev/null
spost $JM "/admin/billing/$SID15/pay" "/admin/billing/$SID15" \
  --data-urlencode "method=cash" --data-urlencode "tendered_yen=1200" >/dev/null
PAY15=$(db1 "SELECT id FROM payments WHERE table_session_id = $SID15 AND method = 'cash' AND status = 'captured' ORDER BY id DESC LIMIT 1")
OI15=$(db1 "SELECT id FROM order_items WHERE order_id = $OID15 AND item_id = $SE ORDER BY id LIMIT 1")
spost $JM "/admin/billing/$SID15/refund" "/admin/billing/$SID15" \
  --data-urlencode "payment_id=$PAY15" --data-urlencode "reason=ST return $RUN" \
  --data-urlencode "qty_$OI15=1" >/dev/null
REF15=$(db1 "SELECT count(*) FROM refunds WHERE payment_id = $PAY15")
if [ "$REF15" -ge 1 ] && [ "$(stock_of $SE)" = "3" ] && [ "$(restore_count $OID15)" = "0" ]; then
  ok "S-15 returning one served unit writes the refund and leaves stock at 3 (consumed food is not restocked)"
else ng "S-15 refund no-restore (refunds=$REF15 stock=$(stock_of $SE) restores=$(restore_count $OID15))"; fi

echo "== S-16: custom register lines carry no stock"
curl -s -b $JM "$BASE/admin/counter-entry?mode=takeout" -o /dev/null
ensure_takeout_draft $MID
D16=$(db1 "SELECT id FROM register_drafts WHERE staff_id = $MID ORDER BY id DESC LIMIT 1")
spost $JM "/admin/counter-entry/custom" "/admin/counter-entry?mode=takeout&draft_id=$D16" \
  --data-urlencode "mode=takeout" --data-urlencode "draft_id=$D16" \
  --data-urlencode "name=ST Custom $RUN" --data-urlencode "price_yen=450" \
  --data-urlencode "tax_class=reduced" --data-urlencode "quantity=2" >/dev/null
spost $JM "/admin/counter-entry/item/$SF/add" "/admin/counter-entry?mode=takeout&draft_id=$D16" \
  --data-urlencode "mode=takeout" --data-urlencode "draft_id=$D16" --data-urlencode "quantity=1" >/dev/null
spost $JM "/admin/counter-entry/place" "/admin/counter-entry?mode=takeout&draft_id=$D16" \
  --data-urlencode "mode=takeout" --data-urlencode "draft_id=$D16" \
  --data-urlencode "name=ST Custom Guest $RUN" --data-urlencode "phone=09011110016" >/dev/null
OID16=$(db1 "SELECT id FROM orders WHERE kind = 'takeout' AND entered_by_staff_id = $MID ORDER BY id DESC LIMIT 1")
CUST16=$(db1 "SELECT count(*) FROM order_items WHERE order_id = $OID16 AND item_id IS NULL")
MOVES16=$(db1 "SELECT count(*) FROM stock_movements WHERE order_id = $OID16")
if [ "$(stock_of $SF)" = "4" ] && [ "$CUST16" = "1" ] && [ "$MOVES16" = "1" ]; then
  ok "S-16 the tracked line decrements once; the custom line places with no stock row and no movement"
else ng "S-16 custom lines (stock=$(stock_of $SF) custom=$CUST16 moves=$MOVES16)"; fi

result
