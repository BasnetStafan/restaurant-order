#!/bin/bash
# Counter order entry (workbook: docs/WORKBOOK_COUNTER_ENTRY.md,
# checks CE-01..CE-13, CE-15..CE-17; CE-14 is the Playwright browser drive).
# The register is a staff skin over the phone flow's own
# pipeline: every expected value below is computed from the
# fixture menu prices by hand, never echoed from the app.
BASE=http://127.0.0.1:3200
. "$(dirname "$0")/lib.sh"

RUN=$(date +%Y%m%d-%H%M%S)
JA=/tmp/t1_ce_admin.txt
JK=/tmp/t1_ce_cashier.txt
JC=/tmp/t1_ce_customer.txt
CAP=/tmp/t1_ce_cap_$RUN
mkdir -p "$CAP"
FP_PID=""
start_printer() {
  fuser -k 9100/tcp 2>/dev/null; sleep 1
  python3 "$ROOT/scripts/fake_printer.py" "$CAP" > /tmp/t1_ce_fp_$RUN.log 2>&1 &
  FP_PID=$!
  sleep 1
}
stop_printer() { [ -n "$FP_PID" ] && kill $FP_PID 2>/dev/null; FP_PID=""; }
trap stop_printer EXIT
start_printer

spost() { # jar url referrer-page [data args...]
  local jar=$1 url=$2 ref=$3; shift 3
  curl -s -b "$jar" "$BASE$ref" -o /tmp/t1_ce_spage.html
  local C=$(csrf /tmp/t1_ce_spage.html)
  curl -s -b "$jar" -c "$jar" -o /tmp/t1_ce_sresp.html -w '%{http_code}' -X POST "$BASE$url" "$@" --data-urlencode "$CTF=$C"
}
cpost() { # jar url referrer-page [data args...]
  local jar=$1 url=$2 ref=$3; shift 3
  curl -s -b "$jar" "$BASE$ref" -o /tmp/t1_ce_cpage.html
  local C=$(csrf /tmp/t1_ce_cpage.html)
  curl -s -b "$jar" -c "$jar" -o /tmp/t1_ce_cresp.html -w '%{http_code}' -X POST "$BASE$url" "$@" --data-urlencode "$CTF=$C" $(order_confirm "$url" /tmp/t1_ce_cpage.html)
}
wait_cap() { # text timeout
  local want=$1 t=${2:-25} i=0
  while [ $i -lt $t ]; do
    cap_find "$want" >/dev/null && return 0
    sleep 1; i=$((i+1))
  done
  return 1
}
# One register add of the main item with its default option
# choice, exactly as the item page's preselected radio posts.
reg_add_main() { # mode table_id quantity
  local REF="/admin/counter-entry/item/$IC?mode=$1"
  local ARGS=(--data-urlencode "mode=$1" --data-urlencode "quantity=$3" --data-urlencode "opt_$GID=$VID_NORMAL")
  if [ "$1" = "dine_in" ]; then
    REF="$REF&table_id=$2"
    ARGS+=(--data-urlencode "table_id=$2")
  fi
  spost $JK "/admin/counter-entry/item/$IC/add" "$REF" "${ARGS[@]}" >/dev/null
}
reg_place_dinein() { # table_id
  spost $JK "/admin/counter-entry/place" "/admin/counter-entry?mode=dine_in&table_id=$1" \
    --data-urlencode "mode=dine_in" --data-urlencode "table_id=$1" >/dev/null
}

echo "== setup: menu fixtures, tables, cashier account"
admin_login $JA
CAT=$(create_category $JA "CE Cat $RUN" "CE Cat $RUN")
IA=$(create_item $JA "$CAT" "CE Light $RUN" "CE Light EN $RUN" 500 8 kitchen)
IB=$(create_item $JA "$CAT" "CE Std $RUN" "CE Std EN $RUN" 5100 10 kitchen)
IC=$(create_item $JA "$CAT" "CE Main $RUN" "CE Main EN $RUN" 800 10 kitchen)
ISO=$(create_item $JA "$CAT" "CE Soldout $RUN" "CE Soldout EN $RUN" 400 10 kitchen)
IIN=$(create_item $JA "$CAT" "CE Inactive $RUN" "CE Inactive EN $RUN" 400 10 kitchen)
db "UPDATE menu_items SET is_sold_out = true WHERE id = $ISO" >/dev/null
db "UPDATE menu_items SET is_active = false WHERE id = $IIN" >/dev/null
# Option group with a +100 value, attached to the main item.
curl -s -b $JA $BASE/admin/options -o /tmp/t1_ce_page.html
C=$(csrf /tmp/t1_ce_page.html)
curl -s -b $JA -c $JA -o /dev/null -X POST $BASE/admin/options \
  --data-urlencode "name=CE Size $RUN" --data-urlencode "name_en=Size" --data-urlencode "$CTF=$C"
GID=$(db1 "SELECT id FROM option_groups WHERE name = 'CE Size $RUN' ORDER BY id DESC LIMIT 1")
for spec in "Normal 0 1" "Large 100 2"; do
  set -- $spec
  curl -s -b $JA $BASE/admin/options/$GID/edit -o /tmp/t1_ce_page.html
  C=$(csrf /tmp/t1_ce_page.html)
  curl -s -b $JA -c $JA -o /dev/null -X POST $BASE/admin/options/$GID/values \
    --data-urlencode "name=$1" --data-urlencode "name_en=$1" \
    --data-urlencode "price_delta_yen=$2" --data-urlencode "display_order=$3" --data-urlencode "$CTF=$C"
done
VID_LARGE=$(db1 "SELECT id FROM option_values WHERE group_id = $GID AND name = 'Large' ORDER BY id DESC LIMIT 1")
VID_NORMAL=$(db1 "SELECT id FROM option_values WHERE group_id = $GID AND name = 'Normal' ORDER BY id DESC LIMIT 1")
spost $JA "/admin/items/$IC/options/attach" "/admin/items/$IC/options" \
  --data-urlencode "group_id=$GID" --data-urlencode "display_order=0" >/dev/null
# Cashier fixture account through the real create form.
curl -s -b $JA $BASE/admin/staff/new -o /tmp/t1_ce_page.html
C=$(csrf /tmp/t1_ce_page.html)
curl -s -b $JA -c $JA -o /dev/null -X POST $BASE/admin/staff \
  --data-urlencode "display_name=CE Cashier $RUN" --data-urlencode "email=ce-cashier-$RUN@example.com" \
  --data-urlencode "$PWF=CashierPass-$RUN" --data-urlencode "home_branch_id=$SUITE_BID" --data-urlencode "$CTF=$C"
KID=$(db1 "SELECT id FROM staff WHERE email = 'ce-cashier-$RUN@example.com' ORDER BY id DESC LIMIT 1")
staff_login $JK "ce-cashier-$RUN@example.com" "CashierPass-$RUN"
[ -n "$IA" ] && [ -n "$KID" ] && ok "setup fixtures ready" || ng "setup fixtures ready"

grant() { # with|without the permission checkbox
  curl -s -b $JA $BASE/admin/staff/$KID/edit -o /tmp/t1_ce_page.html
  local C=$(csrf /tmp/t1_ce_page.html)
  local T=$(grep -o 'name="form_ticket" value="[^"]*"' /tmp/t1_ce_page.html | head -1 | sed 's/.*value="//;s/"$//')
  local ARGS=(--data-urlencode "display_name=CE Cashier $RUN" --data-urlencode "email=ce-cashier-$RUN@example.com" --data-urlencode "$PWF=" --data-urlencode "is_active=1" --data-urlencode "home_branch_id=$SUITE_BID")
  [ "$1" = "with" ] && ARGS+=(--data-urlencode "perm_order_update=1")
  curl -s -b $JA -c $JA -o /dev/null -X POST $BASE/admin/staff/$KID "${ARGS[@]}" --data-urlencode "form_ticket=$T" --data-urlencode "$CTF=$C"
}

echo "== CE-01/CE-02: default deny"
CODE=$(curl -s -b $JK -o /tmp/t1_ce_resp.html -w '%{http_code}' $BASE/admin/counter-entry)
curl -s -b $JK $BASE/admin/orders -o /tmp/t1_ce_board.html
if [ "$CODE" = "403" ] && ! grep -q "counter-entry" /tmp/t1_ce_board.html; then
  ok "CE-01 no-permission staff: register 403 and no sidebar entry"
else ng "CE-01 no-permission staff: register 403 and no sidebar entry (got $CODE)"; fi
CODE=$(spost $JK "/admin/counter-entry/item/$IC/add" "/admin/counter-entry" \
  --data-urlencode "mode=takeout" --data-urlencode "quantity=1")
CODE2=$(spost $JK "/admin/counter-entry/place" "/admin/counter-entry" \
  --data-urlencode "mode=takeout" --data-urlencode "name=X" --data-urlencode "phone=09012345678")
LINES=$(db1 "SELECT count(*) FROM cart_lines WHERE cart_key = 'staff-entry-$KID'")
if [ "$CODE" = "403" ] && [ "$CODE2" = "403" ] && [ "$LINES" = "0" ]; then
  ok "CE-02 direct POSTs refused 403, nothing created"
else ng "CE-02 direct POSTs refused 403, nothing created (add=$CODE place=$CODE2 lines=$LINES)"; fi

echo "== CE-03/CE-04: grant, then revoke mid-session"
grant with
CODE=$(curl -s -b $JK -o /dev/null -w '%{http_code}' $BASE/admin/counter-entry)
curl -s -b $JK $BASE/admin -o /tmp/t1_ce_dash.html
if [ "$CODE" = "200" ] && grep -q "counter-entry" /tmp/t1_ce_dash.html; then
  ok "CE-03 grant via the account form opens the register and the sidebar link"
else ng "CE-03 grant via the account form opens the register (got $CODE)"; fi
grant without
CODE=$(curl -s -b $JK -o /dev/null -w '%{http_code}' $BASE/admin/counter-entry)
[ "$CODE" = "403" ] && ok "CE-04 revoke takes effect on the very next request (403, no re-login)" \
  || ng "CE-04 revoke takes effect on the very next request (got $CODE)"
grant with

echo "== CE-05: dine-in entry on a fresh table, kitchen ticket"
TOKEN1=$(create_table $JA "CE1-$RUN")
TID1=$(db1 "SELECT id FROM dining_tables WHERE label = 'CE1-$RUN' ORDER BY id DESC LIMIT 1")
SF30_BEFORE=$(db1 "SELECT count(*) FROM table_sessions WHERE table_id = $TID1")
curl -s -b $JK "$BASE/admin/counter-entry?mode=dine_in&table_id=$TID1" -o /tmp/t1_ce_reg.html
curl -s -b $JK "$BASE/admin/counter-entry?mode=dine_in&table_id=$TID1" -o /dev/null
SF30_AFTER=$(db1 "SELECT count(*) FROM table_sessions WHERE table_id = $TID1")
SF30_DR0=$(db1 "SELECT count(*) FROM register_drafts WHERE staff_id = $KID")
curl -s -b $JK "$BASE/admin/counter-entry?mode=takeout" -o /dev/null
SF30_DR1=$(db1 "SELECT count(*) FROM register_drafts WHERE staff_id = $KID")
[ "$SF30_BEFORE" = "0" ] && [ "$SF30_AFTER" = "0" ] && [ "$SF30_DR1" = "$SF30_DR0" ] && grep -q "CE1-$RUN" /tmp/t1_ce_reg.html \
  && ok "SF-30 viewing a free table (twice) and takeout mode writes nothing: no session, no draft (WORKBOOK_SAFETY_FIXES)" \
  || ng "SF-30 a GET wrote (sessions $SF30_BEFORE->$SF30_AFTER, drafts $SF30_DR0->$SF30_DR1)"
reg_add_main dine_in "$TID1" 2
SF31_SESS=$(db1 "SELECT count(*) FROM table_sessions WHERE table_id = $TID1 AND status = 'open'")
SF31_LINES=$(db1 "SELECT count(*) FROM cart_lines l JOIN table_sessions s ON s.id = l.table_session_id WHERE s.table_id = $TID1 AND s.status = 'open'")
[ "$SF31_SESS" = "1" ] && [ "$SF31_LINES" -ge 1 ] \
  && ok "SF-31 the first add opens the table's session with the line in it" \
  || ng "SF-31 first add (open sessions $SF31_SESS, lines $SF31_LINES)"
SID1=$(db1 "SELECT id FROM table_sessions WHERE table_id = $TID1 ORDER BY id DESC LIMIT 1")
reg_place_dinein "$TID1"
OID1=$(db1 "SELECT id FROM orders WHERE table_session_id = $SID1 ORDER BY id DESC LIMIT 1")
TOTAL1=$(db1 "SELECT total_yen FROM orders WHERE id = $OID1")
ENTERED1=$(db1 "SELECT entered_by_staff_id FROM orders WHERE id = $OID1")
JOBS1=$(db1 "SELECT count(*) FROM print_jobs WHERE order_id = $OID1 AND target = 'kitchen'")
if [ -n "$SID1" ] && [ "$TOTAL1" = "1600" ] && [ "$ENTERED1" = "$KID" ] && [ "$JOBS1" -ge 1 ]; then
  ok "CE-05 session opened, order 800x2=1600 on it, staff stamp, kitchen job queued"
else ng "CE-05 dine-in entry (sid=$SID1 total=$TOTAL1 entered=$ENTERED1 jobs=$JOBS1)"; fi
wait_cap "Order #$OID1 " && cap_drawn "$(cap_find "Order #$OID1 ")" dish "CE Main EN" "$RUN x2" && ok "CE-05 kitchen ticket reached the fake printer with the English item name" \
  || ng "CE-05 kitchen ticket reached the fake printer"

echo "== CE-06: entry joins the phone session"
TOKEN2=$(create_table $JA "CE2-$RUN")
TID2=$(db1 "SELECT id FROM dining_tables WHERE label = 'CE2-$RUN' ORDER BY id DESC LIMIT 1")
curl -s -c $JC -o /dev/null $BASE/t/$TOKEN2
cpost $JC "/item/$IB/add" "/item/$IB" --data-urlencode "quantity=1" >/dev/null
cpost $JC /order /cart >/dev/null
SID2=$(db1 "SELECT id FROM table_sessions WHERE table_id = $TID2 ORDER BY id DESC LIMIT 1")
reg_add_main dine_in "$TID2" 1
reg_place_dinein "$TID2"
NSESS=$(db1 "SELECT count(*) FROM table_sessions WHERE table_id = $TID2")
NORD=$(db1 "SELECT count(*) FROM orders WHERE table_session_id = $SID2")
[ "$NSESS" = "1" ] && [ "$NORD" = "2" ] && ok "CE-06 staff order joins the phone session (one session, two orders)" \
  || ng "CE-06 staff order joins the phone session (sessions=$NSESS orders=$NORD)"
# KR-1 (TA-08): counter entry needs no phone right, carries no phone,
# and its round reads "Staff entry" beside the phone's "Phone 1".
SO=$(db1 "SELECT id FROM orders WHERE table_session_id = $SID2 AND entered_by_staff_id IS NOT NULL ORDER BY id DESC LIMIT 1")
PO=$(db1 "SELECT id FROM orders WHERE table_session_id = $SID2 AND entered_by_staff_id IS NULL ORDER BY id LIMIT 1")
curl -s -b $JA "$BASE/admin/billing/$SID2" | tr -d '\n' > /tmp/t1_ce_kbill.html
curl -s -b $JC "$BASE/orders" | tr -d '\n' > /tmp/t1_ce_korders.html
if [ -n "$SO" ] && [ -n "$PO" ] && [ "$(db1 "SELECT coalesce(phone_id::text, 'null') FROM orders WHERE id = $SO")" = "null" ] \
   && [ "$(db1 "SELECT p.phone_no FROM orders o JOIN table_session_phones p ON p.id = o.phone_id WHERE o.id = $PO")" = "1" ] \
   && grep -q "#$SO · Staff entry · " /tmp/t1_ce_kbill.html && grep -q "#$PO · Phone 1 · " /tmp/t1_ce_kbill.html \
   && grep -q '<span class="order-who">スタッフ入力</span>' /tmp/t1_ce_korders.html; then
  ok "TA-08 the counter round carries no phone and reads 'Staff entry' on S-12 and the guests' page; the phone round reads 'Phone 1'"
else ng "TA-08 counter labels (staff order $SO phone order $PO)"; fi

echo "== CE-07: frozen session refuses staff entry like the phone"
TOKEN3=$(create_table $JA "CE3-$RUN")
TID3=$(db1 "SELECT id FROM dining_tables WHERE label = 'CE3-$RUN' ORDER BY id DESC LIMIT 1")
curl -s -b $JK "$BASE/admin/counter-entry?mode=dine_in&table_id=$TID3" -o /dev/null
reg_add_main dine_in "$TID3" 1
SID3=$(db1 "SELECT id FROM table_sessions WHERE table_id = $TID3 ORDER BY id DESC LIMIT 1")
reg_place_dinein "$TID3"
reg_add_main dine_in "$TID3" 1
curl -s -b $JC -c $JC -o /dev/null $BASE/t/$TOKEN3
cpost $JC /bill/request /bill >/dev/null
BEFORE=$(db1 "SELECT count(*) FROM orders WHERE table_session_id = $SID3")
FROZEN=$(db1 "SELECT status FROM table_sessions WHERE id = $SID3")
C=$(curl -s -b $JK -c $JK "$BASE/admin/counter-entry?mode=dine_in&table_id=$TID3" | grep -o 'name="csrf_token" value="[^"]*"' | head -1 | sed 's/.*value="//;s/"//')
curl -s -b $JK -c $JK -L -o /tmp/t1_ce_frozen.html $BASE/admin/counter-entry/place \
  --data-urlencode "mode=dine_in" --data-urlencode "table_id=$TID3" --data-urlencode "$CTF=$C"
AFTER=$(db1 "SELECT count(*) FROM orders WHERE table_session_id = $SID3")
reg_add_main dine_in "$TID3" 1
LINES3=$(db1 "SELECT count(*) FROM cart_lines WHERE table_session_id = $SID3")
if [ "$BEFORE" = "1" ] && [ "$FROZEN" = "bill_requested" ] && [ "$AFTER" = "1" ] && grep -q "Unlock the bill" /tmp/t1_ce_frozen.html && [ "$LINES3" = "1" ]; then
  ok "CE-07 frozen session: place refused with the unlock message, add refused, cart untouched"
else ng "CE-07 frozen session refusals (before=$BEFORE frozen=$FROZEN after=$AFTER lines=$LINES3)"; fi
spost $JA "/admin/billing/$SID3/unlock" "/admin/billing/$SID3" --data-urlencode "reason=suite unlock" >/dev/null
reg_place_dinein "$TID3"
AFTER2=$(db1 "SELECT count(*) FROM orders WHERE table_session_id = $SID3")
[ "$AFTER2" = "2" ] && ok "CE-07 after billing unlock, entry works again" || ng "CE-07 after billing unlock, entry works again"

echo "== CE-08/CE-09: takeout entry and its validation"
SF31_DR0=$(db1 "SELECT count(*) FROM register_drafts WHERE staff_id = $KID")
reg_add_main takeout "" 1
SF31_DR1=$(db1 "SELECT count(*) FROM register_drafts WHERE staff_id = $KID")
{ [ "$SF31_DR0" = "0" ] && [ "$SF31_DR1" = "1" ]; } \
  && ok "SF-31 the first takeout add creates the cashier's draft" \
  || ng "SF-31 takeout draft (before $SF31_DR0, after $SF31_DR1)"
spost $JK "/admin/counter-entry/place" "/admin/counter-entry?mode=takeout" \
  --data-urlencode "mode=takeout" --data-urlencode "name=CE Guest $RUN" --data-urlencode "phone=090-1234-5678" >/dev/null
OID8=$(db1 "SELECT id FROM orders WHERE kind = 'takeout' AND entered_by_staff_id = $KID ORDER BY id DESC LIMIT 1")
PICK8=$(db1 "SELECT pickup_number FROM orders WHERE id = $OID8")
ROW8=$(db1 "SELECT status || '|' || payment_method || '|' || customer_phone FROM orders WHERE id = $OID8")
if [ -n "$OID8" ] && [ "$ROW8" = "placed|pickup|09012345678" ] && [ -n "$PICK8" ]; then
  ok "CE-08 takeout placed unpaid (pickup), phone normalised, pickup number issued"
else ng "CE-08 takeout placed unpaid (row=$ROW8 pickup=$PICK8)"; fi
spost $JA "/admin/orders/$OID8/advance" "/admin/orders" --data-urlencode "to=cooking" >/dev/null
spost $JA "/admin/orders/$OID8/advance" "/admin/orders" --data-urlencode "to=ready" >/dev/null
spost $JA "/admin/orders/$OID8/advance" "/admin/orders" --data-urlencode "to=picked_up" \
  --data-urlencode "method=cash" --data-urlencode "tendered_yen=800" >/dev/null
if [ "$(db1 "SELECT status FROM orders WHERE id = $OID8")" = "picked_up" ] \
   && [ "$(db1 "SELECT count(*) FROM payments WHERE order_id = $OID8 AND method = 'cash' AND status = 'captured'")" = "1" ]; then
  ok "CE-08 board lifecycle settles the takeout order to picked_up, pickup cash captured (section 5.4)"
else ng "CE-08 board lifecycle to picked_up with the pickup payment"; fi
reg_add_main takeout "" 1
NBEFORE=$(db1 "SELECT count(*) FROM orders WHERE kind = 'takeout'")
C=$(curl -s -b $JK -c $JK "$BASE/admin/counter-entry?mode=takeout" | grep -o 'name="csrf_token" value="[^"]*"' | head -1 | sed 's/.*value="//;s/"//')
curl -s -b $JK -c $JK -L -o /tmp/t1_ce_noname.html $BASE/admin/counter-entry/place \
  --data-urlencode "mode=takeout" --data-urlencode "name=" --data-urlencode "phone=09012345678" \
  --data-urlencode "$CTF=$C"
C=$(curl -s -b $JK -c $JK "$BASE/admin/counter-entry?mode=takeout" | grep -o 'name="csrf_token" value="[^"]*"' | head -1 | sed 's/.*value="//;s/"//')
curl -s -b $JK -c $JK -L -o /tmp/t1_ce_badphone.html $BASE/admin/counter-entry/place \
  --data-urlencode "mode=takeout" --data-urlencode "name=CE Guest" --data-urlencode "phone=12345" \
  --data-urlencode "$CTF=$C"
NAFTER=$(db1 "SELECT count(*) FROM orders WHERE kind = 'takeout'")
if [ "$NAFTER" = "$NBEFORE" ] && grep -q "Enter the customer" /tmp/t1_ce_noname.html && grep -q "valid phone number" /tmp/t1_ce_badphone.html; then
  ok "CE-09 empty name and invalid phone refused with messages, no order created"
else ng "CE-09 takeout validation (orders $NBEFORE -> $NAFTER)"; fi
spost $JK "/admin/counter-entry/discard" "/admin/counter-entry?mode=takeout" --data-urlencode "mode=takeout" >/dev/null

echo "== CE-10: hand-computed basket (500 reduced + 5100 standard, at a table)"
# DV-2: at a table both lines are eaten in, so one 10% class:
# 5600, tax floor(5600*10/110) = 509.
TOKEN4=$(create_table $JA "CE4-$RUN")
TID4=$(db1 "SELECT id FROM dining_tables WHERE label = 'CE4-$RUN' ORDER BY id DESC LIMIT 1")
curl -s -b $JK "$BASE/admin/counter-entry?mode=dine_in&table_id=$TID4" -o /dev/null
spost $JK "/admin/counter-entry/item/$IA/add" "/admin/counter-entry/item/$IA?mode=dine_in&table_id=$TID4" \
  --data-urlencode "mode=dine_in" --data-urlencode "table_id=$TID4" --data-urlencode "quantity=1" >/dev/null
SID4=$(db1 "SELECT id FROM table_sessions WHERE table_id = $TID4 ORDER BY id DESC LIMIT 1")
spost $JK "/admin/counter-entry/item/$IB/add" "/admin/counter-entry/item/$IB?mode=dine_in&table_id=$TID4" \
  --data-urlencode "mode=dine_in" --data-urlencode "table_id=$TID4" --data-urlencode "quantity=1" >/dev/null
curl -s -b $JK "$BASE/admin/counter-entry?mode=dine_in&table_id=$TID4" -o /tmp/t1_ce_basket.html
if grep -q "10% items: ￥5,600 (incl. tax ￥509)" /tmp/t1_ce_basket.html && ! grep -q "8% items" /tmp/t1_ce_basket.html; then
  ok "CE-10 register tax rows show the hand-computed eat-in class 10%: 5,600 / tax 509"
else ng "CE-10 register tax rows (10% 5600/509)"; fi
reg_place_dinein "$TID4"
[ "$(db1 "SELECT total_yen FROM orders WHERE table_session_id = $SID4 ORDER BY id DESC LIMIT 1")" = "5600" ] \
  && ok "CE-10 placed order total is the hand-computed 5600" || ng "CE-10 placed order total 5600"

echo "== CE-11: sold-out and inactive refused"
curl -s -b $JK "$BASE/admin/counter-entry?mode=takeout" -o /tmp/t1_ce_menu.html
spost $JK "/admin/counter-entry/item/$ISO/add" "/admin/counter-entry/item/$ISO?mode=takeout" \
  --data-urlencode "mode=takeout" --data-urlencode "quantity=1" >/dev/null
spost $JK "/admin/counter-entry/item/$IIN/add" "/admin/counter-entry/item/$IIN?mode=takeout" \
  --data-urlencode "mode=takeout" --data-urlencode "quantity=1" >/dev/null
LINES11=$(db1 "SELECT count(*) FROM cart_lines WHERE cart_key = 'staff-entry-$KID'")
if grep -q "Sold out" /tmp/t1_ce_menu.html && [ "$LINES11" = "0" ]; then
  ok "CE-11 sold-out shown unavailable; sold-out and inactive adds refused"
else ng "CE-11 sold-out/inactive refused (lines=$LINES11)"; fi

echo "== CE-12: the board label"
curl -s -b $JA $BASE/admin/orders -o /tmp/t1_ce_board2.html
PHONE_STAMP=$(db1 "SELECT count(*) FROM orders WHERE table_session_id = $SID2 AND entered_by_staff_id IS NULL")
if grep -q "Staff entry" /tmp/t1_ce_board2.html && [ "$PHONE_STAMP" = "1" ]; then
  ok "CE-12 board shows the Staff entry label; the phone order carries no stamp"
else ng "CE-12 board label (phone stamp rows=$PHONE_STAMP)"; fi

echo "== CE-13: options priced as the phone flow prices them"
TOKEN5=$(create_table $JA "CE5-$RUN")
TID5=$(db1 "SELECT id FROM dining_tables WHERE label = 'CE5-$RUN' ORDER BY id DESC LIMIT 1")
curl -s -b $JK "$BASE/admin/counter-entry?mode=dine_in&table_id=$TID5" -o /dev/null
spost $JK "/admin/counter-entry/item/$IC/add" "/admin/counter-entry/item/$IC?mode=dine_in&table_id=$TID5" \
  --data-urlencode "mode=dine_in" --data-urlencode "table_id=$TID5" --data-urlencode "quantity=1" \
  --data-urlencode "opt_$GID=$VID_LARGE" >/dev/null
SID5=$(db1 "SELECT id FROM table_sessions WHERE table_id = $TID5 ORDER BY id DESC LIMIT 1")
reg_place_dinein "$TID5"
TOTAL13=$(db1 "SELECT total_yen FROM orders WHERE table_session_id = $SID5 ORDER BY id DESC LIMIT 1")
OPT13=$(db1 "SELECT count(*) FROM order_item_options oio JOIN order_items oi ON oi.id = oio.order_item_id JOIN orders o ON o.id = oi.order_id WHERE o.table_session_id = $SID5 AND oio.value_name = 'Large' AND oio.price_delta_yen = 100")
if [ "$TOTAL13" = "900" ] && [ "$OPT13" = "1" ]; then
  ok "CE-13 option delta applied (800+100=900) and the choice is on the order line"
else ng "CE-13 options parity (total=$TOTAL13 opt=$OPT13)"; fi

echo "== CE-15: discard refuses on a frozen session, works after unlock"
TOKEN6=$(create_table $JA "CE6-$RUN")
TID6=$(db1 "SELECT id FROM dining_tables WHERE label = 'CE6-$RUN' ORDER BY id DESC LIMIT 1")
curl -s -b $JK "$BASE/admin/counter-entry?mode=dine_in&table_id=$TID6" -o /dev/null
reg_add_main dine_in "$TID6" 1
SID6=$(db1 "SELECT id FROM table_sessions WHERE table_id = $TID6 ORDER BY id DESC LIMIT 1")
reg_place_dinein "$TID6"
reg_add_main dine_in "$TID6" 1
curl -s -b $JC -c $JC -o /dev/null $BASE/t/$TOKEN6
cpost $JC /bill/request /bill >/dev/null
FROZEN6=$(db1 "SELECT status FROM table_sessions WHERE id = $SID6")
curl -s -b $JK -c $JK -L -o /tmp/t1_ce_discard.html $BASE/admin/counter-entry/discard \
  --data-urlencode "mode=dine_in" --data-urlencode "table_id=$TID6" \
  --data-urlencode "$CTF=$(curl -s -b $JK "$BASE/admin/counter-entry?mode=dine_in&table_id=$TID6" | grep -o 'name="csrf_token" value="[^"]*"' | head -1 | sed 's/.*value="//;s/"//')"
LINES6=$(db1 "SELECT count(*) FROM cart_lines WHERE table_session_id = $SID6")
STILL6=$(db1 "SELECT status FROM table_sessions WHERE id = $SID6")
if [ "$FROZEN6" = "bill_requested" ] && grep -q "Unlock the bill" /tmp/t1_ce_discard.html && [ "$LINES6" = "1" ] && [ "$STILL6" = "bill_requested" ]; then
  ok "CE-15 frozen discard refused with the unlock wording; cart and session untouched"
else ng "CE-15 frozen discard (frozen=$FROZEN6 lines=$LINES6 still=$STILL6)"; fi
spost $JA "/admin/billing/$SID6/unlock" "/admin/billing/$SID6" --data-urlencode "reason=suite unlock" >/dev/null
spost $JK "/admin/counter-entry/discard" "/admin/counter-entry?mode=dine_in&table_id=$TID6" \
  --data-urlencode "mode=dine_in" --data-urlencode "table_id=$TID6" >/dev/null
LINES6B=$(db1 "SELECT count(*) FROM cart_lines WHERE table_session_id = $SID6")
[ "$LINES6B" = "0" ] && ok "CE-15 after unlock, discard empties the cart" || ng "CE-15 discard after unlock (lines=$LINES6B)"


echo "== CE-16: per-line quantity edit and remove (RP-10)"
grant with
create_table $JA "CE16-$RUN" >/dev/null
TID7=$(db1 "SELECT id FROM dining_tables WHERE label = 'CE16-$RUN' ORDER BY id DESC LIMIT 1")
curl -s -b $JK "$BASE/admin/counter-entry?mode=dine_in&table_id=$TID7" -o /dev/null
spost $JK "/admin/counter-entry/item/$IA/add" "/admin/counter-entry/item/$IA?mode=dine_in&table_id=$TID7" \
  --data-urlencode "mode=dine_in" --data-urlencode "table_id=$TID7" --data-urlencode "quantity=1" >/dev/null
SID7=$(db1 "SELECT id FROM table_sessions WHERE table_id = $TID7 AND status = 'open' ORDER BY id DESC LIMIT 1")
spost $JK "/admin/counter-entry/item/$IB/add" "/admin/counter-entry/item/$IB?mode=dine_in&table_id=$TID7" \
  --data-urlencode "mode=dine_in" --data-urlencode "table_id=$TID7" --data-urlencode "quantity=1" >/dev/null
LINEA=$(db1 "SELECT id FROM cart_lines WHERE table_session_id = $SID7 AND item_id = $IA ORDER BY id DESC LIMIT 1")
LINEB=$(db1 "SELECT id FROM cart_lines WHERE table_session_id = $SID7 AND item_id = $IB ORDER BY id DESC LIMIT 1")
spost $JK "/admin/counter-entry/line" "/admin/counter-entry?mode=dine_in&table_id=$TID7" \
  --data-urlencode "mode=dine_in" --data-urlencode "table_id=$TID7" --data-urlencode "line_id=$LINEA" --data-urlencode "quantity=3" >/dev/null
QA=$(db1 "SELECT quantity FROM cart_lines WHERE id = $LINEA")
spost $JK "/admin/counter-entry/line" "/admin/counter-entry?mode=dine_in&table_id=$TID7" \
  --data-urlencode "mode=dine_in" --data-urlencode "table_id=$TID7" --data-urlencode "line_id=$LINEB" --data-urlencode "quantity=0" >/dev/null
NB=$(db1 "SELECT count(*) FROM cart_lines WHERE id = $LINEB")
NA=$(db1 "SELECT count(*) FROM cart_lines WHERE table_session_id = $SID7")
if [ "$QA" = "3" ] && [ "$NB" = "0" ] && [ "$NA" = "1" ]; then
  ok "CE-16 quantity edit applies and remove deletes only its line"
else ng "CE-16 line edit (qty=$QA removed_rows=$NB lines_left=$NA)"; fi
reg_place_dinein $TID7
OID7=$(db1 "SELECT id FROM orders WHERE table_session_id = $SID7 ORDER BY id DESC LIMIT 1")
ITEMS7=$(db1 "SELECT count(*) FROM order_items WHERE order_id = $OID7")
QTY7=$(db1 "SELECT quantity FROM order_items WHERE order_id = $OID7 AND item_id = $IA")
if [ "$ITEMS7" = "1" ] && [ "$QTY7" = "3" ]; then
  ok "CE-16 placement contains exactly the edited lines"
else ng "CE-16 placement lines (items=$ITEMS7 qty=$QTY7)"; fi


echo "== CE-17: the table picker binds on selection; the add carries the table"
# The dine-in picker is a combobox over a native select. The
# register binds a table only when the picker form submits, so
# the form submits itself on selection (data-autosubmit, hooked
# in admin.js); until then no tile form carries a table_id, and
# an add posted in that shape is refused naming the table.
curl -s -b $JK "$BASE/admin/counter-entry?mode=dine_in" -o /tmp/t1_ce_picker.html
curl -s "$BASE/assets/js/admin.js" -o /tmp/t1_ce_adminjs.js
PICK_FORM=$(grep -c 'data-autosubmit' /tmp/t1_ce_picker.html)
STRAY=$(grep -o 'name="table_id" value="[0-9]*"' /tmp/t1_ce_picker.html | wc -l)
HOOK=$(grep -c 'data-autosubmit' /tmp/t1_ce_adminjs.js)
if [ "$PICK_FORM" -ge 1 ] && [ "$STRAY" = "0" ] && [ "$HOOK" -ge 1 ]; then
  ok "CE-17 unbound page: the picker form auto-submits on selection, no tile form carries a table yet, admin.js carries the hook"
else ng "CE-17 picker wiring (form=$PICK_FORM stray=$STRAY hook=$HOOK)"; fi
C=$(csrf /tmp/t1_ce_picker.html)
curl -s -b $JK -c $JK -L "$BASE/admin/counter-entry/item/$IA/add" \
  --data-urlencode "mode=dine_in" --data-urlencode "quantity=1" --data-urlencode "$CTF=$C" \
  -o /tmp/t1_ce_notable.html
if grep -q "Choose a table first" /tmp/t1_ce_notable.html; then
  ok "CE-17 an add posted with no table is refused, naming the table"
else ng "CE-17 no-table add refusal"; fi
create_table $JA "CE17-$RUN" >/dev/null
TID8=$(db1 "SELECT id FROM dining_tables WHERE label = 'CE17-$RUN' ORDER BY id DESC LIMIT 1")
curl -s -b $JK "$BASE/admin/counter-entry?mode=dine_in&table_id=$TID8" -o /tmp/t1_ce_bound.html
spost $JK "/admin/counter-entry/item/$IA/add" "/admin/counter-entry/item/$IA?mode=dine_in&table_id=$TID8" \
  --data-urlencode "mode=dine_in" --data-urlencode "table_id=$TID8" --data-urlencode "quantity=1" >/dev/null
SID8=$(db1 "SELECT id FROM table_sessions WHERE table_id = $TID8 ORDER BY id DESC LIMIT 1")
NL8=$(db1 "SELECT count(*) FROM cart_lines WHERE table_session_id = $SID8 AND item_id = $IA")
if grep -q "name=\"table_id\" value=\"$TID8\"" /tmp/t1_ce_bound.html && [ "$NL8" = "1" ]; then
  ok "CE-17 the bound page carries the table in its tile forms and the add lands on that session"
else ng "CE-17 bound add (lines=$NL8)"; fi

# --- UX Wave 1, Batch A (docs/workbooks/WORKBOOK_UX_WAVE1.md §5) ---
grant with
IW=$(create_item $JA "$CAT" "CE Wave $RUN" "CE Wave EN $RUN" 2500 10 kitchen)
take_page() { curl -s -b $JK "$BASE/admin/counter-entry?mode=takeout" | tr -d '\n' > "$1"; }
hold_button() { grep -o '<button type="submit" form="register-hold-form"[^>]*>' "$1" | head -1; }
spost $JK "/admin/counter-entry/discard" "/admin/counter-entry?mode=takeout" --data-urlencode "mode=takeout" >/dev/null

echo "== UW1-49: an empty takeout slip shows Hold disabled with the reason (EN and JA)"
take_page /tmp/t1_ce_uw49en.html
HB=$(hold_button /tmp/t1_ce_uw49en.html)
spost $JK /admin/lang "/admin/counter-entry?mode=takeout" --data-urlencode "lang=ja" >/dev/null
take_page /tmp/t1_ce_uw49ja.html
spost $JK /admin/lang "/admin/counter-entry?mode=takeout" --data-urlencode "lang=en" >/dev/null
if echo "$HB" | grep -q ' disabled aria-describedby="pos-hold-reason"' \
   && grep -q '<p class="pos-hold-reason" id="pos-hold-reason">Add an item to hold this receipt.</p>' /tmp/t1_ce_uw49en.html \
   && grep -q '<p class="pos-hold-reason" id="pos-hold-reason">商品を追加すると保留できます。</p>' /tmp/t1_ce_uw49ja.html \
   && grep -q 'form="register-hold-form" class="pos-btn pos-btn-hold" disabled aria-describedby="pos-hold-reason">保留<' /tmp/t1_ce_uw49ja.html; then
  ok "UW1-49 Hold is rendered disabled, described by the reason line, in EN and JA"
else ng "UW1-49 empty-slip Hold ($HB)"; fi

echo "== UW1-51: a crafted Hold on the empty slip is still refused (DV-10)"
spost $JK "/admin/counter-entry/hold" "/admin/counter-entry?mode=takeout" --data-urlencode "label=CE UW51 $RUN" >/dev/null
[ "$(db1 "SELECT count(*) FROM register_drafts WHERE label = 'CE UW51 $RUN'")" = "0" ] \
  && ok "UW1-51 the server still refuses an empty Hold; no held receipt is stored" \
  || ng "UW1-51 empty Hold stored a held receipt"

echo "== UW1-50: after one line Hold is enabled with no reason line"
spost $JK "/admin/counter-entry/item/$IW/add" "/admin/counter-entry/item/$IW?mode=takeout" \
  --data-urlencode "mode=takeout" --data-urlencode "quantity=1" >/dev/null
take_page /tmp/t1_ce_uw50.html
HB=$(hold_button /tmp/t1_ce_uw50.html)
if [ -n "$HB" ] && ! echo "$HB" | grep -q 'disabled' && ! grep -q 'pos-hold-reason' /tmp/t1_ce_uw50.html; then
  ok "UW1-50 with a line on the slip Hold is enabled and the reason line is gone"
else ng "UW1-50 Hold with a line ($HB)"; fi

# UX Wave 4 (UQ4-9, W4-13): Delete selected removes at once
# and offers a 5-second Undo instead of the confirm sheet;
# Delete slip keeps its sheet.
echo "== UW1-62: Delete slip carries the confirm sheet, Delete selected the Undo path; a confirmed delete empties the slip"
if grep -qF 'form="register-discard-form" class="pos-btn pos-btn-delete" data-confirm="Delete this slip?" data-confirm-detail="All its lines are discarded. Nothing is charged." data-confirm-action="Delete slip" data-confirm-tone="danger"' /tmp/t1_ce_uw50.html \
   && grep -qF 'id="register-delete-selected-form" hx-post=' /tmp/t1_ce_uw50.html \
   && ! grep -qF 'id="register-delete-selected-form" hx-confirm=' /tmp/t1_ce_uw50.html \
   && grep -q 'form="register-delete-selected-form" class="pos-text-button">Delete selected<' /tmp/t1_ce_uw50.html; then
  ok "UW1-62 Delete slip carries the sheet's title, consequence, action and danger tone; Delete selected posts at once (Undo follows)"
else ng "UW1-62 delete confirm attributes"; fi
spost $JK "/admin/counter-entry/discard" "/admin/counter-entry?mode=takeout" --data-urlencode "mode=takeout" >/dev/null
take_page /tmp/t1_ce_uw62.html
hold_button /tmp/t1_ce_uw62.html | grep -q disabled \
  && ok "UW1-62 the confirmed Delete slip post empties the slip" || ng "UW1-62 delete slip left lines"

echo "== UW1-46: Pay now cash ¥3,000 on ¥2,500 shows the change card with ¥500"
spost $JK "/admin/counter-entry/item/$IW/add" "/admin/counter-entry/item/$IW?mode=takeout" \
  --data-urlencode "mode=takeout" --data-urlencode "quantity=1" >/dev/null
curl -s -b $JK "$BASE/admin/counter-entry?mode=takeout" -o /tmp/t1_ce_uw46p.html
LOC=$(curl -s -b $JK -c $JK -o /dev/null -w '%{redirect_url}' -X POST "$BASE/admin/counter-entry/place" \
  --data-urlencode "mode=takeout" --data-urlencode "name=CE UW46 $RUN" --data-urlencode "phone=09012345678" \
  --data-urlencode "pay=now" --data-urlencode "pay_method=cash" --data-urlencode "tendered_yen=3000" \
  --data-urlencode "$CTF=$(csrf /tmp/t1_ce_uw46p.html)")
curl -s -b $JK "$LOC" | tr -d '\n' > /tmp/t1_ce_uw46.html
O46=$(db1 "SELECT id FROM orders WHERE customer_name = 'CE UW46 $RUN' ORDER BY id DESC LIMIT 1")
P46=$(db1 "SELECT amount_yen || '/' || tendered_yen || '/' || change_yen FROM payments WHERE order_id = ${O46:-0}")
CARD=$(grep -o '<div class="change-card[^"]*" data-change-card.\{0,500\}' /tmp/t1_ce_uw46.html | head -1)
if [ "$P46" = "2500/3000/500" ] && echo "$CARD" | grep -q 'change-card-amount">￥500<' \
   && echo "$CARD" | grep -q 'Tendered ￥3,000</span> · <span>Paid ￥2,500'; then
  ok "UW1-46 the placed page shows the change card ￥500 (Tendered ￥3,000 · Paid ￥2,500) from payment $P46"
else ng "UW1-46 Pay now change card (payment $P46, card ${CARD:0:160})"; fi

result
