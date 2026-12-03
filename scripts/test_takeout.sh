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
# The app hands out pickup numbers per branch as
# highest-issued-today + 1
# (order_repository::max_todays_takeout_sequence,
# branch-scoped since W1) -- predict with the same scope
# and formula over the branch this suite operates in
# (branch 1). Deriving from the maximum, never a count,
# is what keeps a number from being reissued while it is
# still live: deleting an earlier order lowers a count
# but not the maximum. App and suite read the same
# surviving rows, so the prediction also holds after a
# fixture cleanup has deleted some of the day's orders.
today_seq_max() { db1 "SELECT coalesce(max(substring(pickup_number from 3)::int), 0) FROM orders WHERE kind = 'takeout' AND branch_id = 1 AND pickup_number ~ '^T-[0-9]+$' AND created_at >= (date_trunc('day', now() AT TIME ZONE 'Asia/Tokyo') AT TIME ZONE 'Asia/Tokyo')"; }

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

echo "== TO-08B: a deleted earlier order never frees a live number"
# Place two more orders back to back, hard-delete the
# first (the teardown/cleanup shape: the row leaves the
# table entirely), then place a third. A count-based
# sequence would hand the third order the second order's
# still-live number; the maximum-based sequence must
# step past both.
JC3=/tmp/t1_to_jar3.txt; JC4=/tmp/t1_to_jar4.txt; JC5=/tmp/t1_to_jar5.txt
rm -f $JC3 $JC4 $JC5
curl -s -c $JC3 $BASE/takeout -o /dev/null
cpost $JC3 "/takeout/item/$K2/add" "/takeout/item/$K2" --data-urlencode "quantity=1" >/dev/null
cpost $JC3 /takeout/checkout /takeout/cart \
  --data-urlencode "name=T1 Guest5 $RUN" --data-urlencode "phone=09055556666" --data-urlencode "payment_method=pickup" >/dev/null
OIDA=$(order_by_phone 09055556666); PNA=$(db1 "SELECT pickup_number FROM orders WHERE id = $OIDA")
curl -s -c $JC4 $BASE/takeout -o /dev/null
cpost $JC4 "/takeout/item/$K2/add" "/takeout/item/$K2" --data-urlencode "quantity=1" >/dev/null
cpost $JC4 /takeout/checkout /takeout/cart \
  --data-urlencode "name=T1 Guest6 $RUN" --data-urlencode "phone=09066667777" --data-urlencode "payment_method=pickup" >/dev/null
OIDB=$(order_by_phone 09066667777); PNB=$(db1 "SELECT pickup_number FROM orders WHERE id = $OIDB")
db "DELETE FROM order_item_options WHERE order_item_id IN (SELECT id FROM order_items WHERE order_id = $OIDA); DELETE FROM refund_items WHERE order_item_id IN (SELECT id FROM order_items WHERE order_id = $OIDA); DELETE FROM print_jobs WHERE order_id = $OIDA; DELETE FROM payment_alerts WHERE payment_id IN (SELECT id FROM payments WHERE order_id = $OIDA); DELETE FROM payments WHERE order_id = $OIDA; DELETE FROM order_status_events WHERE order_id = $OIDA; DELETE FROM stock_movements WHERE order_id = $OIDA; DELETE FROM order_items WHERE order_id = $OIDA; DELETE FROM orders WHERE id = $OIDA" >/dev/null
curl -s -c $JC5 $BASE/takeout -o /dev/null
cpost $JC5 "/takeout/item/$K2/add" "/takeout/item/$K2" --data-urlencode "quantity=1" >/dev/null
cpost $JC5 /takeout/checkout /takeout/cart \
  --data-urlencode "name=T1 Guest7 $RUN" --data-urlencode "phone=09077778888" --data-urlencode "payment_method=pickup" >/dev/null
OIDC=$(order_by_phone 09077778888); PNC=$(db1 "SELECT pickup_number FROM orders WHERE id = $OIDC")
NA=${PNA#T-}; NB=${PNB#T-}; NC=${PNC#T-}
LIVE_DUPES=$(db1 "SELECT count(*) FROM orders WHERE kind = 'takeout' AND branch_id = 1 AND pickup_number = '$PNC'")
if [ $((10#$NB)) -eq $((10#$NA + 1)) ] && [ $((10#$NC)) -eq $((10#$NB + 1)) ] && [ "$LIVE_DUPES" = "1" ]; then
  ok "TO-08B after deleting $PNA, the next number steps past live $PNB to $PNC (no reissue)"
else ng "TO-08B deletion reissue (A $PNA B $PNB C $PNC live-with-C $LIVE_DUPES)"; fi

echo "== TO-17/TO-18: the confirmation page is earned, not addressable"
if grep -q "T1 Burger $RUN" /tmp/t1_to_done.html && amount_on_page /tmp/t1_to_done.html 800; then
  ok "TO-18 the confirmation lists the order's items and total"
else ng "TO-18 the confirmation lists items and total"; fi
JX=/tmp/t1_to_custx.txt; rm -f $JX
CODE=$(curl -s -c $JX -o /tmp/t1_to_fake.html -w '%{http_code}' "$BASE/takeout/done?pickup=FAKE-1")
if [ "$CODE" = "303" ] && ! grep -q "FAKE-1" /tmp/t1_to_fake.html; then
  ok "TO-17 an invented pickup number earns no confirmation (redirect)"
else ng "TO-17 invented pickup number (got $CODE)"; fi
CODE=$(curl -s -b $JC2 -o /tmp/t1_to_foreign.html -w '%{http_code}' "$BASE/takeout/done?pickup=$PN1")
if [ "$CODE" = "303" ] && ! grep -q "$PN1" /tmp/t1_to_foreign.html; then
  ok "TO-17 another phone's pickup number earns no confirmation"
else ng "TO-17 foreign pickup number (got $CODE)"; fi
CODE=$(curl -s -b $JC -o /dev/null -w '%{http_code}' "$BASE/takeout/done?pickup=$PN1")
[ "$CODE" = "200" ] && ok "TO-17 the placing phone still sees its confirmation" || ng "TO-17 owner confirmation still renders (got $CODE)"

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
TOT13=$(db1 "SELECT total_yen FROM orders WHERE id = $OID1")
spost $JA "/admin/orders/$OID1/advance" "/admin/orders" --data-urlencode "to=picked_up" \
  --data-urlencode "method=cash" --data-urlencode "tendered_yen=$TOT13" >/dev/null
if [ "$(db1 "SELECT status FROM orders WHERE id = $OID1")" = "picked_up" ] \
   && [ "$(db1 "SELECT count(*) FROM payments WHERE order_id = $OID1 AND method = 'cash' AND status = 'captured'")" = "1" ]; then
  ok "TO-13 lifecycle completes at picked_up, pickup cash captured with it (section 5.4)"
else ng "TO-13 lifecycle completes at picked_up with the pickup payment"; fi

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


echo "== TO-22: crafted ?error= text never renders (C-14/S3-06)"
# Only app-generated messages may render: the item and pay
# pages take theirs from the one-shot session flash now, so a
# crafted query string lands nowhere on either page. The pay
# check runs while OID5 is still awaiting_payment.
curl -s -b $JC "$BASE/takeout/item/$K1?error=PWNEDB3A" -o /tmp/t1_to_item_err.html
grep -q "PWNEDB3A" /tmp/t1_to_item_err.html && ng "TO-22 item page reflects ?error=" || ok "TO-22 item page ignores ?error="
curl -s -b $JC2 "$BASE/takeout/pay/$OID5?error=PWNEDB3A" -o /tmp/t1_to_pay_err.html
grep -q "PWNEDB3A" /tmp/t1_to_pay_err.html && ng "TO-22 pay page reflects ?error=" || ok "TO-22 pay page ignores ?error="

echo "== TO-19: the board shows takeout payment state (RP-08)"
# The payment row is born at pay-start (the checkout
# alone creates none): start it, capture at the stub,
# then land the return.
cpost $JC2 "/takeout/pay/$OID5" "/takeout/pay/$OID5" >/dev/null
PAY5=$(db1 "SELECT id FROM payments WHERE order_id = $OID5 AND status = 'pending' ORDER BY id DESC LIMIT 1")
KSES5=$(db1 "SELECT komoju_session_id FROM payments WHERE id = $PAY5")
KPAY5=$(curl -s "$STUB/api/v1/sessions/$KSES5" | python3 -c 'import json,sys; print(json.load(sys.stdin)["payment"]["id"])')
curl -s -X POST $STUB/__capture/$KPAY5 >/dev/null
curl -s -b $JC2 -o /dev/null "$BASE/takeout/pay/$OID5/return?payment=$PAY5"
[ "$(db1 "SELECT status FROM orders WHERE id = $OID5")" = "placed" ] \
  && ok "TO-19 the prepay order is placed after capture" || ng "TO-19 prepay capture lands placed"
row_has() { # file order_id text — a row is keyed by its
  # first cell (#id): a final order carries no action
  # form, so the form URL cannot key the row.
  python3 -c '
import sys
html = open(sys.argv[1], encoding="utf-8").read()
# Any chunk carrying BOTH the order id cell and the text
# counts: the failed-print-jobs table above the board also
# keys rows by order id (without badges), so keying on the
# first id match alone reads the wrong row.
for row in html.split("<tr>"):
    if ("#" + sys.argv[2] + "</td>") in row and sys.argv[3] in row:
        sys.exit(0)
sys.exit(1)
' "$1" "$2" "$3"
}
curl -s -b $JA "$BASE/admin/orders?kind=takeout&status=placed" -o /tmp/t1_to_board19a.html
curl -s -b $JA "$BASE/admin/orders?kind=takeout&status=picked_up" -o /tmp/t1_to_board19b.html
if row_has /tmp/t1_to_board19a.html $OID5 "Prepaid"; then
  ok "TO-19 the prepaid takeout row carries the Prepaid badge"
else ng "TO-19 prepaid badge"; fi
if row_has /tmp/t1_to_board19b.html $OID1 "Pay at pickup"; then
  ok "TO-19 the pickup takeout row carries the Pay at pickup badge"
else ng "TO-19 pay-at-pickup badge"; fi

echo "== TO-20: the takeout language toggle returns to the current page (C-05)"
curl -s -b $JC $BASE/takeout -o /tmp/t1_to_menu_b3a.html
C=$(csrf /tmp/t1_to_menu_b3a.html)
LOC=$(curl -s -b $JC -c $JC -o /dev/null -D - -X POST $BASE/takeout/lang --data-urlencode "lang=en" --data-urlencode "next=/takeout/cart" --data-urlencode "$CTF=$C" | grep -i '^location:' | tr -d '\r' | awk '{print $2}')
[ "$LOC" = "/takeout/cart" ] && ok "TO-20 toggle returns to the current takeout page" || ng "TO-20 toggle return (loc=$LOC)"
LOC=$(curl -s -b $JC -c $JC -o /dev/null -D - -X POST $BASE/takeout/lang --data-urlencode "lang=en" --data-urlencode "next=https://example.com" --data-urlencode "$CTF=$C" | grep -i '^location:' | tr -d '\r' | awk '{print $2}')
[ "$LOC" = "/takeout" ] && ok "TO-20 off-site next falls back to the takeout top" || ng "TO-20 off-site fallback (loc=$LOC)"
cpost $JC /takeout/lang /takeout --data-urlencode "lang=ja" >/dev/null

echo "== TO-21: a found status carries the refresh + resubmit markers (C-10)"
cpost $JC /takeout/status /takeout/status \
  --data-urlencode "pickup=$PN1" --data-urlencode "phone=09011112222" >/dev/null
if grep -q 'data-page-refresh="30"' /tmp/t1_to_cresp.html && grep -q 'data-refresh-resubmit' /tmp/t1_to_cresp.html; then
  ok "TO-21 found status re-runs its lookup every 30s"
else ng "TO-21 status refresh markers"; fi

echo "== TO-23: a missing takeout item gets the styled refusal (C-06)"
CODE=$(curl -s -b $JC -o /tmp/t1_to_missing.html -w '%{http_code}' $BASE/takeout/item/99999999)
if [ "$CODE" = "404" ] && grep -q 'error-exits' /tmp/t1_to_missing.html; then
  ok "TO-23 missing item renders the styled refusal with 404"
else ng "TO-23 missing item refusal (code=$CODE)"; fi

echo "== TO-24: an option group with no active values renders nothing (C-09)"
curl -s -b $JA $BASE/admin/options -o /tmp/t1_to_spage.html
C=$(csrf /tmp/t1_to_spage.html)
curl -s -b $JA -c $JA -o /dev/null -X POST $BASE/admin/options \
  --data-urlencode "name=T1 Toppings $RUN" --data-urlencode "name_en=Toppings" --data-urlencode "$CTF=$C"
TGID=$(db1 "SELECT id FROM option_groups WHERE name = 'T1 Toppings $RUN' ORDER BY id DESC LIMIT 1")
curl -s -b $JA $BASE/admin/options/$TGID/edit -o /tmp/t1_to_spage.html
C=$(csrf /tmp/t1_to_spage.html)
curl -s -b $JA -c $JA -o /dev/null -X POST $BASE/admin/options/$TGID/values \
  --data-urlencode "name=Cheese" --data-urlencode "name_en=Cheese" \
  --data-urlencode "price_delta_yen=50" --data-urlencode "display_order=1" --data-urlencode "$CTF=$C"
TVID=$(db1 "SELECT id FROM option_values WHERE group_id = $TGID ORDER BY id DESC LIMIT 1")
spost $JA "/admin/items/$K2/options/attach" "/admin/items/$K2/options" \
  --data-urlencode "group_id=$TGID" --data-urlencode "display_order=0" >/dev/null
db1 "UPDATE option_values SET is_active = false WHERE id = $TVID" >/dev/null
curl -s -b $JC $BASE/takeout/item/$K2 -o /tmp/t1_to_item_grp.html
grep -q "T1 Toppings $RUN" /tmp/t1_to_item_grp.html && ng "TO-24 empty option group renders" || ok "TO-24 empty option group renders nothing"

result
[ "$FAIL" = "0" ]
