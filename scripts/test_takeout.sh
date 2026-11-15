#!/bin/bash
# Takeout round trip (workbook: docs/WORKBOOK_TAKEOUT.md,
# checks TO-01..TO-16). Expected failure against the
# current code: TO-04 (U3 payment-method reset) — recorded
# in RESTAURANT_TEST_RESULTS.md; never weaken the suite to
# hide it.
#
# This suite owns the app lifecycle (the EC test_payments
# pattern): it starts the KOMOJU stub, restarts the app
# against it so the prepay born-state is hermetic, and
# restarts the app with the normal configuration on exit.
BASE=http://127.0.0.1:3200
. "$(dirname "$0")/lib.sh"

RUN=$(date +%Y%m%d-%H%M%S)
STUB=http://127.0.0.1:18098
JA=/tmp/t1_to_admin.txt; JC=/tmp/t1_to_cust.txt; JC2=/tmp/t1_to_cust2.txt

fuser -k 18098/tcp 2>/dev/null; sleep 1
python3 "$ROOT/scripts/komoju_stub.py" > /tmp/t1_stub_to.log 2>&1 &
STUB_PID=$!
cleanup() {
  kill $STUB_PID 2>/dev/null
  restart_app >/dev/null 2>&1
}
trap cleanup EXIT
write_stub_config
restart_app "CONFIG_PATH=/tmp/t1_config_stub.toml" || { echo "app did not restart against the stub"; exit 1; }
curl -s $STUB/__sessions | grep -q '"count": 0' && ok "setup stub provider up" || ng "setup stub provider up"

spost() { # jar url referrer-page [data args...]
  local jar=$1 url=$2 ref=$3; shift 3
  curl -s -b "$jar" "$BASE$ref" -o /tmp/t1_to_spage.html
  local C=$(csrf /tmp/t1_to_spage.html)
  curl -s -b "$jar" -c "$jar" -o /tmp/t1_to_sresp.html -w '%{http_code}' -X POST "$BASE$url" "$@" --data-urlencode "$CTF=$C"
}
cpost() { # jar url referrer-page [data args...]
  local jar=$1 url=$2 ref=$3; shift 3
  curl -s -b "$jar" "$BASE$ref" -o /tmp/t1_to_cpage.html
  local C=$(csrf /tmp/t1_to_cpage.html)
  curl -s -b "$jar" -c "$jar" -o /tmp/t1_to_cresp.html -w '%{http_code}' -X POST "$BASE$url" "$@" --data-urlencode "$CTF=$C"
}
amount_on_page() { sed 's/,//g' "$1" | grep -q "$2"; }
today_takeout_count() { db1 "SELECT count(*) FROM orders WHERE kind = 'takeout' AND created_at >= date_trunc('day', now())"; }
order_by_phone() { db1 "SELECT id FROM orders WHERE kind = 'takeout' AND customer_phone = '$1' ORDER BY id DESC LIMIT 1"; }
# The pickup sequence runs on the shop's day (Asia/Tokyo),
# not the database's UTC day: the highest number issued so
# far today, shop-local.
today_seq_max() { db1 "SELECT COALESCE(max(substring(pickup_number from 3)::int), 0) FROM orders WHERE kind = 'takeout' AND pickup_number IS NOT NULL AND (created_at AT TIME ZONE 'Asia/Tokyo')::date = (now() AT TIME ZONE 'Asia/Tokyo')::date"; }

echo "== setup"
admin_login $JA
CAT=$(create_category $JA "T1 Takeout $RUN" "T1 Takeout $RUN")
K1=$(create_item $JA "$CAT" "T1 Burger $RUN" "T1 Burger EN $RUN" 400 8 kitchen)
K2=$(create_item $JA "$CAT" "T1 Fries $RUN" "T1 Fries EN $RUN" 300 8 kitchen)
[ -n "$K1" ] && ok "setup items created" || ng "setup items created"

echo "== TO-01..TO-05: menu, cart, checkout validation"
curl -s -c $JC $BASE/takeout -o /tmp/t1_to_menu.html
grep -q "T1 Burger $RUN" /tmp/t1_to_menu.html && ok "TO-01 takeout menu serves the items" || ng "TO-01 takeout menu serves the items"
cpost $JC "/takeout/item/$K1/add" "/takeout/item/$K1" --data-urlencode "quantity=2" >/dev/null
curl -s -b $JC $BASE/takeout/cart -o /tmp/t1_to_cart.html
amount_on_page /tmp/t1_to_cart.html 800 && ok "TO-02 cart total is 800 (400 x 2)" || ng "TO-02 cart total is 800"
ORDWM=$(db1 "SELECT coalesce(max(id),0) FROM orders")
cpost $JC /takeout/checkout /takeout/cart \
  --data-urlencode "name=" --data-urlencode "phone=09011112222" --data-urlencode "payment_method=pickup" >/dev/null
if grep -q '09011112222' /tmp/t1_to_cresp.html && [ "$(db1 "SELECT count(*) FROM orders WHERE customer_phone = '09011112222' AND id > $ORDWM")" = "0" ]; then
  ok "TO-03 empty name refused, typed phone kept, no order"
else ng "TO-03 empty name refused, typed phone kept, no order"; fi
cpost $JC /takeout/checkout /takeout/cart \
  --data-urlencode "name=" --data-urlencode "phone=09011112222" --data-urlencode "payment_method=komoju" >/dev/null
if grep -o '<input[^>]*value="komoju"[^>]*>' /tmp/t1_to_cresp.html | grep -q 'checked'; then
  ok "TO-04 chosen prepay method survives a validation error"
else
  ng "TO-04 chosen prepay method survives a validation error [U3]"
fi
cpost $JC /takeout/checkout /takeout/cart \
  --data-urlencode "name=T1 Guest $RUN" --data-urlencode "phone=123" --data-urlencode "payment_method=pickup" >/dev/null
[ "$(db1 "SELECT count(*) FROM orders WHERE customer_name = 'T1 Guest $RUN'")" = "0" ] \
  && ok "TO-05 malformed phone refused, no order" || ng "TO-05 malformed phone refused, no order"

echo "== TO-06..TO-08: pickup numbers"
BEFORE=$(today_seq_max)
# This checkout goes through a header-capturing POST: the
# guest's confirmation is /takeout/done?pickup=<number>,
# and the number must be visible on that page.
curl -s -b $JC $BASE/takeout/cart -o /tmp/t1_to_cpage.html
C=$(csrf /tmp/t1_to_cpage.html)
curl -s -b $JC -c $JC -D /tmp/t1_to_hdr.txt -o /dev/null -X POST $BASE/takeout/checkout \
  --data-urlencode "name=T1 Guest $RUN" --data-urlencode "phone=09011112222" \
  --data-urlencode "payment_method=pickup" --data-urlencode "$CTF=$C"
LOC=$(grep -i '^location:' /tmp/t1_to_hdr.txt | tr -d '\r' | awk '{print $2}')
curl -s -b $JC "$BASE$LOC" -o /tmp/t1_to_done.html
OID1=$(order_by_phone 09011112222)
PN1=$(db1 "SELECT pickup_number FROM orders WHERE id = $OID1")
EXP1=$(printf 'T-%03d' $((BEFORE + 1)))
OST=$(db1 "SELECT status FROM orders WHERE id = $OID1")
OMETHOD=$(db1 "SELECT payment_method FROM orders WHERE id = $OID1")
NJ=$(db1 "SELECT count(*) FROM print_jobs WHERE order_id = $OID1")
if [ "$OST" = "placed" ] && [ "$OMETHOD" = "pickup" ] && [ "$PN1" = "$EXP1" ] && [ "$NJ" -ge 1 ] && grep -q "$PN1" /tmp/t1_to_done.html; then
  ok "TO-06 pay-at-pickup placed; pickup number $PN1 shown to the guest and printing"
else ng "TO-06 pay-at-pickup (status $OST method $OMETHOD number $PN1 want $EXP1 jobs $NJ)"; fi
curl -s -c $JC2 $BASE/takeout -o /dev/null
cpost $JC2 "/takeout/item/$K2/add" "/takeout/item/$K2" --data-urlencode "quantity=1" >/dev/null
cpost $JC2 /takeout/checkout /takeout/cart \
  --data-urlencode "name=T1 Guest2 $RUN" --data-urlencode "phone=09022223333" --data-urlencode "payment_method=pickup" >/dev/null
OID2=$(order_by_phone 09022223333)
PN2=$(db1 "SELECT pickup_number FROM orders WHERE id = $OID2")
N1=${PN1#T-}; N2=${PN2#T-}
[ $((10#$N2)) -eq $((10#$N1 + 1)) ] && ok "TO-07 pickup numbers are sequential ($PN1 -> $PN2)" || ng "TO-07 pickup numbers sequential ($PN1 -> $PN2)"
spost $JA "/admin/orders/$OID2/cancel" "/admin/orders" --data-urlencode "reason=T1 suite cancel" >/dev/null
[ "$(db1 "SELECT status FROM orders WHERE id = $OID2")" = "cancelled" ] && ok "setup order 2 cancelled" || ng "setup order 2 cancelled"
curl -s -c $JC2 $BASE/takeout -o /dev/null
cpost $JC2 "/takeout/item/$K2/add" "/takeout/item/$K2" --data-urlencode "quantity=1" >/dev/null
cpost $JC2 /takeout/checkout /takeout/cart \
  --data-urlencode "name=T1 Guest3 $RUN" --data-urlencode "phone=09033334444" --data-urlencode "payment_method=pickup" >/dev/null
OID3=$(order_by_phone 09033334444)
PN3=$(db1 "SELECT pickup_number FROM orders WHERE id = $OID3")
N3=${PN3#T-}
[ $((10#$N3)) -eq $((10#$N2 + 1)) ] && ok "TO-08 cancelled number is not reused ($PN2 -> $PN3)" || ng "TO-08 cancelled number not reused ($PN2 -> $PN3)"

echo "== TO-09..TO-13: status lookup and lifecycle"
cpost $JC /takeout/status /takeout/status \
  --data-urlencode "pickup=$PN1" --data-urlencode "phone=09011112222" >/dev/null
# The result page shows the pickup number and the order's
# status (it does not list item names — checked by replay;
# non-disclosure of items is what TO-11/TO-12 assert).
if grep -q "$PN1" /tmp/t1_to_cresp.html && ! grep -q '該当するご注文が見つかりませんでした' /tmp/t1_to_cresp.html; then
  ok "TO-09 pair-matched lookup shows the order"
else ng "TO-09 pair-matched lookup shows the order"; fi
spost $JA "/admin/orders/$OID1/advance" "/admin/orders" --data-urlencode "to=cooking" >/dev/null
spost $JA "/admin/orders/$OID1/advance" "/admin/orders" --data-urlencode "to=ready" >/dev/null
[ "$(db1 "SELECT status FROM orders WHERE id = $OID1")" = "ready" ] && ok "TO-10 staff advances to ready" || ng "TO-10 staff advances to ready"
cpost $JC /takeout/status /takeout/status \
  --data-urlencode "pickup=$PN1" --data-urlencode "phone=09011112222" >/dev/null
if grep -q "$PN1" /tmp/t1_to_cresp.html && ! grep -q '該当するご注文が見つかりませんでした' /tmp/t1_to_cresp.html; then
  ok "TO-10 lookup still finds the order at ready"
else ng "TO-10 lookup still finds the order at ready"; fi
cpost $JC /takeout/status /takeout/status \
  --data-urlencode "pickup=$PN1" --data-urlencode "phone=09099998888" >/dev/null
if grep -q '該当するご注文が見つかりませんでした' /tmp/t1_to_cresp.html && ! grep -q "T1 Burger $RUN" /tmp/t1_to_cresp.html; then
  ok "TO-11 wrong phone refused, nothing disclosed"
else ng "TO-11 wrong phone refused, nothing disclosed"; fi
cpost $JC /takeout/status /takeout/status \
  --data-urlencode "pickup=T-999" --data-urlencode "phone=09011112222" >/dev/null
if grep -q '該当するご注文が見つかりませんでした' /tmp/t1_to_cresp.html && ! grep -q "T1 Burger $RUN" /tmp/t1_to_cresp.html; then
  ok "TO-12 unknown number refused, nothing disclosed"
else ng "TO-12 unknown number refused, nothing disclosed"; fi
spost $JA "/admin/orders/$OID1/advance" "/admin/orders" --data-urlencode "to=picked_up" >/dev/null
[ "$(db1 "SELECT status FROM orders WHERE id = $OID1")" = "picked_up" ] \
  && ok "TO-13 lifecycle completes at picked_up" || ng "TO-13 lifecycle completes at picked_up"

echo "== TO-14: reorder"
cpost $JC "/takeout/reorder/$OID1" /takeout/status --data-urlencode "phone=09011112222" >/dev/null
curl -s -b $JC $BASE/takeout/cart -o /tmp/t1_to_cart.html
grep -q "T1 Burger $RUN" /tmp/t1_to_cart.html && ok "TO-14 reorder restores the lines to the cart" || ng "TO-14 reorder restores the lines"

echo "== TO-15: lookup throttle (own phone, own order)"
curl -s -c $JC2 $BASE/takeout -o /dev/null
cpost $JC2 "/takeout/item/$K2/add" "/takeout/item/$K2" --data-urlencode "quantity=1" >/dev/null
cpost $JC2 /takeout/checkout /takeout/cart \
  --data-urlencode "name=T1 Guest4 $RUN" --data-urlencode "phone=09044445555" --data-urlencode "payment_method=pickup" >/dev/null
OID4=$(order_by_phone 09044445555)
PN4=$(db1 "SELECT pickup_number FROM orders WHERE id = $OID4")
# Six straight failures trip the pair lock (a success in
# between would clear the counter, so none is interleaved);
# the correct pair must then be refused as throttled.
for i in 1 2 3 4 5 6; do
  cpost $JC2 /takeout/status /takeout/status \
    --data-urlencode "pickup=T-999" --data-urlencode "phone=09044445555" >/dev/null
done
cpost $JC2 /takeout/status /takeout/status \
  --data-urlencode "pickup=$PN4" --data-urlencode "phone=09044445555" >/dev/null
if grep -q '確認の試行が続いています' /tmp/t1_to_cresp.html; then
  ok "TO-15 repeated failures throttle even the correct pair"
else ng "TO-15 repeated failures throttle even the correct pair"; fi

echo "== TO-16: prepay born state (stub provider)"
curl -s -c $JC2 $BASE/takeout -o /dev/null
cpost $JC2 "/takeout/item/$K1/add" "/takeout/item/$K1" --data-urlencode "quantity=1" >/dev/null
cpost $JC2 /takeout/checkout /takeout/cart \
  --data-urlencode "name=T1 Guest5 $RUN" --data-urlencode "phone=09055556666" --data-urlencode "payment_method=komoju" >/dev/null
OID5=$(order_by_phone 09055556666)
OST5=$(db1 "SELECT status FROM orders WHERE id = $OID5")
NJ5=$(db1 "SELECT count(*) FROM print_jobs WHERE order_id = $OID5")
[ "$OST5" = "awaiting_payment" ] && [ "$NJ5" = "0" ] \
  && ok "TO-16 prepay order waits with no print jobs" || ng "TO-16 prepay born state (status $OST5 jobs $NJ5)"
curl -s -b $JA "$BASE/admin/orders" -o /tmp/t1_to_board.html
grep -q "orders/$OID5/" /tmp/t1_to_board.html && ng "TO-16 prepay order hidden from the floor list" || ok "TO-16 prepay order hidden from the floor list"
spost $JA "/admin/orders/$OID5/advance" "/admin/orders" --data-urlencode "to=cooking" >/dev/null
[ "$(db1 "SELECT status FROM orders WHERE id = $OID5")" = "awaiting_payment" ] \
  && ok "TO-16 staff cannot advance a prepay order" || ng "TO-16 staff cannot advance a prepay order"

result
[ "$FAIL" = "0" ]
