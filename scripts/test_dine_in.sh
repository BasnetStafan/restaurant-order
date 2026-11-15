#!/bin/bash
# Dine-in round trip (workbook: docs/WORKBOOK_DINE_IN.md,
# checks DI-01..DI-23). Expected failures against the
# current code are the audit baselines: DI-10/DI-11 (M12
# caps), DI-20 (M10 reorder freeze), DI-21 (U1 EN errors) —
# they are recorded in RESTAURANT_TEST_RESULTS.md and must
# NOT be "fixed" by weakening this suite.
BASE=http://127.0.0.1:3200
. "$(dirname "$0")/lib.sh"

RUN=$(date +%Y%m%d-%H%M%S)
JA=/tmp/t1_di_admin.txt; JC=/tmp/t1_di_cust.txt; JC2=/tmp/t1_di_cust2.txt; JC3=/tmp/t1_di_cust3.txt

# Staff-side POST through a real form page (for its CSRF token).
spost() { # jar url referrer-page [data args...]
  local jar=$1 url=$2 ref=$3; shift 3
  curl -s -b "$jar" "$BASE$ref" -o /tmp/t1_di_spage.html
  local C=$(csrf /tmp/t1_di_spage.html)
  curl -s -b "$jar" -c "$jar" -o /tmp/t1_di_sresp.html -w '%{http_code}' -X POST "$BASE$url" "$@" --data-urlencode "$CTF=$C"
}
# Customer-side POST through a real page (for its CSRF token).
cpost() { # jar url referrer-page [data args...]
  local jar=$1 url=$2 ref=$3; shift 3
  curl -s -b "$jar" "$BASE$ref" -o /tmp/t1_di_cpage.html
  local C=$(csrf /tmp/t1_di_cpage.html)
  curl -s -b "$jar" -c "$jar" -o /tmp/t1_di_cresp.html -w '%{http_code}' -X POST "$BASE$url" "$@" --data-urlencode "$CTF=$C"
}
amount_on_page() { # file amount -> 0 when the amount (commas stripped) appears
  sed 's/,//g' "$1" | grep -q "$2"
}

echo "== setup: category, items, option group, table"
admin_login $JA
CAT=$(create_category $JA "T1 DineIn $RUN" "T1 DineIn $RUN")
IA=$(create_item $JA "$CAT" "T1 Ramen $RUN" "T1 Ramen EN $RUN" 500 10 kitchen)
IB=$(create_item $JA "$CAT" "T1 Gyoza $RUN" "T1 Gyoza EN $RUN" 300 10 kitchen)
IC=$(create_item $JA "$CAT" "T1 Cola $RUN" "T1 Cola EN $RUN" 200 10 counter)
ID=$(create_item $JA "$CAT" "T1 Soldout $RUN" "T1 Soldout EN $RUN" 400 10 kitchen)
[ -n "$IA" ] && [ -n "$IB" ] && [ -n "$IC" ] && [ -n "$ID" ] && ok "setup items created" || ng "setup items created"
# Registry group with two values, attached to the ramen.
curl -s -b $JA $BASE/admin/options -o /tmp/t1_di_page.html
C=$(csrf /tmp/t1_di_page.html)
curl -s -b $JA -c $JA -o /dev/null -X POST $BASE/admin/options \
  --data-urlencode "name=T1 Size $RUN" --data-urlencode "name_en=Size" --data-urlencode "$CTF=$C"
GID=$(db1 "SELECT id FROM option_groups WHERE name = 'T1 Size $RUN' ORDER BY id DESC LIMIT 1")
for spec in "Normal 0 1" "Large 100 2"; do
  set -- $spec
  curl -s -b $JA $BASE/admin/options/$GID/edit -o /tmp/t1_di_page.html
  C=$(csrf /tmp/t1_di_page.html)
  curl -s -b $JA -c $JA -o /dev/null -X POST $BASE/admin/options/$GID/values \
    --data-urlencode "name=$1" --data-urlencode "name_en=$1" \
    --data-urlencode "price_delta_yen=$2" --data-urlencode "display_order=$3" --data-urlencode "$CTF=$C"
done
VID_LARGE=$(db1 "SELECT id FROM option_values WHERE group_id = $GID AND name = 'Large' ORDER BY id DESC LIMIT 1")
spost $JA "/admin/items/$IA/options/attach" "/admin/items/$IA/options" \
  --data-urlencode "group_id=$GID" --data-urlencode "display_order=0" >/dev/null
TOKEN=$(create_table $JA "T1T-$RUN")
TID=$(db1 "SELECT id FROM dining_tables WHERE label = 'T1T-$RUN' ORDER BY id DESC LIMIT 1")
[ -n "$TOKEN" ] && [ -n "$GID" ] && ok "setup table + option group ready" || ng "setup table + option group ready"

echo "== DI-01..DI-04: entry, token storage, language"
CODE=$(curl -s -c $JC -o /dev/null -w '%{http_code}' $BASE/t/$TOKEN)
curl -s -b $JC $BASE/menu -o /tmp/t1_di_menu.html
[ "$CODE" = "303" ] && grep -q "T1 Ramen $RUN" /tmp/t1_di_menu.html \
  && ok "DI-01 QR entry binds and the menu opens" || ng "DI-01 QR entry binds and the menu opens (got $CODE)"
SID=$(db1 "SELECT id FROM table_sessions WHERE table_id = $TID ORDER BY id DESC LIMIT 1")
HASH=$(printf %s "$TOKEN" | sha256sum | cut -d' ' -f1)
[ "$(db1 "SELECT token_hash FROM dining_tables WHERE id = $TID")" = "$HASH" ] \
  && ok "DI-02 only the token SHA-256 hash is stored" || ng "DI-02 only the token SHA-256 hash is stored"
grep -q "T1 Ramen $RUN" /tmp/t1_di_menu.html && ok "DI-03 menu shows the registered (JA) name by default" || ng "DI-03 menu shows JA name"
cpost $JC /lang /menu --data-urlencode "lang=en" >/dev/null
curl -s -b $JC $BASE/menu -o /tmp/t1_di_menu_en.html
grep -q "T1 Ramen EN $RUN" /tmp/t1_di_menu_en.html && ok "DI-04 EN toggle shows English names" || ng "DI-04 EN toggle shows English names"
cpost $JC /lang /menu --data-urlencode "lang=ja" >/dev/null

echo "== DI-05..DI-08: options pricing, cart math, quantity update"
curl -s -b $JC $BASE/item/$IA -o /tmp/t1_di_item.html
if grep -q "T1 Size $RUN" /tmp/t1_di_item.html && grep -q "Large" /tmp/t1_di_item.html; then
  ok "DI-05 item page offers the option group and values"
else ng "DI-05 item page offers the option group and values"; fi
cpost $JC "/item/$IA/add" "/item/$IA" --data-urlencode "quantity=2" --data-urlencode "opt_$GID=$VID_LARGE" >/dev/null
curl -s -b $JC $BASE/cart -o /tmp/t1_di_cart.html
amount_on_page /tmp/t1_di_cart.html 1200 && ok "DI-06 option delta priced in (600 x 2 = 1200)" || ng "DI-06 option delta priced in"
cpost $JC "/item/$IB/add" "/item/$IB" --data-urlencode "quantity=1" >/dev/null
curl -s -b $JC $BASE/cart -o /tmp/t1_di_cart.html
amount_on_page /tmp/t1_di_cart.html 1500 && ok "DI-07 cart total is the sum of lines" || ng "DI-07 cart total is the sum of lines"
LINE_B=$(db1 "SELECT id FROM cart_lines WHERE table_session_id = $SID AND item_id = $IB ORDER BY id DESC LIMIT 1")
cpost $JC /cart/line /cart --data-urlencode "line_id=$LINE_B" --data-urlencode "quantity=3" >/dev/null
curl -s -b $JC $BASE/cart -o /tmp/t1_di_cart.html
amount_on_page /tmp/t1_di_cart.html 2100 && ok "DI-08 quantity update reprices the cart" || ng "DI-08 quantity update reprices the cart"
cpost $JC /cart/line /cart --data-urlencode "line_id=$LINE_B" --data-urlencode "quantity=0" >/dev/null
[ "$(db1 "SELECT count(*) FROM cart_lines WHERE id = $LINE_B")" = "0" ] \
  && ok "DI-08 quantity 0 removes the line" || ng "DI-08 quantity 0 removes the line"
cpost $JC "/item/$IB/add" "/item/$IB" --data-urlencode "quantity=1" >/dev/null
cpost $JC "/item/$IC/add" "/item/$IC" --data-urlencode "quantity=1" >/dev/null

echo "== DI-09..DI-11: quantity caps (DI-10/DI-11 are the M12 baseline)"
TOKEN2=$(create_table $JA "T1U-$RUN")
curl -s -c $JC2 -o /dev/null $BASE/t/$TOKEN2
SID2=$(db1 "SELECT id FROM table_sessions WHERE table_id = (SELECT id FROM dining_tables WHERE label = 'T1U-$RUN' ORDER BY id DESC LIMIT 1) ORDER BY id DESC LIMIT 1")
cpost $JC2 "/item/$IA/add" "/item/$IA" --data-urlencode "quantity=21" --data-urlencode "opt_$GID=$VID_LARGE" >/dev/null
[ "$(db1 "SELECT count(*) FROM cart_lines WHERE table_session_id = $SID2")" = "0" ] \
  && ok "DI-09 single add over the 20 cap is refused" || ng "DI-09 single add over the 20 cap is refused"
cpost $JC2 "/item/$IB/add" "/item/$IB" --data-urlencode "quantity=1" >/dev/null
LINE2=$(db1 "SELECT id FROM cart_lines WHERE table_session_id = $SID2 AND item_id = $IB ORDER BY id DESC LIMIT 1")
cpost $JC2 /cart/line /cart --data-urlencode "line_id=$LINE2" --data-urlencode "quantity=25" >/dev/null
Q2=$(db1 "SELECT quantity FROM cart_lines WHERE id = $LINE2")
[ -n "$Q2" ] && [ "$Q2" -le 20 ] && ok "DI-10 quantity update honours the 20 cap" || ng "DI-10 quantity update honours the 20 cap (line qty is $Q2) [M12]"
cpost $JC2 "/item/$IC/add" "/item/$IC" --data-urlencode "quantity=15" >/dev/null
cpost $JC2 "/item/$IC/add" "/item/$IC" --data-urlencode "quantity=15" >/dev/null
Q3=$(db1 "SELECT quantity FROM cart_lines WHERE table_session_id = $SID2 AND item_id = $IC ORDER BY id DESC LIMIT 1")
[ -n "$Q3" ] && [ "$Q3" -le 20 ] && ok "DI-11 merged adds honour the 20 cap" || ng "DI-11 merged adds honour the 20 cap (line qty is $Q3) [M12]"

echo "== DI-12/DI-13: sold-out guard, call staff"
spost $JA "/admin/items/$ID/sold-out" "/admin/items" --data-urlencode "sold_out=true" >/dev/null
cpost $JC "/item/$ID/add" "/item/$ID" --data-urlencode "quantity=1" >/dev/null
[ "$(db1 "SELECT count(*) FROM cart_lines WHERE table_session_id = $SID AND item_id = $ID")" = "0" ] \
  && ok "DI-12 sold-out item cannot be added" || ng "DI-12 sold-out item cannot be added"
spost $JA "/admin/items/$ID/sold-out" "/admin/items" --data-urlencode "sold_out=false" >/dev/null
cpost $JC /call-staff /menu >/dev/null
CALLID=$(db1 "SELECT id FROM staff_calls WHERE table_session_id = $SID AND resolved_at IS NULL ORDER BY id DESC LIMIT 1")
[ -n "$CALLID" ] && ok "DI-13 staff call recorded" || ng "DI-13 staff call recorded"
spost $JA "/admin/calls/$CALLID/resolve" "/admin/orders" >/dev/null
[ -n "$(db1 "SELECT resolved_at FROM staff_calls WHERE id = $CALLID")" ] \
  && ok "DI-13 staff call resolved" || ng "DI-13 staff call resolved"

echo "== DI-14..DI-17: placement, snapshots, print jobs, advance"
cpost $JC /order /cart >/dev/null
OID1=$(db1 "SELECT id FROM orders WHERE table_session_id = $SID ORDER BY id DESC LIMIT 1")
OST=$(db1 "SELECT status FROM orders WHERE id = $OID1")
OTOT=$(db1 "SELECT total_yen FROM orders WHERE id = $OID1")
[ "$OST" = "placed" ] && [ "$OTOT" = "1700" ] && ok "DI-14 order placed with the cart total (1700)" || ng "DI-14 order placed (status $OST total $OTOT)"
UP=$(db1 "SELECT unit_price_yen FROM order_items WHERE order_id = $OID1 AND item_id = $IA ORDER BY id DESC LIMIT 1")
[ "$UP" = "600" ] && ok "DI-14 unit price snapshot includes the option delta (600)" || ng "DI-14 unit price snapshot (got $UP)"
NJOBS=$(db1 "SELECT count(*) FROM print_jobs WHERE order_id = $OID1")
NTGT=$(db1 "SELECT count(DISTINCT target) FROM print_jobs WHERE order_id = $OID1")
[ "$NJOBS" = "2" ] && [ "$NTGT" = "2" ] && ok "DI-14 one print job per distinct target (kitchen + counter)" || ng "DI-14 print jobs per target (jobs $NJOBS targets $NTGT)"
[ "$(db1 "SELECT count(*) FROM cart_lines WHERE table_session_id = $SID")" = "0" ] \
  && ok "DI-14 cart cleared by placement" || ng "DI-14 cart cleared by placement"
cpost $JC "/item/$IB/add" "/item/$IB" --data-urlencode "quantity=1" >/dev/null
cpost $JC /order /cart >/dev/null
OID2=$(db1 "SELECT id FROM orders WHERE table_session_id = $SID ORDER BY id DESC LIMIT 1")
curl -s -b $JC $BASE/orders -o /tmp/t1_di_orders.html
if [ -n "$OID2" ] && [ "$OID2" != "$OID1" ] && grep -q "$OID1" /tmp/t1_di_orders.html && grep -q "$OID2" /tmp/t1_di_orders.html; then
  ok "DI-15 second round placed; the phone's order list shows both"
else ng "DI-15 second round placed and listed"; fi
spost $JA "/admin/orders/$OID1/advance" "/admin/orders" --data-urlencode "to=cooking" >/dev/null
[ "$(db1 "SELECT status FROM orders WHERE id = $OID1")" = "cooking" ] \
  && ok "DI-16 advance placed -> cooking" || ng "DI-16 advance placed -> cooking"
spost $JA "/admin/orders/$OID1/advance" "/admin/orders" --data-urlencode "to=served" >/dev/null
curl -s -b $JC $BASE/orders -o /tmp/t1_di_orders.html
if [ "$(db1 "SELECT status FROM orders WHERE id = $OID1")" = "served" ] && grep -q "$OID1" /tmp/t1_di_orders.html; then
  ok "DI-16 advance cooking -> served (and the phone's list carries the order)"
else ng "DI-16 advance cooking -> served"; fi
spost $JA "/admin/orders/$OID2/advance" "/admin/orders" --data-urlencode "to=served" >/dev/null
[ "$(db1 "SELECT status FROM orders WHERE id = $OID2")" = "placed" ] \
  && ok "DI-17 skipping a step is refused" || ng "DI-17 skipping a step is refused"

echo "== DI-18..DI-22: reorder, freeze, EN error, unlock"
cpost $JC "/orders/$OID1/reorder" /orders >/dev/null
NL=$(db1 "SELECT count(*) FROM cart_lines WHERE table_session_id = $SID")
[ "$NL" -ge 3 ] && ok "DI-18 reorder restores the order's lines" || ng "DI-18 reorder restores the order's lines (got $NL)"
for L in $(db "SELECT id FROM cart_lines WHERE table_session_id = $SID"); do
  cpost $JC /cart/line /cart --data-urlencode "line_id=$L" --data-urlencode "quantity=0" >/dev/null
done
cpost $JC /bill/request /bill >/dev/null
[ "$(db1 "SELECT status FROM table_sessions WHERE id = $SID")" = "bill_requested" ] \
  && ok "DI-19 bill request freezes the session" || ng "DI-19 bill request freezes the session"
cpost $JC "/item/$IB/add" "/item/$IB" --data-urlencode "quantity=1" >/dev/null
[ "$(db1 "SELECT count(*) FROM cart_lines WHERE table_session_id = $SID")" = "0" ] \
  && ok "DI-19 add refused while frozen" || ng "DI-19 add refused while frozen"
cpost $JC /lang /menu --data-urlencode "lang=en" >/dev/null
cpost $JC "/item/$IB/add" "/item/$IB" --data-urlencode "quantity=1" >/dev/null
if grep -q 'お会計の手続き中のため' /tmp/t1_di_cresp.html; then
  ng "DI-21 EN-mode refusal renders in English [U1]"
else
  ok "DI-21 EN-mode refusal renders in English"
fi
cpost $JC /lang /menu --data-urlencode "lang=ja" >/dev/null
cpost $JC "/orders/$OID1/reorder" /orders >/dev/null
NL=$(db1 "SELECT count(*) FROM cart_lines WHERE table_session_id = $SID")
[ "$NL" = "0" ] && ok "DI-20 reorder refused while frozen" || ng "DI-20 reorder refused while frozen (cart has $NL lines) [M10]"
for L in $(db "SELECT id FROM cart_lines WHERE table_session_id = $SID"); do
  cpost $JC /cart/line /cart --data-urlencode "line_id=$L" --data-urlencode "quantity=0" >/dev/null
done
spost $JA "/admin/billing/$SID/unlock" "/admin/billing/$SID" >/dev/null
[ "$(db1 "SELECT status FROM table_sessions WHERE id = $SID")" = "open" ] \
  && ok "DI-22 staff unlock reopens the session" || ng "DI-22 staff unlock reopens the session"
cpost $JC "/item/$IB/add" "/item/$IB" --data-urlencode "quantity=1" >/dev/null
[ "$(db1 "SELECT count(*) FROM cart_lines WHERE table_session_id = $SID")" -ge 1 ] \
  && ok "DI-22 adding works after unlock" || ng "DI-22 adding works after unlock"

echo "== DI-23: a second phone joins the same session"
curl -s -c $JC3 -o /dev/null $BASE/t/$TOKEN
curl -s -b $JC3 $BASE/orders -o /tmp/t1_di_orders3.html
SID3=$(db1 "SELECT id FROM table_sessions WHERE table_id = $TID AND status IN ('open','bill_requested') ORDER BY id DESC LIMIT 1")
[ "$SID3" = "$SID" ] && grep -q "$OID1" /tmp/t1_di_orders3.html \
  && ok "DI-23 second phone shares the table's session and orders" || ng "DI-23 second phone shares the session"

result
[ "$FAIL" = "0" ]
