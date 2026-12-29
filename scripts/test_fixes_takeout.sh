#!/bin/bash
# Takeout and counter-entry fixes (workbook:
# docs/workbooks/WORKBOOK_CAMPAIGN_FIXES.md section 7). Runs on its
# own throwaway branch with takeout switched on; needs no printer (it
# counts the queued jobs). What only a browser can show (the button in
# the bar, typed fields carried over, the console) is in the browser
# proof.
BASE=http://127.0.0.1:3200
. "$(dirname "$0")/lib.sh"

RUN=$(date +%Y%m%d-%H%M%S)
W=/tmp/t1_fxt
JA=${W}_admin.txt
JM=${W}_mgr.txt
JG=${W}_guest.txt
JG2=${W}_guest2.txt
DAY=$(date +%H%M%S)
CE=/admin/counter-entry

# Every post takes its token from a page fetched now; the answer is in
# ${W}_resp.html. With HX=1 it goes as the page's script sends it.
post() { # jar url page [data args...] -> "code location"
  local jar=$1 url=$2 ref=$3 hx=(); shift 3
  [ -n "$HX" ] && hx=(-H 'HX-Request: true')
  curl -s -b "$jar" -c "$jar" "$BASE$ref" -o ${W}_page.html
  local T=$(grep -o 'name="form_ticket" value="[^"]*"' ${W}_page.html | head -1 | sed 's/.*value="//;s/"$//')
  : > ${W}_resp.html
  curl -s -b "$jar" -c "$jar" -o ${W}_resp.html -w '%{http_code} %{redirect_url}' -X POST "$BASE$url" "${hx[@]}" "$@" \
    --data-urlencode "form_ticket=$T" --data-urlencode "$CTF=$(csrf ${W}_page.html)" | sed "s|$BASE||"
}
page() { curl -s -b "$1" -c "$1" "$BASE$2" -o ${W}_page.html; } # jar path
shows() { grep -qF -- "$1" ${W}_page.html; }
answers() { grep -qF -- "$1" ${W}_resp.html; }
field() { grep -o "name=\"$2\"[^>]* value=\"[^\"]*\"" "$1" | head -1 | sed 's/.*value="//; s/"$//'; } # page name

# The counter's takeout draft: DR and what is on it.
draft() {
  db "DELETE FROM cart_lines WHERE draft_id IN (SELECT id FROM register_drafts WHERE staff_id = $MID); DELETE FROM register_drafts WHERE staff_id = $MID" >/dev/null
  DR=$(db1 "INSERT INTO register_drafts (staff_id, mode, branch_id) VALUES ($MID, 'takeout', $SUITE_BID) RETURNING id" | head -1)
  REF="$CE?mode=takeout&draft_id=$DR"; IN=(--data-urlencode "mode=takeout" --data-urlencode "draft_id=$DR")
}
ce() { # action [data args...]: an htmx post on the takeout slip
  local act=$1; shift
  HX=1 post $JM "$CE/$act" "$REF" "${IN[@]}" "$@" >/dev/null
}
put() { ce "item/$1/add" --data-urlencode "quantity=$2" "${@:3}"; } # item qty [more]
place() { # name [data args...]
  local n=$1; shift
  ce place --data-urlencode "name=$n $RUN" --data-urlencode "phone=${PH:-090-1234-5678}" "$@"
}
quote() { # kind value -> the amount the slip asks for
  curl -s -G -b $JM -H 'HX-Request: true' "$BASE$CE/quote" --data-urlencode "mode=takeout" --data-urlencode "draft_id=$DR" \
    --data-urlencode "bill_discount_kind=$1" --data-urlencode "bill_discount_value=$2" -o ${W}_quote.html
  field ${W}_quote.html amount_yen
}
order_of() { db1 "SELECT id FROM orders WHERE branch_id = $SUITE_BID AND customer_name = '$1 $RUN' ORDER BY id DESC LIMIT 1"; }
orders_of() { db1 "SELECT count(*) FROM orders WHERE branch_id = $SUITE_BID AND customer_name = '$1 $RUN'"; }
paid() { db1 "SELECT COALESCE(string_agg(method || '/' || amount_yen || '/' || COALESCE(tendered_yen::text, '-') || '/' || COALESCE(change_yen::text, '-'), ','), 'none') FROM payments WHERE order_id = ${1:-0} AND status = 'captured'"; }
jobs() { db1 "SELECT count(*) FILTER (WHERE kind = 'receipt') || '/' || count(*) FILTER (WHERE kind = 'drawer') FROM print_jobs WHERE order_id = ${1:-0}"; }
lines_on() { db1 "SELECT count(*) FROM cart_lines WHERE draft_id = $DR"; }
discount_on() { db1 "SELECT COALESCE(discount_yen::text, '-') FROM cart_lines WHERE draft_id = $DR ORDER BY id LIMIT 1"; }

# A guest at the branch's takeout link: cart, checkout, number.
add() { HX="" post $1 "/takeout/item/$2/add" "/takeout/item/$2" --data-urlencode "quantity=$3" "${@:4}" >/dev/null; }
checkout() { # jar name phone
  HX="" post $1 /takeout/checkout /takeout/cart --data-urlencode "name=$2 $RUN" --data-urlencode "phone=$3" \
    --data-urlencode "confirmed_total=${SAW:-$(page $1 /takeout/cart; field ${W}_page.html confirmed_total)}"
}
cart_of() { # jar -> what the cart page lists, as item/quantity counts
  page $1 /takeout/cart; grep -c 'class="cart-line-head"' ${W}_page.html
}
lang() { HX="" post $1 /takeout/lang /takeout --data-urlencode "lang=$2" --data-urlencode "next=${3:-/takeout}"; }

echo "== setup"
admin_login $JA
MID=$(make_register_admin $JA $JM "fxt$RUN")
CAT=$(create_category $JA "FXT品 $RUN" "FXT Food $RUN")
RED=$(create_item $JA "$CAT" "弁当 $RUN" "Bento $RUN" 1083 reduced kitchen)
STD=$(create_item $JA "$CAT" "ビール $RUN" "Beer $RUN" 1009 standard kitchen)
CUR=$(create_item $JA "$CAT" "カレー $RUN" "Curry $RUN" 900 reduced kitchen)
NEN=$(create_item $JA "$CAT" "日替わり $RUN" "" 700 reduced kitchen)
HX="" post $JA /admin/options /admin/options --data-urlencode "name=辛さ $RUN" --data-urlencode "name_en=Spice $RUN" --data-urlencode "selection_kind=single" >/dev/null
GRP=$(db1 "SELECT id FROM option_groups WHERE name = '辛さ $RUN' ORDER BY id DESC LIMIT 1")
HX="" post $JA "/admin/options/$GRP/values" "/admin/options/$GRP/edit" --data-urlencode "name=激辛 $RUN" --data-urlencode "name_en=Very hot $RUN" \
  --data-urlencode "price_delta_yen=0" --data-urlencode "display_order=1" >/dev/null
HOT=$(db1 "SELECT id FROM option_values WHERE group_id = ${GRP:-0} LIMIT 1")
HX="" post $JA "/admin/items/$CUR/options/attach" "/admin/items/$CUR/options" --data-urlencode "group_id=$GRP" \
  --data-urlencode "display_order=1" --data-urlencode "is_required_marker=1" >/dev/null
TABLE="FXT-$RUN"; create_table $JA "$TABLE" >/dev/null
TID=$(db1 "SELECT id FROM dining_tables WHERE label = '$TABLE' ORDER BY id DESC LIMIT 1")
staff_lang() { HX="" post $JM /admin/lang /admin --data-urlencode "lang=$1" --data-urlencode "next=/admin" >/dev/null; }
staff_lang en
if [ -n "$MID" ] && [ -n "$RED" ] && [ -n "$STD" ] && [ -n "$NEN" ] && [ -n "$HOT" ] && [ -n "$TID" ] && [ "$SUITE_BID" != "1" ]; then
  ok "setup: a cashier, four dishes, an option group and a table on branch $SUITE_BID"
else ng "setup (staff '$MID', dishes '$RED' '$STD' '$CUR' '$NEN', option '$HOT', table '$TID')"; result; exit 1; fi

echo "== CF-TAKEOUT-B1: Pay now asks for what is recorded"
draft; put $RED 1; put $STD 1
ASK=$(quote yen 200)
place FxtB1a --data-urlencode "pay=now" --data-urlencode "pay_method=cash" --data-urlencode "tendered_yen=2,000" \
  --data-urlencode "bill_discount_kind=yen" --data-urlencode "bill_discount_value=200" --data-urlencode "amount_yen=$ASK"
O=$(order_of FxtB1a)
[ "$ASK" = "1892" ] && [ "$(paid $O)" = "cash/1892/2000/108" ] && [ "$(db1 "SELECT total_yen FROM orders WHERE id = ${O:-0}")" = "1892" ] \
  && ok "CF-TAKEOUT-B1a 2,092 less 200: asks 1,892, records 1,892, change 108" || ng "CF-TAKEOUT-B1a (asked '$ASK', paid $(paid $O))"
draft; put $RED 1; put $STD 1
ASK=$(quote percent "２０％")
place FxtB1b --data-urlencode "pay=now" --data-urlencode "pay_method=card_external" \
  --data-urlencode "bill_discount_kind=percent" --data-urlencode "bill_discount_value=２０％" --data-urlencode "amount_yen=$ASK"
O=$(order_of FxtB1b)
[ -n "$ASK" ] && [ "$ASK" -lt 2092 ] && [ "$(db1 "SELECT amount_yen FROM payments WHERE order_id = ${O:-0} AND method = 'card_external' AND status = 'captured'")" = "$ASK" ] \
  && ok "CF-TAKEOUT-B1b 20% over two tax rates: the card payment is the amount asked for ($ASK)" || ng "CF-TAKEOUT-B1b (asked '$ASK', paid $(paid $O))"
draft; put $RED 1; put $STD 1
place FxtB1c --data-urlencode "pay=now" --data-urlencode "pay_method=cash" --data-urlencode "tendered_yen=2100" \
  --data-urlencode "bill_discount_kind=yen" --data-urlencode "bill_discount_value=200" --data-urlencode "bill_discount_label=Lunch" --data-urlencode "amount_yen=2092"
[ "$(orders_of FxtB1c)" = "0" ] && answers "The total is now ￥1,892" && [ "$(field ${W}_resp.html amount_yen)" = "1892" ] && [ "$(lines_on)" = "2" ] \
  && ok "CF-TAKEOUT-B1c another amount than the recorded one: nothing placed, the new total is named" \
  || ng "CF-TAKEOUT-B1c (orders $(orders_of FxtB1c), asks '$(field ${W}_resp.html amount_yen)')"
B1D=ok
for V in "yen|abc" "percent|101" "percent|12.5"; do
  quote "${V%|*}" "${V#*|}" >/dev/null; grep -q 'class="field-error"' ${W}_quote.html || B1D="$V not named"
done
quote percent "" >/dev/null; [ "$(field ${W}_quote.html amount_yen)" = "2092" ] && ! grep -q field-error ${W}_quote.html || B1D="empty value"
[ "$B1D" = ok ] && ok "CF-TAKEOUT-B1d an unreadable discount is named, an empty one is not" || ng "CF-TAKEOUT-B1d ($B1D)"
ASK=$(quote percent 100)
place FxtB1e --data-urlencode "pay=now" --data-urlencode "pay_method=cash" --data-urlencode "tendered_yen=" \
  --data-urlencode "bill_discount_kind=percent" --data-urlencode "bill_discount_value=100" --data-urlencode "amount_yen=$ASK"
O=$(order_of FxtB1e)
[ "$ASK" = "0" ] && [ -n "$O" ] && [ "$(paid $O)" = "none" ] && ok "CF-TAKEOUT-B1e 100% off: asks 0, places it without a payment" \
  || ng "CF-TAKEOUT-B1e (asked '$ASK', order '$O', paid $(paid $O))"

echo "== CF-TAKEOUT-B5 / B10: a refused Place order keeps the form"
draft; put $RED 1
KEEP=(--data-urlencode "pay=now" --data-urlencode "pay_method=cash" --data-urlencode "tendered_yen=5000" --data-urlencode "bill_discount_kind=yen" \
  --data-urlencode "bill_discount_value=83" --data-urlencode "bill_discount_label=Coupon X" --data-urlencode "amount_yen=1000")
PH=12345 place FxtB5 "${KEEP[@]}"
B5=ok
for WANT in "value=\"FxtB5 $RUN\"" 'name="phone" value="12345"' 'name="bill_discount_value" value="83"' 'value="Coupon X"' \
  'name="tendered_yen" value="5000"' 'name="pay" value="now" checked' 'aria-invalid="true"' "starting with 0"; do
  answers "$WANT" || B5="missing: $WANT"
done
[ "$(orders_of FxtB5)" = "0" ] && [ "$B5" = ok ] && ok "CF-TAKEOUT-B5 a bad phone keeps name, discount, method and cash, and says the rule" || ng "CF-TAKEOUT-B5 ($B5)"
PH="０９０－１２３４－５６７８" place FxtB10
[ "$(db1 "SELECT customer_phone FROM orders WHERE id = $(order_of FxtB10 | grep . || echo 0)")" = "09012345678" ] \
  && ok "CF-TAKEOUT-B10 a full-width phone is accepted at the counter" || ng "CF-TAKEOUT-B10 counter (orders $(orders_of FxtB10))"

echo "== CF-COUNTER-B4 / B14 / N2 / N3: the slip"
draft; put $STD 1; LN=$(db1 "SELECT id FROM cart_lines WHERE draft_id = $DR")
R=""
for V in "yen|1,000|1000" "yen|５００|500" "percent|10%|100" "percent|１０％|100"; do
  IFS='|' read -r K TYPED WANT <<< "$V"
  db "UPDATE cart_lines SET discount_kind = NULL, discount_value = NULL, discount_yen = 0 WHERE id = $LN" >/dev/null
  ce line-discount --data-urlencode "line_id=$LN" --data-urlencode "discount_kind=$K" --data-urlencode "discount_value=$TYPED"
  [ "$(discount_on)" = "$WANT" ] || R="$R $TYPED->$(discount_on)"
done
[ -z "$R" ] && ok "CF-COUNTER-B4 a line discount of 1,000, ５００, 10% and １０％ applies" || ng "CF-COUNTER-B4 ($R)"
db "UPDATE cart_lines SET discount_kind = NULL, discount_value = NULL, discount_yen = 0 WHERE id = $LN" >/dev/null; R=""
for V in "percent|12.5" "yen|abc" "percent|101"; do
  ce line-discount --data-urlencode "line_id=$LN" --data-urlencode "discount_kind=${V%|*}" --data-urlencode "discount_value=${V#*|}"
  [ "$(discount_on)" = "0" ] && answers "line-discount-error-$LN" && answers "name=\"discount_value\" value=\"${V#*|}\"" || R="$R $V"
done
[ -z "$R" ] && ok "CF-COUNTER-B4 12.5, abc and 101% are refused at the line, which keeps what was typed" || ng "CF-COUNTER-B4 refusals ($R)"
ce custom --data-urlencode "name=" --data-urlencode "price_yen=300" --data-urlencode "tax_class=reduced"
SAID=$(grep -c 'Enter a name for the custom item' ${W}_resp.html); N=$(lines_on)
put $RED 1
[ "$SAID" -ge 1 ] && [ "$N" = "1" ] && [ "$(lines_on)" = "2" ] && grep -q 'id="hx-flash"' ${W}_resp.html && ! answers "Enter a name for the custom item" \
  && ok "CF-COUNTER-B14 / N2 a refused custom item says why; the next action clears the message" \
  || ng "CF-COUNTER-B14 / N2 (said $SAID, lines $N then $(lines_on))"
draft; page $JM "$CE/drafts"
E=$(grep -c "draft_id=$DR\"" ${W}_page.html); put $RED 1; page $JM "$CE/drafts"
[ "$E" = "0" ] && shows "draft_id=$DR\"" && ok "CF-COUNTER-N3 an empty draft is not a held receipt; with a dish it is" || ng "CF-COUNTER-N3 (empty listed $E)"
draft; put $RED 20; put $RED 1
[ "$(db1 "SELECT sum(quantity) FROM cart_lines WHERE draft_id = $DR")" = "20" ] && answers "Nothing was added." \
  && ok "CF-TAKEOUT-B11a counter entry says a full line took nothing" || ng "CF-TAKEOUT-B11a counter"

echo "== CF-EN1: names on the order-entry screens"
draft; put $CUR 1 --data-urlencode "opt_$GRP=$HOT"; put $NEN 1
reads() { # mode-query: 1 when the page has these and lacks those
  page $JM "$CE?$1"; tr -d '\n' < ${W}_page.html > ${W}_flat.html
}
CTM="mode=takeout&draft_id=$DR"
reads "$CTM"
[ "$(lines_on)" = "2" ] && shows "FXT Food $RUN" && shows "data-name=\"Curry $RUN\"" && shows "Very hot $RUN" && shows "日替わり $RUN" \
  && ! shows ">カレー $RUN<" && ! shows "激辛 $RUN" && ! shows ">FXT品 $RUN<" \
  && ok "CF-EN1a takeout: category, dish and option read in English; a dish without an English name keeps its own" || ng "CF-EN1a takeout"
grep -o 'data-search="[^"]*"' ${W}_page.html | grep "カレー $RUN" | grep -q "Curry $RUN" \
  && ok "CF-EN1c a tile is searched by both names" || ng "CF-EN1c search text"
page $JM "$CE/item/$CUR?$CTM"
shows "Curry $RUN" && shows "Spice $RUN" && shows "Very hot $RUN" && ! shows "辛さ $RUN" && ! shows "激辛 $RUN" \
  && ok "CF-EN1a the dish page reads in English" || ng "CF-EN1a dish page"
HX=1 post $JM "$CE/item/$CUR/add" "$CE?mode=dine_in&table_id=$TID" --data-urlencode "mode=dine_in" --data-urlencode "table_id=$TID" \
  --data-urlencode "quantity=1" --data-urlencode "opt_$GRP=$HOT" >/dev/null
answers "Curry $RUN" && answers "Very hot $RUN" && ! answers "カレー $RUN" && ! answers "激辛 $RUN" \
  && ok "CF-EN1a table mode: the slip reads in English" || ng "CF-EN1a table slip"
HX=1 post $JM "$CE/place" "$CE?mode=dine_in&table_id=$TID" --data-urlencode "mode=dine_in" --data-urlencode "table_id=$TID" >/dev/null
SAVED=$(db1 "SELECT i.name || '|' || o.option_name || '|' || o.value_name FROM order_items i JOIN order_item_options o ON o.order_item_id = i.id WHERE i.item_id = $CUR ORDER BY i.id DESC LIMIT 1")
staff_lang ja; reads "$CTM"
shows "FXT品 $RUN" && shows "data-name=\"カレー $RUN\"" && shows "激辛 $RUN" && ! shows ">Curry $RUN<" && ! shows "Very hot $RUN" \
  && ok "CF-EN1b a Japanese account reads Japanese, as before" || ng "CF-EN1b Japanese account"
staff_lang en
[ "$SAVED" = "カレー $RUN|辛さ $RUN|激辛 $RUN" ] && ok "CF-EN1d the stored order keeps the registered names" || ng "CF-EN1d stored '$SAVED'"

echo "== CF-TAKEOUT-D3 / B12: checkout and the done page"
takeout_enter $JG; lang $JG en >/dev/null
add $JG $RED 1; page $JG /takeout/cart; SHOWN=$(field ${W}_page.html confirmed_total)
db "UPDATE menu_items SET price_yen = 1183 WHERE id = $RED" >/dev/null
SAW=$SHOWN checkout $JG FxtD3 "０９０－${DAY:0:4}－${DAY:2:4}" >/dev/null
[ "$SHOWN" = "1083" ] && [ "$(orders_of FxtD3)" = "0" ] && answers "The total has changed" && [ "$(field ${W}_resp.html confirmed_total)" = "1183" ] && answers "value=\"FxtD3 $RUN\"" \
  && ok "CF-TAKEOUT-D3 a price raised after the page: nothing placed, the new total shown, the name kept" \
  || ng "CF-TAKEOUT-D3 (page showed '$SHOWN', orders $(orders_of FxtD3))"
TO=$(SAW=1183 checkout $JG FxtD3 "０９０－${DAY:0:4}－${DAY:2:4}")
O1=$(order_of FxtD3); P1=$(db1 "SELECT pickup_number FROM orders WHERE id = ${O1:-0}"); PH1=$(db1 "SELECT customer_phone FROM orders WHERE id = ${O1:-0}")
[ "$(db1 "SELECT total_yen FROM orders WHERE id = ${O1:-0}")" = "1183" ] && [ "$PH1" = "090${DAY:0:4}${DAY:2:4}" ] && [ "$TO" = "303 /takeout/done?pickup=$P1" ] \
  && ok "CF-TAKEOUT-D3 / B10 pressing again places it at 1,183; the full-width phone is stored in half-width" || ng "CF-TAKEOUT-D3 / B10 second press ('$TO', phone '$PH1')"
db "UPDATE menu_items SET price_yen = 1083 WHERE id = $RED" >/dev/null
page $JG "/takeout/done?pickup=$P1"
shows "Please pay at the counter when you pick up your order" && shows "/takeout/status?pickup=$P1" && ok "CF-TAKEOUT-B12 the done page says to pay at pickup and links the filled-in status form" || ng "CF-TAKEOUT-B12 done page"
page $JG "/takeout/status?pickup=$P1"; [ "$(field ${W}_page.html pickup)" = "$P1" ] && ok "CF-TAKEOUT-B12 the status form has the number" || ng "CF-TAKEOUT-B12 status form"

echo "== CF-TAKEOUT-B6: the language switch keeps the page"
TO=$(lang $JG ja "/takeout/done?pickup=$P1"); page $JG "/takeout/done?pickup=$P1"
[ "$TO" = "303 /takeout/done?pickup=$P1" ] && shows "$P1" && shows "お受け取りの際に店頭でお願いいたします" && ok "CF-TAKEOUT-B6a the done page stays, in Japanese" || ng "CF-TAKEOUT-B6a ('$TO')"
HX="" post $JG /takeout/status /takeout/status --data-urlencode "pickup=$P1" --data-urlencode "phone=$PH1" >/dev/null
lang $JG en /takeout/status >/dev/null; page $JG /takeout/status
KEPT=$(grep -c "data-order-id=\"$O1\"" ${W}_page.html); EN=$(grep -c "Order again" ${W}_page.html); page $JG /takeout/status
[ "$KEPT" = "1" ] && [ "$EN" -ge 1 ] && ! shows "data-order-id=" && ! shows "$PH1" \
  && ok "CF-TAKEOUT-B6b the found order stays through the switch; a fresh visit shows the empty form" || ng "CF-TAKEOUT-B6b (kept $KEPT, English $EN)"
HX="" post $JG /takeout/status /takeout/status --data-urlencode "pickup=$P1" --data-urlencode "phone=1234" >/dev/null
answers "10 or 11 digits" && answers 'value="1234"' && ok "CF-TAKEOUT-B10 the status page says how a phone number is written" || ng "CF-TAKEOUT-B10 status page"

echo "== CF-TAKEOUT-B11 / B14: the cart"
takeout_enter $JG2; lang $JG2 en >/dev/null
add $JG2 $RED 18
HX=1 post $JG2 "/takeout/item/$RED/add" /takeout --data-urlencode "quantity=5" >/dev/null; answers "so we added 2 more" && PART=1 || PART=0
HX=1 post $JG2 "/takeout/item/$RED/add" /takeout --data-urlencode "quantity=1" >/dev/null; answers "already has 20" && answers "toast-refused" && FULL=1 || FULL=0
add $JG2 $RED 1; answers "already has 20" && PAGE=1 || PAGE=0
[ "$PART$FULL$PAGE" = "111" ] && ok "CF-TAKEOUT-B11 18 + 5 says 2 were added; a full line says so on the menu and on the dish page" || ng "CF-TAKEOUT-B11 (part $PART, full $FULL, page $PAGE)"
page $JG2 /takeout/cart; CL=$(field ${W}_page.html line_id)
HX=1 post $JG2 /takeout/cart/line /takeout/cart --data-urlencode "line_id=$CL" --data-urlencode "quantity=2" >/dev/null
[ "$(field ${W}_resp.html confirmed_total)" = "2166" ] && ! answers "cart-bar" && ok "CF-TAKEOUT-B14 a quantity change answers the lines and the badge only" || ng "CF-TAKEOUT-B14 (total '$(field ${W}_resp.html confirmed_total)')"

echo "== CF-TAKEOUT-B4 / B7: Order again"
HX=1 post $JG2 /takeout/cart/line /takeout/cart --data-urlencode "line_id=$CL" --data-urlencode "quantity=1" >/dev/null
add $JG2 $CUR 1 --data-urlencode "opt_$GRP="
checkout $JG2 FxtB4 "080${DAY}11" >/dev/null; O4=$(order_of FxtB4)
again() { HX="" post $JG2 "/takeout/reorder/$O4" /takeout; }
empty() { db "DELETE FROM cart_lines WHERE item_id IN ($RED, $CUR) AND cart_key IS NOT NULL" >/dev/null; }
db "UPDATE orders SET status = 'cancelled' WHERE id = ${O4:-0}" >/dev/null
TO=$(again); N=$(cart_of $JG2)
[ -n "$O4" ] && [ "$TO" = "303 /takeout/cart" ] && [ "$N" = "2" ] && ok "CF-TAKEOUT-B4a / B7 a cancelled order goes in whole, the dish without its optional choice too" || ng "CF-TAKEOUT-B4a / B7 (order '$O4', '$TO', lines $N)"
empty; db "UPDATE menu_items SET is_sold_out = true WHERE id = $CUR" >/dev/null
again >/dev/null; N=$(cart_of $JG2)
[ "$N" = "1" ] && shows "Added to your cart, except these" && shows "Curry $RUN" && ok "CF-TAKEOUT-B4b the sold-out dish is named, the rest is added" || ng "CF-TAKEOUT-B4b (lines $N)"
empty; db "UPDATE menu_items SET is_sold_out = true WHERE id = $RED" >/dev/null
again >/dev/null; N=$(cart_of $JG2)
[ "$N" = "0" ] && shows "Nothing was added to your cart" && ok "CF-TAKEOUT-B4c nothing could be added, and the cart says so" || ng "CF-TAKEOUT-B4c (lines $N)"
db "UPDATE menu_items SET is_sold_out = false WHERE id IN ($RED, $CUR)" >/dev/null

echo "== CF-TAKEOUT-B3: paying at pickup prints"
ready() { # name -> sets O, ready to hand over
  draft; put $RED 1; place $1; O=$(order_of $1)
  HX="" post $JM "/admin/orders/$O/advance" /admin/orders --data-urlencode "to=cooking" >/dev/null
  HX="" post $JM "/admin/orders/$O/advance" /admin/orders --data-urlencode "to=ready" >/dev/null
}
ready FxtB3a
page $JM /admin/orders; C=$(csrf ${W}_page.html)
for i in 1 2; do
  curl -s -b $JM -o /dev/null -X POST "$BASE/admin/orders/$O/advance" --data-urlencode "to=picked_up" --data-urlencode "method=cash" \
    --data-urlencode "tendered_yen=1100" --data-urlencode "$CTF=$C" &
  HANDS[$i]=$!
done
wait "${HANDS[@]}"
[ "$(paid $O)" = "cash/1083/1100/17" ] && [ "$(jobs $O)" = "1/1" ] && ok "CF-TAKEOUT-B3a / B3c cash, pressed twice at once: one payment, one receipt, one drawer job" || ng "CF-TAKEOUT-B3a / B3c (paid $(paid $O), receipt/drawer $(jobs $O))"
ready FxtB3b
HX="" post $JM "/admin/orders/$O/advance" /admin/orders --data-urlencode "to=picked_up" --data-urlencode "method=card_external" >/dev/null
[ "$(db1 "SELECT status FROM orders WHERE id = ${O:-0}")" = "picked_up" ] && [ "$(jobs $O)" = "1/0" ] && ok "CF-TAKEOUT-B3b card: one receipt, the drawer stays shut" || ng "CF-TAKEOUT-B3b (receipt/drawer $(jobs $O))"

draft
result
[ "$FAIL" = "0" ]
