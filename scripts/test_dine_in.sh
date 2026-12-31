#!/bin/bash
# Dine-in round trip (workbook: docs/WORKBOOK_DINE_IN.md,
# checks DI-01..DI-25). Expected failures against the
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
  curl -s -b "$jar" -c "$jar" -o /tmp/t1_di_cresp.html -w '%{http_code}' -X POST "$BASE$url" "$@" --data-urlencode "$CTF=$C" $(order_confirm "$url" /tmp/t1_di_cpage.html)
}
# KR-1: a customer post's status and redirect path ("303 /visit-ended"),
# its CSRF token read from the read-only menu page (which a phone whose
# right ended can still open).
kr_loc_of() { # jar url [data args...]
  local jar=$1 url=$2; shift 2
  curl -s -b "$jar" "$BASE/menu" -o /tmp/t1_di_krpage.html
  local C=$(csrf /tmp/t1_di_krpage.html)
  curl -s -b "$jar" -c "$jar" -o /tmp/t1_di_krresp.html -w '%{http_code} %{redirect_url}' -X POST "$BASE$url" "$@" --data-urlencode "$CTF=$C" | sed "s|$BASE||"
}
kr_scan() { # jar token -> "code path" of the QR entry
  # These cases are about phones and parties, not about the QR a
  # paid bill retires: staff made the table's next one.
  qr_reissue "$2"
  curl -s -b "$1" -c "$1" -o /dev/null -w '%{http_code} %{redirect_url}' "$BASE/t/$2" | sed "s|$BASE||"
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
[ "$(db1 "SELECT string_agg(target || '/' || array_to_string(call_reasons, ','), ' ') FROM print_jobs WHERE kind = 'staff_call' AND staff_call_id = ${CALLID:-0}")" = "counter/other" ] \
  && ok "DI-13 the call queued one slip for the counter" || ng "DI-13 the call queued one slip for the counter"
spost $JA "/admin/calls/$CALLID/resolve" "/admin/orders" >/dev/null
[ -n "$(db1 "SELECT resolved_at FROM staff_calls WHERE id = $CALLID")" ] \
  && ok "DI-13 staff call resolved" || ng "DI-13 staff call resolved"

echo "== DI-33: call staff from the orders page"
curl -s -b $JC $BASE/orders -o /tmp/t1_di_orders.html
grep -q 'call-staff-button' /tmp/t1_di_orders.html \
  && ok "DI-33 orders page carries the call-staff button" || ng "DI-33 orders page carries the call-staff button"
cpost $JC /call-staff /orders >/dev/null
curl -s -b $JC $BASE/orders -o /tmp/t1_di_orders2.html
grep -q 'call-staff-active' /tmp/t1_di_orders2.html \
  && ok "DI-33 orders page shows the waiting state while a call is open" || ng "DI-33 orders page shows the waiting state while a call is open"
CALLID2=$(db1 "SELECT id FROM staff_calls WHERE table_session_id = $SID AND resolved_at IS NULL ORDER BY id DESC LIMIT 1")
spost $JA "/admin/calls/$CALLID2/resolve" "/admin/orders" >/dev/null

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
spost $JA "/admin/billing/$SID/unlock" "/admin/billing/$SID" --data-urlencode "reason=suite unlock" >/dev/null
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

echo "== DI-24: token regeneration evicts bound phones (RP-06)"
# JC is still bound under the ORIGINAL token. Regenerate and
# recover the new raw token from the list page, the same
# hash-matching the create helper uses.
spost $JA "/admin/tables/$TID/regenerate" "/admin/tables" >/dev/null
NEWHASH=$(db1 "SELECT token_hash FROM dining_tables WHERE id = $TID")
curl -s -b $JA $BASE/admin/tables -o /tmp/t1_di_tables.html
NEWTOKEN=""
for tok in $(grep -o '/t/[a-f0-9]\{64\}' /tmp/t1_di_tables.html | sed 's|/t/||' | sort -u); do
  if [ "$(printf %s "$tok" | sha256sum | cut -d' ' -f1)" = "$NEWHASH" ]; then NEWTOKEN=$tok; fi
done
[ -n "$NEWTOKEN" ] && [ "$NEWTOKEN" != "$TOKEN" ] \
  && ok "DI-24 regeneration issued a new token" || ng "DI-24 regeneration issued a new token"
curl -s -b $JA $BASE/admin/tables/qr | tr -d '\n' > /tmp/t1_di_qr.html
grep -q '<p class="qr-scan" lang="ja">スマートフォンで読み取ると、このテーブルの注文ページが開きます。</p>' /tmp/t1_di_qr.html \
  && grep -q '<p class="qr-scan" lang="en">Scan with your phone to open this table&#39;s ordering page.</p>' /tmp/t1_di_qr.html \
  && ok "SA-PD-07 the QR sheet prints the Japanese and English scan lines" \
  || ng "SA-PD-07 QR sheet scan lines"
curl -s -b $JC $BASE/menu -o /tmp/t1_di_menu_evicted.html
if grep -q "テーブル情報が確認できません" /tmp/t1_di_menu_evicted.html && ! grep -q "T1 Ramen $RUN" /tmp/t1_di_menu_evicted.html; then
  ok "DI-24 the phone bound under the old token is evicted"
else ng "DI-24 the phone bound under the old token is evicted"; fi
JC4=/tmp/t1_di_cust4.txt
curl -s -c $JC4 -o /tmp/t1_di_oldentry.html $BASE/t/$TOKEN
grep -q "このQRコードは無効です" /tmp/t1_di_oldentry.html \
  && ok "DI-24 the old QR token is refused at entry" || ng "DI-24 the old QR token is refused at entry"
# The sitting itself survives: the new QR rejoins it.
curl -s -c $JC2 -o /dev/null $BASE/t/$NEWTOKEN
curl -s -b $JC2 $BASE/orders -o /tmp/t1_di_orders_new.html
grep -q "$OID1" /tmp/t1_di_orders_new.html \
  && ok "DI-24 the new QR rejoins the same table session" || ng "DI-24 the new QR rejoins the same table session"

echo "== DI-25: deactivation evicts bound phones until reactivation (RP-06)"
spost $JA "/admin/tables/$TID/active" "/admin/tables" --data-urlencode "active=false" >/dev/null
curl -s -b $JC2 $BASE/menu -o /tmp/t1_di_menu_inactive.html
grep -q "テーブル情報が確認できません" /tmp/t1_di_menu_inactive.html \
  && ok "DI-25 a deactivated table refuses its bound phones (menu)" || ng "DI-25 a deactivated table refuses its bound phones (menu)"
curl -s -b $JC2 $BASE/bill -o /tmp/t1_di_bill_inactive.html
grep -q "テーブル情報が確認できません" /tmp/t1_di_bill_inactive.html \
  && ok "DI-25 a deactivated table refuses its bound phones (bill)" || ng "DI-25 a deactivated table refuses its bound phones (bill)"
spost $JA "/admin/tables/$TID/active" "/admin/tables" --data-urlencode "active=true" >/dev/null
curl -s -b $JC2 $BASE/menu -o /tmp/t1_di_menu_back.html
grep -q "T1 Ramen $RUN" /tmp/t1_di_menu_back.html \
  && ok "DI-25 reactivation restores the bound phone" || ng "DI-25 reactivation restores the bound phone"


echo "== DI-26: the tables page is paginated and token-carrying at scale (RP-17)"
PERPAGE=$(grep -oP 'staff_per_page\s*=\s*\K[0-9]+' config.toml)
# The pager needs more tables than one page holds: top branch 1
# up with suite tables (removed by cleanup_fixtures) rather than
# relying on what earlier runs left behind.
PBRANCH=$(db1 "SELECT branch_id FROM dining_tables WHERE id = $TID")
i=0; while [ "$(db1 "SELECT count(*) FROM dining_tables WHERE branch_id = $PBRANCH")" -le "$PERPAGE" ]; do
  i=$((i + 1)); create_table $JA "DI-P$i-$RUN" >/dev/null
done
curl -s -b $JA $BASE/admin/tables -o /tmp/t1_di_tables1.html
TSIZE=$(wc -c < /tmp/t1_di_tables1.html)
if [ "$TSIZE" -lt 1048576 ] && grep -q 'name="csrf_token"' /tmp/t1_di_tables1.html && grep -q "Page 1 of" /tmp/t1_di_tables1.html; then
  ok "DI-26 tables page 1 renders under the CSRF cap, tokens injected, pager shown ($TSIZE bytes)"
else ng "DI-26 tables page 1 (size=$TSIZE)"; fi
POS=$(db1 "SELECT count(*) FROM dining_tables WHERE branch_id = (SELECT branch_id FROM dining_tables WHERE id = $TID) AND (label, id) < (SELECT label, id FROM dining_tables WHERE id = $TID)")
TPAGE=$(( POS / PERPAGE + 1 ))
curl -s -b $JA "$BASE/admin/tables?page=$TPAGE" -o /tmp/t1_di_tables_p.html
if grep -q "Page $TPAGE of" /tmp/t1_di_tables_p.html && grep -q "/admin/tables/$TID/active" /tmp/t1_di_tables_p.html; then
  ok "DI-26 the suite table renders on its own page ($TPAGE)"
else ng "DI-26 table page location (page=$TPAGE)"; fi
C=$(csrf /tmp/t1_di_tables_p.html)
LOC=$(curl -s -b $JA -c $JA -o /dev/null -D - -X POST $BASE/admin/tables/$TID/active --data-urlencode "active=false" --data-urlencode "page=$TPAGE" --data-urlencode "$CTF=$C" | grep -i '^location:' | tr -d '\r' | awk '{print $2}')
if [ "$TPAGE" -gt 1 ]; then WANT="/admin/tables?page=$TPAGE"; else WANT="/admin/tables"; fi
if [ "$LOC" = "$WANT" ] && [ "$(db1 "SELECT is_active FROM dining_tables WHERE id = $TID")" = "f" ]; then
  ok "DI-26 a row action from page $TPAGE works and returns to that page"
else ng "DI-26 row action return (loc=$LOC)"; fi
spost $JA "/admin/tables/$TID/active" "/admin/tables" --data-urlencode "active=true" >/dev/null

echo "== DI-27: the orders board fragment poll (HTMX build; was RP-09)"
curl -s -b $JA $BASE/admin/orders -o /tmp/t1_di_board.html
grep -q 'hx-trigger="every 30s"' /tmp/t1_di_board.html && grep -q 'data-poll' /tmp/t1_di_board.html && grep -q 'id="board"' /tmp/t1_di_board.html \
  && ok "DI-27 the board polls its fragment every 30s" || ng "DI-27 board poll marker"
curl -s "$BASE/assets/js/admin.js" -o /tmp/t1_di_adminjs.txt
if grep -q 'htmx:beforeRequest' /tmp/t1_di_adminjs.txt && grep -q 'data-poll' /tmp/t1_di_adminjs.txt && grep -q 'document.hidden' /tmp/t1_di_adminjs.txt && grep -q 'activeElement' /tmp/t1_di_adminjs.txt; then
  ok "DI-27 the poll defers while hidden or while the operator is editing the board"
else ng "DI-27 poll defer conditions"; fi

echo "== DI-27B: the board's view tabs (whole-day counts since DV-8)"
curl -s -b $JA "$BASE/admin/orders" -o /tmp/t1_di_board_tabs.html
ALLN=$(grep -o 'data-board-row' /tmp/t1_di_board_tabs.html | wc -l)
PRTN=$(grep -o 'data-board-print-failed' /tmp/t1_di_board_tabs.html | wc -l)
INFL=$(grep -o 'data-board-inflight' /tmp/t1_di_board_tabs.html | wc -l)
TABALL=$(grep -o 'data-board-tab-button="all"[^<]*' /tmp/t1_di_board_tabs.html | grep -o '([0-9]*)' | tr -d '()')
TABPRT=$(grep -o 'data-board-tab-button="print"[^<]*' /tmp/t1_di_board_tabs.html | grep -o '([0-9]*)' | tr -d '()')
TABINF=$(grep -o 'data-board-tab-button="inflight"[^<]*' /tmp/t1_di_board_tabs.html | grep -o '([0-9]*)' | tr -d '()')
# DV-8: the tabs count the whole day, not the page. On one
# page they equal the rendered markers; past a page they are
# at least as large.
if [ -n "$TABALL" ] && [ -n "$TABPRT" ] && [ -n "$TABINF" ] \
   && { { [ "$ALLN" -lt 20 ] && [ "$TABALL" = "$ALLN" ] && [ "$TABPRT" = "$PRTN" ] && [ "$TABINF" = "$INFL" ]; } \
        || { [ "$ALLN" = "20" ] && [ "$TABALL" -ge "$ALLN" ] && [ "$TABPRT" -ge "$PRTN" ] && [ "$TABINF" -ge "$INFL" ]; }; }; then
  ok "DI-27B board tabs carry whole-day counts (all=$TABALL inflight=$TABINF print=$TABPRT; rendered rows $ALLN)"
else ng "DI-27B board tab counts (tab all=$TABALL rows=$ALLN tab inflight=$TABINF markers=$INFL tab print=$TABPRT markers=$PRTN)"; fi

echo "== DI-28..DI-32: batch 3a customer fixes (C-05, C-10, C-11, C-07)"
# A fresh table and phone for these checks: DI-25's
# deactivation rotated the setup table's token (RP-06), so
# the setup phone cannot rejoin with the old URL. The create
# flow flashes the new table's URL exactly once, on the
# tables page.
JB=/tmp/t1_di_b3a.txt
spost $JA "/admin/tables" "/admin/tables" --data-urlencode "label=T1B3A-$RUN" >/dev/null
curl -s -b $JA $BASE/admin/tables -o /tmp/t1_di_tables_b3a.html
TOKEN3=$(grep -o '/t/[A-Za-z0-9_-]*' /tmp/t1_di_tables_b3a.html | head -1 | cut -d/ -f3)
curl -s -c $JB -o /dev/null $BASE/t/$TOKEN3
curl -s -b $JB $BASE/menu -o /tmp/t1_di_menu_b3a.html
grep -q "T1 Ramen $RUN" /tmp/t1_di_menu_b3a.html \
  && ok "DI-28 setup: fresh phone bound to a fresh table" || ng "DI-28 setup bind"

# DI-28 (C-05): the toggle returns to the page the customer is
# on; anything that is not a page of this front (off-site, or
# the other front) falls back to this front's menu.
C=$(csrf /tmp/t1_di_menu_b3a.html)
LOC=$(curl -s -b $JB -c $JB -o /dev/null -D - -X POST $BASE/lang --data-urlencode "lang=en" --data-urlencode "next=/cart" --data-urlencode "$CTF=$C" | grep -i '^location:' | tr -d '\r' | awk '{print $2}')
[ "$LOC" = "/cart" ] && ok "DI-28 toggle returns to the current page" || ng "DI-28 toggle return (loc=$LOC)"
LOC=$(curl -s -b $JB -c $JB -o /dev/null -D - -X POST $BASE/lang --data-urlencode "lang=en" --data-urlencode "next=https://example.com" --data-urlencode "$CTF=$C" | grep -i '^location:' | tr -d '\r' | awk '{print $2}')
[ "$LOC" = "/menu" ] && ok "DI-28 off-site next falls back to the menu" || ng "DI-28 off-site fallback (loc=$LOC)"
LOC=$(curl -s -b $JB -c $JB -o /dev/null -D - -X POST $BASE/lang --data-urlencode "lang=en" --data-urlencode "next=/takeout/cart" --data-urlencode "$CTF=$C" | grep -i '^location:' | tr -d '\r' | awk '{print $2}')
[ "$LOC" = "/menu" ] && ok "DI-28 cross-front next falls back to the menu" || ng "DI-28 cross-front fallback (loc=$LOC)"
cpost $JB /lang /menu --data-urlencode "lang=ja" >/dev/null

# DI-29 (C-10): the orders and bill pages opt into the 30s
# refresh, and the served customer script carries the defer
# discipline (hidden, submitting, focus in a form, or any
# typing since the page loaded).
curl -s -b $JB $BASE/orders -o /tmp/t1_di_orders_b3a.html
grep -q 'data-page-refresh="30"' /tmp/t1_di_orders_b3a.html \
  && ok "DI-29 orders page opts into the 30s refresh" || ng "DI-29 orders refresh marker"
curl -s -b $JB $BASE/bill -o /tmp/t1_di_bill_b3a.html
grep -q 'data-page-refresh="30"' /tmp/t1_di_bill_b3a.html \
  && ok "DI-29 bill page opts into the 30s refresh" || ng "DI-29 bill refresh marker"
curl -s "$BASE/assets/js/app.js" -o /tmp/t1_di_appjs.txt
if grep -q 'data-page-refresh' /tmp/t1_di_appjs.txt && grep -q 'document.hidden' /tmp/t1_di_appjs.txt && grep -q 'data-submitting' /tmp/t1_di_appjs.txt && grep -q 'activeElement' /tmp/t1_di_appjs.txt && grep -q 'interacted' /tmp/t1_di_appjs.txt; then
  ok "DI-29 the refresh defers while hidden, submitting, focused, or after typing"
else ng "DI-29 refresh defer conditions"; fi

# DI-30 (C-11): the menu card search key carries both names,
# so search matches the English name in Japanese mode too.
grep -q "data-name=\"T1 Ramen $RUN T1 Ramen EN $RUN\"" /tmp/t1_di_menu_b3a.html \
  && ok "DI-30 menu search key carries JA and EN names" || ng "DI-30 search key names"

# DI-32 (C-07): an unbound phone's refusal page names the shop
# and offers exits instead of ending at the message.
# An unbound phone has no branch: the page names the default
# branch's shop (a read of branch 1; nothing is written there).
SHOP=$(db1 "SELECT shop_name FROM shop_profile WHERE branch_id = 1")
curl -s -c /tmp/t1_di_fresh.txt $BASE/menu -o /tmp/t1_di_refusal.html
# The takeout exit follows the default branch's takeout switch
# (first-release scope RS-03; branch 1 ships with it off).
B1_TAKEOUT=$(db1 "SELECT takeout_enabled FROM shop_profile WHERE branch_id = 1")
TK_EXIT=$(grep -c 'href="/takeout"' /tmp/t1_di_refusal.html)
if grep -q 'href="/"' /tmp/t1_di_refusal.html && grep -q "$SHOP" /tmp/t1_di_refusal.html \
   && { { [ "$B1_TAKEOUT" = "t" ] && [ "$TK_EXIT" -ge 1 ]; } || { [ "$B1_TAKEOUT" = "f" ] && [ "$TK_EXIT" = "0" ]; }; }; then
  ok "DI-32 refusal page names the shop and offers exits (takeout exit only while takeout is on: $B1_TAKEOUT)"
else ng "DI-32 refusal exits (shop=$SHOP)"; fi

echo "== SA-2-02 / SA-2-04: dine-in phone orders are taxed eat-in"
# A reduced-eligible curry (¥1,100) and a standard beer
# (¥660): eaten in, both are 10%. Prices never move.
ICUR=$(create_item $JA "$CAT" "T1 Curry $RUN" "T1 Curry EN $RUN" 1100 reduced kitchen)
IBEER=$(create_item $JA "$CAT" "T1 Beer $RUN" "T1 Beer EN $RUN" 660 standard counter)
JT=/tmp/t1_di_tax.txt
spost $JA "/admin/tables" "/admin/tables" --data-urlencode "label=T1TAX-$RUN" >/dev/null
curl -s -b $JA $BASE/admin/tables -o /tmp/t1_di_tables_tax.html
TOKENT=$(grep -o '/t/[A-Za-z0-9_-]*' /tmp/t1_di_tables_tax.html | head -1 | cut -d/ -f3)
rm -f $JT; curl -s -c $JT -o /dev/null $BASE/t/$TOKENT
curl -s -b $JT $BASE/item/$ICUR -o /tmp/t1_di_curry.html
grep -q '税込・標準税率10%' /tmp/t1_di_curry.html && grep -q '￥100' /tmp/t1_di_curry.html \
  && ok "SA-2-02 the dine-in item page shows the curry at 10% (tax ¥100)" \
  || ng "SA-2-02 dine-in item page tax note"
cpost $JT "/item/$ICUR/add" "/item/$ICUR" --data-urlencode "quantity=1" >/dev/null
cpost $JT "/item/$IBEER/add" "/item/$IBEER" --data-urlencode "quantity=1" >/dev/null
cpost $JT /order /cart >/dev/null
SIDT=$(db1 "SELECT ts.id FROM table_sessions ts JOIN dining_tables dt ON dt.id = ts.table_id WHERE dt.label = 'T1TAX-$RUN' ORDER BY ts.id DESC LIMIT 1")
OIDT=$(db1 "SELECT id FROM orders WHERE table_session_id = $SIDT ORDER BY id DESC LIMIT 1")
CUR=$(db1 "SELECT tax_rate || '/' || tax_kind || '/' || line_total_yen FROM order_items WHERE order_id = $OIDT AND item_id = $ICUR")
BEER=$(db1 "SELECT tax_rate || '/' || tax_kind || '/' || line_total_yen FROM order_items WHERE order_id = $OIDT AND item_id = $IBEER")
[ "$CUR" = "10/eat_in/1100" ] \
  && ok "SA-2-02 the curry line is snapshotted at 10%, eat_in, ¥1,100" || ng "SA-2-02 curry line ($CUR)"
[ "$BEER" = "10/eat_in/660" ] \
  && ok "SA-2-04 the standard beer is 10% eaten in" || ng "SA-2-04 beer line ($BEER)"
curl -s -b $JT $BASE/bill -o /tmp/t1_di_bill_tax.html
grep -q '10% 対象: ￥1,760（内消費税 ￥160）' /tmp/t1_di_bill_tax.html \
  && ! grep -q '8% 対象' /tmp/t1_di_bill_tax.html \
  && ok "SA-2-02 the bill has one 10% group of ¥1,760 with ¥160 tax and no 8% group" \
  || ng "SA-2-02 bill tax rows"


echo "== PB-01: table seats (form, list, floor tile; Part B)"
seats_of() { db1 "SELECT COALESCE(seats::text, 'NULL') FROM dining_tables WHERE label = '$1' ORDER BY id DESC LIMIT 1"; }
spost $JA "/admin/tables" "/admin/tables" --data-urlencode "label=DI-S1-$RUN" --data-urlencode "seats=4" >/dev/null
TS1=$(db1 "SELECT id FROM dining_tables WHERE label = 'DI-S1-$RUN' ORDER BY id DESC LIMIT 1")
# The list is paginated: read the page that holds the table.
SPAGE=$(( $(db1 "SELECT count(*) FROM dining_tables WHERE branch_id = (SELECT branch_id FROM dining_tables WHERE id = $TS1) AND (label, id) < (SELECT label, id FROM dining_tables WHERE id = $TS1)") / PERPAGE + 1 ))
curl -s -b $JA "$BASE/admin/tables?page=$SPAGE" -o /tmp/t1_di_seats_list.html
curl -s -b $JA $BASE/admin/billing -o /tmp/t1_di_seats_tiles.html
if [ "$(seats_of "DI-S1-$RUN")" = "4" ] && grep -q "4 seats" /tmp/t1_di_seats_list.html \
   && tr -d '\n' < /tmp/t1_di_seats_tiles.html | grep -q "DI-S1-$RUN[^<]*<[^>]*billing-tile-seats[^>]*>[^<]*4 seats"; then
  ok "PB-01 a table created with 4 seats stores them; the list and the floor tile read '4 seats'"
else ng "PB-01 create with seats (stored $(seats_of "DI-S1-$RUN"))"; fi
for V in 0 100 abc -2; do
  spost $JA "/admin/tables" "/admin/tables" --data-urlencode "label=DI-SX-$V-$RUN" --data-urlencode "seats=$V" >/dev/null
done
[ "$(db1 "SELECT count(*) FROM dining_tables WHERE label LIKE 'DI-SX-%-$RUN'")" = "0" ] \
  && ok "PB-01 seats 0, 100, abc and -2 are refused (no table created)" \
  || ng "PB-01 invalid seats ($(db1 "SELECT count(*) FROM dining_tables WHERE label LIKE 'DI-SX-%-$RUN'") created)"
spost $JA "/admin/tables" "/admin/tables" --data-urlencode "label=DI-S2-$RUN" --data-urlencode "seats=" >/dev/null
[ "$(seats_of "DI-S2-$RUN")" = "NULL" ] && ok "PB-01 seats are optional (blank stores none)" || ng "PB-01 blank seats ($(seats_of "DI-S2-$RUN"))"
rename_table() { # id [data args...] — posts the row's own form ticket
  local id=$1; shift
  local pg=$(( $(db1 "SELECT count(*) FROM dining_tables WHERE branch_id = (SELECT branch_id FROM dining_tables WHERE id = $id) AND (label, id) < (SELECT label, id FROM dining_tables WHERE id = $id)") / PERPAGE + 1 ))
  curl -s -b $JA "$BASE/admin/tables?page=$pg" -o /tmp/t1_di_rpage.html
  local C=$(csrf /tmp/t1_di_rpage.html)
  local T=$(tr -d '\n' < /tmp/t1_di_rpage.html | grep -o "action=\"/admin/tables/$id/rename\".*" | grep -o 'name="form_ticket" value="[^"]*"' | head -1 | sed 's/.*value="//;s/"$//')
  curl -s -b $JA -c $JA -o /dev/null -X POST "$BASE/admin/tables/$id/rename" "$@" \
    --data-urlencode "form_ticket=$T" --data-urlencode "$CTF=$C"
}
rename_table $TS1 --data-urlencode "label=DI-S1b-$RUN" --data-urlencode "seats=6" >/dev/null
S6=$(seats_of "DI-S1b-$RUN")
rename_table $TS1 --data-urlencode "label=DI-S1c-$RUN" >/dev/null
S6K=$(seats_of "DI-S1c-$RUN")
rename_table $TS1 --data-urlencode "label=DI-S1c-$RUN" --data-urlencode "seats=0" >/dev/null
S6R=$(seats_of "DI-S1c-$RUN")
rename_table $TS1 --data-urlencode "label=DI-S1c-$RUN" --data-urlencode "seats=" >/dev/null
[ "$S6" = "6" ] && [ "$S6K" = "6" ] && [ "$S6R" = "6" ] && [ "$(seats_of "DI-S1c-$RUN")" = "NULL" ] \
  && ok "PB-01 edit sets 6 seats; a rename without the field keeps them; 0 is refused; blank clears" \
  || ng "PB-01 edit seats (set $S6, kept $S6K, after 0: $S6R, cleared $(seats_of "DI-S1c-$RUN"))"
for T in $TS1 $(db1 "SELECT id FROM dining_tables WHERE label = 'DI-S2-$RUN'"); do
  spost $JA "/admin/tables/$T/active" "/admin/tables" --data-urlencode "active=0" >/dev/null
done

echo "== SA-6-03 / SA-6-04 / SA-6-07: the day rollover (DV-6)"
# Each session is made stale by moving its opening two days
# back; scripts/day_rollover.sh runs one pass now.
JR1=/tmp/t1_di_roll1.txt; JR2=/tmp/t1_di_roll2.txt; JR3=/tmp/t1_di_roll3.txt; rm -f $JR1 $JR2 $JR3
TOKR1=$(create_table $JA "DI-R1-$RUN"); TOKR2=$(create_table $JA "DI-R2-$RUN"); TOKR3=$(create_table $JA "DI-R3-$RUN")
live_sid() { db1 "SELECT ts.id FROM table_sessions ts JOIN dining_tables dt ON dt.id = ts.table_id WHERE dt.label = '$1' ORDER BY ts.id DESC LIMIT 1"; }
curl -s -c $JR1 -o /dev/null $BASE/t/$TOKR1
curl -s -c $JR2 -o /dev/null $BASE/t/$TOKR2
cpost $JR2 "/item/$IB/add" "/item/$IB" --data-urlencode "quantity=1" >/dev/null
cpost $JR2 /order /cart >/dev/null
curl -s -c $JR3 -o /dev/null $BASE/t/$TOKR3
cpost $JR3 "/item/$IB/add" "/item/$IB" --data-urlencode "quantity=1" >/dev/null
SR1=$(live_sid "DI-R1-$RUN"); SR2=$(live_sid "DI-R2-$RUN"); SR3=$(live_sid "DI-R3-$RUN")
db "UPDATE table_sessions SET opened_at = now() - interval '2 days' WHERE id IN ($SR1, $SR2, $SR3)" >/dev/null
"$ROOT/scripts/day_rollover.sh" >/tmp/t1_di_rollover.txt 2>&1
curl -s -c $JR1 -b $JR1 -o /dev/null $BASE/t/$TOKR1
SR1B=$(live_sid "DI-R1-$RUN")
if [ "$(db1 "SELECT status FROM table_sessions WHERE id = $SR1")" = "closed" ] && [ "$SR1B" != "$SR1" ] \
   && [ "$(db1 "SELECT status FROM table_sessions WHERE id = ${SR1B:-0}")" = "open" ]; then
  ok "SA-6-03 an empty session opened two days ago is closed; a new scan opens a fresh one"
else ng "SA-6-03 empty session ($SR1 -> $(db1 "SELECT status FROM table_sessions WHERE id = $SR1"), new $SR1B)"; fi
CODE=$(curl -s -b $JA -o /dev/null -w '%{http_code}' $BASE/admin/billing/$SR2)
[ "$(db1 "SELECT status FROM table_sessions WHERE id = $SR2")" = "open" ] && [ "$CODE" = "200" ] \
  && ok "SA-6-04 a session with an unpaid order from before the day start stays open and billable" \
  || ng "SA-6-04 session with orders ($(db1 "SELECT status FROM table_sessions WHERE id = $SR2"), billing $CODE)"
[ "$(db1 "SELECT status FROM table_sessions WHERE id = $SR3")" = "open" ] \
   && [ "$(db1 "SELECT count(*) FROM cart_lines WHERE table_session_id = $SR3")" = "1" ] \
  && ok "SA-6-07 an old empty session with a cart line touched today stays open, its cart intact" \
  || ng "SA-6-07 active session ($(db1 "SELECT status FROM table_sessions WHERE id = $SR3"))"

echo "== UX Wave 1 Batch B: frozen banner, review sheet, shared cart, hand-off (UW1-01..05, 07, 09..12, 14, 15)"
JU1=/tmp/t1_di_uw_a.txt; JU2=/tmp/t1_di_uw_b.txt; JU3=/tmp/t1_di_uw_c.txt; rm -f $JU1 $JU2 $JU3
TOKU=$(create_table $JA "DI-UW-$RUN")
curl -s -c $JU1 -o /dev/null $BASE/t/$TOKU
curl -s -c $JU2 -b $JU2 -o /dev/null $BASE/t/$TOKU
SU=$(live_sid "DI-UW-$RUN")
cpost $JU1 /lang /menu --data-urlencode "lang=en" >/dev/null
sig_of() { grep -o 'data-cart-summary data-cart-signature="[^"]*"' "$1" | sed 's/.*signature="//; s/"$//'; }
uw_orders() { db1 "SELECT count(*) FROM orders WHERE table_session_id = $SU"; }

curl -s -b $JU1 $BASE/cart/summary -o /tmp/t1_di_uw11a.html
SIG0=$(sig_of /tmp/t1_di_uw11a.html)
curl -s -b $JU1 $BASE/cart/summary -o /tmp/t1_di_uw11b.html
rm -f /tmp/t1_di_uw11c.html
UW11C=$(curl -s -o /tmp/t1_di_uw11c.html -w '%{http_code}' $BASE/cart/summary)
if [ "$SIG0" = "0.0.0.0.0" ] && [ "$(sig_of /tmp/t1_di_uw11b.html)" = "$SIG0" ] \
   && grep -q 'id="cart-bar" data-cart-signature="0.0.0.0.0"' /tmp/t1_di_uw11a.html \
   && [ "$(db1 "SELECT count(*) FROM cart_lines WHERE table_session_id = $SU")" = "0" ] \
   && [ "$UW11C" = "286" ] && [ ! -s /tmp/t1_di_uw11c.html ]; then
  ok "UW1-11 /cart/summary returns the bar and signature, writes nothing, and tells a phone without a table to stop asking"
else ng "UW1-11 cart summary (sig '$SIG0')"; fi

cpost $JU2 "/item/$IB/add" "/item/$IB" --data-urlencode "quantity=1" >/dev/null
curl -s -b $JU1 $BASE/cart/summary -o /tmp/t1_di_uw12.html
SIG1=$(sig_of /tmp/t1_di_uw12.html)
LINEU=$(db1 "SELECT id FROM cart_lines WHERE table_session_id = $SU ORDER BY id DESC LIMIT 1")
if [ -n "$SIG1" ] && [ "$SIG1" != "$SIG0" ] && echo "$SIG1" | grep -q "^1\.1\.$LINEU\." \
   && grep -q '<span class="cart-badge">1</span>' /tmp/t1_di_uw12.html; then
  ok "UW1-12 phone B's add changes phone A's next summary (signature $SIG1, bar count 1)"
else ng "UW1-12 summary after another phone's add ('$SIG0' -> '$SIG1')"; fi
# This phone's own change answers with the new signature on the bar (no self-toast).
curl -s -b $JU1 "$BASE/item/$IB" -o /tmp/t1_di_uw13p.html
curl -s -b $JU1 -H 'HX-Request: true' -X POST "$BASE/item/$IB/add" --data-urlencode "quantity=2" \
  --data-urlencode "$CTF=$(csrf /tmp/t1_di_uw13p.html)" -o /tmp/t1_di_uw13.html
curl -s -b $JU1 $BASE/cart/summary -o /tmp/t1_di_uw13s.html
SIG2=$(sig_of /tmp/t1_di_uw13s.html)
grep -q "id=\"cart-bar\" data-cart-signature=\"$SIG2\"" /tmp/t1_di_uw13.html \
  && ok "UW1-13 (server half) an add answers with the cart's new signature, so the phone's own change is not news to it" \
  || ng "UW1-13 own-add answer carries the signature ($SIG2)"

curl -s -b $JU1 $BASE/cart | tr -d '\n' > /tmp/t1_di_uw07en.html
curl -s -b $JU2 $BASE/cart | tr -d '\n' > /tmp/t1_di_uw07ja.html
if grep -q '<dialog class="review-sheet" data-review-sheet' /tmp/t1_di_uw07en.html \
   && grep -q '>Send 3 items to the kitchen?</h2>' /tmp/t1_di_uw07en.html \
   && grep -q "<span class=\"review-line-name\">T1 Gyoza EN $RUN ×3</span><span class=\"review-line-total\">[^<]*900</span>" /tmp/t1_di_uw07en.html \
   && grep -q 'class="review-total"><span>Total</span><span><strong>[^<]*900</strong>' /tmp/t1_di_uw07en.html \
   && grep -q "name=\"cart_signature\" value=\"$SIG2\"" /tmp/t1_di_uw07en.html \
   && grep -q '>Back to cart</button>' /tmp/t1_di_uw07en.html && grep -q '>Send order</button>' /tmp/t1_di_uw07en.html \
   && grep -q '>3点を注文しますか？</h2>' /tmp/t1_di_uw07ja.html \
   && grep -q '<form method="post" action="/order" data-review-open>' /tmp/t1_di_uw07en.html; then
  ok "UW1-07 the cart holds the review sheet: 'Send 3 items to the kitchen?' (JA 3点を注文しますか？), the lines, the total and the signature"
else ng "UW1-07 review sheet markup"; fi

cpost $JU1 /order /cart --data-urlencode "cart_signature=$SIG1" >/dev/null
tr -d '\n' < /tmp/t1_di_cresp.html > /tmp/t1_di_uw10.html
if [ "$(uw_orders)" = "0" ] && [ "$(db1 "SELECT sum(quantity) FROM cart_lines WHERE table_session_id = $SU")" = "3" ] \
   && grep -q 'Your table changed the cart. Please check it and send again.' /tmp/t1_di_uw10.html \
   && grep -q '<dialog class="review-sheet"' /tmp/t1_di_uw10.html; then
  ok "UW1-10 a stale signature places nothing; the cart re-renders with the changed-cart message"
else ng "UW1-10 stale signature (orders $(uw_orders))"; fi

curl -s -b $JU1 $BASE/cart -o /tmp/t1_di_uw09p.html
C=$(csrf /tmp/t1_di_uw09p.html)
for i in 1 2; do
  curl -s -b $JU1 -o /dev/null -X POST $BASE/order --data-urlencode "cart_signature=$SIG2" --data-urlencode "$CTF=$C" $(order_confirm /order /tmp/t1_di_uw09p.html) &
done
wait
[ "$(uw_orders)" = "1" ] && [ "$(db1 "SELECT count(*) FROM cart_lines WHERE table_session_id = $SU")" = "0" ] \
  && ok "UW1-09 Send order places one order; a double tap still makes one (C07-A1)" \
  || ng "UW1-09 send order (orders $(uw_orders))"

cpost $JU1 /bill/request /bill >/dev/null
curl -s -b $JU1 $BASE/menu | tr -d '\n' > /tmp/t1_di_uw01.html
if grep -q '<section class="frozen-banner" role="status">  <p class="frozen-banner-title">You&#39;ve asked for the bill</p>  <p class="frozen-banner-guidance">Please ask staff if you&#39;d like to add more.</p>  <a class="frozen-banner-link" href="/bill">View bill</a>' /tmp/t1_di_uw01.html \
   && ! grep -q 'class="card-add-form"' /tmp/t1_di_uw01.html && ! grep -q 'data-cart-watch' /tmp/t1_di_uw01.html; then
  ok "UW1-01 a guest's bill request: the menu shows 'You've asked for the bill', the guidance and View bill; no add control, no cart refresh"
else ng "UW1-01 guest-frozen menu banner"; fi
curl -s -b $JU1 $BASE/item/$IB | tr -d '\n' > /tmp/t1_di_uw03.html
cpost $JU1 "/item/$IB/add" "/item/$IB" --data-urlencode "quantity=1" >/dev/null
if grep -q 'class="frozen-banner"' /tmp/t1_di_uw03.html && ! grep -q "action=\"/item/$IB/add\"" /tmp/t1_di_uw03.html \
   && ! grep -q 'name="quantity"' /tmp/t1_di_uw03.html \
   && [ "$(db1 "SELECT count(*) FROM cart_lines WHERE table_session_id = $SU")" = "0" ]; then
  ok "UW1-03 frozen: the item page shows the banner and no add form; a crafted add is still refused"
else ng "UW1-03 frozen item page"; fi
curl -s -b $JU1 $BASE/cart | tr -d '\n' > /tmp/t1_di_uw04.html
if grep -q '<p class="frozen-banner-title">You&#39;ve asked for the bill</p>' /tmp/t1_di_uw04.html \
   && ! grep -q 'class="form-notice"' /tmp/t1_di_uw04.html && ! grep -q 'data-review-sheet' /tmp/t1_di_uw04.html; then
  ok "UW1-04 frozen: the cart shows the same banner in place of the plain notice"
else ng "UW1-04 frozen cart banner"; fi
curl -s -b $JU1 $BASE/cart/summary -o /tmp/t1_di_uw01s.html
grep -q 'data-cart-summary data-cart-signature="[^"]*" data-frozen' /tmp/t1_di_uw01s.html \
  && ok "UW1-12 (stop) a frozen session's summary says so, and the phone stops asking" \
  || ng "UW1-12 frozen summary marker"

cpost $JU1 /bill/pay-at-register /bill >/dev/null
curl -s -b $JU1 $BASE/bill | tr -d '\n' > /tmp/t1_di_uw14.html
cpost $JU1 /lang /menu --data-urlencode "lang=ja" >/dev/null
curl -s -b $JU1 $BASE/bill | tr -d '\n' > /tmp/t1_di_uw15ja.html
if grep -q '<p class="handoff-lead" id="handoff-lead">Show this screen to the cashier</p>' /tmp/t1_di_uw14.html \
   && grep -q "<p class=\"handoff-table\">Table DI-UW-$RUN</p>" /tmp/t1_di_uw14.html \
   && grep -q '<p class="handoff-amount-label">Amount to pay</p>  <p class="handoff-amount">[^<]*900</p>' /tmp/t1_di_uw14.html \
   && grep -q '<p class="handoff-note">Our staff will settle your bill at the register.</p>' /tmp/t1_di_uw14.html \
   && grep -q '<p class="handoff-lead" id="handoff-lead">この画面をレジでお見せください</p>' /tmp/t1_di_uw15ja.html; then
  ok "UW1-14 after Pay at the register the hand-off card shows the lead, the table label and the remaining ¥900"
else ng "UW1-14 hand-off card"; fi
if ! grep -qi 'by phone' /tmp/t1_di_uw14.html && ! grep -q 'スマホでのお支払い' /tmp/t1_di_uw15ja.html \
   && grep -q 'スタッフがレジでお会計を承ります。</p>' /tmp/t1_di_uw15ja.html; then
  ok "UW1-15 nothing on the bill page offers paying by phone (EN and JA)"
else ng "UW1-15 phone-payment wording"; fi

TOKV=$(create_table $JA "DI-UV-$RUN")
curl -s -c $JU3 -o /dev/null $BASE/t/$TOKV
cpost $JU3 "/item/$IB/add" "/item/$IB" --data-urlencode "quantity=1" >/dev/null
cpost $JU3 /order /cart >/dev/null
SV=$(live_sid "DI-UV-$RUN")
spost $JA "/admin/billing/$SV/start" "/admin/billing/$SV" >/dev/null
curl -s -b $JU3 $BASE/menu | tr -d '\n' > /tmp/t1_di_uw02.html
if grep -q '<p class="frozen-banner-title">お会計の準備を進めています</p>' /tmp/t1_di_uw02.html \
   && grep -q '<p class="frozen-banner-guidance">追加のご注文はスタッフにお声がけください。</p>' /tmp/t1_di_uw02.html; then
  ok "UW1-02 a staff-started bill reads 'Your bill is being prepared' (お会計の準備を進めています)"
else ng "UW1-02 staff-started banner"; fi
spost $JA "/admin/billing/$SV/pay" "/admin/billing/$SV" --data-urlencode "method=cash" --data-urlencode "tendered_yen=300" >/dev/null
curl -s -b $JU3 $BASE/menu | tr -d '\n' > /tmp/t1_di_uw05.html
CODE=$(cpost $JU3 "/item/$IB/add" "/item/$IB" --data-urlencode "quantity=1")
if [ "$(db1 "SELECT status FROM table_sessions WHERE id = $SV")" = "closed" ] \
   && grep -q '<p class="frozen-banner-title">お会計が完了しました</p>' /tmp/t1_di_uw05.html \
   && grep -q '<p class="frozen-banner-guidance">ありがとうございました。追加のご注文は、スタッフに新しいQRコードをお申し付けください。</p>' /tmp/t1_di_uw05.html \
   && ! grep -q 'class="card-add-form"' /tmp/t1_di_uw05.html \
   && [ "$CODE" = "303" ] && [ "$(kr_loc_of "$JU3" "/item/$IB/add" --data-urlencode "quantity=1")" = "303 /visit-ended" ] \
   && [ "$(db1 "SELECT count(*) FROM cart_lines WHERE table_session_id = $SV")" = "0" ]; then
  ok "UW1-05 a closed session's menu shows the closed text; an add post is refused with the visit-ended page (KR-1)"
else ng "UW1-05 closed session (status $(db1 "SELECT status FROM table_sessions WHERE id = $SV"))"; fi
echo "== KR-1 table access (WORKBOOK_TABLE_ACCESS TA-01..TA-08, TA-10)"
KT="DI-KR-$RUN"; KTOK=$(create_table $JA "$KT")
# An option-free item of its own (IA carries the setup's option group).
KI=$(create_item $JA "$CAT" "T1 KR Tea $RUN" "T1 KR Tea EN $RUN" 200 10 kitchen)
KTID=$(db1 "SELECT id FROM dining_tables WHERE label = '$KT'")
KP1=/tmp/t1_di_kp1.txt; KP2=/tmp/t1_di_kp2.txt; KP3=/tmp/t1_di_kp3.txt; KP4=/tmp/t1_di_kp4.txt; KP5=/tmp/t1_di_kp5.txt
rm -f $KP1 $KP2 $KP3 $KP4 $KP5
k_events() { db1 "SELECT count(*) FROM table_access_events WHERE table_id = $KTID"; }
k_sessions() { db1 "SELECT count(*) FROM table_sessions WHERE table_id = $KTID"; }
k_tile() { # tiles-page file -> the KR table's tile text, tags as |
  python3 - "$KT" "$1" <<'PYEOF'
import re, sys
label, path = sys.argv[1], sys.argv[2]
html = open(path).read()
for m in re.finditer(r'<(a|div) class="billing-tile[^"]*"[^>]*>(.*?)</\1>', html, re.S):
    if label in m.group(2):
        print(re.sub(r'<[^>]+>', '|', m.group(2)))
        break
PYEOF
}
S1=$(kr_scan $KP1 "$KTOK"); S2=$(kr_scan $KP2 "$KTOK")
KSID=$(db1 "SELECT id FROM table_sessions WHERE table_id = $KTID AND status <> 'closed' ORDER BY id DESC LIMIT 1")
# TA-02 setup: the visit opened 20 minutes ago, so the third phone joins late.
db "UPDATE table_sessions SET opened_at = now() - interval '20 minutes' WHERE id = $KSID" >/dev/null
S3=$(kr_scan $KP3 "$KTOK")
PH=$(db1 "SELECT string_agg(phone_no::text, ',' ORDER BY phone_no) FROM table_session_phones WHERE table_session_id = $KSID")
cpost $KP1 "/item/$KI/add" "/item/$KI" --data-urlencode "quantity=1" >/dev/null
curl -s -b $KP2 $BASE/cart -o /tmp/t1_di_kcart2.html
if [ "$S1" = "303 /menu" ] && [ "$S2" = "303 /menu" ] && [ "$S3" = "303 /menu" ] && [ "$PH" = "1,2,3" ] \
   && [ "$(k_sessions)" = "1" ] && grep -q "T1 KR Tea $RUN" /tmp/t1_di_kcart2.html; then
  ok "TA-01 three phones join one visit as Phone 1, 2, 3 with no staff step and share one cart"
else ng "TA-01 join (scans $S1/$S2/$S3 phones $PH sessions $(k_sessions))"; fi
kr_scan $KP1 "$KTOK" >/dev/null
[ "$(db1 "SELECT count(*) FROM table_session_phones WHERE table_session_id = $KSID")" = "3" ] \
  && ok "TA-01 a rescan keeps Phone 1 (no new phone row)" || ng "TA-01 rescan added a phone row"

cpost $KP3 "/item/$IB/add" "/item/$IB" --data-urlencode "quantity=1" >/dev/null
cpost $KP3 /order /cart >/dev/null
KO3=$(db1 "SELECT id FROM orders WHERE table_session_id = $KSID ORDER BY id DESC LIMIT 1")
KO3PH=$(db1 "SELECT p.phone_no FROM orders o JOIN table_session_phones p ON p.id = o.phone_id WHERE o.id = $KO3")
curl -s -b $JA "$BASE/admin/billing?view=tiles" > /tmp/t1_di_ktiles.html
TILE=$(k_tile /tmp/t1_di_ktiles.html)
if [ "$KO3PH" = "3" ] && echo "$TILE" | grep -q "3 phones" && echo "$TILE" | grep -q "New phone · "; then
  ok "TA-02 a phone joining 20 minutes in orders normally; the tile shows '3 phones' and 'New phone · time'"
else ng "TA-02 late join (order phone $KO3PH tile: $TILE)"; fi

curl -s -b $JA "$BASE/admin/orders" | tr -d '\n' > /tmp/t1_di_kboard.html
curl -s -b $JA "$BASE/admin/billing/$KSID" | tr -d '\n' > /tmp/t1_di_kbill.html
curl -s -b $KP3 "$BASE/orders" | tr -d '\n' > /tmp/t1_di_korders.html
if grep -q "<span class=\"rail-id\">#$KO3</span> <strong class=\"rail-place\">$KT</strong> <span class=\"rail-who\">Phone 3</span>" /tmp/t1_di_kboard.html \
   && grep -q "#$KO3 · Phone 3 · T1 Gyoza $RUN" /tmp/t1_di_kbill.html \
   && grep -q '<span class="order-who">スマホ 3</span>' /tmp/t1_di_korders.html; then
  ok "TA-08 the round shows 'Phone 3' on the board, S-12 and the guests' orders page (スマホ 3)"
else ng "TA-08 round labels"; fi
grep -q 'id="bill-phones"' /tmp/t1_di_kbill.html && grep -q "phones/2/remove" /tmp/t1_di_kbill.html \
  && ok "TA-07 S-12 lists the visit's phones with a remove tool each" || ng "TA-07 S-12 Phones panel missing"

E0=$(k_events)
spost $JA "/admin/table-sessions/$KSID/phones/2/remove" "/admin/billing/$KSID" >/dev/null
R2=$(kr_loc_of $KP2 "/item/$KI/add" --data-urlencode "quantity=1")
L0=$(db1 "SELECT coalesce(sum(quantity), 0) FROM cart_lines WHERE table_session_id = $KSID")
cpost $KP1 "/item/$KI/add" "/item/$KI" --data-urlencode "quantity=1" >/dev/null
L1=$(db1 "SELECT coalesce(sum(quantity), 0) FROM cart_lines WHERE table_session_id = $KSID")
RS2=$(kr_scan $KP2 "$KTOK")
AUD=$(db1 "SELECT count(*) FROM staff_audit_logs WHERE action = 'table.phone_remove' AND target_id = $KSID AND detail = '2'")
if [ "$R2" = "303 /visit-ended" ] && [ "$L1" = "$((L0 + 1))" ] && [ "$RS2" = "303 /visit-ended" ] && [ "$AUD" = "1" ] \
   && [ "$(k_events)" = "$((E0 + 2))" ]; then
  ok "TA-07 removed Phone 2: its add and its rescan get C-04c (two events), Phone 1 carries on, the removal is audited"
else ng "TA-07 remove (p2 add $R2 rescan $RS2 lines $L0->$L1 audit $AUD events $E0->$(k_events))"; fi
curl -s -b $KP2 $BASE/visit-ended | tr -d '\n' > /tmp/t1_di_kended.html
grep -q '<h1>このテーブルでのご利用は終了しました。ありがとうございました。</h1>' /tmp/t1_di_kended.html \
  && grep -q '追加のご注文は、スタッフに新しいQRコードをお申し付けください。' /tmp/t1_di_kended.html \
  && grep -q 'href="/"' /tmp/t1_di_kended.html \
  && { { [ "$(db1 "SELECT takeout_enabled FROM shop_profile WHERE branch_id = 1")" = "f" ] && ! grep -q 'href="/takeout"' /tmp/t1_di_kended.html; } \
       || { [ "$(db1 "SELECT takeout_enabled FROM shop_profile WHERE branch_id = 1")" = "t" ] && grep -q 'href="/takeout"' /tmp/t1_di_kended.html; }; } \
  && ok "TA-07 C-04c reads 'このテーブルでのご利用は終了しました' with the top exit (and takeout only while takeout is on)" || ng "TA-07 C-04c page"

spost $JA "/admin/table-sessions/$KSID/phones/reset" "/admin/billing/$KSID" >/dev/null
cpost $KP1 "/item/$KI/add" "/item/$KI" --data-urlencode "quantity=1" >/dev/null
RESET_REFUSED=$(grep -c "テーブル情報が確認できません" /tmp/t1_di_cresp.html)
RS1=$(kr_scan $KP1 "$KTOK")
P1NEW=$(db1 "SELECT max(phone_no) FROM table_session_phones WHERE table_session_id = $KSID AND removed_at IS NULL")
cpost $KP1 "/item/$KI/add" "/item/$KI" --data-urlencode "quantity=1" >/dev/null
L2=$(db1 "SELECT coalesce(sum(quantity), 0) FROM cart_lines WHERE table_session_id = $KSID")
if [ "$RESET_REFUSED" -ge 1 ] && [ "$RS1" = "303 /menu" ] && [ "$P1NEW" = "4" ] && [ "$L2" = "$((L1 + 1))" ] \
   && [ "$(db1 "SELECT count(*) FROM staff_audit_logs WHERE action = 'table.phone_reset' AND target_id = $KSID")" = "1" ]; then
  ok "TA-07 Reset phones: every phone must scan again; the rescanned phone joins as Phone 4 and keeps the shared cart"
else ng "TA-07 reset (refused $RESET_REFUSED rescan $RS1 phone $P1NEW lines $L1->$L2)"; fi

# TA-03: the bill is paid; every changing action of a phone of that visit is refused.
cpost $KP1 /order /cart >/dev/null
spost $JA "/admin/billing/$KSID/start" "/admin/billing/$KSID" >/dev/null
spost $JA "/admin/billing/$KSID/pay" "/admin/billing/$KSID" --data-urlencode "method=cash" --data-urlencode "tendered_yen=100000" >/dev/null
KST=$(db1 "SELECT status FROM table_sessions WHERE id = $KSID")
sleep 2
JOBS0=$(db1 "SELECT count(*) FROM print_jobs WHERE branch_id = $SUITE_BID")
ORD0=$(db1 "SELECT count(*) FROM orders WHERE table_session_id = $KSID")
E1=$(k_events)
A1=$(kr_loc_of $KP1 "/item/$KI/add" --data-urlencode "quantity=1")
A2=$(kr_loc_of $KP1 /order)
A3=$(kr_loc_of $KP1 "/orders/$KO3/reorder")
A4=$(kr_loc_of $KP1 /call-staff --data-urlencode "reason=water")
A5=$(kr_loc_of $KP1 /bill/request)
if [ "$KST" = "closed" ] && [ "$A1 $A2 $A3 $A4 $A5" = "303 /visit-ended 303 /visit-ended 303 /visit-ended 303 /visit-ended 303 /visit-ended" ] \
   && [ "$(db1 "SELECT count(*) FROM print_jobs WHERE branch_id = $SUITE_BID")" = "$JOBS0" ] \
   && [ "$(db1 "SELECT count(*) FROM orders WHERE table_session_id = $KSID")" = "$ORD0" ] \
   && [ "$(k_events)" = "$((E1 + 5))" ]; then
  ok "TA-03 after payment: add, place, reorder, call staff and request bill all answer C-04c; nothing prints; five events"
else ng "TA-03 paid visit ($KST: $A1|$A2|$A3|$A4|$A5 events $E1->$(k_events))"; fi

# TA-04: the paid phone reopens the link while the next party is ordering.
# The phone staff removed from that visit (KP2) stays out even at the free table.
SC0=$(k_sessions); E2=$(k_events)
F1=$(kr_scan $KP2 "$KTOK")
FREE_OK=$([ "$F1" = "303 /visit-ended" ] && [ "$(k_sessions)" = "$SC0" ] && echo y)
N1=$(kr_scan $KP4 "$KTOK")
KSID2=$(db1 "SELECT id FROM table_sessions WHERE table_id = $KTID AND status <> 'closed' ORDER BY id DESC LIMIT 1")
cpost $KP4 "/item/$IB/add" "/item/$IB" --data-urlencode "quantity=2" >/dev/null
F2=$(kr_scan $KP1 "$KTOK")
J2=$(db1 "SELECT count(*) FROM table_session_phones WHERE table_session_id = $KSID2")
Q2=$(db1 "SELECT coalesce(sum(quantity), 0) FROM cart_lines WHERE table_session_id = $KSID2")
if [ "$N1" = "303 /menu" ] && [ -n "$KSID2" ] && [ "$KSID2" != "$KSID" ] \
   && [ "$F2" = "303 /visit-ended" ] && [ "$J2" = "1" ] && [ "$Q2" = "2" ] && [ "$(k_events)" = "$((E2 + 2))" ]; then
  ok "TA-04 during the next party's visit the paid phone gets C-04c: not joined, their cart untouched, one event"
else ng "TA-04 reopen (next $N1 sid $KSID2 reopen $F2 phones $J2 cart $Q2)"; fi
[ "$FREE_OK" = "y" ] && ok "TA-16 a phone staff removed stays out for the day, also at the free table after the bill" || ng "TA-16 removed phone at the free table ($F1)"

# TA-06 (the documented residual risk): a fresh browser context joins the current visit.
N5=$(kr_scan $KP5 "$KTOK")
[ "$N5" = "303 /menu" ] && [ "$(db1 "SELECT max(phone_no) FROM table_session_phones WHERE table_session_id = $KSID2")" = "2" ] \
  && ok "TA-06 a fresh context (no cookies) joins the next party's visit as Phone 2 (the stated residual risk)" || ng "TA-06 fresh context ($N5)"

# TA-05: a visit that ended on an earlier business date does not block.
cpost $KP4 /order /cart >/dev/null
spost $JA "/admin/billing/$KSID2/start" "/admin/billing/$KSID2" >/dev/null
spost $JA "/admin/billing/$KSID2/pay" "/admin/billing/$KSID2" --data-urlencode "method=cash" --data-urlencode "tendered_yen=100000" >/dev/null
db "UPDATE table_sessions SET opened_at = opened_at - interval '1 day', closed_at = closed_at - interval '1 day' WHERE id = $KSID2" >/dev/null
Y1=$(kr_scan $KP4 "$KTOK")
KSID3=$(db1 "SELECT id FROM table_sessions WHERE table_id = $KTID AND status <> 'closed' ORDER BY id DESC LIMIT 1")
if [ "$Y1" = "303 /menu" ] && [ -n "$KSID3" ] && [ "$KSID3" != "$KSID2" ]; then
  ok "TA-05 a phone whose visit ended on an earlier business date opens a new visit normally"
else ng "TA-05 next business date ($Y1 sid $KSID3)"; fi

# TA-11: opened before the day start, paid after it. The visit is billed on
# today's business date, so its phone stays out of the next party's visit.
KP6=/tmp/t1_di_kp6.txt; KP7=/tmp/t1_di_kp7.txt; KP8=/tmp/t1_di_kp8.txt; rm -f $KP6 $KP7 $KP8
ktable() { db1 "SELECT id FROM dining_tables WHERE label = '$1'"; }
klive() { db1 "SELECT id FROM table_sessions WHERE table_id = $1 AND status <> 'closed' ORDER BY id DESC LIMIT 1"; }
KTOK11=$(create_table $JA "DI-KX-$RUN"); KT11=$(ktable "DI-KX-$RUN")
kr_scan $KP6 "$KTOK11" >/dev/null; KS11=$(klive $KT11)
cpost $KP6 "/item/$IB/add" "/item/$IB" --data-urlencode "quantity=1" >/dev/null
cpost $KP6 /order /cart >/dev/null
db "UPDATE table_sessions SET opened_at = opened_at - interval '1 day' WHERE id = $KS11" >/dev/null
spost $JA "/admin/billing/$KS11/start" "/admin/billing/$KS11" >/dev/null
spost $JA "/admin/billing/$KS11/pay" "/admin/billing/$KS11" --data-urlencode "method=cash" --data-urlencode "tendered_yen=100000" >/dev/null
ST11=$(db1 "SELECT status FROM table_sessions WHERE id = $KS11")
kr_scan $KP7 "$KTOK11" >/dev/null; NEXT11=$(klive $KT11)
X2=$(kr_scan $KP6 "$KTOK11")
J11=$(db1 "SELECT count(*) FROM table_session_phones WHERE table_session_id = ${NEXT11:-0}")
if [ "$ST11" = "closed" ] && [ -n "$NEXT11" ] && [ "$X2" = "303 /visit-ended" ] && [ "$J11" = "1" ]; then
  ok "TA-11 a phone of a visit opened before the day start and paid after it stays out of the next party's visit today"
else ng "TA-11 across the day start (bill $ST11, next $NEXT11, reopen $X2 phones $J11)"; fi

# TA-12: an empty visit the rollover closed blocks nothing.
KTOK12=$(create_table $JA "DI-KY-$RUN"); KT12=$(ktable "DI-KY-$RUN")
kr_scan $KP8 "$KTOK12" >/dev/null; KS12=$(klive $KT12)
db "UPDATE table_sessions SET opened_at = opened_at - interval '1 day', status = 'closed', closed_at = now() WHERE id = $KS12" >/dev/null
X3=$(kr_scan $KP8 "$KTOK12"); KS12B=$(klive $KT12)
[ "$X3" = "303 /menu" ] && [ -n "$KS12B" ] && [ "$KS12B" != "$KS12" ] \
  && ok "TA-12 an empty visit closed by the day rollover blocks nothing on the new date" || ng "TA-12 empty visit ($X3, sid $KS12B)"
# TA-13..15: returning guests, the same day after payment.
RA=/tmp/t1_di_kra.txt; RB=/tmp/t1_di_krb.txt; RC=/tmp/t1_di_krc.txt; RD=/tmp/t1_di_krd.txt; RE=/tmp/t1_di_kre.txt; rm -f $RA $RB $RC $RD $RE
kpay() { spost $JA "/admin/billing/$1/start" "/admin/billing/$1" >/dev/null
  spost $JA "/admin/billing/$1/pay" "/admin/billing/$1" --data-urlencode "method=cash" --data-urlencode "tendered_yen=100000" >/dev/null; }
kround() { cpost $1 "/item/$IB/add" "/item/$IB" --data-urlencode "quantity=1" >/dev/null; cpost $1 /order /cart >/dev/null; }
kmoney() { db1 "SELECT (SELECT string_agg(o::text, ';' ORDER BY id) FROM orders o WHERE table_session_id = $1) || (SELECT string_agg(p::text, ';' ORDER BY id) FROM payments p WHERE table_session_id = $1)"; }
KTOK13=$(create_table $JA "DI-KQ-$RUN"); KT13=$(ktable "DI-KQ-$RUN")
kr_scan $RA "$KTOK13" >/dev/null; kr_scan $RB "$KTOK13" >/dev/null; kr_scan $RE "$KTOK13" >/dev/null; V1=$(klive $KT13)
kround $RA; kpay $V1; M1=$(kmoney $V1)
O1=$(kr_loc_of $RA "/item/$IB/add" --data-urlencode "quantity=1")
G1=$(kr_scan $RA "$KTOK13"); V2=$(klive $KT13); kround $RA
N2=$(db1 "SELECT count(*) FROM orders WHERE table_session_id = ${V2:-0}")
if [ "$O1" = "303 /visit-ended" ] && [ "$G1" = "303 /menu" ] && [ -n "$V2" ] && [ "$V2" != "$V1" ] && [ "$N2" = "1" ] && [ -n "$M1" ] && [ "$(kmoney $V1)" = "$M1" ]; then
  ok "TA-13 after paying, the old page stays refused; scanning again the same day opens a new visit and orders on it; the paid bill is untouched"
else ng "TA-13 return (old page $O1, scan $G1, visits $V1/$V2, orders $N2)"; fi
G2=$(kr_scan $RB "$KTOK13"); G2B=$(kr_scan $RB "$KTOK13")
J13=$(db1 "SELECT count(*) || '/' || count(returned_from) FROM table_session_phones WHERE table_session_id = ${V2:-0}")
kpay $V2; kr_scan $RA "$KTOK13" >/dev/null; V3=$(klive $KT13); kround $RA
G3=$(kr_scan $RB "$KTOK13"); G4=$(kr_scan $RE "$KTOK13")
[ "$G2 $G2B $G3 $G4" = "303 /menu 303 /menu 303 /menu 303 /menu" ] && [ "$J13" = "2/2" ] && [ -n "$V3" ] && [ "$V3" != "$V2" ] \
  && ok "TA-14 the party's other paid phone joins the visit its own party started again (a rescan adds no second row), also after a second bill and for a phone that sat that one out" \
  || ng "TA-14 same party ($G2 / $G2B / $G3 / $G4, phones $J13, visits $V2/$V3)"
kpay $V3

# TA-15: a returning phone alone, nothing ordered. In use or recent, it is a visit
# like any other; unused for 15 minutes, it makes way for the next party.
kr_scan $RA "$KTOK13" >/dev/null; V4=$(klive $KT13)
age20() { db "UPDATE table_sessions SET opened_at = opened_at - interval '20 minutes' WHERE id = $1" >/dev/null; db "UPDATE table_session_phones SET joined_at = joined_at - interval '20 minutes' WHERE table_session_id = $1" >/dev/null; }
cpost $RA "/item/$IB/add" "/item/$IB" --data-urlencode "quantity=1" >/dev/null; age20 $V4
rm -f $RC; kr_scan $RC "$KTOK13" >/dev/null; V4B=$(klive $KT13)
kround $RA; kpay $V4
kr_scan $RA "$KTOK13" >/dev/null; V5=$(klive $KT13); age20 $V5
rm -f $RD; H1=$(kr_scan $RD "$KTOK13"); V6=$(klive $KT13); H2=$(kr_scan $RA "$KTOK13")
if [ -n "$V4" ] && [ "$V4" = "$V4B" ] && [ -n "$V5" ] && [ "$V5" != "$V4" ] && [ "$H1" = "303 /menu" ] && [ -n "$V6" ] && [ "$V6" != "$V5" ] \
   && [ "$(db1 "SELECT status FROM table_sessions WHERE id = $V5")" = "closed" ] && [ "$H2" = "303 /visit-ended" ] \
   && [ "$(db1 "SELECT count(*) FROM table_session_phones WHERE table_session_id = $V6")" = "1" ]; then
  ok "TA-15 a returning phone's visit unused for 15 minutes makes way for the next party, who does not share it; one with a cart line stays"
else ng "TA-15 unused return (kept $V4/$V4B, replaced $V5/$V6, scans $H1 / $H2)"; fi
# TA-17: the paid phone's scan meets another party's visit being opened (the
# insert is held open for 3 s, so the scan starts while the table is still free).
QA=/tmp/t1_di_kqa.txt; QB=/tmp/t1_di_kqb.txt; QC=/tmp/t1_di_kqc.txt; rm -f $QA $QB $QC
KTOK17=$(create_table $JA "DI-KZ-$RUN"); KT17=$(ktable "DI-KZ-$RUN")
kr_scan $QA "$KTOK17" >/dev/null; kr_scan $QB "$KTOK17" >/dev/null; W1=$(klive $KT17)
kround $QA; kpay $W1
db "BEGIN; INSERT INTO table_sessions (table_id, branch_id) SELECT id, branch_id FROM dining_tables WHERE id = $KT17; INSERT INTO table_session_phones (table_session_id, phone_no) SELECT id, 1 FROM table_sessions WHERE table_id = $KT17 AND status = 'open'; SELECT pg_sleep(3); COMMIT;" >/dev/null &
HOLD=$!; sleep 1; BEFORE17=$(klive $KT17); I1=$(kr_scan $QA "$KTOK17"); wait $HOLD; W2=$(klive $KT17)
JN17=$(db1 "SELECT count(*) FROM table_session_phones WHERE table_session_id = ${W2:-0}")
db "UPDATE table_sessions SET status = 'closed', closed_at = now() WHERE id = ${W2:-0}" >/dev/null
kr_scan $QA "$KTOK17" > /tmp/t1_di_kq1.txt & P17A=$!; kr_scan $QB "$KTOK17" > /tmp/t1_di_kq2.txt & P17B=$!; wait $P17A $P17B
W3=$(klive $KT17); JN17B=$(db1 "SELECT count(*) || '/' || count(returned_from) FROM table_session_phones WHERE table_session_id = ${W3:-0}")
if [ -z "$BEFORE17" ] && [ -n "$W2" ] && [ "$I1" = "303 /visit-ended" ] && [ "$JN17" = "1" ] \
   && [ "$(cat /tmp/t1_di_kq1.txt /tmp/t1_di_kq2.txt | grep -o '303 /menu' | wc -l)" = "2" ] && [ "$JN17B" = "2/2" ]; then
  ok "TA-17 a paid phone scanning while another party's visit opens is kept out of it; two phones of one paid party scanning together share one new visit"
else ng "TA-17 simultaneous scans (free before: '$BEFORE17', scan $I1, phones $JN17; together $(cat /tmp/t1_di_kq1.txt /tmp/t1_di_kq2.txt | tr '\n' ' ')phones $JN17B)"; fi

# TA-18: two parties mixed on a returned visit do not vouch for each other later.
KTOK18=$(create_table $JA "DI-KW-$RUN"); KT18=$(ktable "DI-KW-$RUN")
rm -f $QA $QB $QC; kr_scan $QA "$KTOK18" >/dev/null; kr_scan $QB "$KTOK18" >/dev/null; U1=$(klive $KT18); kround $QA; kpay $U1
kr_scan $QA "$KTOK18" >/dev/null; U2=$(klive $KT18); kr_scan $QC "$KTOK18" >/dev/null; kround $QA; kpay $U2
kr_scan $QC "$KTOK18" >/dev/null; U3=$(klive $KT18)
L1=$(kr_scan $QB "$KTOK18"); L2=$(kr_scan $QA "$KTOK18")
if [ -n "$U3" ] && [ "$U3" != "$U2" ] && [ "$U2" != "$U1" ] && [ "$L1" = "303 /visit-ended" ] && [ "$L2" = "303 /menu" ] && [ "$(klive $KT18)" = "$U3" ]; then
  ok "TA-18 a phone of the first party is kept out of a visit started by a stranger who only sat with its friend; the friend may join"
else ng "TA-18 mixed parties (visits $U1/$U2/$U3, first party $L1, friend $L2)"; fi

# TA-19: a phone that scanned a second table before its first bill was paid.
MA=/tmp/t1_di_kma.txt; MB=/tmp/t1_di_kmb.txt; MC=/tmp/t1_di_kmc.txt; MD=/tmp/t1_di_kmd.txt; rm -f $MA $MB $MC $MD
KTOK19=$(create_table $JA "DI-KA-$RUN"); KT19=$(ktable "DI-KA-$RUN"); KTOK19B=$(create_table $JA "DI-KB-$RUN"); KT19B=$(ktable "DI-KB-$RUN")
kr_scan $MA "$KTOK19" >/dev/null; kr_scan $MB "$KTOK19" >/dev/null; A1V=$(klive $KT19)
B1=$(kr_scan $MA "$KTOK19B"); B1V=$(klive $KT19B)
kround $MB; kpay $A1V
kr_scan $MC "$KTOK19" >/dev/null; A2V=$(klive $KT19); kround $MC
EV0=$(db1 "SELECT count(*) FROM table_access_events WHERE table_id = $KT19 AND kind = 'join_refused'")
R19=$(kr_scan $MA "$KTOK19"); EV1=$(db1 "SELECT count(*) FROM table_access_events WHERE table_id = $KT19 AND kind = 'join_refused'"); kround $MA
O19=$(db1 "SELECT (SELECT count(*) FROM table_session_phones WHERE table_session_id = $A2V) || '/' || (SELECT count(*) FROM orders WHERE table_session_id = $A2V)")
OB19=$(db1 "SELECT count(*) FROM orders WHERE table_session_id = $B1V")
kpay $A2V; R19B=$(kr_scan $MA "$KTOK19"); A3V=$(klive $KT19)
RF19=$(db1 "SELECT returned_from FROM table_session_phones WHERE table_session_id = ${A3V:-0}")
if [ "$B1" = "303 /menu" ] && [ -n "$A2V" ] && [ "$A2V" != "$A1V" ] && [ "$R19" = "303 /visit-ended" ] && [ "$O19" = "1/1" ] && [ "$((EV1 - EV0))" = "1" ] \
   && [ "$OB19" = "1" ] && [ "$R19B" = "303 /menu" ] && [ "$RF19" = "$A1V" ]; then
  ok "TA-19 a phone that scanned a second table before its first bill was paid is kept out of the next party's visit; its second table still works, and the free table opens it a new visit"
else ng "TA-19 second table (scan B $B1, back at A $R19, new party's phones/orders $O19, events $EV0->$EV1, orders at B $OB19, free table $R19B from ${RF19:-none} want $A1V)"; fi

# TA-20: coming back to the first table while its visit is still open.
rm -f $MA $MB; KTOK20=$(create_table $JA "DI-KC-$RUN"); KT20=$(ktable "DI-KC-$RUN")
kr_scan $MA "$KTOK20" >/dev/null; kr_scan $MD "$KTOK20" >/dev/null; C1V=$(klive $KT20)
kr_scan $MA "$KTOK19B" >/dev/null; K1=$(kr_scan $MA "$KTOK20"); cpost $MA "/item/$IB/add" "/item/$IB" --data-urlencode "quantity=1" >/dev/null; cpost $MA /order /cart >/dev/null
PH20=$(db1 "SELECT (SELECT count(*) FROM table_session_phones WHERE table_session_id = $C1V) || '/' || (SELECT string_agg(p.phone_no::text, ',') FROM orders o JOIN table_session_phones p ON p.id = o.phone_id WHERE o.table_session_id = $C1V)")
spost $JA "/admin/table-sessions/$C1V/phones/2/remove" "/admin/billing/$C1V" >/dev/null
kr_scan $MD "$KTOK19B" >/dev/null; K2=$(kr_scan $MD "$KTOK20"); PH20B=$(db1 "SELECT count(*) FROM table_session_phones WHERE table_session_id = $C1V")
kpay $C1V; K3=$(kr_scan $MD "$KTOK20")
if [ "$K1" = "303 /menu" ] && [ "$PH20" = "2/1" ] && [ "$K2" = "303 /visit-ended" ] && [ "$PH20B" = "2" ] && [ "$K3" = "303 /visit-ended" ] && [ -z "$(klive $KT20)" ]; then
  ok "TA-20 back at the first table a phone keeps its number; one staff removed stays out after scanning another table, also once the bill is paid"
else ng "TA-20 back at the first table (scan $K1, phones/ordering $PH20, removed: $K2 rows $PH20B, after the bill $K3)"; fi
for T_ID in $KT11 $KT12 $KT13 $KT17 $KT18 $KT19 $KT19B $KT20; do spost $JA "/admin/tables/$T_ID/active" "/admin/tables" --data-urlencode "active=0" >/dev/null; done

# TA-10: refused attempts on the board and the tile, cleared at the rollover.
curl -s -b $JA "$BASE/admin/orders" | tr -d '\n' > /tmp/t1_di_kboard2.html
curl -s -b $JA "$BASE/admin/billing?view=tiles" > /tmp/t1_di_ktiles2.html
B_ON=$(grep -c 'Blocked attempts today' /tmp/t1_di_kboard2.html)
T_ON=$(k_tile /tmp/t1_di_ktiles2.html | grep -c 'Blocked attempt · ')
db "UPDATE table_access_events SET created_at = created_at - interval '1 day' WHERE table_id = $KTID" >/dev/null
curl -s -b $JA "$BASE/admin/billing?view=tiles" > /tmp/t1_di_ktiles3.html
T_OFF=$(k_tile /tmp/t1_di_ktiles3.html | grep -c 'Blocked attempt · ')
if [ "$B_ON" -ge 1 ] && [ "$T_ON" -ge 1 ] && [ "$T_OFF" = "0" ]; then
  ok "TA-10 refused attempts show as 'Blocked attempt · time' on the board and the tile, and clear at the day rollover"
else ng "TA-10 blocked notices (board $B_ON tile $T_ON after rollover $T_OFF)"; fi
spost $JA "/admin/billing/$KSID3/start" "/admin/billing/$KSID3" >/dev/null
spost $JA "/admin/tables/$KTID/active" "/admin/tables" --data-urlencode "active=0" >/dev/null

for T in "DI-UW-$RUN" "DI-UV-$RUN"; do
  T_ID=$(db1 "SELECT id FROM dining_tables WHERE label = '$T'")
  spost $JA "/admin/tables/$T_ID/active" "/admin/tables" --data-urlencode "active=0" >/dev/null
done

result
[ "$FAIL" = "0" ]
