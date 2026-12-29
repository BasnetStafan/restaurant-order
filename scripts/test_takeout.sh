#!/bin/bash
# Takeout round trip (workbook: docs/WORKBOOK_TAKEOUT.md,
# checks TO-01..TO-24; docs/workbooks/WORKBOOK_SPEC_ALIGNMENT.md
# Phase 1, SA-18-03/04/06). Takeout is always paid at
# pickup (spec M7); there is no online prepayment.
BASE=http://127.0.0.1:3200
. "$(dirname "$0")/lib.sh"

RUN=$(date +%Y%m%d-%H%M%S)
JA=/tmp/t1_to_admin.txt; JC=/tmp/t1_to_cust.txt; JC2=/tmp/t1_to_cust2.txt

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
  curl -s -b "$jar" -c "$jar" -o /tmp/t1_to_cresp.html -w '%{http_code}' -X POST "$BASE$url" "$@" --data-urlencode "$CTF=$C" $(order_confirm "$url" /tmp/t1_to_cpage.html)
}
amount_on_page() { sed 's/,//g' "$1" | grep -q "$2"; }
today_takeout_count() { db1 "SELECT count(*) FROM orders WHERE kind = 'takeout' AND created_at >= date_trunc('day', now())"; }
order_by_phone() { db1 "SELECT id FROM orders WHERE kind = 'takeout' AND customer_phone = '$1' ORDER BY id DESC LIMIT 1"; }
# Pickup numbers come from a per-branch, per-business-date
# counter (pickup_sequences, Part B) that only ever goes up:
# order_repository::next_pickup_sequence. The suite predicts
# the next number from the same counter row for branch 1
# (the branch's cutoff, Asia/Tokyo). Removing orders
# (fixture cleanup) never lowers it, so a number is never
# reissued within a day.
# (Phase: suites off branch 1) the suite branch's counter; the
# SQL is built at call time, once the suite branch exists.
biz_date_sql() { echo "((now() AT TIME ZONE 'Asia/Tokyo') - COALESCE((SELECT business_day_start FROM shop_profile WHERE branch_id = $SUITE_BID), '00:00'::time)::interval)::date"; }
today_seq_max() { db1 "SELECT coalesce((SELECT last_number FROM pickup_sequences WHERE branch_id = $SUITE_BID AND business_date = $(biz_date_sql)), 0)"; }

echo "== setup"
admin_login $JA
CAT=$(create_category $JA "T1 Takeout $RUN" "T1 Takeout $RUN")
K1=$(create_item $JA "$CAT" "T1 Burger $RUN" "T1 Burger EN $RUN" 400 8 kitchen)
K2=$(create_item $JA "$CAT" "T1 Fries $RUN" "T1 Fries EN $RUN" 300 8 kitchen)
[ -n "$K1" ] && ok "setup items created" || ng "setup items created"

echo "== TO-01..TO-05: menu, cart, checkout validation"
takeout_enter $JC; curl -s -b $JC -c $JC $BASE/takeout -o /tmp/t1_to_menu.html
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
if ! grep -q 'name="payment_method"' /tmp/t1_to_cart.html && ! grep -q 'name="payment_method"' /tmp/t1_to_cresp.html \
   && grep -q 'name="phone"' /tmp/t1_to_cart.html; then
  ok "SA-18-03 checkout offers no payment choice (cart page and error re-render)"
else ng "SA-18-03 checkout offers no payment choice"; fi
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
  --data-urlencode "payment_method=pickup" --data-urlencode "$CTF=$C" $(order_confirm /takeout/checkout /tmp/t1_to_cpage.html)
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
takeout_enter $JC2; curl -s -b $JC2 -c $JC2 $BASE/takeout -o /dev/null
cpost $JC2 "/takeout/item/$K2/add" "/takeout/item/$K2" --data-urlencode "quantity=1" >/dev/null
cpost $JC2 /takeout/checkout /takeout/cart \
  --data-urlencode "name=T1 Guest2 $RUN" --data-urlencode "phone=09022223333" --data-urlencode "payment_method=pickup" >/dev/null
OID2=$(order_by_phone 09022223333)
PN2=$(db1 "SELECT pickup_number FROM orders WHERE id = $OID2")
N1=${PN1#T-}; N2=${PN2#T-}
[ $((10#$N2)) -eq $((10#$N1 + 1)) ] && ok "TO-07 pickup numbers are sequential ($PN1 -> $PN2)" || ng "TO-07 pickup numbers sequential ($PN1 -> $PN2)"
spost $JA "/admin/orders/$OID2/cancel" "/admin/orders" --data-urlencode "reason=T1 suite cancel" >/dev/null
[ "$(db1 "SELECT status FROM orders WHERE id = $OID2")" = "cancelled" ] && ok "setup order 2 cancelled" || ng "setup order 2 cancelled"
takeout_enter $JC2; curl -s -b $JC2 -c $JC2 $BASE/takeout -o /dev/null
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
takeout_enter $JC3; curl -s -b $JC3 -c $JC3 $BASE/takeout -o /dev/null
cpost $JC3 "/takeout/item/$K2/add" "/takeout/item/$K2" --data-urlencode "quantity=1" >/dev/null
cpost $JC3 /takeout/checkout /takeout/cart \
  --data-urlencode "name=T1 Guest5 $RUN" --data-urlencode "phone=09055556666" --data-urlencode "payment_method=pickup" >/dev/null
OIDA=$(order_by_phone 09055556666); PNA=$(db1 "SELECT pickup_number FROM orders WHERE id = $OIDA")
takeout_enter $JC4; curl -s -b $JC4 -c $JC4 $BASE/takeout -o /dev/null
cpost $JC4 "/takeout/item/$K2/add" "/takeout/item/$K2" --data-urlencode "quantity=1" >/dev/null
cpost $JC4 /takeout/checkout /takeout/cart \
  --data-urlencode "name=T1 Guest6 $RUN" --data-urlencode "phone=09066667777" --data-urlencode "payment_method=pickup" >/dev/null
OIDB=$(order_by_phone 09066667777); PNB=$(db1 "SELECT pickup_number FROM orders WHERE id = $OIDB")
db "DELETE FROM order_item_options WHERE order_item_id IN (SELECT id FROM order_items WHERE order_id = $OIDA); DELETE FROM refund_items WHERE order_item_id IN (SELECT id FROM order_items WHERE order_id = $OIDA); DELETE FROM print_jobs WHERE order_id = $OIDA; DELETE FROM payment_alerts WHERE payment_id IN (SELECT id FROM payments WHERE order_id = $OIDA); DELETE FROM payments WHERE order_id = $OIDA; DELETE FROM order_status_events WHERE order_id = $OIDA; DELETE FROM stock_movements WHERE order_id = $OIDA; DELETE FROM order_items WHERE order_id = $OIDA; DELETE FROM orders WHERE id = $OIDA" >/dev/null
takeout_enter $JC5; curl -s -b $JC5 -c $JC5 $BASE/takeout -o /dev/null
cpost $JC5 "/takeout/item/$K2/add" "/takeout/item/$K2" --data-urlencode "quantity=1" >/dev/null
cpost $JC5 /takeout/checkout /takeout/cart \
  --data-urlencode "name=T1 Guest7 $RUN" --data-urlencode "phone=09077778888" --data-urlencode "payment_method=pickup" >/dev/null
OIDC=$(order_by_phone 09077778888); PNC=$(db1 "SELECT pickup_number FROM orders WHERE id = $OIDC")
NA=${PNA#T-}; NB=${PNB#T-}; NC=${PNC#T-}
# Pickup numbers restart each business date, so a still-open
# order from an earlier day may carry the same number: only
# the same date counts as a reissue.
LIVE_DUPES=$(db1 "SELECT count(*) FROM orders WHERE kind = 'takeout' AND branch_id = $SUITE_BID AND pickup_number = '$PNC' AND (created_at AT TIME ZONE 'Asia/Tokyo')::date = (SELECT (created_at AT TIME ZONE 'Asia/Tokyo')::date FROM orders WHERE id = $OIDC)")
if [ $((10#$NB)) -eq $((10#$NA + 1)) ] && [ $((10#$NC)) -eq $((10#$NB + 1)) ] && [ "$LIVE_DUPES" = "1" ]; then
  ok "TO-08B after deleting $PNA, the next number steps past live $PNB to $PNC (no reissue)"
else ng "TO-08B deletion reissue (A $PNA B $PNB C $PNC live-with-C $LIVE_DUPES)"; fi

echo "== TO-17/TO-18: the confirmation page is earned, not addressable"
if grep -q "T1 Burger $RUN" /tmp/t1_to_done.html && amount_on_page /tmp/t1_to_done.html 800; then
  ok "TO-18 the confirmation lists the order's items and total"
else ng "TO-18 the confirmation lists items and total"; fi
JX=/tmp/t1_to_custx.txt; rm -f $JX
takeout_enter $JX; CODE=$(curl -s -b $JX -c $JX -o /tmp/t1_to_fake.html -w '%{http_code}' "$BASE/takeout/done?pickup=FAKE-1")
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
grep -q "<section class=\"status-result\" data-order-status=\"placed\" data-order-id=\"$OID1\">" /tmp/t1_to_cresp.html \
  && ! grep -q 'class="ready-card"' /tmp/t1_to_cresp.html \
  && ok "UW1-16 (not ready) a received order keeps the plain result block, carrying its status for the page script" \
  || ng "UW1-16 received order block"
spost $JA "/admin/orders/$OID1/advance" "/admin/orders" --data-urlencode "to=cooking" >/dev/null
spost $JA "/admin/orders/$OID1/advance" "/admin/orders" --data-urlencode "to=ready" >/dev/null
[ "$(db1 "SELECT status FROM orders WHERE id = $OID1")" = "ready" ] && ok "TO-10 staff advances to ready" || ng "TO-10 staff advances to ready"
cpost $JC /takeout/status /takeout/status \
  --data-urlencode "pickup=$PN1" --data-urlencode "phone=09011112222" >/dev/null
if grep -q "$PN1" /tmp/t1_to_cresp.html && ! grep -q '該当するご注文が見つかりませんでした' /tmp/t1_to_cresp.html; then
  ok "TO-10 lookup still finds the order at ready"
else ng "TO-10 lookup still finds the order at ready"; fi
echo "== UW1-16 / UW1-17: the ready card (UX-G7)"
tr -d '\n' < /tmp/t1_to_cresp.html > /tmp/t1_to_uw17ja.html
cpost $JC /takeout/lang /takeout --data-urlencode "lang=en" >/dev/null
cpost $JC /takeout/status /takeout/status \
  --data-urlencode "pickup=$PN1" --data-urlencode "phone=09011112222" >/dev/null
tr -d '\n' < /tmp/t1_to_cresp.html > /tmp/t1_to_uw16en.html
cpost $JC /takeout/lang /takeout --data-urlencode "lang=ja" >/dev/null
if grep -q "<section class=\"status-result is-ready\" data-order-status=\"ready\" data-order-id=\"$OID1\">" /tmp/t1_to_uw16en.html \
   && grep -q '<p class="ready-card-status">Ready for pickup</p>' /tmp/t1_to_uw16en.html \
   && grep -q "<p class=\"ready-card-number\">$PN1</p>" /tmp/t1_to_uw16en.html \
   && grep -q '<p class="ready-card-guidance">Please show this pickup number at the counter.</p>' /tmp/t1_to_uw16en.html; then
  ok "UW1-16 a ready order's lookup shows the marigold card: Ready for pickup, $PN1 and the guidance"
else ng "UW1-16 ready card (EN)"; fi
if grep -q '<p class="ready-card-status">できあがりました</p>' /tmp/t1_to_uw17ja.html \
   && grep -q '<p class="ready-card-guidance">カウンターでこの受け取り番号をお見せください。</p>' /tmp/t1_to_uw17ja.html; then
  ok "UW1-17 the same card in JA: できあがりました and the counter guidance"
else ng "UW1-17 ready card (JA)"; fi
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
takeout_enter $JC2; curl -s -b $JC2 -c $JC2 $BASE/takeout -o /dev/null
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

echo "== SA-18-04: a crafted prepay post places a normal pay-at-pickup order"
takeout_enter $JC2; curl -s -b $JC2 -c $JC2 $BASE/takeout -o /dev/null
cpost $JC2 "/takeout/item/$K1/add" "/takeout/item/$K1" --data-urlencode "quantity=1" >/dev/null
cpost $JC2 /takeout/checkout /takeout/cart \
  --data-urlencode "name=T1 Guest5 $RUN" --data-urlencode "phone=09055550000" --data-urlencode "payment_method=komoju" >/dev/null
OID5=$(order_by_phone 09055550000)
OST5=$(db1 "SELECT status || '/' || payment_method FROM orders WHERE id = $OID5")
NJ5=$(db1 "SELECT count(*) FROM print_jobs WHERE order_id = $OID5")
NP5=$(db1 "SELECT count(*) FROM payments WHERE order_id = $OID5")
if [ "$OST5" = "placed/pickup" ] && [ "$NJ5" -ge 1 ] && [ "$NP5" = "0" ]; then
  ok "SA-18-04 payment_method=komoju is ignored: placed, pay at pickup, printing, no payment row"
else ng "SA-18-04 crafted prepay (order $OST5, jobs $NJ5, payments $NP5)"; fi
C1=$(curl -s -b $JC2 -o /dev/null -w '%{http_code}' "$BASE/takeout/pay/$OID5")
C2=$(curl -s -b $JC2 -o /dev/null -w '%{http_code}' "$BASE/takeout/pay/$OID5/return?payment=1")
[ "$C1" = "404" ] && [ "$C2" = "404" ] \
  && ok "SA-18-04 /takeout/pay/{id} and its return answer 404" || ng "SA-18-04 pay pages gone (got $C1/$C2)"

echo "== TO-22: crafted ?error= text never renders (C-14/S3-06)"
# Only app-generated messages may render: the item page
# takes its message from the one-shot session flash, so a
# crafted query string lands nowhere on it.
curl -s -b $JC "$BASE/takeout/item/$K1?error=PWNEDB3A" -o /tmp/t1_to_item_err.html
grep -q "PWNEDB3A" /tmp/t1_to_item_err.html && ng "TO-22 item page reflects ?error=" || ok "TO-22 item page ignores ?error="

echo "== TO-19: the board shows takeout payment state (RP-08)"
row_has() { # file order_id text — a card is keyed by its
  # #id span: a final order carries no action form, so the
  # form URL cannot key the card.
  python3 -c '
import sys
html = open(sys.argv[1], encoding="utf-8").read()
# Any card carrying BOTH the order id and the text counts:
# the failed-print-jobs table above the board also names
# orders by id (without badges), so keying on the first id
# match alone reads the wrong row.
for row in html.split("data-board-row"):
    if ("<span class=\"rail-id\">#" + sys.argv[2] + "</span>") in row and sys.argv[3] in row:
        sys.exit(0)
sys.exit(1)
' "$1" "$2" "$3"
}
curl -s -b $JA "$BASE/admin/orders?kind=takeout&status=picked_up" -o /tmp/t1_to_board19b.html
if row_has /tmp/t1_to_board19b.html $OID1 "<dd>Paid</dd>"; then
  ok "TO-19 the collected pickup order reads Paid on the board (CF-TAKEOUT-B2)"
else ng "TO-19 paid badge"; fi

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

echo "== SA-2-03 / SA-2-09: takeout orders are taxed takeout"
# The same ¥1,100 reduced-eligible curry taken out is 8%
# (tax ¥81); a standard beer stays 10%.
TCUR=$(create_item $JA "$CAT" "T1 TCurry $RUN" "T1 TCurry EN $RUN" 1100 reduced kitchen)
TBEER=$(create_item $JA "$CAT" "T1 TBeer $RUN" "T1 TBeer EN $RUN" 660 standard counter)
JTX=/tmp/t1_to_tax.txt; rm -f $JTX
takeout_enter $JTX; curl -s -b $JTX -c $JTX $BASE/takeout -o /dev/null
curl -s -b $JTX $BASE/takeout/item/$TCUR -o /tmp/t1_to_curry.html
grep -q '税込・軽減税率8%' /tmp/t1_to_curry.html && grep -q '￥81' /tmp/t1_to_curry.html \
  && ok "SA-2-03 the takeout item page shows the curry at 8% (tax ¥81)" \
  || ng "SA-2-03 takeout item page tax note"
cpost $JTX "/takeout/item/$TCUR/add" "/takeout/item/$TCUR" --data-urlencode "quantity=1" >/dev/null
cpost $JTX "/takeout/item/$TBEER/add" "/takeout/item/$TBEER" --data-urlencode "quantity=1" >/dev/null
curl -s -b $JTX $BASE/takeout/cart -o /tmp/t1_to_cart_tax.html
grep -q '8%対象</span><span>￥1,100</span><span>内消費税 ￥81' /tmp/t1_to_cart_tax.html \
  && grep -q '10%対象</span><span>￥660</span><span>内消費税 ￥60' /tmp/t1_to_cart_tax.html \
  && ok "SA-2-09 the takeout cart shows an 8% group (¥1,100, tax ¥81) and a 10% group (¥660, tax ¥60)" \
  || ng "SA-2-09 takeout cart tax groups"
ORDWT=$(db1 "SELECT coalesce(max(id),0) FROM orders")
cpost $JTX /takeout/checkout /takeout/cart \
  --data-urlencode "name=SA2 Guest" --data-urlencode "phone=09055552222" >/dev/null
OIDTX=$(db1 "SELECT id FROM orders WHERE customer_phone = '09055552222' AND id > $ORDWT ORDER BY id DESC LIMIT 1")
TC=$(db1 "SELECT tax_rate || '/' || tax_kind FROM order_items WHERE order_id = $OIDTX AND item_id = $TCUR")
TB=$(db1 "SELECT tax_rate || '/' || tax_kind FROM order_items WHERE order_id = $OIDTX AND item_id = $TBEER")
[ -n "$OIDTX" ] && [ "$TC" = "8/takeout" ] && [ "$TB" = "10/takeout" ] \
  && ok "SA-2-03 the order snapshots the curry at 8% and the beer at 10%, both takeout" \
  || ng "SA-2-03 takeout snapshot (order=$OIDTX curry=$TC beer=$TB)"

echo "== PB-02: a pickup number is never reused, even after the order is removed (Part B)"
# Place an order, remove it the way fixture cleanup does,
# then place another: the counter must not hand the removed
# number out again.
takeout_enter $JC2; curl -s -b $JC2 -c $JC2 $BASE/takeout -o /dev/null
cpost $JC2 "/takeout/item/$K1/add" "/takeout/item/$K1" --data-urlencode "quantity=1" >/dev/null
cpost $JC2 /takeout/checkout /takeout/cart \
  --data-urlencode "name=PB Gone $RUN" --data-urlencode "phone=09066660001" >/dev/null
OGONE=$(order_by_phone 09066660001); PGONE=$(db1 "SELECT pickup_number FROM orders WHERE id = $OGONE")
db "BEGIN; DELETE FROM print_jobs WHERE order_id = $OGONE; DELETE FROM order_status_events WHERE order_id = $OGONE; DELETE FROM stock_movements WHERE order_id = $OGONE; DELETE FROM order_item_options WHERE order_item_id IN (SELECT id FROM order_items WHERE order_id = $OGONE); DELETE FROM order_items WHERE order_id = $OGONE; DELETE FROM order_discount_shares WHERE order_id = $OGONE; DELETE FROM orders WHERE id = $OGONE; COMMIT;" >/dev/null
takeout_enter $JC2; curl -s -b $JC2 -c $JC2 $BASE/takeout -o /dev/null
cpost $JC2 "/takeout/item/$K1/add" "/takeout/item/$K1" --data-urlencode "quantity=1" >/dev/null
cpost $JC2 /takeout/checkout /takeout/cart \
  --data-urlencode "name=PB Next $RUN" --data-urlencode "phone=09066660002" >/dev/null
PNEXT=$(db1 "SELECT pickup_number FROM orders WHERE id = $(order_by_phone 09066660002)")
NG1=${PGONE#T-}; NN=${PNEXT#T-}
if [ -n "$PGONE" ] && [ -z "$(db1 "SELECT id FROM orders WHERE id = $OGONE")" ] && [ $((10#$NN)) -eq $((10#$NG1 + 1)) ]; then
  ok "PB-02 after $PGONE was removed, the next order got $PNEXT (no reuse)"
else ng "PB-02 pickup reuse (removed $PGONE, next $PNEXT)"; fi

echo "== SA-19-04: a register Pay-now order hands over with no second payment"
curl -s -b $JA "$BASE/admin/counter-entry?mode=takeout" -o /dev/null
ADMIN_SID=$(db1 "SELECT id FROM staff WHERE email = '$ADMIN_EMAIL' ORDER BY id DESC LIMIT 1")
ensure_takeout_draft $ADMIN_SID
DPN=$(db1 "SELECT id FROM register_drafts WHERE staff_id = $ADMIN_SID ORDER BY id DESC LIMIT 1")
spost $JA "/admin/counter-entry/item/$K1/add" "/admin/counter-entry/item/$K1?mode=takeout&draft_id=$DPN" \
  --data-urlencode "mode=takeout" --data-urlencode "draft_id=$DPN" --data-urlencode "quantity=1" >/dev/null
spost $JA "/admin/counter-entry/place" "/admin/counter-entry?mode=takeout&draft_id=$DPN" \
  --data-urlencode "mode=takeout" --data-urlencode "draft_id=$DPN" \
  --data-urlencode "name=SA19 PaidNow $RUN" --data-urlencode "phone=09066660003" \
  --data-urlencode "pay=now" --data-urlencode "pay_method=card_external" >/dev/null
OPN=$(order_by_phone 09066660003)
spost $JA "/admin/orders/$OPN/advance" "/admin/orders" --data-urlencode "to=cooking" >/dev/null
spost $JA "/admin/orders/$OPN/advance" "/admin/orders" --data-urlencode "to=ready" >/dev/null
curl -s -b $JA $BASE/admin/service -o /tmp/t1_to_svc.html
# The paid order's row: no tendered field, the Paid label.
ROWHTML=$(tr -d '\n' < /tmp/t1_to_svc.html | grep -o "$(db1 "SELECT pickup_number FROM orders WHERE id = $OPN")</strong>.*" | sed 's#</tr>.*##')
echo "$ROWHTML" | grep -q 'name="tendered_yen"' && SVC1=ng || SVC1=ok
echo "$ROWHTML" | grep -q '>Paid<\|支払済' && SVC2=ok || SVC2=ng
spost $JA "/admin/orders/$OPN/advance" "/admin/service" --data-urlencode "to=picked_up" --data-urlencode "ret=service" >/dev/null
if [ -n "$OPN" ] && [ "$SVC1" = "ok" ] && [ "$SVC2" = "ok" ] && [ "$(db1 "SELECT status FROM orders WHERE id = $OPN")" = "picked_up" ] \
   && [ "$(db1 "SELECT count(*) FROM payments WHERE order_id = $OPN")" = "1" ]; then
  ok "SA-19-04 the paid order shows Paid with no payment fields; Picked up records no second payment"
else ng "SA-19-04 paid hand-over (order $OPN, no fields $SVC1, paid label $SVC2, status $(db1 "SELECT status FROM orders WHERE id = ${OPN:-0}"), payments $(db1 "SELECT count(*) FROM payments WHERE order_id = ${OPN:-0}"))"; fi

echo "== SA-6-08 / SA-6-06: stale takeout carts go at rollover; a second pass changes nothing (DV-6)"
JO=/tmp/t1_to_roll_old.txt; JN=/tmp/t1_to_roll_new.txt; rm -f $JO $JN
# A fresh item: earlier sections attach a required option to K2.
KR=$(create_item $JA "$CAT" "T1 Rollover $RUN" "T1 Rollover EN $RUN" 200 8 kitchen)
newest_key() { db1 "SELECT cart_key FROM cart_lines WHERE cart_key IS NOT NULL ORDER BY id DESC LIMIT 1"; }
takeout_enter $JO; curl -s -b $JO -c $JO -o /dev/null $BASE/takeout
cpost $JO "/takeout/item/$KR/add" "/takeout/item/$KR" --data-urlencode "quantity=1" >/dev/null
KOLD=$(newest_key)
takeout_enter $JN; curl -s -b $JN -c $JN -o /dev/null $BASE/takeout
cpost $JN "/takeout/item/$KR/add" "/takeout/item/$KR" --data-urlencode "quantity=1" >/dev/null
KNEW=$(newest_key)
# The cart_lines trigger stamps updated_at on every update:
# it is suspended for this one statement so the line can be
# made two days old.
db "SET session_replication_role = replica; UPDATE cart_lines SET updated_at = now() - interval '2 days' WHERE cart_key = '$KOLD'; UPDATE takeout_carts SET created_at = now() - interval '2 days' WHERE cart_key = '$KOLD'" >/dev/null
"$ROOT/scripts/day_rollover.sh" >/tmp/t1_to_rollover1.txt 2>&1
OLDL=$(db1 "SELECT count(*) FROM cart_lines WHERE cart_key = '$KOLD'"); OLDC=$(db1 "SELECT count(*) FROM takeout_carts WHERE cart_key = '$KOLD'")
NEWL=$(db1 "SELECT count(*) FROM cart_lines WHERE cart_key = '$KNEW'"); NEWC=$(db1 "SELECT count(*) FROM takeout_carts WHERE cart_key = '$KNEW'")
if [ -n "$KOLD" ] && [ "$KOLD" != "$KNEW" ] && [ "$OLDL/$OLDC" = "0/0" ] && [ "$NEWL/$NEWC" = "1/1" ]; then
  ok "SA-6-08 a takeout cart last touched two days ago is purged with its branch record; today's cart is kept"
else ng "SA-6-08 cart purge (old lines/record $OLDL/$OLDC, new $NEWL/$NEWC)"; fi
NAUD0=$(db1 "SELECT count(*) FROM staff_audit_logs WHERE action IN ('day.rollover', 'call.expire')")
"$ROOT/scripts/day_rollover.sh" >/tmp/t1_to_rollover2.txt 2>&1
NAUD1=$(db1 "SELECT count(*) FROM staff_audit_logs WHERE action IN ('day.rollover', 'call.expire')")
grep -q "sessions closed 0, session cart lines 0, calls expired 0, takeout cart lines 0, takeout carts 0, held drafts 0" /tmp/t1_to_rollover2.txt \
   && [ "$NAUD1" = "$NAUD0" ] \
  && ok "SA-6-06 a second pass right after changes nothing and writes no audit row" \
  || ng "SA-6-06 second pass ($(tail -1 /tmp/t1_to_rollover2.txt); audit $NAUD0 -> $NAUD1)"


echo "== SF-33: a refused add says why and keeps the modal open (WORKBOOK_SAFETY_FIXES)"
SFX=$(create_item $JA "$CAT" "T1 SoldLater $RUN" "T1 SoldLater EN $RUN" 500 8 kitchen)
JSF=/tmp/t1_to_sf33.txt
takeout_enter $JSF; curl -s -b $JSF -c $JSF $BASE/takeout -o /dev/null
curl -s -b $JSF $BASE/takeout/item/$SFX -o /tmp/t1_to_sf33p.html
SFC=$(csrf /tmp/t1_to_sf33p.html)
db "UPDATE menu_items SET is_sold_out = true WHERE id = $SFX" >/dev/null
sf33_add() { # -> headers in /tmp/t1_to_sf33h.txt, body in /tmp/t1_to_sf33b.html
  curl -s -b $JSF -c $JSF -D /tmp/t1_to_sf33h.txt -o /tmp/t1_to_sf33b.html -H 'HX-Request: true' \
    -X POST "$BASE/takeout/item/$SFX/add" --data-urlencode "quantity=1" --data-urlencode "$CTF=$SFC"
}
sf33_add
SF_JA_OK=0; grep -qi '^hx-trigger: cart-refused' /tmp/t1_to_sf33h.txt && grep -q 'toast-refused' /tmp/t1_to_sf33b.html \
  && grep -q "申し訳ありません。「T1 SoldLater $RUN」は現在ご注文いただけません。" /tmp/t1_to_sf33b.html && SF_JA_OK=1
cpost $JSF /takeout/lang /takeout --data-urlencode "lang=en" >/dev/null
SFC=$(csrf /tmp/t1_to_cpage.html)
sf33_add
SF_EN_OK=0; grep -qi '^hx-trigger: cart-refused' /tmp/t1_to_sf33h.txt && grep -q "Sorry, “T1 SoldLater EN $RUN” is not available right now." /tmp/t1_to_sf33b.html && SF_EN_OK=1
SF_LINES=$(db1 "SELECT count(*) FROM cart_lines WHERE item_id = $SFX")
[ "$SF_JA_OK" = "1" ] && [ "$SF_EN_OK" = "1" ] && [ "$SF_LINES" = "0" ] \
  && ok "SF-33 a sold-out add answers cart-refused with the reason (JA and EN); the cart is unchanged" \
  || ng "SF-33 refused add (JA $SF_JA_OK, EN $SF_EN_OK, lines $SF_LINES)"
db "UPDATE menu_items SET is_sold_out = false WHERE id = $SFX" >/dev/null
curl -s -b $JSF -c $JSF -D /tmp/t1_to_sf33h.txt -o /tmp/t1_to_sf33b.html -H 'HX-Request: true' \
  -X POST "$BASE/takeout/item/$SFX/add" --data-urlencode "quantity=1" --data-urlencode "$CTF=$SFC"
! grep -qi '^hx-trigger: cart-refused' /tmp/t1_to_sf33h.txt && grep -q 'id="cart-count"' /tmp/t1_to_sf33b.html \
  && ok "SF-33 a successful add carries no cart-refused header" \
  || ng "SF-33 successful add was marked refused"

echo "== GL-07 (phase 6, SEC-7): ten takeout orders per phone in 30 minutes"
GLPH="090$(date +%H%M%S)7"
GLJ=/tmp/t1_to_gl07.txt
GLW=$(db1 "SELECT coalesce(max(id),0) FROM orders")
for n in $(seq 1 11); do
  takeout_enter $GLJ; curl -s -c $GLJ -b $GLJ $BASE/takeout -o /dev/null
  cpost $GLJ "/takeout/item/$K1/add" "/takeout/item/$K1" --data-urlencode "quantity=1" >/dev/null
  cpost $GLJ /takeout/checkout /takeout/cart \
    --data-urlencode "name=GL Limit $RUN" --data-urlencode "phone=$GLPH" >/dev/null
done
GLN=$(db1 "SELECT count(*) FROM orders WHERE id > $GLW AND customer_phone = '$GLPH'")
if [ "$GLN" = "10" ] && grep -q 'Many orders have come from this phone recently\|短時間に多くのご注文' /tmp/t1_to_cresp.html \
   && grep -q "T1 Burger $RUN" /tmp/t1_to_cresp.html; then
  ok "GL-07 orders 1-10 placed; the 11th refused with the limit message, cart kept"
else ng "GL-07 placement limit ($GLN orders)"; fi
for O in $(db "SELECT id FROM orders WHERE id > $GLW AND customer_phone = '$GLPH'"); do
  db "BEGIN; DELETE FROM print_jobs WHERE order_id = $O; DELETE FROM order_status_events WHERE order_id = $O; DELETE FROM stock_movements WHERE order_id = $O; DELETE FROM order_item_options WHERE order_item_id IN (SELECT id FROM order_items WHERE order_id = $O); DELETE FROM order_items WHERE order_id = $O; DELETE FROM order_discount_shares WHERE order_id = $O; DELETE FROM orders WHERE id = $O; COMMIT;" >/dev/null
done

echo "== RS-02..RS-07: the takeout switch (WORKBOOK_RELEASE_SCOPE)"
# rs_post jar url referrer [hx] [data...] -> "code location-or-hx-redirect"
rs_post() {
  local jar=$1 url=$2 ref=$3; shift 3
  local HX=()
  if [ "${1:-}" = "hx" ]; then HX=(-H "HX-Request: true"); shift; fi
  curl -s -b "$jar" "$BASE$ref" -o /tmp/t1_to_rs_page.html
  local C; C=$(csrf /tmp/t1_to_rs_page.html)
  curl -s -b "$jar" -c "$jar" -o /tmp/t1_to_rs_resp.html -D /tmp/t1_to_rs_hdr.txt -w '%{http_code}' -X POST "$BASE$url" \
    "${HX[@]}" "$@" --data-urlencode "$CTF=$C" > /tmp/t1_to_rs_code.txt
  local L; L=$(grep -i -E '^(location|hx-redirect):' /tmp/t1_to_rs_hdr.txt | head -1 | sed 's/^[^:]*: *//' | tr -d '\r')
  echo "$(cat /tmp/t1_to_rs_code.txt) $L"
}
rs_counts() { db1 "SELECT (SELECT count(*) FROM orders WHERE branch_id = $SUITE_BID) || '/' || (SELECT count(*) FROM print_jobs WHERE branch_id = $SUITE_BID) || '/' || (SELECT count(*) FROM cart_lines) || '/' || (SELECT count(*) FROM register_drafts WHERE branch_id = $SUITE_BID)"; }
# Switch off through the real settings form.
AUD0=$(db1 "SELECT count(*) FROM staff_audit_logs WHERE action = 'shop_profile.takeout_off' AND target_id = $SUITE_BID")
shop_form_post $JA "takeout_field=1" >/dev/null
AUD1=$(db1 "SELECT count(*) FROM staff_audit_logs WHERE action = 'shop_profile.takeout_off' AND target_id = $SUITE_BID")
[ "$(db1 "SELECT takeout_enabled FROM shop_profile WHERE branch_id = $SUITE_BID")" = "f" ] && [ "$AUD1" = "$((AUD0 + 1))" ] \
  && ok "RS-06 the switch turns off from shop settings, audited" || ng "RS-06 switch off (audit $AUD0 -> $AUD1)"
JRS=/tmp/t1_to_rs_guest.txt
takeout_enter $JRS
BEFORE=$(rs_counts)
OFFT='テイクアウトは現在ご利用いただけません'
GETS_OK=1
for U in /takeout "/takeout/item/$K1" /takeout/cart /takeout/done /takeout/status; do
  CODE=$(curl -s -b $JRS -c $JRS -o /tmp/t1_to_rs_get.html -w '%{http_code}' "$BASE$U")
  { [ "$CODE" = "200" ] && grep -q "$OFFT" /tmp/t1_to_rs_get.html && grep -q 'href="/"' /tmp/t1_to_rs_get.html; } || { GETS_OK=0; echo "    off GET $U -> $CODE"; }
done
[ "$GETS_OK" = "1" ] && ok "RS-02 with takeout off, the menu, item, cart, done and status pages show the not-available page with the top link" \
  || ng "RS-02 not-available GETs"
POSTS_OK=1
for P in "/takeout/item/$K1/add|quantity=1" "/takeout/cart/line|line_id=1" "/takeout/checkout|name=RS" "/takeout/status|phone=0900000000" "/takeout/reorder/1|x=1"; do
  R=$(rs_post $JRS "${P%%|*}" /takeout --data-urlencode "${P#*|}")
  [ "$R" = "303 /takeout" ] || { POSTS_OK=0; echo "    off POST ${P%%|*} -> $R"; }
done
R=$(rs_post $JRS "/takeout/item/$K1/add" /takeout hx --data-urlencode "quantity=1")
[ "$R" = "200 /takeout" ] || { POSTS_OK=0; echo "    off hx POST add -> $R"; }
AFTER=$(rs_counts)
[ "$POSTS_OK" = "1" ] && [ "$BEFORE" = "$AFTER" ] \
  && ok "RS-02 every takeout post is sent to the not-available page (htmx through HX-Redirect); no order, print job or cart line is created" \
  || ng "RS-02 takeout posts while off (counts $BEFORE -> $AFTER)"
# RS-04: staff counter entry.
curl -s -b $JA $BASE/admin/counter-entry?mode=takeout -o /tmp/t1_to_rs_ce.html
curl -s -b $JA $BASE/admin/counter-entry/drafts -o /tmp/t1_to_rs_dr.html
curl -s -b $JA "$BASE/admin/counter-entry?mode=dine_in" -o /tmp/t1_to_rs_ce_d.html
R1=$(rs_post $JA "/admin/counter-entry/item/$K1/add" "/admin/counter-entry?mode=dine_in" --data-urlencode "mode=takeout" --data-urlencode "quantity=1")
R2=$(rs_post $JA "/admin/counter-entry/item/$K1/add" "/admin/counter-entry?mode=dine_in" hx --data-urlencode "mode=takeout" --data-urlencode "quantity=1")
R3=$(rs_post $JA "/admin/counter-entry/hold" "/admin/counter-entry?mode=dine_in")
R4=$(rs_post $JA "/admin/counter-entry/place" "/admin/counter-entry?mode=dine_in" --data-urlencode "mode=takeout" --data-urlencode "name=RS")
AFTER2=$(rs_counts)
if grep -q 'Takeout is switched off for this branch' /tmp/t1_to_rs_ce.html && grep -q 'Takeout is switched off for this branch' /tmp/t1_to_rs_dr.html \
   && ! grep -q 'counter-entry?mode=takeout' /tmp/t1_to_rs_ce_d.html \
   && [ "$R1" = "303 /admin/counter-entry?mode=takeout" ] && [ "$R2" = "200 /admin/counter-entry?mode=takeout" ] \
   && [ "$R3" = "303 /admin/counter-entry?mode=takeout" ] && [ "$R4" = "303 /admin/counter-entry?mode=takeout" ] && [ "$AFTER" = "$AFTER2" ]; then
  ok "RS-04 counter entry: takeout mode and receipts show the switched-off page, takeout posts go to it, the Takeout button is gone, nothing is written"
else ng "RS-04 counter entry while off (add $R1, hx $R2, hold $R3, place $R4, counts $AFTER -> $AFTER2)"; fi
# RS-05: no pickup table while off with nothing waiting.
curl -s -b $JA $BASE/admin/service -o /tmp/t1_to_rs_svc.html
PICKUPS=$(db1 "SELECT count(*) FROM orders WHERE branch_id = $SUITE_BID AND kind = 'takeout' AND status = 'ready'")
if [ "$PICKUPS" != "0" ] || ! grep -q 'status-bar-ready' /tmp/t1_to_rs_svc.html; then
  ok "RS-05 the service board shows no pickup table while takeout is off (ready takeout orders waiting: $PICKUPS)"
else ng "RS-05 service pickup table while off"; fi
# RS-03: dine-in still orders while takeout is off; a refusal page has no takeout link.
DTOK=$(create_table $JA "T1 RS Dine $RUN"); JRD=/tmp/t1_to_rs_dine.txt; rm -f $JRD
curl -s -c $JRD -b $JRD -o /dev/null "$BASE/t/$DTOK"
cpost $JRD "/item/$K1/add" "/item/$K1" --data-urlencode "quantity=1" >/dev/null
cpost $JRD /order /cart >/dev/null
DSID=$(db1 "SELECT s.id FROM table_sessions s JOIN dining_tables t ON t.id = s.table_id WHERE t.label = 'T1 RS Dine $RUN' ORDER BY s.id DESC LIMIT 1")
DORD=$(db1 "SELECT count(*) FROM orders WHERE table_session_id = ${DSID:-0}")
curl -s -o /tmp/t1_to_rs_bad.html "$BASE/t/not-a-real-token-$RUN"
[ "$DORD" = "1" ] && ! grep -q 'href="/takeout"' /tmp/t1_to_rs_bad.html \
  && ok "RS-03 dine-in scans and orders as before; the refusal page offers no takeout link" \
  || ng "RS-03 dine-in while takeout off (orders $DORD)"
# RS-06: back on through the form; the pages return.
AUD2=$(db1 "SELECT count(*) FROM staff_audit_logs WHERE action = 'shop_profile.takeout_on' AND target_id = $SUITE_BID")
shop_form_post $JA "takeout_field=1" "takeout_enabled=1" >/dev/null
AUD3=$(db1 "SELECT count(*) FROM staff_audit_logs WHERE action = 'shop_profile.takeout_on' AND target_id = $SUITE_BID")
curl -s -b $JRS -c $JRS -o /tmp/t1_to_rs_on.html "$BASE/takeout"
curl -s -b $JA "$BASE/admin/counter-entry?mode=dine_in" -o /tmp/t1_to_rs_ce_on.html
if [ "$AUD3" = "$((AUD2 + 1))" ] && ! grep -q "$OFFT" /tmp/t1_to_rs_on.html && grep -q "T1 Burger $RUN" /tmp/t1_to_rs_on.html \
   && grep -q 'counter-entry?mode=takeout' /tmp/t1_to_rs_ce_on.html; then
  ok "RS-06 switching on from shop settings (audited) brings back the takeout menu and the counter's Takeout button"
else ng "RS-06 switch on (audit $AUD2 -> $AUD3)"; fi

result
[ "$FAIL" = "0" ]
