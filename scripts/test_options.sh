#!/bin/bash
# Options registry (workbook: docs/WORKBOOK_OPTIONS.md,
# checks O-01..O-14). Expected failure against the current
# code: O-10 (M13 negative line price) — recorded in
# RESTAURANT_TEST_RESULTS.md; never weaken the suite to
# hide it. OPEN workbook rows (duplicate names, in-place
# value edits, in-use value deletion) are deliberately not
# asserted here.
BASE=http://127.0.0.1:3200
. "$(dirname "$0")/lib.sh"

RUN=$(date +%Y%m%d-%H%M%S)
JA=/tmp/t1_op_admin.txt; JC=/tmp/t1_op_cust.txt

spost() { # jar url referrer-page [data args...]
  local jar=$1 url=$2 ref=$3; shift 3
  curl -s -b "$jar" "$BASE$ref" -o /tmp/t1_op_spage.html
  local C=$(csrf /tmp/t1_op_spage.html)
  local T=$(grep -o 'name="form_ticket" value="[^"]*"' /tmp/t1_op_spage.html | head -1 | sed 's/.*value="//;s/"$//')
  curl -s -b "$jar" -c "$jar" -o /tmp/t1_op_sresp.html -w '%{http_code}' -X POST "$BASE$url" "$@" --data-urlencode "form_ticket=$T" --data-urlencode "$CTF=$C"
}
cpost() { # jar url referrer-page [data args...]
  local jar=$1 url=$2 ref=$3; shift 3
  curl -s -b "$jar" "$BASE$ref" -o /tmp/t1_op_cpage.html
  local C=$(csrf /tmp/t1_op_cpage.html)
  curl -s -b "$jar" -c "$jar" -o /tmp/t1_op_cresp.html -w '%{http_code}' -X POST "$BASE$url" "$@" --data-urlencode "$CTF=$C" $(order_confirm "$url" /tmp/t1_op_cpage.html)
}
amount_on_page() { sed 's/,//g' "$1" | grep -q "$2"; }
ADMIN_ID=$(db1 "SELECT id FROM staff WHERE email = '$ADMIN_EMAIL' ORDER BY id DESC LIMIT 1")

echo "== setup"
admin_login $JA
CAT=$(create_category $JA "T1 Options $RUN" "T1 Options $RUN")
ITEM=$(create_item $JA "$CAT" "T1 OptDish $RUN" "T1 OptDish EN $RUN" 500 10 kitchen)
[ -n "$ITEM" ] && ok "setup item created" || ng "setup item created"
TOKEN=$(create_table $JA "T1O-$RUN")
curl -s -c $JC -o /dev/null $BASE/t/$TOKEN

echo "== O-01/O-02: group and values"
spost $JA /admin/options /admin/options \
  --data-urlencode "name=T1 Topping $RUN" --data-urlencode "name_en=Topping" >/dev/null
GID=$(db1 "SELECT id FROM option_groups WHERE name = 'T1 Topping $RUN' ORDER BY id DESC LIMIT 1")
[ -n "$GID" ] && [ "$(db1 "SELECT name_en FROM option_groups WHERE id = $GID")" = "Topping" ] \
  && ok "O-01 group registered with both names" || ng "O-01 group registered"
mkvalue() { # group name delta order
  spost $JA "/admin/options/$1/values" "/admin/options/$1/edit" \
    --data-urlencode "name=$2" --data-urlencode "name_en=$2" \
    --data-urlencode "price_delta_yen=$3" --data-urlencode "display_order=$4" >/dev/null
}
mkvalue "$GID" "Plain" 0 1
mkvalue "$GID" "Extra Cheese" 150 2
VCHEESE=$(db1 "SELECT id FROM option_values WHERE group_id = $GID AND name = 'Extra Cheese' ORDER BY id DESC LIMIT 1")
VPLAIN=$(db1 "SELECT id FROM option_values WHERE group_id = $GID AND name = 'Plain' ORDER BY id DESC LIMIT 1")
[ -n "$VCHEESE" ] && [ -n "$VPLAIN" ] && ok "O-02 values registered with deltas" || ng "O-02 values registered"

echo "== O-05/O-12: attach, offered order, pre-checked default"
spost $JA "/admin/items/$ITEM/options/attach" "/admin/items/$ITEM/options" \
  --data-urlencode "group_id=$GID" --data-urlencode "display_order=1" >/dev/null
[ "$(db1 "SELECT count(*) FROM item_option_attachments WHERE item_id = $ITEM AND group_id = $GID")" = "1" ] \
  && ok "O-05 group attached to the item" || ng "O-05 group attached"
curl -s -b $JC $BASE/item/$ITEM -o /tmp/t1_op_item.html
P1=$(grep -bo 'Plain' /tmp/t1_op_item.html | head -1 | cut -d: -f1)
P2=$(grep -bo 'Extra Cheese' /tmp/t1_op_item.html | head -1 | cut -d: -f1)
if [ -n "$P1" ] && [ -n "$P2" ] && [ "$P1" -lt "$P2" ]; then
  ok "O-05 item page lists values in display order"
else ng "O-05 item page lists values in display order"; fi
RADIO=$(grep -o "<input[^>]*value=\"$VPLAIN\"[^>]*>" /tmp/t1_op_item.html | head -1)
echo "$RADIO" | grep -q 'checked' && ok "O-12 first value is the pre-checked default" || ng "O-12 first value pre-checked (radio: $RADIO)"

echo "== O-06/O-07: a second group, then reordering flips the offer"
spost $JA /admin/options /admin/options \
  --data-urlencode "name=T1 Second $RUN" --data-urlencode "name_en=Second" >/dev/null
GID2=$(db1 "SELECT id FROM option_groups WHERE name = 'T1 Second $RUN' ORDER BY id DESC LIMIT 1")
mkvalue "$GID2" "Second Value" 0 1
spost $JA "/admin/items/$ITEM/options/attach" "/admin/items/$ITEM/options" \
  --data-urlencode "group_id=$GID2" --data-urlencode "display_order=0" >/dev/null
curl -s -b $JC $BASE/item/$ITEM -o /tmp/t1_op_item.html
A=$(grep -bo "T1 Second $RUN" /tmp/t1_op_item.html | head -1 | cut -d: -f1)
B=$(grep -bo "T1 Topping $RUN" /tmp/t1_op_item.html | head -1 | cut -d: -f1)
if [ -n "$A" ] && [ -n "$B" ] && [ "$A" -lt "$B" ]; then
  ok "O-06 the lower-ordered second group is offered first"
else ng "O-06 second group offered first"; fi
spost $JA "/admin/items/$ITEM/options/$GID2/order" "/admin/items/$ITEM/options" \
  --data-urlencode "display_order=7" >/dev/null
curl -s -b $JC $BASE/item/$ITEM -o /tmp/t1_op_item.html
A=$(grep -bo "T1 Second $RUN" /tmp/t1_op_item.html | head -1 | cut -d: -f1)
B=$(grep -bo "T1 Topping $RUN" /tmp/t1_op_item.html | head -1 | cut -d: -f1)
if [ -n "$A" ] && [ -n "$B" ] && [ "$B" -lt "$A" ]; then
  ok "O-07 changing an attachment's order flips the offer"
else ng "O-07 attachment order flips the offer"; fi
spost $JA "/admin/items/$ITEM/options/$GID2/detach" "/admin/items/$ITEM/options" >/dev/null

echo "== O-08: detach"
spost $JA "/admin/items/$ITEM/options/$GID/detach" "/admin/items/$ITEM/options" >/dev/null
curl -s -b $JC $BASE/item/$ITEM -o /tmp/t1_op_item2.html
if ! grep -q "T1 Topping $RUN" /tmp/t1_op_item2.html && [ "$(db1 "SELECT count(*) FROM item_option_attachments WHERE item_id = $ITEM AND group_id = $GID")" = "0" ]; then
  ok "O-08 detached group disappears from the item page and the attachment row is gone"
else ng "O-08 detached group disappears"; fi
spost $JA "/admin/items/$ITEM/options/attach" "/admin/items/$ITEM/options" \
  --data-urlencode "group_id=$GID" --data-urlencode "display_order=1" >/dev/null

echo "== O-09/O-03/O-04: snapshot survives rename and value deletion"
cpost $JC "/item/$ITEM/add" "/item/$ITEM" --data-urlencode "quantity=1" --data-urlencode "opt_$GID=$VCHEESE" >/dev/null
curl -s -b $JC $BASE/cart -o /tmp/t1_op_cart.html
amount_on_page /tmp/t1_op_cart.html 650 && ok "O-09 cart prices base + delta (650)" || ng "O-09 cart prices base + delta"
cpost $JC /order /cart >/dev/null
SID1=$(db1 "SELECT id FROM table_sessions WHERE table_id = (SELECT id FROM dining_tables WHERE label = 'T1O-$RUN' ORDER BY id DESC LIMIT 1) ORDER BY id DESC LIMIT 1")
OID=$(db1 "SELECT id FROM orders WHERE table_session_id = $SID1 ORDER BY id DESC LIMIT 1")
SNAP=$(db1 "SELECT option_name || '/' || value_name || '/' || price_delta_yen FROM order_item_options WHERE order_item_id = (SELECT id FROM order_items WHERE order_id = $OID ORDER BY id DESC LIMIT 1) ORDER BY id DESC LIMIT 1")
[ "$SNAP" = "T1 Topping $RUN/Extra Cheese/150" ] && ok "O-09 order snapshots group, value and delta" || ng "O-09 order snapshot (got $SNAP)"
spost $JA "/admin/options/$GID" "/admin/options/$GID/edit" \
  --data-urlencode "name=T1 Topping Renamed $RUN" --data-urlencode "name_en=Topping" >/dev/null
curl -s -b $JC $BASE/item/$ITEM -o /tmp/t1_op_item3.html
grep -q "T1 Topping Renamed $RUN" /tmp/t1_op_item3.html \
  && ok "O-03 attached items show the renamed group" || ng "O-03 renamed group shows on the item page"
spost $JA "/admin/options/$GID/values/$VCHEESE/delete" "/admin/options/$GID/edit" >/dev/null
curl -s -b $JC $BASE/item/$ITEM -o /tmp/t1_op_item4.html
if [ "$(db1 "SELECT count(*) FROM option_values WHERE id = $VCHEESE")" = "0" ] && ! grep -q "Extra Cheese" /tmp/t1_op_item4.html; then
  ok "O-04 deleted value is gone from the registry and the item page"
else ng "O-04 deleted value gone"; fi
SNAP2=$(db1 "SELECT option_name || '/' || value_name || '/' || price_delta_yen FROM order_item_options WHERE order_item_id = (SELECT id FROM order_items WHERE order_id = $OID ORDER BY id DESC LIMIT 1) ORDER BY id DESC LIMIT 1")
[ "$SNAP2" = "T1 Topping $RUN/Extra Cheese/150" ] \
  && ok "O-09 placed order is immune to master rename and value deletion" || ng "O-09 placed order immune (got $SNAP2)"

echo "== O-13: a non-numeric delta is refused"
spost $JA "/admin/options/$GID/values" "/admin/options/$GID/edit" \
  --data-urlencode "name=Bad" --data-urlencode "name_en=Bad" \
  --data-urlencode "price_delta_yen=abc" --data-urlencode "display_order=9" >/dev/null
[ "$(db1 "SELECT count(*) FROM option_values WHERE group_id = $GID AND name = 'Bad'")" = "0" ] \
  && ok "O-13 non-numeric delta refused" || ng "O-13 non-numeric delta refused"

echo "== O-10: negative line price probe (M13)"
spost $JA /admin/options /admin/options \
  --data-urlencode "name=T1 Discount $RUN" --data-urlencode "name_en=Discount" >/dev/null
GID3=$(db1 "SELECT id FROM option_groups WHERE name = 'T1 Discount $RUN' ORDER BY id DESC LIMIT 1")
mkvalue "$GID3" "Big Discount" -2000 1
VDISC=$(db1 "SELECT id FROM option_values WHERE group_id = $GID3 ORDER BY id DESC LIMIT 1")
spost $JA "/admin/items/$ITEM/options/$GID/detach" "/admin/items/$ITEM/options" >/dev/null
spost $JA "/admin/items/$ITEM/options/attach" "/admin/items/$ITEM/options" \
  --data-urlencode "group_id=$GID3" --data-urlencode "display_order=1" >/dev/null
cpost $JC "/item/$ITEM/add" "/item/$ITEM" --data-urlencode "quantity=1" --data-urlencode "opt_$GID3=$VDISC" >/dev/null
curl -s -b $JC $BASE/cart -o /tmp/t1_op_cart3.html
NEG=$(sed 's/,//g' /tmp/t1_op_cart3.html | grep -o -- '-1500' | head -1)
LINES=$(db1 "SELECT count(*) FROM cart_lines WHERE table_session_id = $SID1")
if [ "$LINES" = "0" ]; then
  ng "O-10 discount line could not even be added (harness/flow failure)"
elif [ -z "$NEG" ]; then ok "O-10 no negative line price is reachable"; else ng "O-10 negative line price reachable [M13]"; fi

echo "== O-14/O-11: group deletion cascades; registry work is audited"
spost $JA /admin/options /admin/options \
  --data-urlencode "name=T1 Cascade $RUN" --data-urlencode "name_en=Cascade" >/dev/null
GID4=$(db1 "SELECT id FROM option_groups WHERE name = 'T1 Cascade $RUN' ORDER BY id DESC LIMIT 1")
mkvalue "$GID4" "Cascade Value" 50 1
V4=$(db1 "SELECT id FROM option_values WHERE group_id = $GID4 ORDER BY id DESC LIMIT 1")
spost $JA "/admin/items/$ITEM/options/attach" "/admin/items/$ITEM/options" \
  --data-urlencode "group_id=$GID4" --data-urlencode "display_order=2" >/dev/null
spost $JA "/admin/items/$ITEM/options/$GID3/detach" "/admin/items/$ITEM/options" >/dev/null
cpost $JC "/item/$ITEM/add" "/item/$ITEM" --data-urlencode "quantity=1" --data-urlencode "opt_$GID4=$V4" >/dev/null
cpost $JC /order /cart >/dev/null
SNAPN=$(db1 "SELECT count(*) FROM order_item_options WHERE option_name = 'T1 Cascade $RUN'")
# The design refuses to delete a group that is still
# attached (options_admin guard: deleting would silently
# strip the option from dishes) — detach first, then the
# delete lands.
spost $JA "/admin/options/$GID4/delete" "/admin/options/$GID4/edit" >/dev/null
[ "$(db1 "SELECT count(*) FROM option_groups WHERE id = $GID4")" = "1" ] \
  && ok "O-14 deleting an attached group is refused" || ng "O-14 attached group delete refused"
spost $JA "/admin/items/$ITEM/options/$GID4/detach" "/admin/items/$ITEM/options" >/dev/null
spost $JA "/admin/options/$GID4/delete" "/admin/options/$GID4/edit" >/dev/null
GONE=$(db1 "SELECT count(*) FROM option_groups WHERE id = $GID4")
VLEFT=$(db1 "SELECT count(*) FROM option_values WHERE group_id = $GID4")
ATT=$(db1 "SELECT count(*) FROM item_option_attachments WHERE group_id = $GID4")
SNAP3=$(db1 "SELECT count(*) FROM order_item_options WHERE option_name = 'T1 Cascade $RUN'")
if [ "$SNAPN" -ge 1 ] && [ "$GONE" = "0" ] && [ "$VLEFT" = "0" ] && [ "$ATT" = "0" ] && [ "$SNAP3" = "$SNAPN" ]; then
  ok "O-14 group deletion removes masters and attachments, keeps order history"
else ng "O-14 group deletion (snapshots $SNAPN -> $SNAP3, groups $GONE, values $VLEFT, attachments $ATT)"; fi
AUD_C=$(db1 "SELECT count(*) FROM staff_audit_logs WHERE action = 'option_group.create' AND target_id = $GID AND staff_id = $ADMIN_ID")
AUD_A=$(db1 "SELECT count(*) FROM staff_audit_logs WHERE action = 'menu_item_option.attach' AND staff_id = $ADMIN_ID AND created_at > now() - interval '30 minutes'")
AUD_D=$(db1 "SELECT count(*) FROM staff_audit_logs WHERE action = 'menu_item_option.detach' AND staff_id = $ADMIN_ID AND created_at > now() - interval '30 minutes'")
if [ "$AUD_C" -ge 1 ] && [ "$AUD_A" -ge 1 ] && [ "$AUD_D" -ge 1 ]; then
  ok "O-11 group create and attach/detach are audited with the acting staff member"
else ng "O-11 registry audit rows (create $AUD_C, attach $AUD_A, detach $AUD_D)"; fi


echo "== SF-34: option names follow the guest's language (WORKBOOK_SAFETY_FIXES)"
spost $JA /admin/options /admin/options \
  --data-urlencode "name=T1 ナン変更 $RUN" --data-urlencode "name_en=Naan change $RUN" >/dev/null
GID34=$(db1 "SELECT id FROM option_groups WHERE name = 'T1 ナン変更 $RUN' ORDER BY id DESC LIMIT 1")
spost $JA "/admin/options/$GID34/values" "/admin/options/$GID34/edit" \
  --data-urlencode "name=チーズナン" --data-urlencode "name_en=Cheese naan" \
  --data-urlencode "price_delta_yen=200" --data-urlencode "display_order=1" >/dev/null
V34=$(db1 "SELECT id FROM option_values WHERE group_id = $GID34 ORDER BY id DESC LIMIT 1")
ITEM34=$(create_item $JA "$CAT" "T1 キッズセット $RUN" "T1 Kids Set $RUN" 900 10 kitchen)
spost $JA "/admin/items/$ITEM34/options/attach" "/admin/items/$ITEM34/options" \
  --data-urlencode "group_id=$GID34" --data-urlencode "display_order=1" >/dev/null
cpost $JC "/item/$ITEM34/add" "/item/$ITEM34" --data-urlencode "quantity=1" --data-urlencode "opt_$GID34=$V34" >/dev/null
cpost $JC /lang /menu --data-urlencode "lang=en" >/dev/null
curl -s -b $JC $BASE/cart -o /tmp/t1_op_sf34en.html
cpost $JC /lang /menu --data-urlencode "lang=ja" >/dev/null
curl -s -b $JC $BASE/cart -o /tmp/t1_op_sf34ja.html
grep -q "Naan change $RUN: Cheese naan" /tmp/t1_op_sf34en.html && ! grep -q 'チーズナン' /tmp/t1_op_sf34en.html \
  && grep -q "T1 ナン変更 $RUN: チーズナン" /tmp/t1_op_sf34ja.html \
  && ok "SF-34 the EN cart shows English option and value names, the JA cart Japanese" \
  || ng "SF-34 cart option language (EN $(grep -c 'Cheese naan' /tmp/t1_op_sf34en.html), JA $(grep -c 'チーズナン' /tmp/t1_op_sf34ja.html))"
cpost $JC /order /cart >/dev/null
cpost $JC /lang /menu --data-urlencode "lang=en" >/dev/null
curl -s -b $JC $BASE/bill -o /tmp/t1_op_sf34bill.html
cpost $JC /lang /menu --data-urlencode "lang=ja" >/dev/null
grep -q "Naan change $RUN: Cheese naan" /tmp/t1_op_sf34bill.html && grep -q "T1 Kids Set $RUN" /tmp/t1_op_sf34bill.html \
  && ok "SF-34 the EN bill shows the English item, option and value names" \
  || ng "SF-34 EN bill names (option $(grep -c 'Cheese naan' /tmp/t1_op_sf34bill.html), item $(grep -c "T1 Kids Set $RUN" /tmp/t1_op_sf34bill.html))"

result
[ "$FAIL" = "0" ]
