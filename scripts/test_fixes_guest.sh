#!/bin/bash
# Guest fixes of 2026-12-29 (WORKBOOK_CAMPAIGN_FIXES, section 3).
# What only a screen can show (GUEST-B1, B2, B8, B10) is proven in a
# browser, not here.
BASE=http://127.0.0.1:3200
. "$(dirname "$0")/lib.sh"

RUN=$(date +%Y%m%d-%H%M%S)
W=/tmp/t1_fxg
JA=${W}_admin.txt; A=${W}_a.txt; B=${W}_b.txt; TK=${W}_tk.txt

spost() { # jar url referrer-page [data args...] -> code
  local jar=$1 url=$2 ref=$3; shift 3
  curl -s -b "$jar" "$BASE$ref" -o ${W}_spage.html
  local C=$(csrf ${W}_spage.html)
  local T=$(grep -o 'name="form_ticket" value="[^"]*"' ${W}_spage.html | head -1 | sed 's/.*value="//;s/"$//')
  curl -s -b "$jar" -c "$jar" -o ${W}_sresp.html -w '%{http_code}' -X POST "$BASE$url" "$@" \
    --data-urlencode "form_ticket=$T" --data-urlencode "$CTF=$C"
}
# A guest post from a page fetched now. Prints "code path"; the answer
# is in _resp.html.
gpost() { # jar url page [data args...]
  local jar=$1 url=$2 ref=$3; shift 3
  curl -s -b "$jar" -c "$jar" "$BASE$ref" -o ${W}_page.html
  send_from "$jar" "$url" ${W}_page.html "$@" $(order_confirm "$url" ${W}_page.html)
}
# The same from a page saved earlier: what a phone does whose screen is
# older than the cart.
send_from() { # jar url saved-page [data args...]
  local jar=$1 url=$2 page=$3; shift 3
  curl -s -b "$jar" -c "$jar" -o ${W}_resp.html -w '%{http_code} %{redirect_url}' -X POST "$BASE$url" "$@" \
    --data-urlencode "$CTF=$(csrf "$page")" | sed "s|$BASE||"
}
# The same as the page's own background request; headers in _hdr.txt.
hpost() { # jar url page [data args...]
  local jar=$1 url=$2 ref=$3; shift 3
  curl -s -b "$jar" -c "$jar" "$BASE$ref" -o ${W}_page.html
  : > ${W}_resp.html
  curl -s -b "$jar" -c "$jar" -D ${W}_hdr.txt -o ${W}_resp.html -H 'HX-Request: true' -X POST "$BASE$url" "$@" \
    --data-urlencode "$CTF=$(csrf ${W}_page.html)"
}
page() { curl -s -b "$1" -c "$1" "$BASE$2" -o ${W}_page.html; } # jar path
shows() { grep -qF -- "$1" ${W}_page.html; }
answers() { grep -qF -- "$1" ${W}_resp.html; }
sent_to() { tr -d '\r' < ${W}_hdr.txt | grep -qi "^hx-redirect: $1\$"; }
field() { grep -o "name=\"$2\" value=\"[^\"]*\"" "$1" | head -1 | sed 's/.*value="//; s/"$//'; } # page name
# What the review sheet of a saved cart page posts.
sheet_of() { # saved-page
  printf -- '--data-urlencode cart_signature=%s ' "$(field "$1" cart_signature)"
  [ -n "$(field "$1" confirmed_total)" ] && printf -- '--data-urlencode confirmed_total=%s' "$(field "$1" confirmed_total)"
}
lang() { gpost "$1" /lang /menu --data-urlencode "lang=$2" >/dev/null; }
scan() { curl -s -b "$1" -c "$1" -o /dev/null "$BASE/t/$2"; } # jar token
add() { gpost "$1" "/item/$2/add" "/item/$2" --data-urlencode "quantity=$3" "${@:4}" >/dev/null; } # jar item qty
visit_of() { db1 "SELECT s.id FROM table_sessions s JOIN dining_tables t ON t.id = s.table_id WHERE t.label = '$1' ORDER BY s.id DESC LIMIT 1"; }
table_of() { db1 "SELECT id FROM dining_tables WHERE label = '$1' ORDER BY id DESC LIMIT 1"; }
orders_in() { db1 "SELECT count(*) FROM orders WHERE table_session_id = $1"; }
held() { db1 "SELECT coalesce(sum(quantity), 0) FROM cart_lines WHERE table_session_id = $1 AND item_id = $2"; } # visit item
line_of() { db1 "SELECT id FROM cart_lines WHERE table_session_id = $1 AND item_id = $2 ORDER BY id DESC LIMIT 1"; }
empty_cart() { db "DELETE FROM cart_lines WHERE table_session_id = $1" >/dev/null; }
price() { db "UPDATE menu_items SET price_yen = $2 WHERE id = $1" >/dev/null; }
mkgroup() { # name name_en -> id, with one value
  spost $JA /admin/options /admin/options --data-urlencode "name=$1" --data-urlencode "name_en=$2" \
    --data-urlencode "selection_kind=single" >/dev/null
  local id=$(db1 "SELECT id FROM option_groups WHERE name = '$1' ORDER BY id DESC LIMIT 1")
  spost $JA "/admin/options/$id/values" "/admin/options/$id/edit" --data-urlencode "name=辛口" --data-urlencode "name_en=Hot" \
    --data-urlencode "price_delta_yen=0" --data-urlencode "display_order=1" >/dev/null
  echo "$id"
}
attach() { # item group [required]
  local more=(); [ -n "$3" ] && more=(--data-urlencode "is_required=1")
  spost $JA "/admin/items/$1/options/attach" "/admin/items/$1/options" --data-urlencode "group_id=$2" \
    --data-urlencode "display_order=1" --data-urlencode "is_required_marker=1" "${more[@]}" >/dev/null
}

rm -f $A $B $TK
admin_login $JA
CAT=$(create_category $JA "FXG品 $RUN" "FXG $RUN")
SAM=$(create_item $JA "$CAT" "サモサ $RUN" "Samosa $RUN" 500 10 kitchen)
KUL=$(create_item $JA "$CAT" "クルフィ $RUN" "Kulfi $RUN" 300 10 kitchen)
CUR=$(create_item $JA "$CAT" "カレー $RUN" "Curry $RUN" 900 10 kitchen)
SET=$(create_item $JA "$CAT" "定食 $RUN" "Set $RUN" 1200 10 kitchen)
GOPT=$(mkgroup "辛さ $RUN" "Spice $RUN"); GREQ=$(mkgroup "ナン $RUN" "Bread $RUN")
attach "$CUR" "$GOPT"; attach "$SET" "$GREQ" 1
HOT=$(db1 "SELECT id FROM option_values WHERE group_id = ${GOPT:-0} LIMIT 1")
L="FXG-$RUN"; L2="FXG2-$RUN"; L3="FXG3-$RUN"
TOK=$(create_table $JA "$L"); TOK2=$(create_table $JA "$L2"); TOK3=$(create_table $JA "$L3")
scan $A "$TOK"; scan $B "$TOK"; V=$(visit_of "$L")
lang $A en; lang $B ja
if [ -n "$SAM" ] && [ -n "$KUL" ] && [ -n "$HOT" ] && [ -n "$GREQ" ] && [ -n "$V" ] \
   && [ "$(db1 "SELECT count(*) FROM table_session_phones WHERE table_session_id = ${V:-0}")" = "2" ]; then
  ok "setup: four dishes, two option groups, two phones (EN, JA) at one table"
else ng "setup (items $SAM $KUL $CUR $SET, groups $GOPT $GREQ, visit $V)"; result; exit 1; fi

echo "== The total the guest confirmed (CF-D3)"
add $A $SAM 1; page $A /cart; cp ${W}_page.html ${W}_sheet.html
price $SAM 600
send_from $A /order ${W}_sheet.html $(sheet_of ${W}_sheet.html) >/dev/null
if [ "$(orders_in $V)" = "0" ] && answers "The total has changed" && answers 'name="confirmed_total" value="600"'; then
  ok "CF-ADMIN-B1a price up after the review sheet: nothing ordered, the new total is shown"
else ng "CF-ADMIN-B1a price up (orders $(orders_in $V))"; fi
cp ${W}_resp.html ${W}_sheet.html
send_from $A /order ${W}_sheet.html $(sheet_of ${W}_sheet.html) >/dev/null
O1=$(db1 "SELECT id FROM orders WHERE table_session_id = $V ORDER BY id DESC LIMIT 1")
[ "$(db1 "SELECT total_yen FROM orders WHERE id = ${O1:-0}")" = "600" ] && [ "$(orders_in $V)" = "1" ] \
  && ok "CF-ADMIN-B1a sending again from that page orders once, at 600" || ng "CF-ADMIN-B1a confirm again (orders $(orders_in $V))"
add $A $SAM 1; page $A /cart; cp ${W}_page.html ${W}_sheet.html
price $SAM 500
send_from $A /order ${W}_sheet.html $(sheet_of ${W}_sheet.html) >/dev/null
[ "$(orders_in $V)" = "1" ] && answers "The total has changed" \
  && ok "CF-ADMIN-B1b price down: the same, nothing ordered" || ng "CF-ADMIN-B1b price down (orders $(orders_in $V))"
page $A /cart; cp ${W}_page.html ${W}_sheet.html
send_from $A /order ${W}_sheet.html >/dev/null; N1=$(orders_in $V); M1=$(grep -c "has not been sent yet" ${W}_resp.html)
send_from $A /order ${W}_sheet.html --data-urlencode "confirmed_total=5.00" >/dev/null
[ "$N1" = "1" ] && [ "$M1" -ge 1 ] && [ "$(orders_in $V)" = "1" ] && answers "has not been sent yet" \
  && ok "CF-ADMIN-B1c no total, or an unreadable one: nothing ordered, asked to confirm" || ng "CF-ADMIN-B1c no total (orders $N1, $(orders_in $V))"

echo "== Two phones, one cart"
page $A /cart; cp ${W}_page.html ${W}_pa.html; page $B /cart; cp ${W}_page.html ${W}_pb.html
send_from $A /order ${W}_pa.html $(sheet_of ${W}_pa.html) >/dev/null
TO=$(send_from $B /order ${W}_pb.html $(sheet_of ${W}_pb.html)); page $B /orders
[ "$(orders_in $V)" = "2" ] && [ "$TO" = "303 /orders" ] && shows "このご注文は、すでに送信済みです。" \
  && ok "CF-GUEST-B9a the slower of two phones lands on Orders and reads that the order went in" \
  || ng "CF-GUEST-B9a second sender (orders $(orders_in $V), answer '$TO')"

add $A $SAM 2; LN=$(line_of $V $SAM); page $A /cart; SHOWN=$(field ${W}_page.html shown)
gpost $B /cart/line /cart --data-urlencode "line_id=$LN" --data-urlencode "quantity=5" --data-urlencode "shown=2" >/dev/null
hpost $A /cart/line /menu --data-urlencode "line_id=$LN" --data-urlencode "quantity=3" --data-urlencode "shown=${SHOWN:-2}"
if [ "$(held $V $SAM)" = "5" ] && [ "$SHOWN" = "2" ] && answers "had already changed this to 5" && answers 'name="shown" value="5"'; then
  ok "CF-GUEST-B7 a change made from an old quantity keeps the other phone's 5 and says so"
else ng "CF-GUEST-B7 lost change (holds $(held $V $SAM), page showed '$SHOWN')"; fi
hpost $A /cart/line /menu --data-urlencode "line_id=$LN" --data-urlencode "quantity=4" --data-urlencode "shown=5"
[ "$(held $V $SAM)" = "4" ] && ! answers "had already changed" \
  && ok "CF-GUEST-B7 a change made from the current quantity applies" || ng "CF-GUEST-B7 plain change (holds $(held $V $SAM))"
empty_cart $V

echo "== The limit of 20"
add $A $SAM 1
hpost $A "/item/$SAM/add" /menu --data-urlencode "quantity=20"; P=$(grep -c "so we added 19 more" ${W}_resp.html)
hpost $A "/item/$SAM/add" /menu --data-urlencode "quantity=5"
if [ "$P" = "1" ] && answers "Not added: your cart already has 20" && answers "toast-refused" && [ "$(held $V $SAM)" = "20" ]; then
  ok "CF-GUEST-B5 1 + 20 says 19 were added; 20 + 5 says none were; the cart holds 20"
else ng "CF-GUEST-B5 limit (partial $P, holds $(held $V $SAM))"; fi
gpost $B "/item/$SAM/add" "/item/$SAM" --data-urlencode "quantity=1" >/dev/null
answers "上限の20点がすでにカートに入っています" && ok "CF-GUEST-B5 the item page says so too (JA)" || ng "CF-GUEST-B5 item page at the limit"
empty_cart $V

echo "== Refusals name the dish and the option group"
add $A $KUL 1; add $A $SAM 1; N0=$(orders_in $V)
db "UPDATE menu_items SET is_sold_out = true WHERE id = $KUL" >/dev/null
gpost $A /order /cart >/dev/null
answers "Sorry, “Kulfi $RUN” is not available right now." && ! answers "「クルフィ" && EN1=1 || EN1=0
MARKED=$(grep -c 'cart-line is-unavailable' ${W}_resp.html)
gpost $B /order /cart >/dev/null
answers "申し訳ありません。「クルフィ $RUN」は現在ご注文いただけません。" && JA1=1 || JA1=0
[ "$EN1$JA1" = "11" ] && [ "$MARKED" = "1" ] && [ "$(orders_in $V)" = "$N0" ] \
  && ok "CF-GUEST-B6 the refusal names the dish in the guest's language, one line is marked, nothing ordered" \
  || ng "CF-GUEST-B6 sold-out refusal (EN $EN1 JA $JA1 marked $MARKED orders $N0 -> $(orders_in $V))"
gpost $A "/item/$SET/add" "/item/$SET" --data-urlencode "quantity=1" >/dev/null
answers "Please choose an option for “Bread $RUN”." && EN2=1 || EN2=0
gpost $B "/item/$SET/add" "/item/$SET" --data-urlencode "quantity=1" >/dev/null
answers "「ナン $RUN」を選択してください。" && JA2=1 || JA2=0
[ "$EN2$JA2" = "11" ] && [ "$(held $V $SET)" = "0" ] \
  && ok "CF-ADMIN-B11 an unchosen required option is named in the guest's language" || ng "CF-ADMIN-B11 option group (EN $EN2 JA $JA2)"
empty_cart $V

echo "== Order again, and the orders page"
db "UPDATE menu_items SET is_sold_out = false WHERE id = $KUL" >/dev/null
add $A $CUR 1 --data-urlencode "opt_$GOPT=$HOT" --data-urlencode "note=no nuts $RUN"; add $A $CUR 1; gpost $A /order /cart >/dev/null
O2=$(db1 "SELECT id FROM orders WHERE table_session_id = $V ORDER BY id DESC LIMIT 1")
page $A /orders
FIRST=$(grep -o '/orders/[0-9]*/reorder' ${W}_page.html | head -1)
if [ "$FIRST" = "/orders/$O2/reorder" ] && [ "$O2" -gt "$O1" ] && shows "Spice $RUN: Hot" && shows "no nuts $RUN"; then
  ok "CF-GUEST-B12 the newest round comes first; its lines show the option and the note"
else ng "CF-GUEST-B12 orders page (first $FIRST, newest $O2)"; fi
gpost $A "/orders/$O2/reorder" /orders >/dev/null; page $A /orders
[ "$(held $V $CUR)" = "2" ] && ! shows "can&#39;t be ordered right now" && ! shows "can't be ordered right now" \
  && ok "CF-TAKEOUT-B4g a dish whose optional choice was left open comes back with the rest" \
  || ng "CF-TAKEOUT-B4g optional choice (holds $(held $V $CUR) of 2)"
empty_cart $V
add $A $KUL 1; add $A $SAM 1; gpost $A /order /cart >/dev/null
O3=$(db1 "SELECT id FROM orders WHERE table_session_id = $V ORDER BY id DESC LIMIT 1")
db "UPDATE menu_items SET is_sold_out = true WHERE id = $KUL" >/dev/null
gpost $A "/orders/$O3/reorder" /orders >/dev/null; page $A /orders
shows "Added to your cart, except these" && shows "right now: Kulfi $RUN" && [ "$(held $V $SAM)" = "1" ] && SOME=1 || SOME=0
empty_cart $V
db "UPDATE menu_items SET is_sold_out = true WHERE id = $SAM" >/dev/null
gpost $A "/orders/$O3/reorder" /orders >/dev/null; page $A /orders
shows "Nothing was added to your cart." && NONE=1 || NONE=0
db "UPDATE menu_items SET is_sold_out = false WHERE id IN ($SAM, $KUL)" >/dev/null
[ "$SOME$NONE" = "11" ] && ok "CF-TAKEOUT-B4g what is left out is named, and 'nothing was added' is said" || ng "CF-TAKEOUT-B4g left out (some $SOME none $NONE)"

echo "== The staff call"
gpost $A /call-staff /menu --data-urlencode "reason=water" >/dev/null
curl -s -b $B -H 'HX-Request: true' "$BASE/call-staff" -o ${W}_page.html
shows 'data-call-state="open:water"' && shows "call-staff-active" && ON=1 || ON=0
CALL=$(db1 "SELECT id FROM staff_calls WHERE table_session_id = $V AND resolved_at IS NULL")
spost $JA "/admin/calls/${CALL:-0}/resolve" /admin/service --data-urlencode "ret=service" >/dev/null
curl -s -b $B -H 'HX-Request: true' "$BASE/call-staff" -o ${W}_page.html
shows 'data-call-state=""' && ! shows "call-staff-active" && ! shows "is-sent" && OFF=1 || OFF=0
CODE=$(curl -s -o /dev/null -w '%{http_code}' -H 'HX-Request: true' "$BASE/call-staff")
[ -n "$CALL" ] && [ "$ON$OFF" = "11" ] && [ "$CODE" = "286" ] \
  && ok "CF-GUEST-B3 the page can ask how the call stands; after staff resolve it every reason is free again; a phone without a table is told to stop" \
  || ng "CF-GUEST-B3 call state (call $CALL open $ON resolved $OFF stranger $CODE)"

echo "== Language switch and the error page"
R1=$(gpost $A /lang /menu --data-urlencode "lang=en" --data-urlencode "next=/item/$SAM/add")
R2=$(gpost $A /lang /menu --data-urlencode "lang=en" --data-urlencode "next=//example.com/menu")
R3=$(gpost $A /lang /menu --data-urlencode "lang=en" --data-urlencode "next=/item/1/../../admin")
[ "$R1|$R2|$R3" = "303 /item/$SAM|303 /menu|303 /menu" ] \
  && ok "CF-GUEST-B11 the switch goes back to the item page, never off the menu's own pages" || ng "CF-GUEST-B11 switch ($R1|$R2|$R3)"
SHOP=$(db1 "SELECT p.shop_name FROM shop_profile p JOIN branches b ON b.id = p.branch_id WHERE b.id = 1")
page $A "/item/$SAM/add"
[ -n "$SHOP" ] && shows "<p class=\"error-shop-name\">$SHOP</p>" && ok "CF-GUEST-B11 an error page is headed with the shop's own name" \
  || ng "CF-GUEST-B11 error page name ($(grep -o 'error-shop-name">[^<]*' ${W}_page.html))"
takeout_enter $TK
T1=$(gpost $TK /takeout/lang /takeout --data-urlencode "lang=en" --data-urlencode "next=/takeout/done?pickup=T-012")
T2=$(gpost $TK /takeout/lang /takeout --data-urlencode "lang=en" --data-urlencode "next=/takeout/done?pickup=<b>")
[ "$T1|$T2" = "303 /takeout/done?pickup=T-012|303 /takeout/done" ] \
  && ok "CF-TAKEOUT-B6g the switch keeps the pickup number, and only a pickup number" || ng "CF-TAKEOUT-B6g switch ($T1|$T2)"

echo "== The bill"
gpost $A /bill/request /bill >/dev/null
gpost $A "/orders/$O3/reorder" /orders >/dev/null; page $A /orders
shows "The bill is being processed" && [ "$(held $V $SAM)" = "0" ] \
  && ok "CF-GUEST-B9b Order again while the bill is settled speaks about the bill" || ng "CF-GUEST-B9b frozen order again"
spost $JA "/admin/billing/$V/pay" "/admin/billing/$V" --data-urlencode "method=cash" --data-urlencode "tendered_yen=100000" >/dev/null
page $A /menu
[ "$(db1 "SELECT status FROM table_sessions WHERE id = $V")" = "closed" ] && shows "To order again, scan the QR code on your table, or ask our staff." \
  && ok "CF-GUEST-B9c a paid visit's menu says a new scan works" || ng "CF-GUEST-B9c paid menu"
spost $JA "/admin/billing/$V/void" "/admin/billing/$V" --data-urlencode "reason=FXG $RUN" >/dev/null
page $A /bill
if [ -n "$(db1 "SELECT voided_at FROM table_sessions WHERE id = $V")" ] && shows "This bill was cancelled" && ! shows "fully paid"; then
  ok "CF-D7g the guest's page of a voided bill says cancelled, not paid"
else ng "CF-D7g voided bill (voided '$(db1 "SELECT voided_at FROM table_sessions WHERE id = $V")')"; fi

echo "== A phone that lost its table"
lost() { # name: every action of phone A goes to the scan-again page
  local bad="" url
  for url in "/item/$SAM/add|quantity=1" "/cart/line|quantity=1" "/call-staff|reason=water" "/bill/request|x=1"; do
    hpost $A "${url%%|*}" /menu --data-urlencode "${url##*|}" --data-urlencode "line_id=1"
    sent_to /scan-again && [ ! -s ${W}_resp.html ] || bad="$bad ${url%%|*}"
  done
  page $A /scan-again
  shows "<h1>Please scan the QR code again</h1>" || bad="$bad page"
  [ -z "$bad" ] && [ "$(held $VL $SAM)" = "0" ] \
    && [ "$(db1 "SELECT count(*) FROM staff_calls WHERE table_session_id = $VL")" = "0" ] \
    && [ "$(db1 "SELECT status FROM table_sessions WHERE id = $VL")" = "open" ] \
    && ok "CF-GUEST-B4 $1: add, stepper, call and bill all lead to 'Please scan the QR code again'; nothing is done" \
    || ng "CF-GUEST-B4 $1 (not sent there:${bad:- none}; holds $(held $VL $SAM))"
}
scan $A "$TOK2"; VL=$(visit_of "$L2")
spost $JA "/admin/table-sessions/$VL/phones/reset" "/admin/billing/$VL" >/dev/null
lost "phones reset"
scan $A "$TOK2"; spost $JA "/admin/tables/$(table_of "$L2")/regenerate" /admin/tables >/dev/null
lost "QR code made anew"
scan $A "$TOK3"; VL=$(visit_of "$L3")
spost $JA "/admin/tables/$(table_of "$L3")/active" /admin/tables --data-urlencode "active=0" >/dev/null
lost "table taken out of use"

for T in "$L" "$L2"; do
  spost $JA "/admin/tables/$(table_of "$T")/active" /admin/tables --data-urlencode "active=0" >/dev/null
done
result
[ "$FAIL" = "0" ]
