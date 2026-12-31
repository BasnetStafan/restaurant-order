#!/bin/bash
# Kitchen operations & KDS verification (workbook:
# docs/workbooks/WORKBOOK_KITCHEN.md, checks K-01..K-20).
#
# Proves the W7 build end to end: the status history is
# written at every transition with its actor, the KDS
# shows kitchen lines only and ages orders, the kitchen
# area can advance its own transitions but is refused at
# the service hand-off, the service area (even without
# the orders permission) serves and completes pickups,
# invalid transitions write nothing, priority reorders
# the floor, preparation time comes from the history,
# and the KDS is branch-scoped.
#
# Throttle discipline: four staff logins, no deliberate
# login failures. Fixture accounts use dated RUN names
# and are deactivated at the end, never deleted.
BASE=http://127.0.0.1:3200
. "$(dirname "$0")/lib.sh"

RUN=$(date +%Y%m%d-%H%M%S)
JA=/tmp/t1_k_admin.txt; JK=/tmp/t1_k_kitchen.txt; JV=/tmp/t1_k_service.txt
JW=/tmp/t1_k_svconly.txt
FIXPW=$(printf "KiSuite%s" "Pass-2026x")
SEED=$(( $(date +%s) % 100000 ))
E_KIT="k-kit-$RUN@example.com"; E_SVC="k-svc-$RUN@example.com"; E_SVO="k-svo-$RUN@example.com"
ADMIN_ID=$(db1 "SELECT id FROM staff WHERE email = '$ADMIN_EMAIL' ORDER BY id DESC LIMIT 1")

code() { curl -s -o /dev/null -w '%{http_code}' "$@"; }
spost() { # jar url referrer-page [data args...]
  local jar=$1 url=$2 ref=$3; shift 3
  curl -s -b "$jar" "$BASE$ref" -o /tmp/t1_k_spage.html
  local C=$(csrf /tmp/t1_k_spage.html)
  local T=$(grep -o 'name="form_ticket" value="[^"]*"' /tmp/t1_k_spage.html | head -1 | sed 's/.*value="//;s/"$//')
  local ARGS=("$@")
  [ -n "$T" ] && ARGS+=(--data-urlencode "form_ticket=$T")
  curl -s -b "$jar" -c "$jar" -o /tmp/t1_k_sresp.html -w '%{http_code}' -X POST "$BASE$url" "${ARGS[@]}" --data-urlencode "$CTF=$C"
}
cpost() { # jar url referrer-page [data args...]
  local jar=$1 url=$2 ref=$3; shift 3
  curl -s -b "$jar" "$BASE$ref" -o /tmp/t1_k_cpage.html
  local C=$(csrf /tmp/t1_k_cpage.html)
  curl -s -b "$jar" -c "$jar" -o /tmp/t1_k_cresp.html -w '%{http_code}' -X POST "$BASE$url" "$@" --data-urlencode "$CTF=$C" $(order_confirm "$url" /tmp/t1_k_cpage.html)
}
acct_create() { # name email pw role
  curl -s -b $JA $BASE/admin/staff/new -o /tmp/t1_k_form.html
  local C=$(csrf /tmp/t1_k_form.html)
  curl -s -b $JA -c $JA -o /dev/null -X POST $BASE/admin/staff --data-urlencode "home_branch_id=$SUITE_BID" \
    --data-urlencode "display_name=$1" --data-urlencode "email=$2" \
    --data-urlencode "$PWF=$3" --data-urlencode "role=$4" --data-urlencode "$CTF=$C"
}
acct_create_custom() { # name email pw perm-field...
  local name=$1 email=$2 pw=$3; shift 3
  curl -s -b $JA $BASE/admin/staff/new -o /tmp/t1_k_form.html
  local C=$(csrf /tmp/t1_k_form.html)
  curl -s -b $JA -c $JA -o /dev/null -X POST $BASE/admin/staff --data-urlencode "home_branch_id=$SUITE_BID" \
    --data-urlencode "display_name=$name" --data-urlencode "email=$email" \
    --data-urlencode "$PWF=$pw" "$@" --data-urlencode "$CTF=$C"
}
switch_branch() { spost "$1" "/admin/branch" "/admin" --data-urlencode "branch_id=$2" >/dev/null; }
phone() { printf '090%08d' $((SEED + $1)); }
order_by_phone() { db1 "SELECT id FROM orders WHERE kind = 'takeout' AND customer_phone = '$1' ORDER BY id DESC LIMIT 1"; }
events_of() { db1 "SELECT count(*) FROM order_status_events WHERE order_id = $1"; }
status_of() { db1 "SELECT status FROM orders WHERE id = $1"; }
pickup_of() { db1 "SELECT pickup_number FROM orders WHERE id = $1"; }

# Places a pay-at-pickup takeout order. Args: jar phone item...
takeout_order() {
  local jar=$1 ph=$2; shift 2
  takeout_enter "$jar"; curl -s -b "$jar" -c "$jar" $BASE/takeout -o /dev/null
  local it
  for it in "$@"; do
    cpost "$jar" "/takeout/item/$it/add" "/takeout/item/$it" --data-urlencode "quantity=1" >/dev/null
  done
  cpost "$jar" /takeout/checkout /takeout/cart \
    --data-urlencode "name=K Guest $RUN" --data-urlencode "phone=$ph" \
    --data-urlencode "payment_method=pickup" >/dev/null
  order_by_phone "$ph"
}
# Places a dine-in order with the kitchen item. Args: jar label
dinein_order() {
  local jar=$1 label=$2
  local token=$(create_table $JA "$label")
  curl -s -c "$jar" $BASE/t/$token -o /dev/null
  cpost "$jar" "/item/$KITEM/add" "/item/$KITEM" --data-urlencode "quantity=1" >/dev/null
  cpost "$jar" /order /cart >/dev/null
  local tid=$(db1 "SELECT id FROM dining_tables WHERE label = '$label' ORDER BY id DESC LIMIT 1")
  local sid=$(db1 "SELECT id FROM table_sessions WHERE table_id = $tid ORDER BY id DESC LIMIT 1")
  db1 "SELECT id FROM orders WHERE table_session_id = $sid ORDER BY id DESC LIMIT 1"
}

echo "== setup: menu, accounts"
admin_login $JA
CAT=$(create_category $JA "K Kitchen $RUN" "K Kitchen $RUN")
KITEM=$(create_item $JA "$CAT" "K Ramen $RUN" "K Ramen EN $RUN" 500 10 kitchen)
CITEM=$(create_item $JA "$CAT" "K Cola $RUN" "K Cola EN $RUN" 200 10 counter)
[ -n "$KITEM" ] && [ -n "$CITEM" ] && ok "setup items created" || ng "setup items created"
acct_create "K Kitchen $RUN" "$E_KIT" "$FIXPW" kitchen
acct_create "K Service $RUN" "$E_SVC" "$FIXPW" service
acct_create_custom "K SvcOnly $RUN" "$E_SVO" "$FIXPW" --data-urlencode "perm_service=1"
KID=$(db1 "SELECT id FROM staff WHERE email = '$E_KIT'")
VID=$(db1 "SELECT id FROM staff WHERE email = '$E_SVC'")
WID=$(db1 "SELECT id FROM staff WHERE email = '$E_SVO'")
[ -n "$KID" ] && [ -n "$VID" ] && [ -n "$WID" ] && ok "setup accounts created" || ng "setup accounts created"
staff_login $JK "$E_KIT" "$FIXPW"
staff_login $JV "$E_SVC" "$FIXPW"
staff_login $JW "$E_SVO" "$FIXPW"

echo "== K-01/K-02: birth event, printing, KDS line filtering"
OID1=$(takeout_order /tmp/t1_k_c1.txt "$(phone 1)" $KITEM $CITEM)
PN1=$(pickup_of $OID1)
EV1=$(db1 "SELECT count(*) FROM order_status_events WHERE order_id = $OID1 AND from_status IS NULL AND to_status = 'placed' AND staff_id IS NULL")
NJ1=$(db1 "SELECT count(*) FROM print_jobs WHERE order_id = $OID1")
if [ "$(status_of $OID1)" = "placed" ] && [ "$EV1" = "1" ] && [ "$NJ1" -ge 1 ]; then
  ok "K-01 placement writes the birth event (actor: customer) and still prints"
else ng "K-01 birth event (status $(status_of $OID1) events $EV1 jobs $NJ1)"; fi
curl -s -b $JK $BASE/admin/kitchen -o /tmp/t1_k_kds.html
# The kitchen screen is English (owner decision 2026-12-12):
# lines show the item's English name.
if grep -q "/admin/orders/$OID1/" /tmp/t1_k_kds.html && grep -q "K Ramen EN $RUN" /tmp/t1_k_kds.html \
   && ! grep -q "K Cola EN $RUN" /tmp/t1_k_kds.html && ! grep -q "K Cola $RUN" /tmp/t1_k_kds.html; then
  ok "K-02 KDS shows the placed order with its kitchen line only, by its English name"
else ng "K-02 KDS line filtering"; fi
# K-37: a Japanese-language account still gets the English
# kitchen screen, and an action sent from it answers in English.
db "UPDATE staff SET lang = 'ja' WHERE id = $KID" >/dev/null
curl -s -b $JK $BASE/admin/kitchen -o /tmp/t1_k_kds_ja.html
if grep -q '<html lang="en"' /tmp/t1_k_kds_ja.html && grep -q "K Ramen EN $RUN" /tmp/t1_k_kds_ja.html \
   && grep -q 'Start cooking' /tmp/t1_k_kds_ja.html && grep -q '>Takeout<' /tmp/t1_k_kds_ja.html \
   && ! grep -q '調理開始\|注文済み\|>テイクアウト<\|>店内<\|新規' /tmp/t1_k_kds_ja.html; then
  ok "K-37 a Japanese account's kitchen screen is English (labels and item names)"
else ng "K-37 kitchen screen English for a JA account"; fi
db "UPDATE staff SET lang = NULL WHERE id = $KID" >/dev/null

echo "== K-03: the two gates"
C1=$(code -b $JK $BASE/admin/service); C2=$(code -b $JV $BASE/admin/kitchen)
C3=$(code -b $JA $BASE/admin/kitchen); C4=$(code -b $JA $BASE/admin/service)
if [ "$C1" = "403" ] && [ "$C2" = "403" ] && [ "$C3" = "200" ] && [ "$C4" = "200" ]; then
  ok "K-03 kitchen gate refuses service staff, service gate refuses kitchen staff, full-permission staff pass both"
else ng "K-03 gates (svc-as-kitchen $C1 kds-as-service $C2 admin $C3/$C4)"; fi

echo "== K-04..K-06: area transitions and their actors"
spost $JK "/admin/orders/$OID1/advance" "/admin/kitchen" --data-urlencode "to=cooking" --data-urlencode "ret=kitchen" >/dev/null
EVK=$(db1 "SELECT count(*) FROM order_status_events WHERE order_id = $OID1 AND from_status = 'placed' AND to_status = 'cooking' AND staff_id = $KID")
[ "$(status_of $OID1)" = "cooking" ] && [ "$EVK" = "1" ] \
  && ok "K-04 kitchen starts cooking; the event names the kitchen actor" || ng "K-04 kitchen advance (status $(status_of $OID1) event $EVK)"

OID2=$(dinein_order /tmp/t1_k_c2.txt "K Table2 $RUN")
spost $JA "/admin/orders/$OID2/advance" "/admin/orders" --data-urlencode "to=cooking" >/dev/null
EVB=$(events_of $OID2)
curl -s -b $JK $BASE/admin/kitchen -o /tmp/t1_k_kpage.html
CK=$(csrf /tmp/t1_k_kpage.html)
LOC=$(curl -s -b $JK -o /dev/null -D - -X POST "$BASE/admin/orders/$OID2/advance" \
  --data-urlencode "to=served" --data-urlencode "ret=kitchen" --data-urlencode "$CTF=$CK" | grep -i '^location:' | tr -d '\r')
if [ "$(status_of $OID2)" = "cooking" ] && [ "$(events_of $OID2)" = "$EVB" ] && printf '%s' "$LOC" | grep -q 'error='; then
  ok "K-05 the kitchen area is refused at the service hand-off (no write, refusal carried home)"
else ng "K-05 area refusal (status $(status_of $OID2) events $(events_of $OID2) loc $LOC)"; fi

C5=$(code -b $JW $BASE/admin/service)
spost $JW "/admin/orders/$OID2/advance" "/admin/service" --data-urlencode "to=served" --data-urlencode "ret=service" >/dev/null
EVW=$(db1 "SELECT count(*) FROM order_status_events WHERE order_id = $OID2 AND from_status = 'cooking' AND to_status = 'served' AND staff_id = $WID")
if [ "$C5" = "200" ] && [ "$(status_of $OID2)" = "served" ] && [ "$EVW" = "1" ]; then
  ok "K-06 a service-only account (no orders permission) serves from the service view; the event names the server"
else ng "K-06 service-only serve (service page $C5 status $(status_of $OID2) event $EVW)"; fi

echo "== K-07: pickup completion collects the money"
spost $JK "/admin/orders/$OID1/advance" "/admin/kitchen" --data-urlencode "to=ready" --data-urlencode "ret=kitchen" >/dev/null
EVR=$(events_of $OID1)
spost $JV "/admin/orders/$OID1/advance" "/admin/service" --data-urlencode "to=picked_up" --data-urlencode "ret=service" >/dev/null
NOPAY=$(status_of $OID1); EVM=$(events_of $OID1)
spost $JV "/admin/orders/$OID1/advance" "/admin/service" --data-urlencode "to=picked_up" --data-urlencode "ret=service" \
  --data-urlencode "method=cash" --data-urlencode "tendered_yen=700" >/dev/null
PAY=$(db1 "SELECT count(*) FROM payments WHERE order_id = $OID1 AND method = 'cash' AND amount_yen = 700")
EVP=$(db1 "SELECT count(*) FROM order_status_events WHERE order_id = $OID1 AND from_status = 'ready' AND to_status = 'picked_up' AND staff_id = $VID")
if [ "$NOPAY" = "ready" ] && [ "$EVM" = "$EVR" ] && [ "$(status_of $OID1)" = "picked_up" ] && [ "$PAY" = "1" ] && [ "$EVP" = "1" ]; then
  ok "K-07 pickup without payment details is refused; with cash 700 tendered it completes and records the payment"
else ng "K-07 pickup payment (nopay $NOPAY final $(status_of $OID1) payments $PAY)"; fi

echo "== K-08: invalid transitions write nothing"
OID3=$(takeout_order /tmp/t1_k_c3.txt "$(phone 3)" $KITEM)
spost $JA "/admin/orders/$OID3/advance" "/admin/orders" --data-urlencode "to=served" >/dev/null
spost $JA "/admin/orders/$OID3/advance" "/admin/orders" --data-urlencode "to=picked_up" >/dev/null
S_A=$(status_of $OID3); E_A=$(events_of $OID3)
spost $JA "/admin/orders/$OID3/advance" "/admin/orders" --data-urlencode "to=cooking" >/dev/null
spost $JA "/admin/orders/$OID3/advance" "/admin/orders" --data-urlencode "to=cooking" >/dev/null
if [ "$S_A" = "placed" ] && [ "$E_A" = "1" ] && [ "$(status_of $OID3)" = "cooking" ] && [ "$(events_of $OID3)" = "2" ]; then
  ok "K-08 skipping steps and repeating a step are refused with no event; the legal step lands once"
else ng "K-08 invalid transitions (mid $S_A/$E_A final $(status_of $OID3)/$(events_of $OID3))"; fi

echo "== K-09: priority reorders the floor"
OID4=$(takeout_order /tmp/t1_k_c4.txt "$(phone 4)" $KITEM); PN4=$(pickup_of $OID4)
OID5=$(takeout_order /tmp/t1_k_c5.txt "$(phone 5)" $KITEM); PN5=$(pickup_of $OID5)
curl -s -b $JK $BASE/admin/kitchen -o /tmp/t1_k_kds.html
# Cards are found by order ID: pickup numbers are per business
# date, so an older day's still-open order can carry the same T-number.
card_line() { grep -n "action=\"/admin/orders/$1/" /tmp/t1_k_kds.html | head -1 | cut -d: -f1; }
L4=$(card_line $OID4); L5=$(card_line $OID5)
spost $JK "/admin/orders/$OID5/priority" "/admin/kitchen" --data-urlencode "priority=urgent" --data-urlencode "ret=kitchen" >/dev/null
curl -s -b $JK $BASE/admin/kitchen -o /tmp/t1_k_kds.html
M4=$(card_line $OID4); M5=$(card_line $OID5)
curl -s -b $JA "$BASE/admin/orders?q=$PN5" -o /tmp/t1_k_board.html
AUD=$(db1 "SELECT count(*) FROM staff_audit_logs WHERE action = 'order.priority' AND target_id = $OID5")
if [ "$L4" -lt "$L5" ] && [ "$M5" -lt "$M4" ] && [ "$(db1 "SELECT priority FROM orders WHERE id = $OID5")" = "urgent" ] && [ "$AUD" -ge 1 ] && grep -q "Urgent" /tmp/t1_k_board.html; then
  ok "K-09 marking the younger order urgent moves it first on the KDS, is audited and badged on the board"
else ng "K-09 priority (before $L4<$L5 after $M5<$M4 audit $AUD)"; fi
spost $JK "/admin/orders/$OID5/priority" "/admin/kitchen" --data-urlencode "priority=normal" --data-urlencode "ret=kitchen" >/dev/null

echo "== K-10: the board's prep figure comes from the history"
db "UPDATE order_status_events SET created_at = (SELECT created_at FROM order_status_events WHERE order_id = $OID1 AND to_status = 'ready') - interval '30 seconds' WHERE order_id = $OID1 AND to_status = 'cooking'" >/dev/null
curl -s -b $JA "$BASE/admin/orders?q=$PN1" -o /tmp/t1_k_board.html
# The order card (Rail) shows the figure in its Details block.
grep -q "<dt>Preparation</dt><dd>&#60;1 min</dd>" /tmp/t1_k_board.html && PRE1=ok || PRE1=ng
db "UPDATE order_status_events SET created_at = (SELECT created_at FROM order_status_events WHERE order_id = $OID1 AND to_status = 'ready') - interval '3 minutes' WHERE order_id = $OID1 AND to_status = 'cooking'" >/dev/null
curl -s -b $JA "$BASE/admin/orders?q=$PN1" -o /tmp/t1_k_board.html
grep -q "<dt>Preparation</dt><dd>3 min</dd>" /tmp/t1_k_board.html && PRE2=ok || PRE2=ng
[ "$PRE1" = "ok" ] && [ "$PRE2" = "ok" ] \
  && ok "K-10 board prep follows the history: <1 min at a 30-second prep, 3 min at a 3-minute prep (fixture shifts)" \
  || ng "K-10 board prep (fast $PRE1 backdated $PRE2)"

echo "== K-11: branch isolation on the KDS"
spost $JA "/admin/branches" "/admin/branches/new" \
  --data-urlencode "name=K Annex $RUN" --data-urlencode "name_en=K Annex $RUN" \
  --data-urlencode "address=1-1 Annex" --data-urlencode "phone=03-0000-0000" \
  --data-urlencode "display_order=9" >/dev/null
BID=$(db1 "SELECT id FROM branches WHERE name = 'K Annex $RUN'")
switch_branch $JA $BID
curl -s -b $JA $BASE/admin/kitchen -o /tmp/t1_k_kds.html
grep -q "/admin/orders/$OID4/" /tmp/t1_k_kds.html && ISO1=ng || ISO1=ok
suite_branch_use $JA
curl -s -b $JA $BASE/admin/kitchen -o /tmp/t1_k_kds.html
grep -q "/admin/orders/$OID4/" /tmp/t1_k_kds.html && ISO2=ok || ISO2=ng
[ -n "$BID" ] && [ "$ISO1" = "ok" ] && [ "$ISO2" = "ok" ] \
  && ok "K-11 the KDS shows the working branch's orders only" || ng "K-11 branch isolation (other $ISO1 own $ISO2)"

echo "== K-12: rejection from the KDS is the cancel path"
OID6=$(takeout_order /tmp/t1_k_c6.txt "$(phone 6)" $KITEM); PN6=$(pickup_of $OID6)
spost $JK "/admin/orders/$OID6/cancel" "/admin/kitchen" \
  --data-urlencode "reason=K Reject $RUN" --data-urlencode "ret=kitchen" >/dev/null
EVC=$(db1 "SELECT count(*) FROM order_status_events WHERE order_id = $OID6 AND from_status = 'placed' AND to_status = 'cancelled' AND staff_id = $KID")
curl -s -b $JK $BASE/admin/kitchen -o /tmp/t1_k_kds.html
if [ "$(status_of $OID6)" = "cancelled" ] && [ "$(db1 "SELECT cancel_reason FROM orders WHERE id = $OID6")" = "K Reject $RUN" ] && [ "$EVC" = "1" ] && ! grep -q "action=\"/admin/orders/$OID6/" /tmp/t1_k_kds.html; then
  ok "K-12 kitchen rejection cancels with the reason, records the event and clears the card"
else ng "K-12 rejection (status $(status_of $OID6) event $EVC)"; fi

echo "== SA-3-07: KDS Reject still works for cooking; a ready order is not rejected (DV-3)"
OIDR1=$(takeout_order /tmp/t1_k_cr1.txt "$(phone 71)" $KITEM)
spost $JK "/admin/orders/$OIDR1/advance" "/admin/kitchen" --data-urlencode "to=cooking" --data-urlencode "ret=kitchen" >/dev/null
spost $JK "/admin/orders/$OIDR1/cancel" "/admin/kitchen" \
  --data-urlencode "reason=K Reject cooking $RUN" --data-urlencode "ret=kitchen" >/dev/null
OIDR2=$(takeout_order /tmp/t1_k_cr2.txt "$(phone 72)" $KITEM)
spost $JK "/admin/orders/$OIDR2/advance" "/admin/kitchen" --data-urlencode "to=cooking" --data-urlencode "ret=kitchen" >/dev/null
spost $JK "/admin/orders/$OIDR2/advance" "/admin/kitchen" --data-urlencode "to=ready" --data-urlencode "ret=kitchen" >/dev/null
CODE=$(spost $JK "/admin/orders/$OIDR2/cancel" "/admin/kitchen" \
  --data-urlencode "reason=K Reject ready $RUN" --data-urlencode "ret=kitchen")
if [ "$(status_of $OIDR1)" = "cancelled" ] && [ "$(status_of $OIDR2)" = "ready" ] && [ "$CODE" = "403" ]; then
  ok "SA-3-07 Reject cancels a cooking order; a ready order answers 403 and stays ready (comp is the register's)"
else ng "SA-3-07 KDS reject (cooking -> $(status_of $OIDR1), ready -> $(status_of $OIDR2), code $CODE)"; fi

echo "== K-13/K-14: aging colours and the KDS prep figure"
OID7=$(takeout_order /tmp/t1_k_c7.txt "$(phone 7)" $KITEM)
db "UPDATE orders SET created_at = now() - interval '12 minutes' WHERE id = $OID7" >/dev/null
curl -s -b $JK $BASE/admin/kitchen -o /tmp/t1_k_kds.html
if grep -q 'age-late' /tmp/t1_k_kds.html && grep -q '12 min' /tmp/t1_k_kds.html; then
  ok "K-13 an order placed 12 minutes ago (fixture shift) shows the late escalation and its age"
else ng "K-13 aging escalation"; fi
OID8=$(takeout_order /tmp/t1_k_c8.txt "$(phone 8)" $KITEM); PN8=$(pickup_of $OID8)
spost $JK "/admin/orders/$OID8/advance" "/admin/kitchen" --data-urlencode "to=cooking" --data-urlencode "ret=kitchen" >/dev/null
spost $JK "/admin/orders/$OID8/advance" "/admin/kitchen" --data-urlencode "to=ready" --data-urlencode "ret=kitchen" >/dev/null
db "UPDATE order_status_events SET created_at = created_at - interval '4 minutes' WHERE order_id = $OID8 AND to_status = 'cooking'" >/dev/null
curl -s -b $JK $BASE/admin/kitchen -o /tmp/t1_k_kds.html
curl -s -b $JV $BASE/admin/service -o /tmp/t1_k_svc.html
if grep -q 'Prep: 4 min' /tmp/t1_k_kds.html && grep -q "$PN8" /tmp/t1_k_svc.html && grep -q '4 min' /tmp/t1_k_svc.html; then
  ok "K-14 the ready card and the service pickup both show the history-derived prep time (4 min, fixture shift)"
else ng "K-14 prep on KDS/service"; fi

echo "== K-15: the service view serves, lists and answers calls"
OID9=$(dinein_order /tmp/t1_k_c9.txt "K Table9 $RUN")
spost $JA "/admin/orders/$OID9/advance" "/admin/orders" --data-urlencode "to=cooking" >/dev/null
cpost /tmp/t1_k_c9.txt /call-staff /orders >/dev/null
curl -s -b $JV $BASE/admin/service -o /tmp/t1_k_svc.html
grep -q "K Table9 $RUN" /tmp/t1_k_svc.html && SVC1=ok || SVC1=ng
spost $JV "/admin/orders/$OID9/advance" "/admin/service" --data-urlencode "to=served" --data-urlencode "ret=service" >/dev/null
SID9=$(db1 "SELECT table_session_id FROM orders WHERE id = $OID9")
CALLID=$(db1 "SELECT id FROM staff_calls WHERE table_session_id = $SID9 AND resolved_at IS NULL ORDER BY id DESC LIMIT 1")
spost $JV "/admin/calls/$CALLID/resolve" "/admin/service" --data-urlencode "ret=service" >/dev/null
curl -s -b $JV $BASE/admin/service -o /tmp/t1_k_svc.html
if [ "$SVC1" = "ok" ] && [ "$(status_of $OID9)" = "served" ] && [ -n "$(db1 "SELECT resolved_at FROM staff_calls WHERE id = $CALLID")" ] && grep -q "K Table9 $RUN" /tmp/t1_k_svc.html; then
  ok "K-15 service view lists the table to serve and its open call; serving and resolving both land"
else ng "K-15 service view (list $SVC1 status $(status_of $OID9))"; fi

echo "== K-16: board search"
curl -s -b $JA "$BASE/admin/orders?q=$PN8" -o /tmp/t1_k_board.html
grep -q "/admin/orders/$OID8/advance" /tmp/t1_k_board.html && ! grep -q "/admin/orders/$OID4/advance" /tmp/t1_k_board.html && SR1=ok || SR1=ng
curl -s -b $JA "$BASE/admin/orders?q=$(phone 8)" -o /tmp/t1_k_board.html
grep -q "/admin/orders/$OID8/advance" /tmp/t1_k_board.html && SR2=ok || SR2=ng
curl -s -b $JA "$BASE/admin/orders?q=$OID8" -o /tmp/t1_k_board.html
grep -q "/admin/orders/$OID8/advance" /tmp/t1_k_board.html && SR3=ok || SR3=ng
[ "$SR1" = "ok" ] && [ "$SR2" = "ok" ] && [ "$SR3" = "ok" ] \
  && ok "K-16 the board finds an order by pickup number, by phone and by exact order id" \
  || ng "K-16 board search (pickup $SR1 phone $SR2 id $SR3)"

echo "== K-17/K-18/K-20: kitchen limits and KDS exclusions"
C6=$(code -b $JK $BASE/admin/billing)
spost $JK "/admin/orders/$OID1/void" "/admin/kitchen" --data-urlencode "reason=K Void $RUN" --data-urlencode "ret=kitchen" >/dev/null
if [ "$C6" = "403" ] && [ "$(status_of $OID1)" = "picked_up" ] && [ -z "$(db1 "SELECT voided_at FROM orders WHERE id = $OID1")" ]; then
  ok "K-17 the kitchen area is refused at billing and cannot void a paid order"
else ng "K-17 kitchen limits (billing $C6 status $(status_of $OID1))"; fi
JC10=/tmp/t1_k_c10.txt
takeout_enter $JC10; curl -s -b $JC10 -c $JC10 $BASE/takeout -o /dev/null
cpost $JC10 "/takeout/item/$KITEM/add" "/takeout/item/$KITEM" --data-urlencode "quantity=1" >/dev/null
cpost $JC10 /takeout/checkout /takeout/cart \
  --data-urlencode "name=K Crafted $RUN" --data-urlencode "phone=$(phone 10)" \
  --data-urlencode "payment_method=komoju" >/dev/null
OID10=$(order_by_phone "$(phone 10)"); PN10=$(pickup_of $OID10)
OID12=$(takeout_order /tmp/t1_k_c12.txt "$(phone 12)" $CITEM); PN12=$(pickup_of $OID12)
curl -s -b $JK $BASE/admin/kitchen -o /tmp/t1_k_kds.html
if [ "$(status_of $OID10)" = "placed" ] && grep -q "/admin/orders/$OID10/" /tmp/t1_k_kds.html; then
  ok "K-18 a crafted prepay checkout is an ordinary placed order on the kitchen display (DV-18)"
else ng "K-18 crafted prepay checkout reaches the kitchen (status $(status_of $OID10))"; fi
curl -s -b $JA "$BASE/admin/orders?q=$PN12" -o /tmp/t1_k_board.html
if ! grep -q "/admin/orders/$OID12/" /tmp/t1_k_kds.html && grep -q "/admin/orders/$OID12/advance" /tmp/t1_k_board.html; then
  ok "K-20 a counter-only order is on the board but never on the KDS"
else ng "K-20 counter-only exclusion"; fi

echo "== K-19: a session void records its event"
acct_create "K Manager $RUN" "k-mgr-$RUN@example.com" "$FIXPW" branch_manager
MID=$(db1 "SELECT id FROM staff WHERE email = 'k-mgr-$RUN@example.com'")
JM=/tmp/t1_k_mgr.txt
staff_login $JM "k-mgr-$RUN@example.com" "$FIXPW"
OID11=$(dinein_order /tmp/t1_k_c11.txt "K Table11 $RUN")
SID11=$(db1 "SELECT table_session_id FROM orders WHERE id = $OID11")
spost $JM "/admin/billing/$SID11/start" "/admin/billing/$SID11" >/dev/null
# A void is for a settled bill (WORKBOOK_SAFETY_FIXES SF-04): settle first.
spost $JM "/admin/billing/$SID11/pay" "/admin/billing/$SID11" --data-urlencode "method=card_external" >/dev/null
spost $JM "/admin/billing/$SID11/void" "/admin/billing/$SID11" --data-urlencode "reason=K Void $RUN" >/dev/null
EVV=$(db1 "SELECT count(*) FROM order_status_events WHERE order_id = $OID11 AND to_status = 'voided' AND staff_id = $MID")
if [ "$(status_of $OID11)" = "voided" ] && [ "$EVV" = "1" ]; then
  ok "K-19 voiding a session's bill moves the order to voided with the event recorded"
else ng "K-19 void event (status $(status_of $OID11) event $EVV)"; fi

# --- UX Wave 1, Batch A (docs/workbooks/WORKBOOK_UX_WAVE1.md §5) ---
KW=$(create_item $JA "$CAT" "K Wave $RUN" "K Wave EN $RUN" 2500 10 kitchen)
adv() { spost $JA "/admin/orders/$1/advance" "/admin/orders" --data-urlencode "to=$2" >/dev/null; }
hxadv() { # jar referrer order [data...] -> HX answer in /tmp/t1_k_hx.html
  local jar=$1 ref=$2 oid=$3; shift 3
  curl -s -b "$jar" "$BASE$ref" -o /tmp/t1_k_hpage.html
  curl -s -b "$jar" -c "$jar" -H 'HX-Request: true' -o /tmp/t1_k_hx.html -X POST "$BASE/admin/orders/$oid/advance" \
    "$@" --data-urlencode "$CTF=$(csrf /tmp/t1_k_hpage.html)"
}
U_P=$(takeout_order /tmp/t1_k_uwp.txt "$(phone 901)" $KW)
U_C=$(takeout_order /tmp/t1_k_uwc.txt "$(phone 902)" $KW); adv $U_C cooking
U_R=$(takeout_order /tmp/t1_k_uwr.txt "$(phone 903)" $KW); adv $U_R cooking; adv $U_R ready
U_X=$(takeout_order /tmp/t1_k_uwx.txt "$(phone 904)" $KW)
spost $JA "/admin/orders/$U_X/cancel" "/admin/orders" --data-urlencode "reason=K UW40 $RUN" >/dev/null
U_S=$(dinein_order /tmp/t1_k_uws.txt "K-UW40-$RUN"); adv $U_S cooking; adv $U_S served

echo "== UW1-40: every board status badge carries its colour class"
curl -s -b $JA "$BASE/admin/orders" | tr -d '\n' > /tmp/t1_k_uw40.html
# The order card (Rail): the first status badge after the card's
# order number is the card's own (every card carries one). Found
# by byte offset, so a print-failed line with several reprints
# between the two never pushes the badge out of reach.
badge_of() {
  local off
  off=$(grep -boF "<span class=\"rail-id\">#$1</span>" /tmp/t1_k_uw40.html | head -1 | cut -d: -f1)
  [ -n "$off" ] && tail -c +"$((off + 1))" /tmp/t1_k_uw40.html | head -c 20000 | grep -o 'admin-badge status-[a-z_]*' | head -1
}
GOT="$(badge_of $U_P) $(badge_of $U_C) $(badge_of $U_R) $(badge_of $U_S) $(badge_of $U_X)"
WANT="admin-badge status-placed admin-badge status-cooking admin-badge status-ready admin-badge status-served admin-badge status-cancelled"
if [ "$GOT" = "$WANT" ] && grep -q 'class="dash-status-chip status-cooking"' /tmp/t1_k_uw40.html; then
  ok "UW1-40 placed, cooking, ready, served and cancelled rows carry status-placed/-cooking/-ready/-served/-cancelled; the count chips too"
else ng "UW1-40 board status classes (got: $GOT)"; fi

echo "== UW1-42: KDS columns and service sections carry the status bar"
curl -s -b $JK "$BASE/admin/kitchen" | tr -d '\n' > /tmp/t1_k_uw42k.html
curl -s -b $JV "$BASE/admin/service" | tr -d '\n' > /tmp/t1_k_uw42s.html
NK=0; for st in placed cooking ready; do grep -q "class=\"kds-column status-bar status-bar-$st\" data-kds-col=\"$st\"" /tmp/t1_k_uw42k.html && NK=$((NK+1)); done
NS=$(grep -o 'class="admin-panel status-bar status-bar-[a-z]*">  <h2' /tmp/t1_k_uw42s.html | wc -l)
if [ "$NK" = "3" ] && [ "$NS" -ge 2 ] && grep -q 'status-bar status-bar-ready">  <h2 class="admin-h2">Ready for pickup' /tmp/t1_k_uw42s.html; then
  ok "UW1-42 the three KDS columns and the service sections ($NS) carry their status bar class"
else ng "UW1-42 status bars (KDS $NK/3, service sections $NS)"; fi

echo "== UW1-47: a cash Picked up of ¥3,000 on ¥2,500 shows the change card (S-05 and S-07)"
hxadv $JA "/admin/orders" $U_R --data-urlencode "to=picked_up" --data-urlencode "method=cash" --data-urlencode "tendered_yen=3000"
C5=$(tr -d '\n' < /tmp/t1_k_hx.html | grep -o 'id="change-card-slot" hx-swap-oob="true"><div class="change-card" data-change-card.\{0,400\}')
U_R2=$(takeout_order /tmp/t1_k_uwr2.txt "$(phone 905)" $KW); adv $U_R2 cooking; adv $U_R2 ready
hxadv $JV "/admin/service" $U_R2 --data-urlencode "to=picked_up" --data-urlencode "ret=service" --data-urlencode "method=cash" --data-urlencode "tendered_yen=3000"
C7=$(tr -d '\n' < /tmp/t1_k_hx.html | grep -o 'id="change-card-slot" hx-swap-oob="true"><div class="change-card" data-change-card.\{0,400\}')
P5=$(db1 "SELECT amount_yen || '/' || tendered_yen || '/' || change_yen FROM payments WHERE order_id = $U_R")
P7=$(db1 "SELECT amount_yen || '/' || tendered_yen || '/' || change_yen FROM payments WHERE order_id = $U_R2")
if [ "$P5" = "2500/3000/500" ] && [ "$P7" = "2500/3000/500" ] \
   && echo "$C5" | grep -q 'change-card-amount">￥500<' && echo "$C7" | grep -q 'change-card-amount">￥500<' \
   && echo "$C7" | grep -q 'Tendered ￥3,000</span> · <span>Paid ￥2,500'; then
  ok "UW1-47 the board and the service view answer a cash pickup with the change card ￥500"
else ng "UW1-47 pickup change card (S-05 payment $P5 card ${C5:0:80}; S-07 payment $P7 card ${C7:0:80})"; fi

# --- UX Wave 1, Batch C (docs/workbooks/WORKBOOK_UX_WAVE1.md §7) ---
# Cuts one order's card out of a saved KDS page (newlines removed).
kds_card() { # file order-id
  tr -d '\n' < "$1" | sed 's/<article /\n<article /g' | grep "/admin/orders/$2/" | head -1
}
C_P=$(takeout_order /tmp/t1_k_ucp.txt "$(phone 911)" $KW)
C_C=$(takeout_order /tmp/t1_k_ucc.txt "$(phone 912)" $KW); adv $C_C cooking
C_R=$(takeout_order /tmp/t1_k_ucr.txt "$(phone 913)" $KW); adv $C_R cooking; adv $C_R ready
C_D=$(dinein_order /tmp/t1_k_ucd.txt "K-UWC-$RUN"); adv $C_D cooking
db "UPDATE order_items SET note = 'K no nuts $RUN' WHERE order_id = $C_P" >/dev/null
curl -s -b $JK "$BASE/admin/kitchen" -o /tmp/t1_k_uwc.html
CARD_P=$(kds_card /tmp/t1_k_uwc.html $C_P)
CARD_C=$(kds_card /tmp/t1_k_uwc.html $C_C)
CARD_R=$(kds_card /tmp/t1_k_uwc.html $C_R)
CARD_D=$(kds_card /tmp/t1_k_uwc.html $C_D)

echo "== UW1-20: the KDS top bar starts with sound off"
if tr -d '\n' < /tmp/t1_k_uwc.html | grep -q 'data-sound-toggle="kds-sound" aria-pressed="false"[^>]*>🔕 Sound off</button>' \
   && grep -q 'data-alert-scope="kds-sound"' /tmp/t1_k_uwc.html && grep -q 'data-dark-toggle aria-pressed="false">◐ Dark<' /tmp/t1_k_uwc.html; then
  ok "UW1-20 the sound toggle reads 🔕 Sound off with aria-pressed=false; the dark toggle is off"
else ng "UW1-20 sound toggle markup"; fi
if echo "$CARD_P" | grep -q "data-alert-id=\"o$C_P\"" && ! echo "$CARD_C" | grep -q 'data-alert-id' && ! echo "$CARD_R" | grep -q 'data-alert-id'; then
  ok "UW1-20 only a Placed card carries the alert id (cooking and ready never alert)"
else ng "UW1-20 alert ids (placed/cooking/ready)"; fi

echo "== UW1-27: a line note renders as a boxed ⚠ row"
if echo "$CARD_P" | grep -q "<span class=\"kds-note-box\"><span class=\"kds-note-icon\" aria-hidden=\"true\">⚠</span> <span class=\"kds-note\">K no nuts $RUN</span></span>" \
   && ! echo "$CARD_C" | grep -q 'kds-note-box'; then
  ok "UW1-27 the note sits in its own kds-note-box with the ⚠ icon; a line without a note has none"
else ng "UW1-27 boxed note row"; fi

echo "== UW1-30: a placed card's header is one submit button that starts cooking"
if echo "$CARD_P" | grep -q "<form method=\"post\" action=\"/admin/orders/$C_P/advance\" class=\"kds-head-form\"" \
   && echo "$CARD_P" | grep -q '<input type="hidden" name="to" value="cooking">' \
   && echo "$CARD_P" | grep -q '<button type="submit" class="kds-card-head kds-head-button" data-kds-head="cooking">' \
   && echo "$CARD_P" | grep -q '▶</span> Start cooking</span>'; then
  ok "UW1-30 the placed header is the Start cooking submit button"
else ng "UW1-30 placed header button"; fi
hxadv $JK "/admin/kitchen" $C_P --data-urlencode "to=cooking" --data-urlencode "ret=kitchen"
[ "$(status_of $C_P)" = "cooking" ] && grep -q 'kds-columns' /tmp/t1_k_hx.html \
  && ok "UW1-30 tapping the header moves the order to cooking and answers the board" \
  || ng "UW1-30 header tap (status $(status_of $C_P))"

echo "== UW1-31: a takeout cooking card's header marks it ready"
if echo "$CARD_C" | grep -q 'data-kds-head="ready"' && echo "$CARD_C" | grep -q '✓</span> Mark ready</span>'; then
  hxadv $JK "/admin/kitchen" $C_C --data-urlencode "to=ready" --data-urlencode "ret=kitchen"
  [ "$(status_of $C_C)" = "ready" ] && ok "UW1-31 the takeout cooking header is ✓ Mark ready and marks it ready" \
    || ng "UW1-31 mark ready via header (status $(status_of $C_C))"
else ng "UW1-31 takeout cooking header button missing"; fi

echo "== UW1-32: a ready takeout card has no header button"
if [ -n "$CARD_R" ] && ! echo "$CARD_R" | grep -q 'kds-head-button' \
   && echo "$CARD_R" | grep -q '<header class="kds-card-head">.*Ready for pickup' && ! echo "$CARD_R" | grep -q 'With service'; then
  ok "UW1-32 a ready takeout card keeps a plain header with Ready for pickup"
else ng "UW1-32 plain header"; fi

echo "== UW1-67..72: the optional dine-in Mark ready step"
# One order's event count for a move made by a given account.
moved_by() { db1 "SELECT count(*) FROM order_status_events WHERE order_id = $1 AND from_status = '$2' AND to_status = '$3' AND staff_id = $4"; }
ready_count() { tr -d '\n' < "$1" | grep -o 'data-kds-tab-button="ready"[^>]*>Ready ([0-9]*)' | grep -o '[0-9]*)' | tr -d ')'; }
D_R=$(dinein_order /tmp/t1_k_udr.txt "K-UW67-$RUN")
hxadv $JK "/admin/kitchen" $D_R --data-urlencode "to=cooking" --data-urlencode "ret=kitchen"
curl -s -b $JK "$BASE/admin/kitchen" -o /tmp/t1_k_uw67.html
CARD=$(kds_card /tmp/t1_k_uw67.html $D_R); NR0=$(ready_count /tmp/t1_k_uw67.html)
echo "$CARD" | grep -q 'data-kds-head="ready"' && echo "$CARD" | grep -q '✓</span> Mark ready</span>' && ! echo "$CARD" | grep -q 'With service' && HEAD=ok || HEAD=ng
hxadv $JK "/admin/kitchen" $D_R --data-urlencode "to=ready" --data-urlencode "ret=kitchen"
if [ "$HEAD" = "ok" ] && [ "$(status_of $D_R)" = "ready" ] && [ "$(moved_by $D_R placed cooking $KID)" = "1" ] && [ "$(moved_by $D_R cooking ready $KID)" = "1" ]; then
  ok "UW1-67 the kitchen takes a dine-in order placed -> cooking -> ready from its own screen"
else ng "UW1-67 dine-in mark ready (header $HEAD status $(status_of $D_R))"; fi
curl -s -b $JK "$BASE/admin/kitchen" -o /tmp/t1_k_uw68.html
CARD=$(kds_card /tmp/t1_k_uw68.html $D_R); NR1=$(ready_count /tmp/t1_k_uw68.html)
INCOL=$(tr -d '\n' < /tmp/t1_k_uw68.html | grep -o 'data-kds-col="ready".*' | grep -c "/admin/orders/$D_R/")
if [ "$INCOL" = "1" ] && [ "$NR1" = "$((NR0 + 1))" ] && ! echo "$CARD" | grep -q 'kds-head-button\|/advance"\|Ready for pickup' && echo "$CARD" | grep -q '<header class="kds-card-head">.*With service'; then
  ok "UW1-68 the ready dine-in card is in the Ready column and count ($NR0 -> $NR1), With service, no further action"
else ng "UW1-68 ready dine-in card (in column $INCOL, count $NR0 -> $NR1)"; fi

# Guest pages carry no kitchen progress (owner decision
# 2026-12-29); the order itself is there, in both languages.
G72=ok
for L in en ja; do
  cpost /tmp/t1_k_udr.txt /lang /orders --data-urlencode "lang=$L" >/dev/null
  for P in orders bill; do
    curl -s -b /tmp/t1_k_udr.txt "$BASE/$P" | tr -d '\n' > /tmp/t1_k_uw72_${P}_$L.html
    grep -q ": $D_R\b" /tmp/t1_k_uw72_${P}_$L.html || G72="ng ($P $L: order missing)"
    grep -q 'Received\|Cooking\|Served\|Ready for pickup\|注文受付\|調理中\|提供済み\|できあがりました\|order-step' /tmp/t1_k_uw72_${P}_$L.html && G72="ng ($P $L: progress shown)"
  done
done
[ "$G72" = "ok" ] && ok "UW1-72 the guest's order page and bill list a ready order without any kitchen progress" || ng "UW1-72 guest status $G72"

EV0=$(events_of $D_R)
spost $JK "/admin/orders/$D_R/advance" "/admin/kitchen" --data-urlencode "to=served" --data-urlencode "ret=kitchen" >/dev/null
S69K=$(status_of $D_R); EV1=$(events_of $D_R)
curl -s -b $JW "$BASE/admin/service" | tr -d '\n' > /tmp/t1_k_uw69.html
ROW=$(grep -o '<ul class="svc-tables".*' /tmp/t1_k_uw69.html | sed 's/<section .*//' | sed 's/<li>/\n<li>/g' | grep "/admin/orders/$D_R/advance" | grep -c 'name="to" value="served"')
PICK=$(grep -c "<tr data-alert-id=\"o$D_R\"" /tmp/t1_k_uw69.html)
spost $JW "/admin/orders/$D_R/advance" "/admin/service" --data-urlencode "to=served" --data-urlencode "ret=service" >/dev/null
if [ "$S69K" = "ready" ] && [ "$EV0" = "$EV1" ] && [ "$ROW" = "1" ] && [ "$PICK" = "0" ] && [ "$(status_of $D_R)" = "served" ] && [ "$(moved_by $D_R ready served $WID)" = "1" ]; then
  ok "UW1-69 the service view lists the ready dine-in order at its table and serves it; the kitchen account is refused that move"
else ng "UW1-69 serve from ready (kitchen try $S69K, row $ROW, pickup row $PICK, status $(status_of $D_R))"; fi

# UW1-78: that same service page, D_R ready beside C_D cooking.
svc_row() { grep -o '<ul class="svc-tables".*' /tmp/t1_k_uw69.html | sed 's/<section .*//' | sed 's/<li/\n<li/g' | grep "/admin/orders/$1/advance"; }
R78=$(svc_row $D_R); C78=$(svc_row $C_D)
if echo "$R78" | grep -q "<li data-alert-id=\"o$D_R\">.*Ready to serve" && [ -n "$C78" ] && ! echo "$C78" | grep -q 'data-alert-id\|Ready to serve'; then
  ok "UW1-78 the ready dine-in row carries the Ready to serve chip and an alert id; the cooking one has neither"
else ng "UW1-78 service ready chip"; fi

# C_D is still cooking: never marked ready.
spost $JW "/admin/orders/$C_D/advance" "/admin/service" --data-urlencode "to=served" --data-urlencode "ret=service" >/dev/null
[ "$(status_of $C_D)" = "served" ] && [ "$(moved_by $C_D cooking served $WID)" = "1" ] && [ "$(db1 "SELECT count(*) FROM order_status_events WHERE order_id = $C_D AND to_status = 'ready'")" = "0" ] \
  && ok "UW1-70 a dine-in order the kitchen never marked ready is served straight from cooking" || ng "UW1-70 serve from cooking (status $(status_of $C_D))"

T_X=$(takeout_order /tmp/t1_k_utx.txt "$(phone 915)" $KW); adv $T_X cooking; adv $T_X served; T1=$(status_of $T_X)
adv $T_X ready; T2=$(status_of $T_X); adv $T_X served; T3=$(status_of $T_X)
spost $JV "/admin/orders/$T_X/advance" "/admin/service" --data-urlencode "to=picked_up" --data-urlencode "ret=service" --data-urlencode "method=cash" --data-urlencode "tendered_yen=2500" >/dev/null
[ "$T1/$T2/$T3/$(status_of $T_X)" = "cooking/ready/ready/picked_up" ] \
  && ok "UW1-71 takeout is unchanged: cooking -> ready -> picked_up, served refused at both steps" || ng "UW1-71 takeout path ($T1/$T2/$T3/$(status_of $T_X))"

echo "== UW1-73..76: dine-in leftovers can be marked served"
served_btn() { kds_card "$1" "$2" | grep -c 'class="kds-served-form".*name="to" value="served".*Mark served</button>'; }
backdate() { db "UPDATE orders SET created_at = now() - interval '2 days' WHERE id = $1" >/dev/null; }
L_P=$(dinein_order /tmp/t1_k_ul1.txt "K-UW73P-$RUN"); L_C=$(dinein_order /tmp/t1_k_ul2.txt "K-UW73C-$RUN"); L_R=$(dinein_order /tmp/t1_k_ul3.txt "K-UW73R-$RUN")
adv $L_C cooking; adv $L_R cooking; adv $L_R ready
curl -s -b $JK "$BASE/admin/kitchen" -o /tmp/t1_k_uw74.html
B74="$(served_btn /tmp/t1_k_uw74.html $L_P)$(served_btn /tmp/t1_k_uw74.html $L_C)$(served_btn /tmp/t1_k_uw74.html $L_R)"
EV0=$(events_of $L_P)
hxadv $JK "/admin/kitchen" $L_P --data-urlencode "to=served" --data-urlencode "ret=kitchen"; K74=$(status_of $L_P)
hxadv $JA "/admin/kitchen" $L_P --data-urlencode "to=served" --data-urlencode "ret=kitchen"
[ "$B74" = "000" ] && [ "$K74/$(status_of $L_P)" = "placed/placed" ] && [ "$(events_of $L_P)" = "$EV0" ] \
  && ok "UW1-74 today's dine-in orders have no Mark served on the KDS, and placed -> served is refused (kitchen and full account)" \
  || ng "UW1-74 today's orders (buttons $B74, status $K74/$(status_of $L_P))"

# L_C's bill is recorded as paid and closed, as after a guest has left.
L_S=$(db1 "SELECT table_session_id FROM orders WHERE id = $L_C")
db "INSERT INTO payments (table_session_id, branch_id, method, status, amount_yen) SELECT table_session_id, branch_id, 'cash', 'captured', total_yen FROM orders WHERE id = $L_C" >/tmp/t1_k_uw76.log 2>&1
db "UPDATE table_sessions SET status = 'closed', closed_at = now() WHERE id = $L_S" >/dev/null
money76() { db1 "SELECT (SELECT total_yen FROM orders WHERE id = $L_C) || '|' || (SELECT string_agg(p::text, ';' ORDER BY p.id) FROM payments p WHERE table_session_id = $L_S)"; }
M0=$(money76)
backdate $L_P; backdate $L_C; backdate $L_R
curl -s -b $JK "$BASE/admin/kitchen" -o /tmp/t1_k_uw73.html
B73="$(served_btn /tmp/t1_k_uw73.html $L_P)$(served_btn /tmp/t1_k_uw73.html $L_C)$(served_btn /tmp/t1_k_uw73.html $L_R)"
for O in $L_P $L_C $L_R; do hxadv $JK "/admin/kitchen" $O --data-urlencode "to=served" --data-urlencode "ret=kitchen"; done
curl -s -b $JK "$BASE/admin/kitchen" -o /tmp/t1_k_uw73b.html
GONE=$(grep -c "/admin/orders/\($L_P\|$L_C\|$L_R\)/" /tmp/t1_k_uw73b.html)
E73="$(moved_by $L_P placed served $KID)$(moved_by $L_C cooking served $KID)$(moved_by $L_R ready served $KID)"
[ "$B73" = "111" ] && [ "$(status_of $L_P)/$(status_of $L_C)/$(status_of $L_R)" = "served/served/served" ] && [ "$E73" = "111" ] && [ "$GONE" = "0" ] \
  && ok "UW1-73 the kitchen marks placed, cooking and ready dine-in leftovers served; one event each, and the cards leave the strip" \
  || ng "UW1-73 leftovers (buttons $B73, status $(status_of $L_P)/$(status_of $L_C)/$(status_of $L_R), events $E73, still shown $GONE)"
[ -n "$M0" ] && [ "$M0" = "$(money76)" ] && ok "UW1-76 a paid bill's leftover: the order total and payment row are untouched" || ng "UW1-76 money moved or no payment row ($M0 -> $(money76); $(head -c 200 /tmp/t1_k_uw76.log))"

L_T=$(takeout_order /tmp/t1_k_ul4.txt "$(phone 916)" $KW); adv $L_T cooking; adv $L_T ready; backdate $L_T
curl -s -b $JK "$BASE/admin/kitchen" -o /tmp/t1_k_uw75.html
hxadv $JA "/admin/kitchen" $L_T --data-urlencode "to=served" --data-urlencode "ret=kitchen"
[ -n "$(kds_card /tmp/t1_k_uw75.html $L_T)" ] && [ "$(served_btn /tmp/t1_k_uw75.html $L_T)" = "0" ] && [ "$(status_of $L_T)" = "ready" ] \
  && ok "UW1-75 a takeout leftover has no Mark served and served is refused" || ng "UW1-75 takeout leftover (status $(status_of $L_T))"

echo "== UW1-33: Reject is reached through ⋯ and still needs a reason"
MORE_P=$(echo "$CARD_P" | grep -o '<details class="kds-more">.*</details>')
if echo "$MORE_P" | grep -q '<div class="kds-more-menu" role="group" aria-label="More actions">' && echo "$MORE_P" | grep -q '<summary class="kds-more-button" aria-label="More actions"' \
   && echo "$MORE_P" | grep -q "action=\"/admin/orders/$C_P/cancel\"" && echo "$MORE_P" | grep -q 'name="reason" required' \
   && echo "$MORE_P" | grep -q 'Mark urgent' && ! echo "$CARD_P" | sed 's|<details class="kds-more">.*||; s|<form[^>]*class="dish-cancel"[^>]*>||g' | grep -q '/priority\|/cancel' \
   && echo "$CARD_R" | grep -q '<details class="kds-more">' && ! echo "$CARD_R" | grep -q '/cancel"'; then
  ok "UW1-33 Mark urgent and Reject (the whole order) live only in the ⋯ menu; a ready card's menu has no Reject"
else ng "UW1-33 ⋯ menu contents"; fi
C_J=$(takeout_order /tmp/t1_k_ucj.txt "$(phone 914)" $KW)
CODE=$(spost $JK "/admin/orders/$C_J/cancel" "/admin/kitchen" --data-urlencode "ret=kitchen" --data-urlencode "reason=")
S1=$(status_of $C_J)
spost $JK "/admin/orders/$C_J/cancel" "/admin/kitchen" --data-urlencode "ret=kitchen" --data-urlencode "reason=K UW33 $RUN" >/dev/null
if [ "$S1" = "placed" ] && [ "$(status_of $C_J)" = "cancelled" ]; then
  ok "UW1-33 Reject without a reason changes nothing; with a reason the order is cancelled (S06-A3)"
else ng "UW1-33 reject reason rule (blank -> $S1, reason -> $(status_of $C_J))"; fi

# UX-G3 (Wave 5): a call's alert id is c{id}-{reason count}, so an
# appended reason changes it and alerts again (UQ5-5).
echo "== UW1-25 (markup): the service view carries its own sound toggle and alert ids"
CALLT=$(create_table $JA "K-UWCall-$RUN")
curl -s -c /tmp/t1_k_call.txt $BASE/t/$CALLT -o /dev/null
cpost /tmp/t1_k_call.txt /call-staff /menu >/dev/null
CALLID=$(db1 "SELECT c.id FROM staff_calls c JOIN table_sessions s ON s.id = c.table_session_id JOIN dining_tables t ON t.id = s.table_id WHERE t.label = 'K-UWCall-$RUN' ORDER BY c.id DESC LIMIT 1")
curl -s -b $JV "$BASE/admin/service" | tr -d '\n' > /tmp/t1_k_uwcs.html
if grep -q 'data-sound-toggle="service-sound" aria-pressed="false"' /tmp/t1_k_uwcs.html && grep -q 'data-alert-scope="service-sound"' /tmp/t1_k_uwcs.html \
   && grep -q "<tr data-alert-id=\"o$C_R\">" /tmp/t1_k_uwcs.html && [ -n "$CALLID" ] && grep -q "<li data-alert-id=\"c$CALLID-1\">" /tmp/t1_k_uwcs.html \
   && grep -q 'status-bar status-bar-cooking">  <h2 class="admin-h2">At the tables' /tmp/t1_k_uwcs.html; then
  ok "UW1-25 S-07 has a separate service-sound toggle; pickup rows and open calls carry alert ids; the per-table section (UX-K5, was To serve) has the Cooking bar"
else ng "UW1-25 service alert markup (call id '$CALLID')"; fi
[ -n "$CALLID" ] && spost $JA "/admin/calls/$CALLID/resolve" "/admin/orders" >/dev/null

# --- SF-27..SF-29 (WORKBOOK_SAFETY_FIXES): the floor's "today" is the
# branch's business date, not the JST calendar day. The branch-1 cutoff is
# moved to the next whole hour (so it is still "last night" now), an order
# is back-dated to one minute after last night's cutoff (the previous JST
# calendar date), then the cutoff is restored.
echo "== SF-27..SF-29: business-date floor window"
SF_CUT_SAVED=$(db1 "SELECT business_day_start FROM shop_profile WHERE branch_id = $SUITE_BID")
restore_cutoff() { db "UPDATE shop_profile SET business_day_start = '$SF_CUT_SAVED' WHERE branch_id = $SUITE_BID" >/dev/null 2>&1; }
trap 'restore_cutoff' EXIT
SF_H=$(db1 "SELECT extract(hour FROM now() AT TIME ZONE 'Asia/Tokyo')::int")
if [ "$SF_H" -ge 23 ]; then
  ok "SF-27 skipped: 23:xx JST has no later whole hour on the same date (rerun after midnight)"
else
  SF_CUT=$(printf '%02d:00' $((SF_H + 1)))
  SF_PH=$(phone 927)
  SF_O=$(takeout_order /tmp/t1_k_sf27.txt "$SF_PH" $KW)
  SF_PN=$(pickup_of $SF_O)
  D80=$(dinein_order /tmp/t1_k_uw80.txt "K-UW80-$RUN")
  # Ready, so the service view lists it too (its cooking rows are
  # dine-in only; a takeout order shows once ready for pickup).
  hxadv $JK "/admin/kitchen" $SF_O --data-urlencode "to=cooking" --data-urlencode "ret=kitchen"
  hxadv $JK "/admin/kitchen" $SF_O --data-urlencode "to=ready" --data-urlencode "ret=kitchen"
  db "UPDATE shop_profile SET business_day_start = '$SF_CUT' WHERE branch_id = $SUITE_BID" >/dev/null
  db "UPDATE orders SET created_at = (((now() AT TIME ZONE 'Asia/Tokyo')::date - 1 + '$SF_CUT'::time + interval '1 minute') AT TIME ZONE 'Asia/Tokyo') WHERE id IN ($SF_O, $D80)" >/dev/null
  SF_PREV=$(db1 "SELECT (created_at AT TIME ZONE 'Asia/Tokyo')::date < (now() AT TIME ZONE 'Asia/Tokyo')::date FROM orders WHERE id = $SF_O")
  curl -s -b $JK $BASE/admin/kitchen -o /tmp/t1_k_sf27.html
  curl -s -b $JA $BASE/admin/service -o /tmp/t1_k_sf27s.html
  curl -s -b $JA $BASE/admin/orders -o /tmp/t1_k_sf27b.html
  # The leftovers strip runs from its <details> to the first column.
  SF_LEFT=$(tr -d '\n' < /tmp/t1_k_sf27.html | sed -n 's/.*<details class="kds-leftovers"[^>]*>//p' | sed 's/<section class="kds-column.*//' | grep -c "/admin/orders/$SF_O/")
  if [ "$SF_PREV" = "t" ] && [ -n "$(kds_card /tmp/t1_k_sf27.html $SF_O)" ] && [ "$SF_LEFT" = "0" ] \
     && grep -q "/admin/orders/$SF_O/" /tmp/t1_k_sf27s.html && grep -q "/admin/orders/$SF_O" /tmp/t1_k_sf27b.html; then
    ok "SF-27 under a $SF_CUT day start, last night's open order is on the KDS columns, service view and board, not in the leftovers"
  else ng "SF-27 business-date window (previous calendar date $SF_PREV, KDS card $( [ -n "$(kds_card /tmp/t1_k_sf27.html $SF_O)" ] && echo y || echo n), in leftovers $SF_LEFT, service $(grep -c "/admin/orders/$SF_O/" /tmp/t1_k_sf27s.html), board $(grep -c "/admin/orders/$SF_O" /tmp/t1_k_sf27b.html))"; fi
  # UW1-80: the same window for a dine-in order. It is still today's,
  # so the leftover close does not apply to it.
  EV0=$(events_of $D80); B80=$(served_btn /tmp/t1_k_sf27.html $D80)
  hxadv $JK "/admin/kitchen" $D80 --data-urlencode "to=served" --data-urlencode "ret=kitchen"
  [ -n "$(kds_card /tmp/t1_k_sf27.html $D80)" ] && [ "$B80" = "0" ] && [ "$(status_of $D80)" = "placed" ] && [ "$(events_of $D80)" = "$EV0" ] \
    && ok "UW1-80 last night's dine-in order after a $SF_CUT day start is today's: no Mark served, and placed -> served is refused" \
    || ng "UW1-80 last night's dine-in order (button $B80, status $(status_of $D80), events $EV0 -> $(events_of $D80))"
  cpost /tmp/t1_k_sf27.txt /takeout/status /takeout/status \
    --data-urlencode "pickup=$SF_PN" --data-urlencode "phone=$SF_PH" >/dev/null
  grep -q "data-order-id=\"$SF_O\"" /tmp/t1_k_cresp.html \
    && ok "SF-29 the takeout status lookup still finds last night's order on the same business date" \
    || ng "SF-29 takeout lookup of last night's order (pickup $SF_PN)"
  # SF-28: back on a midnight start, the same order is yesterday's and is
  # a leftover, exactly as before the change.
  db "UPDATE shop_profile SET business_day_start = '00:00' WHERE branch_id = $SUITE_BID" >/dev/null
  curl -s -b $JK $BASE/admin/kitchen -o /tmp/t1_k_sf28.html
  SF_LEFT=$(tr -d '\n' < /tmp/t1_k_sf28.html | sed -n 's/.*<details class="kds-leftovers"[^>]*>//p' | sed 's/<section class="kds-column.*//' | grep -c "/admin/orders/$SF_O/")
  SF_COLS=$(tr -d '\n' < /tmp/t1_k_sf28.html | grep -o '<section class="kds-column.*' | grep -c "/admin/orders/$SF_O/")
  [ "$SF_LEFT" = "1" ] && [ "$SF_COLS" = "0" ] \
    && ok "SF-28 with a 00:00 start, a previous-day order stays a leftover, not in today's columns" \
    || ng "SF-28 midnight start (leftovers $SF_LEFT, columns $SF_COLS)"
  restore_cutoff
  spost $JA "/admin/orders/$SF_O/cancel" "/admin/orders" --data-urlencode "reason=suite cleanup" >/dev/null
  spost $JA "/admin/orders/$D80/cancel" "/admin/orders" --data-urlencode "reason=suite cleanup" >/dev/null
fi

echo "== cleanup: fixture accounts deactivated"
for E in "$E_KIT" "$E_SVC" "$E_SVO" "k-mgr-$RUN@example.com"; do
  AID=$(db1 "SELECT id FROM staff WHERE email = '$E'")
  curl -s -b $JA $BASE/admin/staff/$AID/edit -o /tmp/t1_k_form.html
  C=$(csrf /tmp/t1_k_form.html)
  T=$(grep -o 'name="form_ticket" value="[^"]*"' /tmp/t1_k_form.html | head -1 | sed 's/.*value="//;s/"$//')
  curl -s -b $JA -c $JA -o /dev/null -X POST $BASE/admin/staff/$AID --data-urlencode "home_branch_id=$SUITE_BID" \
    --data-urlencode "display_name=K Fixture $RUN" --data-urlencode "email=$E" \
    --data-urlencode "$PWF=" --data-urlencode "form_ticket=$T" --data-urlencode "$CTF=$C"
done

result
[ "$FAIL" = "0" ]
