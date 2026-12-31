#!/bin/bash
# Cancelling one dish of an order
# (workbook: docs/workbooks/WORKBOOK_LINE_CANCEL.md, LC-01..LC-14, LC-19).
BASE=${BASE:-http://127.0.0.1:3200}
. "$(dirname "$0")/lib.sh"

RUN=$(date +%Y%m%d-%H%M%S)
W=$(mktemp -d /tmp/t1_lc.XXXXXX); CAP=$W/cap; mkdir -p "$CAP"
JA=$W/admin.txt; G=$W/guest.txt
# Its own printer on its own port, as in test_tax.sh.
LCPORT=9109
python3 "$ROOT/scripts/fake_printer.py" "$CAP" $LCPORT >/dev/null 2>&1 & FPID=$!
trap 'kill $FPID 2>/dev/null; rm -rf "$W"' EXIT

post() { # jar url referrer-page [data args...] -> status; body in $W/resp.html
  local jar=$1 url=$2 ref=$3; shift 3
  curl -s -b "$jar" -c "$jar" "$BASE$ref" -o $W/page.html
  curl -s -b "$jar" -c "$jar" -o $W/resp.html -w '%{http_code}' -X POST "$BASE$url" "$@" \
    --data-urlencode "$CTF=$(csrf $W/page.html)" $(order_confirm "$url" $W/page.html)
}
check() { if eval "$2"; then ok "$1"; else ng "$1${3:+ ($(eval "echo \"$3\""))}"; fi; }
get() { curl -s -b $JA "$BASE$1" -o "$2"; }
add() { post $G "/item/$1/add" "/item/$1" --data-urlencode "quantity=$2" "${@:3}" >/dev/null; } # item qty [data...]
send() { post $G /order /cart >/dev/null; db1 "SELECT max(id) FROM orders WHERE table_session_id = $S AND split_from IS NULL"; }
line() { db1 "SELECT id FROM order_items WHERE order_id = $1 AND item_id = $2"; } # order item
lines() { db1 "SELECT string_agg(item_id || 'x' || quantity, ' ' ORDER BY item_id) FROM order_items WHERE order_id = $1"; }
status() { db1 "SELECT status || ' ' || total_yen FROM orders WHERE id = $1"; }
split() { db1 "SELECT id FROM orders WHERE split_from = $1 ORDER BY id DESC LIMIT 1"; }
splits() { db1 "SELECT count(*) FROM orders WHERE split_from = $1"; }
stock() { db1 "SELECT stock_quantity FROM menu_items WHERE id = $1"; }
cancel() { # order line:quantity:shown|all reason [screen] -> status
  local page=${4:-orders} what=()
  [ "$2" = all ] || what=(--data-urlencode "what=${2%%:*}:${2##*:}" --data-urlencode "quantity=$(echo "$2" | cut -d: -f2)")
  post $JA "/admin/orders/$1/cancel" "/admin/$page" "${what[@]}" --data-urlencode "reason=$3" --data-urlencode "ret=$page"
}
offers() { # page order -> its dishes' Cancel buttons: what|portions|question
  python3 - "$1" "$2" <<'P'
import re, sys, html
page = open(sys.argv[1]).read()
for form in re.findall(r'<form[^>]*action="/admin/orders/%s/cancel" class="dish-cancel".*?</form>' % sys.argv[2], page, re.S):
    get = lambda pattern: html.unescape(re.search(pattern, form).group(1))
    print(get(r'name="what" value="([^"]*)"'), get(r'data-confirm-portions="([^"]*)"'), get(r'hx-confirm="([^"]*)"'), sep="|")
P
}
slip() { # order-number drawn-dish-line -> the CANCELLED slip showing it
  local i f
  for i in $(seq 1 25); do
    for f in $(grep -l "Order #$1 " $(grep -l CANCELLED "$CAP"/conn_*.txt 2>/dev/null) /dev/null); do
      cap_drawn "$f" dish "$2" && { echo "$f"; return 0; }
    done
    sleep 1
  done
  return 1
}

echo "== setup"
admin_login $JA
db "UPDATE printer_settings SET kitchen_port = $LCPORT, counter_port = $LCPORT WHERE branch_id = $SUITE_BID" >/dev/null
CAT=$(create_category $JA "LC $RUN" "LC $RUN")
MOMO=$(create_item $JA "$CAT" "LCモモ $RUN" "Momo" 1100 10 kitchen)
CHAAT=$(create_item $JA "$CAT" "LCチャート $RUN" "Chaat" 770 10 kitchen)
BEER=$(create_item $JA "$CAT" "LCビール $RUN" "Beer" 600 10 counter)
db "UPDATE menu_items SET stock_quantity = 50 WHERE id IN ($MOMO, $CHAAT, $BEER)" >/dev/null
post $JA /admin/options /admin/options --data-urlencode "name=LC辛さ $RUN" --data-urlencode "name_en=Spice" >/dev/null
GID=$(db1 "SELECT id FROM option_groups WHERE name = 'LC辛さ $RUN'")
post $JA "/admin/options/$GID/values" "/admin/options/$GID/edit" --data-urlencode "name=激辛" --data-urlencode "name_en=Extra hot" --data-urlencode "price_delta_yen=50" --data-urlencode "display_order=1" >/dev/null
VAL=$(db1 "SELECT id FROM option_values WHERE group_id = $GID")
post $JA "/admin/items/$CHAAT/options/attach" "/admin/items/$CHAAT/options" --data-urlencode "group_id=$GID" --data-urlencode "display_order=1" >/dev/null
TOKEN=$(create_table $JA "LC-$RUN"); TID=$(db1 "SELECT id FROM dining_tables WHERE label = 'LC-$RUN'")
curl -s -b $G -c $G -L -o /dev/null "$BASE/t/$TOKEN"
S=$(db1 "SELECT id FROM table_sessions WHERE table_id = $TID")
OPT=(--data-urlencode "opt_$GID=$VAL" --data-urlencode "note=no onion")
add $MOMO 3; add $CHAAT 1 "${OPT[@]}"; add $BEER 1; O=$(send)
check "setup: one order, 3 momo, a chaat with an option and note, a beer" \
  '[ "$(status $O)" = "placed 4720" ] && [ "$(stock $MOMO) $(stock $CHAAT) $(stock $BEER)" = "47 49 49" ]' '$(status $O) / $(lines $O)'
LM=$(line $O $MOMO); LC=$(line $O $CHAAT); LB=$(line $O $BEER)
for i in $(seq 1 25); do [ "$(grep -l "Order #$O " "$CAP"/conn_*.txt 2>/dev/null | wc -l)" -ge 2 ] && break; sleep 1; done

echo "== LC-01: the choices"
get /admin/orders $W/o.html; get /admin/kitchen $W/k.html
offers $W/o.html $O > $W/o.opt; offers $W/k.html $O > $W/k.opt
WANT="$LM:3|3|Cancel Momo?
$LC:1|0|Cancel Chaat?
$LB:1|0|Cancel Beer?"
check "LC-01 Orders has a Cancel button on every dish, with its portions" '[ "$(cat $W/o.opt)" = "$WANT" ]' '$(cat $W/o.opt)'
check "LC-01 Kitchen has them on the kitchen's dishes" '[ "$(cat $W/k.opt)" = "$(echo "$WANT" | grep -v Beer)" ]' '$(cat $W/k.opt)'

echo "== LC-02..LC-05, LC-10: one dish"
cancel $O "$LC:1:1" "out of chutney" kitchen >/dev/null; X=$(split $O)
check "LC-02 the order keeps the others, the dish is cancelled" '[ "$(status $O)" = "placed 3900" ] && [ "$(lines $O)" = "${MOMO}x3 ${BEER}x1" ] && [ "$(status ${X:-0})" = "cancelled 820" ] && [ "$(lines ${X:-0})" = "${CHAAT}x1" ]' '$(status $O) $(lines $O) / $(status ${X:-0})'
check "LC-02 reason, staff event and audit entry" '[ "$(db1 "SELECT cancel_reason FROM orders WHERE id = ${X:-0}")" = "out of chutney" ] && [ "$(db1 "SELECT count(*) FROM order_status_events WHERE order_id = ${X:-0} AND to_status = '"'cancelled'"' AND staff_id IS NOT NULL")" = 1 ] && [ "$(db1 "SELECT detail FROM staff_audit_logs WHERE action = '"'order.line_cancel'"' AND target_id = $O")" = "1 × LCチャート $RUN: out of chutney" ]'
get "/admin/billing/$S" $W/b.html
check "LC-03 the bill drops by the dish: 3,900" 'grep -q "3,900" $W/b.html && ! grep -q "4,720" $W/b.html'
check "LC-04 only its stock comes back" '[ "$(stock $MOMO) $(stock $CHAAT) $(stock $BEER)" = "47 50 49" ]' '$(stock $MOMO) $(stock $CHAAT) $(stock $BEER)'
F=$(slip $O "Chaat x1")
check "LC-05 the slip: CANCELLED, the first order's number, that dish" '[ -n "$F" ]' '$(cap_plain "$(ls -t $CAP/conn_*.bin | head -1)" | tr -cd "[:print:]" | cut -c1-200)'
check "LC-10 its option is on the slip" 'grep -q "Extra hot" "${F:-/dev/null}"'
check "LC-05 one slip, at its own station" '[ "$(db1 "SELECT string_agg(target, '"','"') FROM print_jobs WHERE order_id = ${X:-0}")" = kitchen ]'
curl -s -b $G -c $G "$BASE/orders" -o $W/g.html
check "LC-02 the guest's page shows it as cancelled" 'tr -d "\n" < $W/g.html | grep -q ": ${X:-0} <span class=\"order-status\">[^<]*<" && ! grep -q ": $O <span" $W/g.html'

post $JA "/admin/print-jobs/$(db1 "SELECT id FROM print_jobs WHERE order_id = $O AND target = 'kitchen' ORDER BY id LIMIT 1")/reprint" /admin/orders >/dev/null
for i in $(seq 1 25); do R=$(grep -l "Order #$O " $(grep -l REPRINT "$CAP"/conn_*.txt 2>/dev/null) /dev/null | head -1); [ -n "$R" ] && break; sleep 1; done
check "LC-05 the order's own slip, printed again, no longer has the dish" '[ -n "$R" ] && cap_drawn $R dish "Momo x3" && ! cap_drawn $R dish "Chaat x1"'

echo "== LC-07, LC-06: a repeat, then portions"
cancel $O "$LC:1:1" "again" >/dev/null
check "LC-07 a repeated post cancels nothing more" '[ "$(splits $O)" = 1 ] && [ "$(status $O)" = "placed 3900" ]'
get /admin/orders $W/page.html; TK=$(csrf $W/page.html)
for i in 1 2; do
  curl -s -b $JA -o /dev/null -X POST "$BASE/admin/orders/$O/cancel" --data-urlencode "what=$LM:3" --data-urlencode "quantity=1" --data-urlencode "$CTF=$TK" &
  POSTS[$i]=$!
done; wait ${POSTS[1]} ${POSTS[2]}
X2=$(split $O)
check "LC-06 1 of 3, posted twice at once: 2 stay" '[ "$(splits $O)" = 2 ] && [ "$(status $O)" = "placed 2800" ] && [ "$(lines $O)" = "${MOMO}x2 ${BEER}x1" ] && [ "$(status ${X2:-0})" = "cancelled 1100" ] && [ "$(stock $MOMO)" = 48 ]' '$(splits $O) $(status $O) $(lines $O) stock $(stock $MOMO)'
F=$(slip $O "Momo x1")
check "LC-06 the slip says 1" '[ -n "$F" ]'

echo "== LC-09: refusals"
add $BEER 1; O2=$(send); L2=$(line $O2 $BEER)
cancel $O "" "x" >/dev/null; cancel $O "junk" "x" >/dev/null; cancel $O all "" >/dev/null; cancel $O "$L2:1:1" "x" >/dev/null; cancel $O "$LM:3:2" "x" >/dev/null
check "LC-09 no dish, a whole order without a reason, another order's line, too many" '[ "$(splits $O)" = 2 ] && [ "$(status $O) $(status $O2)" = "placed 2800 placed 600" ]'
get /admin/orders $W/o.html
check "LC-01 a single portion asks no quantity" '[ "$(offers $W/o.html $O2)" = "$L2:1|0|Cancel Beer?" ] && grep -q "/admin/orders/$O2/cancel" $W/o.html'

echo "== LC-08: the last dish is the order"
cancel $O2 "$L2:1:1" "x" >/dev/null
check "LC-08 the order itself is cancelled" '[ "$(status $O2)" = "cancelled 600" ] && [ "$(splits $O2)" = 0 ]'

echo "== LC-19, LC-09, LC-14: a reopened bill, a frozen one, and the payment"
post $JA "/admin/billing/$S/start" "/admin/billing/$S" >/dev/null
post $JA "/admin/billing/$S/discount" "/admin/billing/$S" --data-urlencode "kind=yen" --data-urlencode "value=300" >/dev/null
cancel $O "$LB:1:1" "frozen" >/dev/null
check "LC-09 a requested bill refuses" '[ "$(splits $O)" = 2 ] && [ "$(status $O)" = "placed 2800" ]' '$(status $O)'
post $JA "/admin/billing/$S/unlock" "/admin/billing/$S" --data-urlencode "reason=lc" >/dev/null
db "UPDATE orders SET bill_discount_yen = 300 WHERE id = $O" >/dev/null
cancel $O "$LB:1:1" "no beer" >/dev/null
check "LC-19 a table order with an old discount figure drops by the dish only" '[ "$(status $O)" = "placed 2200" ] && [ "$(stock $BEER)" = 50 ]' '$(status $O)'
check "LC-05 a drink's slip goes to the counter" '[ "$(db1 "SELECT string_agg(target, '"','"') FROM print_jobs WHERE order_id = $(split $O)")" = counter ]'
post $JA "/admin/orders/$O/advance" /admin/kitchen --data-urlencode "to=cooking" --data-urlencode "ret=kitchen" >/dev/null
cancel $O "$LM:1:2" "" kitchen >/dev/null
check "LC-02 a cooking order too, without a reason" '[ "$(status $O)" = "cooking 1100" ] && [ "$(db1 "SELECT detail FROM staff_audit_logs WHERE action = '"'order.line_cancel'"' AND target_id = $O ORDER BY id DESC LIMIT 1")" = "1 × LCモモ $RUN" ] && [ "$(lines $O)" = "${MOMO}x1" ]' '$(status $O)'
add $MOMO 2; O3=$(send); post $JA "/admin/orders/$O3/advance" /admin/kitchen --data-urlencode "to=cooking" --data-urlencode "ret=kitchen" >/dev/null
post $JA "/admin/orders/$O3/advance" /admin/kitchen --data-urlencode "to=ready" --data-urlencode "ret=kitchen" >/dev/null
CODE=$(cancel $O3 "$(line $O3 $MOMO):1:2" "x" kitchen)
check "LC-09 a ready order refuses" '[ "$(status $O3)" = "ready 2200" ] && [ "$(splits $O3)" = 0 ]' '$CODE $(status $O3)'
post $JA "/admin/billing/$S/start" "/admin/billing/$S" >/dev/null
post $JA "/admin/billing/$S/pay" "/admin/billing/$S" --data-urlencode "method=cash" --data-urlencode "tendered_yen=10000" >/dev/null
PAID=$(db1 "SELECT sum(amount_yen) FROM payments WHERE table_session_id = $S AND status = 'captured'")
NET=$(db1 "SELECT sum(oi.line_total_yen) FROM order_items oi JOIN orders o ON o.id = oi.order_id WHERE o.table_session_id = $S AND o.status NOT IN ('cancelled', 'voided')")
DISC=$(db1 "SELECT bill_discount_yen FROM table_sessions WHERE id = $S")
get /admin/reports $W/r.html
check "LC-14 the payment, the lines and the Day report agree" '[ -n "$PAID" ] && [ "$PAID" = "$((NET - DISC))" ] && grep -q "$(printf "%'"'"'d" $PAID 2>/dev/null || echo $PAID)\|$(echo $PAID | sed "s/\(...\)$/,\1/")" $W/r.html' '$PAID $NET $DISC'
check "LC-13 the cancelled dishes stay cancelled" '[ "$(db1 "SELECT count(*) FROM orders WHERE table_session_id = $S AND split_from IS NOT NULL AND status = '"'cancelled'"'")" = 4 ]'

echo "== LC-11, LC-12: takeout, discounts, whole order"
take() { # [place data...] -> order id
  post $JA /admin/counter-entry/place "/admin/counter-entry?mode=takeout" --data-urlencode "mode=takeout" --data-urlencode "name=LC Guest" --data-urlencode "phone=$PHONE" "$@" >/dev/null
  db1 "SELECT max(id) FROM orders WHERE kind = 'takeout' AND branch_id = $SUITE_BID AND split_from IS NULL"
}
tadd() { post $JA "/admin/counter-entry/item/$1/add" "/admin/counter-entry/item/$1?mode=takeout" --data-urlencode "mode=takeout" --data-urlencode "quantity=$2" "${@:3}" >/dev/null; }
PHONE=090$(date +%H%M%S)77
tadd $MOMO 1; tadd $BEER 2; T=$(take --data-urlencode "bill_discount_kind=percent" --data-urlencode "bill_discount_value=10")
tadd $MOMO 1; TB=$(take --data-urlencode "bill_discount_kind=percent" --data-urlencode "bill_discount_value=10")
sig() { db1 "SELECT total_yen || '/' || bill_discount_yen || '/' || coalesce((SELECT string_agg(tax_rate || ':' || discount_yen, ',' ORDER BY tax_rate) FROM order_discount_shares WHERE order_id = o.id), '-') FROM orders o WHERE id = $1"; }
check "setup: a takeout with 10% off" '[ "$(sig $T | cut -d/ -f1,2)" = "2070/230" ]' '$(sig $T)'
cancel $T "$(line $T $BEER):2:2" "no beer" >/dev/null
check "LC-11 what is left equals the same order placed without it" '[ "$(sig $T)" = "$(sig $TB)" ] && [ "$(status $T)" = "placed 990" ]' '$(sig $T) vs $(sig $TB)'
PN=$(db1 "SELECT pickup_number FROM orders WHERE id = $T")
takeout_enter $W/t; post $W/t /takeout/status /takeout/status --data-urlencode "pickup=$PN" --data-urlencode "phone=$PHONE" >/dev/null
check "LC-11 the status page finds the live order" 'grep -q "data-order-status=\"placed\" data-order-id=\"$T\"" $W/resp.html'
tadd $MOMO 2; tadd $BEER 1; T3=$(take)
LT=$(line $T3 $MOMO); db "UPDATE order_items SET discount_kind = 'yen', discount_value = 200, discount_yen = 200, line_total_yen = 2000 WHERE id = $LT; UPDATE orders SET total_yen = 2600 WHERE id = $T3" >/dev/null
get /admin/orders $W/o.html; offers $W/o.html $T3 > $W/o.opt
cancel $T3 "$LT:1:2" "part" >/dev/null; P1=$(status $T3); cancel $T3 "$LT:2:2" "whole" >/dev/null
check "LC-12 an item-discounted dish goes whole, at its discounted price" 'grep -q "^$LT:2|0|" $W/o.opt && [ "$P1" = "placed 2600" ] && [ "$(status $T3)" = "placed 600" ] && [ "$(status $(split $T3))" = "cancelled 2000" ]' '$P1 / $(status $T3)'
db "UPDATE orders SET status = 'awaiting_payment' WHERE id = $TB; UPDATE order_items SET quantity = 2 WHERE order_id = $TB" >/dev/null
get /admin/orders $W/o.html; cancel $TB "$(line $TB $MOMO):1:2" "x" >/dev/null
check "LC-09 an order waiting for its online payment is cancelled whole only" '[ "$(status $TB)" = "awaiting_payment 990" ] && [ "$(splits $TB)" = 0 ] && [ -z "$(offers $W/o.html $TB)" ]' '$(status $TB)'
db "UPDATE orders SET status = 'placed' WHERE id = $TB; UPDATE order_items SET quantity = 1 WHERE order_id = $TB" >/dev/null
cancel $TB all "whole" >/dev/null
check "LC-13 the whole order, as before" '[ "$(status $TB)" = "cancelled 990" ] && [ "$(splits $TB)" = 0 ]'
get /admin/audit $W/a.html
check "LC-02 the audit page words it" 'grep -q "cancelled part of" $W/a.html'
result
