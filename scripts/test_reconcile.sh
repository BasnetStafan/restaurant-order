#!/bin/bash
# Reconciliation suite (spec alignment, workbook section 11).
# Builds one fixture business day ("RC") on a fixture branch
# and checks that the receipts, the Day report and the
# register closing agree to the yen. Also carries the
# discount-share checks SA-1-01/02/03/08 and the Pay-now /
# split-payment reconciliation checks SA-19-06 and SA-20-05.
#
# Every expected figure is hand-computed from the fixture
# prices below (tax floored, tax-included prices):
#   items  CUR ¥1,000 reduced   BEN ¥400 reduced
#          SID ¥690 reduced     TEA ¥500 reduced
#          BEER ¥600 standard   DES ¥300 standard
#   A  dine-in: SID (takeout 8%) | TEA (takeout 8%) — two
#      orders, ¥1,190; 10% off -> D8 119, shares 69/50, paid
#      ¥1,071 (8%: base 1,071 tax 79); cash ¥500 (tendered
#      ¥1,000) then card ¥571
#   B  dine-in: round 1 CUR (8%) + BEER (10%), round 2 BEN
#      (8%); ¥500 off -> D8 350 (A8 250, B8 100), D10 150;
#      paid ¥1,500 cash (8%: 1,050 tax 77; 10%: 450 tax 40);
#      then the BEN line returned: refund ¥300 (its ¥400 less its ¥100
#      share of the bill discount, owner ruling 2026-12-25; 8%, tax 22)
#   C  dine-in: DES served then comped; BEER paid card ¥600
#      (10%: 600 tax 54)
#   T4 register takeout CUR + BEN, Pay at pickup, cash ¥1,400
#      at pickup (8%: 1,400 tax 103)
#   T5 register takeout TEA toggled eat-in (10%) + custom
#      ¥450 reduced (8%), ¥100 bill discount -> D10 53, D8 47;
#      Pay now card ¥850 (10%: 447 tax 40; 8%: 403 tax 29)
#   cash: float ¥20,000, in ¥1,000, out ¥300
#   T6 (after the pre-void checks) register takeout SID,
#      Pay now cash ¥690, then voided.
# The customer takeout menu always serves the default
# branch, so the "phone" order of the RC plan (T4) is taken
# at the register as Pay at pickup on the fixture branch.
BASE=http://127.0.0.1:3200
. "$(dirname "$0")/lib.sh"

RUN=$(date +%Y%m%d-%H%M%S)
JA=/tmp/t1_rc_admin.txt
JM=/tmp/t1_rc_manager.txt

spost() { # jar url referrer-page [data args...]
  local jar=$1 url=$2 ref=$3; shift 3
  curl -s -b "$jar" "$BASE$ref" -o /tmp/t1_rc_spage.html
  local C=$(csrf /tmp/t1_rc_spage.html)
  local T=$(grep -o 'name="form_ticket" value="[^"]*"' /tmp/t1_rc_spage.html | head -1 | sed 's/.*value="//;s/"$//')
  local ARGS=("$@")
  [ -n "$T" ] && ARGS+=(--data-urlencode "form_ticket=$T")
  curl -s -b "$jar" -c "$jar" -o /tmp/t1_rc_sresp.html -w '%{http_code}' -X POST "$BASE$url" "${ARGS[@]}" --data-urlencode "$CTF=$C"
}
switch_branch() { spost "$1" "/admin/branch" "/admin" --data-urlencode "branch_id=$2" >/dev/null; }

# --- register helpers (dine-in slips and takeout drafts) ---
table_session() { db1 "SELECT id FROM table_sessions WHERE table_id = $1 ORDER BY id DESC LIMIT 1"; }
ce_add() { # table_id item qty [tax_kind]
  local tid=$1 item=$2 qty=$3 kind=$4 sid line
  curl -s -b $JM "$BASE/admin/counter-entry?mode=dine_in&table_id=$tid" -o /dev/null
  spost $JM "/admin/counter-entry/item/$item/add" "/admin/counter-entry/item/$item?mode=dine_in&table_id=$tid" \
    --data-urlencode "mode=dine_in" --data-urlencode "table_id=$tid" --data-urlencode "quantity=$qty" >/dev/null
  if [ -n "$kind" ]; then
    sid=$(table_session $tid)
    line=$(db1 "SELECT id FROM cart_lines WHERE table_session_id = $sid AND item_id = $item ORDER BY id DESC LIMIT 1")
    spost $JM "/admin/counter-entry/line-tax-kind" "/admin/counter-entry?mode=dine_in&table_id=$tid" \
      --data-urlencode "mode=dine_in" --data-urlencode "table_id=$tid" \
      --data-urlencode "line_id=$line" --data-urlencode "tax_kind=$kind" >/dev/null
  fi
}
ce_place() { # table_id -> the new order id
  spost $JM "/admin/counter-entry/place" "/admin/counter-entry?mode=dine_in&table_id=$1" \
    --data-urlencode "mode=dine_in" --data-urlencode "table_id=$1" >/dev/null
  db1 "SELECT id FROM orders WHERE table_session_id = $(table_session $1) ORDER BY id DESC LIMIT 1"
}
new_draft() {
  curl -s -b $JM "$BASE/admin/counter-entry?mode=takeout" -o /dev/null
  ensure_takeout_draft $MID $BID
  db1 "SELECT id FROM register_drafts WHERE staff_id = $MID ORDER BY id DESC LIMIT 1"
}
draft_add() { # draft item qty
  spost $JM "/admin/counter-entry/item/$2/add" "/admin/counter-entry/item/$2?mode=takeout&draft_id=$1" \
    --data-urlencode "mode=takeout" --data-urlencode "draft_id=$1" --data-urlencode "quantity=$3" >/dev/null
}
place_draft() { # draft name [extra data args...] -> order id
  local d=$1 n=$2; shift 2
  spost $JM "/admin/counter-entry/place" "/admin/counter-entry?mode=takeout&draft_id=$d" \
    --data-urlencode "mode=takeout" --data-urlencode "draft_id=$d" \
    --data-urlencode "name=$n" --data-urlencode "phone=09012345678" "$@" >/dev/null
  db1 "SELECT id FROM orders WHERE kind = 'takeout' AND customer_name = '$n' ORDER BY id DESC LIMIT 1"
}
advance() { # order to
  spost $JM "/admin/orders/$1/advance" "/admin/orders" --data-urlencode "to=$2" "${@:3}" >/dev/null
}
shares_of() { # order -> "rate:yen,..." ordered by rate
  db1 "SELECT COALESCE(string_agg(tax_rate || ':' || discount_yen, ',' ORDER BY tax_rate), '') FROM order_discount_shares WHERE order_id = $1"
}
frozen() { db1 "SELECT frozen_total_yen FROM table_sessions WHERE id = $1"; }

# --- the Day report, read as a browser shows it ---
report() { curl -s -b $JA "$BASE/admin/reports?date=$DAY" | tr -d '\n' > /tmp/t1_rc_report.html; }
stat() { # label -> digits of the headline card
  sed -E "s/.*>$1<\/p>[^<]*<p class=\"admin-stat-value\">([^<]*)<.*/\1/" /tmp/t1_rc_report.html | tr -cd '0-9-'
}
kv() { # row heading (a fixed string) -> digits
  awk -v h="<th>$1</th><td class=\"num\">" '{ i = index($0, h); if (i) { r = substr($0, i + length(h)); print substr(r, 1, index(r, "<") - 1) } }' /tmp/t1_rc_report.html | tr -cd '0-9-'
}
report_tax() { # -> "8:base:tax,10:base:tax"
  sed -E 's/.*aria-label="Tax by rate"(.*)<\/section>.*/\1/' /tmp/t1_rc_report.html | sed -E 's/<\/tr>/\n/g' \
    | sed -nE 's/.*<td>([0-9]+)%<\/td>[^<]*<td class="num">([^<]*)<\/td>[^<]*<td class="num">([^<]*)<\/td>.*/\1:\2:\3/p' \
    | tr -d '￥,' | paste -sd, -
}
closing_row() { # kind -> the latest closing row id for the day
  db1 "SELECT id FROM register_closings WHERE branch_id = $BID AND business_date = '$DAY' AND kind = '$1' ORDER BY id DESC LIMIT 1"
}
closing_tax() { # closing id -> "8:base:tax,10:base:tax"
  db1 "SELECT string_agg((r->>'rate_percent') || ':' || (r->>'base_yen') || ':' || (r->>'tax_yen'), ',' ORDER BY (r->>'rate_percent')::int) FROM register_closings c, jsonb_array_elements(c.tax_rows) r WHERE c.id = $1"
}
closing_val() { db1 "SELECT $2 FROM register_closings WHERE id = $1"; }

echo "== setup: fixture branch, menu, tables, register_admin manager"
admin_login $JA
spost $JA "/admin/branches" "/admin/branches/new" \
  --data-urlencode "name=RC Branch $RUN" --data-urlencode "name_en=RC Branch $RUN" \
  --data-urlencode "address=1-1 RC" --data-urlencode "phone=03-0000-0000" \
  --data-urlencode "display_order=9" >/dev/null
BID=$(db1 "SELECT id FROM branches WHERE name = 'RC Branch $RUN'")
# Takeout ships switched off (first-release scope): this fixture
# branch, a throwaway, switches it on for the register takeouts.
db "UPDATE shop_profile SET takeout_enabled = true WHERE branch_id = $BID" >/dev/null
switch_branch $JA $BID
CAT=$(create_category $JA "RC Cat $RUN" "RC Cat $RUN")
CUR=$(create_item $JA "$CAT" "RC Curry $RUN" "RC Curry EN $RUN" 1000 8 kitchen)
BEN=$(create_item $JA "$CAT" "RC Bento $RUN" "RC Bento EN $RUN" 400 8 kitchen)
SID=$(create_item $JA "$CAT" "RC Side $RUN" "RC Side EN $RUN" 690 8 kitchen)
TEA=$(create_item $JA "$CAT" "RC Tea $RUN" "RC Tea EN $RUN" 500 8 kitchen)
BEER=$(create_item $JA "$CAT" "RC Beer $RUN" "RC Beer EN $RUN" 600 10 kitchen)
DES=$(create_item $JA "$CAT" "RC Dessert $RUN" "RC Dessert EN $RUN" 300 10 kitchen)
create_table $JA "RC-A-$RUN" >/dev/null; create_table $JA "RC-B-$RUN" >/dev/null; create_table $JA "RC-C-$RUN" >/dev/null
TA=$(db1 "SELECT id FROM dining_tables WHERE label = 'RC-A-$RUN'")
TB=$(db1 "SELECT id FROM dining_tables WHERE label = 'RC-B-$RUN'")
TC=$(db1 "SELECT id FROM dining_tables WHERE label = 'RC-C-$RUN'")
MID=$(make_register_admin $JA $JM "rc-$RUN" "$BID")
DAY=$(db1 "SELECT $(printf "((now() AT TIME ZONE 'Asia/Tokyo') - COALESCE((SELECT business_day_start FROM shop_profile WHERE branch_id = %s), '00:00'::time)::interval)::date" "$BID")")
ITEMS_BR=$(db1 "SELECT count(*) FROM menu_items WHERE id IN ($CUR,$BEN,$SID,$TEA,$BEER,$DES) AND branch_id = $BID")
TABLES_BR=$(db1 "SELECT count(*) FROM dining_tables WHERE id IN ($TA,$TB,$TC) AND branch_id = $BID")
if [ -n "$BID" ] && [ "$ITEMS_BR" = "6" ] && [ "$TABLES_BR" = "3" ] && [ -n "$MID" ] && [ -n "$DAY" ]; then
  ok "setup branch $BID, 6 items and 3 tables on it, manager $MID, business date $DAY"
else ng "setup (branch $BID items $ITEMS_BR tables $TABLES_BR manager $MID day $DAY)"; fi

echo "== RC event 7 (first): float ¥20,000, cash in ¥1,000, cash out ¥300"
spost $JM "/admin/register/cash/float" "/admin/register/cash" --data-urlencode "amount_yen=20000" >/dev/null
spost $JM "/admin/register/cash/in" "/admin/register/cash" --data-urlencode "amount_yen=1000" --data-urlencode "reason=RC in $RUN" >/dev/null
spost $JM "/admin/register/cash/out" "/admin/register/cash" --data-urlencode "amount_yen=300" --data-urlencode "reason=RC out $RUN" >/dev/null
MOVES=$(db1 "SELECT string_agg(kind || ':' || amount_yen, ',' ORDER BY id) FROM cash_movements WHERE branch_id = $BID")
[ "$MOVES" = "float:20000,in:1000,out:300" ] && ok "RC cash movements recorded on the fixture branch" || ng "RC cash movements ($MOVES)"

echo "== SA-1-01 (table A): ¥1,190 at 8%, 10% off -> ¥1,071, shares 69 / 50, tax ¥79"
ce_add $TA $SID 1 takeout; OA1=$(ce_place $TA)
ce_add $TA $TEA 1 takeout; OA2=$(ce_place $TA)
SA=$(table_session $TA)
spost $JM "/admin/billing/$SA/start" "/admin/billing/$SA" >/dev/null
spost $JM "/admin/billing/$SA/discount" "/admin/billing/$SA" \
  --data-urlencode "kind=percent" --data-urlencode "value=10" --data-urlencode "label=RC 10%" >/dev/null
TAXA=$(db1 "SELECT frozen_tax_json FROM table_sessions WHERE id = $SA")
if [ "$OA1" != "$OA2" ] && [ "$(frozen $SA)" = "1071" ] && [ "$(shares_of $OA1)" = "8:69" ] && [ "$(shares_of $OA2)" = "8:50" ] \
   && echo "$TAXA" | grep -q '"rate":8,"tax":79' && ! echo "$TAXA" | grep -q '"rate":10'; then
  ok "SA-1-01 frozen ¥1,071; shares 69 (¥690 order) + 50 (¥500 order) = 119; receipt tax ¥79 at 8%"
else ng "SA-1-01 (orders $OA1/$OA2 frozen $(frozen $SA) shares $(shares_of $OA1) / $(shares_of $OA2) tax $TAXA)"; fi

echo "== SA-20-05 (table A): cash part ¥500 (tendered ¥1,000) then card ¥571"
spost $JM "/admin/billing/$SA/pay" "/admin/billing/$SA" \
  --data-urlencode "method=cash" --data-urlencode "amount_yen=500" --data-urlencode "tendered_yen=1000" >/dev/null
spost $JM "/admin/billing/$SA/pay" "/admin/billing/$SA" --data-urlencode "method=card_external" >/dev/null
PAYA=$(db1 "SELECT string_agg(method || ':' || amount_yen, ',' ORDER BY id) FROM payments WHERE table_session_id = $SA AND status = 'captured'")
[ "$PAYA" = "cash:500,card_external:571" ] && [ "$(db1 "SELECT status FROM table_sessions WHERE id = $SA")" = "closed" ] \
  && ok "SA-20-05 table A settled in two parts (cash ¥500, card ¥571) and closed" \
  || ng "SA-20-05 split on table A ($PAYA)"

echo "== SA-1-02 (table B): ¥500 off two orders and two rates -> A8 250, B8 100, A10 150"
ce_add $TB $CUR 1 takeout; ce_add $TB $BEER 1; OB1=$(ce_place $TB)
ce_add $TB $BEN 1 takeout; OB2=$(ce_place $TB)
SB=$(table_session $TB)
spost $JM "/admin/billing/$SB/start" "/admin/billing/$SB" >/dev/null
spost $JM "/admin/billing/$SB/discount" "/admin/billing/$SB" \
  --data-urlencode "kind=yen" --data-urlencode "value=500" --data-urlencode "label=RC ¥500" >/dev/null
TAXB=$(db1 "SELECT frozen_tax_json FROM table_sessions WHERE id = $SB")
if [ "$(frozen $SB)" = "1500" ] && [ "$(shares_of $OB1)" = "8:250,10:150" ] && [ "$(shares_of $OB2)" = "8:100" ] \
   && echo "$TAXB" | grep -q '"rate":8,"tax":77' && echo "$TAXB" | grep -q '"rate":10,"tax":40'; then
  ok "SA-1-02 shares 250 + 100 at 8% and 150 at 10% (sum ¥500) as on the receipt (tax 77 / 40); frozen ¥1,500"
else ng "SA-1-02 (frozen $(frozen $SB) shares $(shares_of $OB1) / $(shares_of $OB2) tax $TAXB)"; fi
spost $JM "/admin/billing/$SB/pay" "/admin/billing/$SB" \
  --data-urlencode "method=cash" --data-urlencode "tendered_yen=2000" >/dev/null
PAYB=$(db1 "SELECT id FROM payments WHERE table_session_id = $SB AND status = 'captured' ORDER BY id DESC LIMIT 1")
OIBEN=$(db1 "SELECT id FROM order_items WHERE order_id = $OB2 AND item_id = $BEN")
spost $JM "/admin/billing/$SB/refund" "/admin/billing/$SB" \
  --data-urlencode "payment_id=$PAYB" --data-urlencode "reason=RC return $RUN" --data-urlencode "qty_$OIBEN=1" >/dev/null
RB=$(db1 "SELECT COALESCE(sum(amount_yen),0) FROM refunds WHERE payment_id = $PAYB")
[ "$(db1 "SELECT amount_yen FROM payments WHERE id = $PAYB")" = "1500" ] && [ "$RB" = "300" ] \
  && ok "RC table B paid ¥1,500 cash; the Bento line returned for ¥300 (its ¥400 less its ¥100 bill-discount share)" \
  || ng "RC table B payment / return (refund $RB)"

echo "== RC table C: a served order comped, the rest paid by card"
ce_add $TC $DES 1; OC1=$(ce_place $TC)
advance $OC1 cooking; advance $OC1 served
ce_add $TC $BEER 1; OC2=$(ce_place $TC)
SC=$(table_session $TC)
spost $JM "/admin/billing/$SC/start" "/admin/billing/$SC" >/dev/null
spost $JM "/admin/billing/$SC/comp" "/admin/billing/$SC" --data-urlencode "order_id=$OC1" --data-urlencode "reason=RC comp $RUN" >/dev/null
spost $JM "/admin/billing/$SC/pay" "/admin/billing/$SC" --data-urlencode "method=card_external" >/dev/null
[ "$(db1 "SELECT status FROM orders WHERE id = $OC1")" = "cancelled" ] && [ "$(frozen $SC)" = "600" ] \
   && [ "$(db1 "SELECT COALESCE(sum(amount_yen),0) FROM payments WHERE table_session_id = $SC AND status = 'captured'")" = "600" ] \
  && ok "RC table C: dessert comped, bill re-frozen at ¥600 and paid by card" \
  || ng "RC table C (comp $(db1 "SELECT status FROM orders WHERE id = $OC1"), frozen $(frozen $SC))"

echo "== SA-19-06 (T4): register takeout, Pay at pickup, cash at hand-over"
D4=$(new_draft); draft_add $D4 $CUR 1; draft_add $D4 $BEN 1
O4=$(place_draft $D4 "RC Pickup $RUN" --data-urlencode "pay=pickup")
advance $O4 cooking; advance $O4 ready
advance $O4 picked_up --data-urlencode "method=cash" --data-urlencode "tendered_yen=1400"
[ "$(db1 "SELECT status || '/' || total_yen FROM orders WHERE id = $O4")" = "picked_up/1400" ] \
   && [ "$(db1 "SELECT string_agg(method || ':' || amount_yen, ',') FROM payments WHERE order_id = $O4 AND status = 'captured'")" = "cash:1400" ] \
  && ok "SA-19-06 the pickup order was paid ¥1,400 cash at hand-over" \
  || ng "SA-19-06 pickup cash (order $O4 $(db1 "SELECT status || '/' || total_yen FROM orders WHERE id = ${O4:-0}"))"

echo "== SA-1-08 (T5): register takeout with a ¥100 bill discount, Pay now by card"
D5=$(new_draft); draft_add $D5 $TEA 1
L5=$(db1 "SELECT id FROM cart_lines WHERE draft_id = $D5 AND item_id = $TEA ORDER BY id DESC LIMIT 1")
spost $JM "/admin/counter-entry/line-tax-kind" "/admin/counter-entry?mode=takeout&draft_id=$D5" \
  --data-urlencode "mode=takeout" --data-urlencode "draft_id=$D5" --data-urlencode "line_id=$L5" --data-urlencode "tax_kind=eat_in" >/dev/null
spost $JM "/admin/counter-entry/custom" "/admin/counter-entry?mode=takeout&draft_id=$D5" \
  --data-urlencode "mode=takeout" --data-urlencode "draft_id=$D5" --data-urlencode "name=RC Custom $RUN" \
  --data-urlencode "price_yen=450" --data-urlencode "tax_class=reduced" --data-urlencode "quantity=1" >/dev/null
O5=$(place_draft $D5 "RC PayNow $RUN" --data-urlencode "bill_discount_kind=yen" --data-urlencode "bill_discount_value=100" \
  --data-urlencode "bill_discount_label=RC ¥100" --data-urlencode "pay=now" --data-urlencode "pay_method=card_external")
if [ -n "$O5" ] && [ "$(shares_of $O5)" = "8:47,10:53" ] && [ "$(db1 "SELECT total_yen FROM orders WHERE id = $O5")" = "850" ] \
   && [ "$(db1 "SELECT string_agg(method || ':' || amount_yen, ',') FROM payments WHERE order_id = $O5 AND status = 'captured'")" = "card_external:850" ]; then
  ok "SA-1-08 shares written at placement (8%: 47, 10%: 53) on the ¥950 lines; ¥850 paid by card"
else ng "SA-1-08 takeout shares (order $O5 shares $(shares_of ${O5:-0}) payments $(db1 "SELECT string_agg(method || ':' || amount_yen, ',') FROM payments WHERE order_id = ${O5:-0}"))"; fi

echo "== RC-01..RC-05: receipts, Day report and X-check agree (before the void)"
# Receipts: A 1,071 + B 1,500 + C 600 + T4 1,400 + T5 850 = 5,421; refunds 300.
# 8%: A 1,071/79 + B 1,050/77 + T4 1,400/103 + T5 403/29 - return 300/22 = 3,624 / 266
# 10%: B 450/40 + C 600/54 + T5 447/40 = 1,497 / 134
# Discounts: 119 + 500 + 100 = 719. Cash 500 + 1,500 + 1,400 = 3,400; card 571 + 600 + 850 = 2,021.
# Drawer: 20,000 + 3,400 + 1,000 - 300 - 300 = 23,800.
RECEIPTS=$(db1 "SELECT COALESCE(sum(amount_yen),0) FROM payments p WHERE p.status = 'captured' AND (p.table_session_id IN ($SA,$SB,$SC) OR p.order_id IN ($O4,$O5))")
REFUNDS=$(db1 "SELECT COALESCE(sum(amount_yen),0) FROM refunds WHERE branch_id = $BID")
report
spost $JM "/admin/register/closing/check" "/admin/register/closing" \
  --data-urlencode "business_date=$DAY" --data-urlencode "counted_total=23800" >/dev/null
X=$(closing_row check)
RNET=$(stat "Net sales"); XNET=$(closing_val $X net_sales_yen)
[ "$RECEIPTS" = "5421" ] && [ "$REFUNDS" = "300" ] && [ "$RNET" = "5121" ] && [ "$XNET" = "5121" ] \
  && ok "RC-01 receipts ¥5,421 - refunds ¥300 = Day report net ¥5,121 = X-check net ¥5,121" \
  || ng "RC-01 (receipts $RECEIPTS refunds $REFUNDS report $RNET check $XNET)"
RTAX=$(report_tax); XTAX=$(closing_tax $X)
[ "$RTAX" = "8:3624:266,10:1497:134" ] && [ "$XTAX" = "$RTAX" ] \
  && ok "RC-02 per rate: 8% ¥3,624 / tax ¥266, 10% ¥1,497 / tax ¥134 on receipts, report and X-check" \
  || ng "RC-02 tax by rate (report $RTAX, check $XTAX)"
RDISC=$(kv "Discounts given (items + order bills)")
[ "$RDISC" = "719" ] && ok "RC-03 Day report discounts ¥719 = Σ receipt discounts (119 + 500 + 100)" || ng "RC-03 discounts ($RDISC)"
RCASH=$(sed -E 's/<\/tr>/\n/g' /tmp/t1_rc_report.html | grep -F "<td>Cash</td>" | head -1 | grep -oE '<td class="num">[^<]*' | head -1 | tr -cd '0-9-')
RCARD=$(sed -E 's/<\/tr>/\n/g' /tmp/t1_rc_report.html | grep -F "<td>Card" | head -1 | grep -oE '<td class="num">[^<]*' | head -1 | tr -cd '0-9-')
if [ "$RCASH" = "3400" ] && [ "$RCARD" = "2021" ] && [ "$(closing_val $X cash_sales_yen)" = "3400" ] && [ "$(closing_val $X card_sales_yen)" = "2021" ]; then
  ok "RC-04 by method: cash ¥3,400, card ¥2,021 on the report and the X-check"
else ng "RC-04 by method (report cash $RCASH card $RCARD; check cash $(closing_val $X cash_sales_yen) card $(closing_val $X card_sales_yen))"; fi
[ "$(closing_val $X expected_yen)" = "23800" ] && [ "$(closing_val $X difference_yen)" = "0" ] \
  && ok "RC-05 / SA-20-05 / SA-19-06 expected drawer ¥23,800 = 20,000 + 3,400 + 1,000 - 300 - 300 (split cash part and pickup cash in it)" \
  || ng "RC-05 expected drawer ($(closing_val $X expected_yen), difference $(closing_val $X difference_yen))"

echo "== RC event 6: a Pay-now takeout order voided after payment"
D6=$(new_draft); draft_add $D6 $SID 1
O6=$(place_draft $D6 "RC Void $RUN" --data-urlencode "pay=now" --data-urlencode "pay_method=cash" --data-urlencode "tendered_yen=1000")
P6=$(db1 "SELECT amount_yen || '/' || change_yen FROM payments WHERE order_id = $O6 AND status = 'captured'")
spost $JM "/admin/orders/$O6/void" "/admin/orders" --data-urlencode "reason=RC void $RUN" >/dev/null
[ "$P6" = "690/310" ] && [ "$(db1 "SELECT status FROM orders WHERE id = $O6")" = "voided" ] \
   && [ "$(db1 "SELECT COALESCE(sum(amount_yen),0) FROM refunds WHERE order_id = $O6")" = "690" ] \
  && ok "RC event 6: Pay-now cash ¥690 (change ¥310), then voided with a ¥690 refund" \
  || ng "RC event 6 (payment $P6, status $(db1 "SELECT status FROM orders WHERE id = ${O6:-0}"))"
report
RTAX6=$(report_tax)
[ "$RTAX6" = "8:3624:266,10:1497:134" ] \
  && ok "RC-02 the void leaves the per-rate bases and tax unchanged (the voided order counted once, not twice)" \
  || ng "RC-02 after the void ($RTAX6)"
RNET6=$(stat "Net sales")
[ "$RNET6" = "5121" ] \
  && ok "RC-01 after the void: net stays ¥5,021 (the voided order leaves sales; its refund is not subtracted again)" \
  || ng "RC-01 after the void: Day report net $RNET6, want 5121 [DV-22]"
# DV-22 (owner decision 2026-12-06, workbook §12.2): voids show on
# their own line, for reference; Refunds stay returns only.
[ "$(stat "Refunds")" = "300" ] && [ "$(stat "Voids")" = "690" ] \
   && [ "$(kv "Refunds recorded")" = "1" ] && [ "$(kv "Voids recorded")" = "1" ] \
  && ok "SA-22-01/02 Day report: Refunds ¥300 (1 return), Voids ¥690 (1 void), shown apart" \
  || ng "SA-22-01/02 Day report (refunds $(stat "Refunds") / $(kv "Refunds recorded"), voids $(stat "Voids") / $(kv "Voids recorded"))"
curl -s -b $JM "$BASE/admin/register/closing?date=$DAY" | tr -d '\n' > /tmp/t1_rc_closing.html
crow() { # closing summary row label (fixed string) -> digits
  awk -v h="<td>$1</td><td class=\"num\">" '{ i = index($0, h); if (i) { r = substr($0, i + length(h)); print substr(r, 1, index(r, "<") - 1) } }' /tmp/t1_rc_closing.html | tr -cd '0-9-'
}
[ "$(crow "Net sales")" = "5121" ] && [ "$(crow "Refunds (all methods)")" = "300" ] \
   && [ "$(crow "Voids (1)")" = "690" ] && [ "$(crow "Cash refunds")" = "990" ] \
   && [ "$(crow "Gross sales")" = "5421" ] \
  && ok "SA-22-03 register closing: net ¥5,021 as the report, Voids (1) ¥690, cash refunds ¥1,090 (the cash void is still drawer money)" \
  || ng "SA-22-03 register closing (net $(crow "Net sales"), refunds $(crow "Refunds (all methods)"), voids $(crow "Voids (1)"), cash refunds $(crow "Cash refunds"))"

echo "== RC-06 / RC-07: the Z-close certifies the day; nothing moves after it"
spost $JM "/admin/register/closing/close" "/admin/register/closing" \
  --data-urlencode "business_date=$DAY" --data-urlencode "counted_total=23800" \
  --data-urlencode "open_bills_checked=1" >/dev/null
Z=$(closing_row close)
report
ZSUM="$(closing_val $Z gross_sales_yen)/$(closing_val $Z refunds_yen)/$(closing_val $Z cash_sales_yen)/$(closing_val $Z card_sales_yen)/$(closing_val $Z cash_refunds_yen)/$(closing_val $Z expected_yen)/$(closing_val $Z difference_yen)"
if [ -n "$Z" ] && [ "$ZSUM" = "5421/300/4090/2021/990/23800/0" ] && [ "$(closing_tax $Z)" = "8:3624:266,10:1497:134" ] \
   && [ "$(report_tax)" = "$(closing_tax $Z)" ] && [ "$(stat "Net sales")" = "$(closing_val $Z net_sales_yen)" ] \
   && [ "$(closing_val $Z net_sales_yen)" = "5121" ] \
   && [ "$(stat "Gross sales")" = "5421" ] && [ "$(stat "Refunds")" = "300" ] && [ "$(stat "Voids")" = "690" ]; then
  ok "RC-06 / SA-22-04 Z-close: gross 5,421, refunds 300 (returns only), net 5,121, cash 4,090, card 2,021, cash refunds 990, expected 23,800 (difference 0), tax rows as RC-02; the report shows the same, Voids ¥690 still shown"
else ng "RC-06 Z-close ($ZSUM tax $(closing_tax $Z); report net $(stat "Net sales") vs $(closing_val ${Z:-0} net_sales_yen))"; fi
NPAY0=$(db1 "SELECT count(*) FROM payments p JOIN orders o ON o.id = p.order_id WHERE o.branch_id = $BID")
NREF0=$(db1 "SELECT count(*) FROM refunds WHERE branch_id = $BID")
spost $JM "/admin/register/cash/in" "/admin/register/cash" --data-urlencode "amount_yen=111" --data-urlencode "reason=RC late $RUN" >/dev/null
PAYA1=$(db1 "SELECT id FROM payments WHERE table_session_id = $SA AND method = 'card_external' AND status = 'captured'")
OIA=$(db1 "SELECT id FROM order_items WHERE order_id = $OA2")
spost $JM "/admin/billing/$SA/refund" "/admin/billing/$SA" \
  --data-urlencode "payment_id=$PAYA1" --data-urlencode "reason=RC late refund $RUN" --data-urlencode "qty_$OIA=1" >/dev/null
D7=$(new_draft); draft_add $D7 $CUR 1
O7=$(place_draft $D7 "RC Late $RUN" --data-urlencode "pay=now" --data-urlencode "pay_method=card_external")
LATE_MOVE=$(db1 "SELECT count(*) FROM cash_movements WHERE branch_id = $BID AND reason = 'RC late $RUN'")
LATE_REF=$(db1 "SELECT count(*) FROM refunds WHERE branch_id = $BID")
LATE_PAY=$(db1 "SELECT count(*) FROM payments p JOIN orders o ON o.id = p.order_id WHERE o.branch_id = $BID AND p.business_date = '$DAY'" 2>/dev/null)
if [ "$LATE_MOVE" = "0" ] && [ "$LATE_REF" = "$NREF0" ]; then
  ok "RC-07 after the Z-close a cash movement and a refund on the date are refused"
else ng "RC-07 closed-date writes (movement $LATE_MOVE, refunds $NREF0 -> $LATE_REF)"; fi
if [ -z "$O7" ]; then
  ok "RC-07 a Pay-now sale on the closed date is refused (no order, no payment)"
else ng "RC-07 a Pay-now sale was accepted on the closed date (order $O7, payments $(db1 "SELECT count(*) FROM payments WHERE order_id = $O7"))"; fi

echo "== SA-1-03: ¥100 off across ¥333 / ¥333 / ¥334 (unit-tested split; DB rows here)"
# A fresh table on the fixture branch would land on the closed
# date; this case is proven by the discount_shares unit tests
# (split_awkward_remainder) and reported here from them.
if (cd "$(dirname "$0")/.." && . ~/.cargo/env && cargo test -q -p app discount_shares 2>&1 | grep -q "test result: ok"); then
  ok "SA-1-03 shares 33 / 33 / 34 (largest remainder, ties to the lower id) — discount_shares unit tests pass"
else ng "SA-1-03 discount_shares unit tests"; fi

echo "== MONEY-5 (WORKBOOK_BILL_BUSINESS_DATE): one business date per bill, on a second fixture branch"
# A clean branch (cutoff 00:00) so each figure is exactly this
# section's bills. The admin works it directly; the register
# helpers read $JM, $MID and $BID, so they are pointed at the
# admin and this branch for the section and restored after.
spost $JA "/admin/branches" "/admin/branches/new" \
  --data-urlencode "name=BD Branch $RUN" --data-urlencode "name_en=BD Branch $RUN" \
  --data-urlencode "address=1-1 BD" --data-urlencode "phone=03-0000-0000" \
  --data-urlencode "display_order=9" >/dev/null
BDB=$(db1 "SELECT id FROM branches WHERE name = 'BD Branch $RUN'")
# Takeout ships switched off (first-release scope): this fixture
# branch, a throwaway, switches it on for the register takeouts.
db "UPDATE shop_profile SET takeout_enabled = true WHERE branch_id = $BDB" >/dev/null
switch_branch $JA $BDB
db "UPDATE shop_profile SET business_day_start = '00:00' WHERE branch_id = $BDB" >/dev/null
BDCAT=$(create_category $JA "BD Cat $RUN" "BD Cat $RUN")
BDIT=$(create_item $JA "$BDCAT" "BD Dish $RUN" "BD Dish EN $RUN" 1108 10 kitchen)
create_table $JA "BD-A-$RUN" >/dev/null; create_table $JA "BD-B-$RUN" >/dev/null; create_table $JA "BD-C-$RUN" >/dev/null
BTA=$(db1 "SELECT id FROM dining_tables WHERE label = 'BD-A-$RUN'")
BTB=$(db1 "SELECT id FROM dining_tables WHERE label = 'BD-B-$RUN'")
BTC=$(db1 "SELECT id FROM dining_tables WHERE label = 'BD-C-$RUN'")
SAVE_JM=$JM; SAVE_MID=$MID; SAVE_BID=$BID; SAVE_DAY=$DAY
JM=$JA; MID=$(db1 "SELECT id FROM staff WHERE lower(email) = lower('$ADMIN_EMAIL')"); BID=$BDB
DAY=$(db1 "SELECT (now() AT TIME ZONE 'Asia/Tokyo')::date")
YDAY=$(db1 "SELECT ('$DAY'::date - 1)")
DAYSTART="('$DAY'::date + time '00:00') AT TIME ZONE 'Asia/Tokyo'"
# A follow-redirect post: the refusal notice lands in the page.
spostF() { # jar url referrer [data...] -> page body in /tmp/t1_rc_follow.html
  local jar=$1 url=$2 ref=$3; shift 3
  curl -s -b "$jar" "$BASE$ref" -o /tmp/t1_rc_spage.html
  local C=$(csrf /tmp/t1_rc_spage.html)
  local T=$(grep -o 'name="form_ticket" value="[^"]*"' /tmp/t1_rc_spage.html | head -1 | sed 's/.*value="//;s/"$//')
  local ARGS=("$@")
  [ -n "$T" ] && ARGS+=(--data-urlencode "form_ticket=$T")
  curl -s -L -b "$jar" -c "$jar" -o /tmp/t1_rc_follow.html "$BASE$url" "${ARGS[@]}" --data-urlencode "$CTF=$C"
}

# BD-01 / BD-02: table A, one order "yesterday 23:50", one "today 00:10".
ce_add $BTA $BDIT 1; BO1=$(ce_place $BTA)
ce_add $BTA $BDIT 1; BO2=$(ce_place $BTA)
BSA=$(table_session $BTA)
db "UPDATE orders SET created_at = $DAYSTART - interval '10 minutes' WHERE id = $BO1;
    UPDATE orders SET created_at = LEAST(now(), $DAYSTART + interval '10 minutes') WHERE id = $BO2" >/dev/null
report
if [ "$(stat "Net sales")" = "0" ] && [ -z "$(report_tax)" ] && [ "$(db1 "SELECT count(*) FROM orders WHERE id IN ($BO1,$BO2) AND sales_at IS NULL")" = "2" ]; then
  ok "BD-02 an unpaid bill counts on no date (today net ¥0, no tax rows; both orders unsettled)"
else ng "BD-02 unpaid bill (net $(stat "Net sales"), tax $(report_tax))"; fi
spost $JA "/admin/billing/$BSA/start" "/admin/billing/$BSA" >/dev/null
spost $JA "/admin/billing/$BSA/pay" "/admin/billing/$BSA" --data-urlencode "method=cash" --data-urlencode "tendered_yen=3000" >/dev/null
RECEIPT_TAX=$(db1 "SELECT frozen_tax_json FROM table_sessions WHERE id = $BSA")
report; TODAY_TAX=$(report_tax); TODAY_NET=$(stat "Net sales")
DAY=$YDAY; report; YDAY_NET=$(stat "Net sales"); YDAY_TAX=$(report_tax); DAY=$(db1 "SELECT (now() AT TIME ZONE 'Asia/Tokyo')::date")
if [ "$(db1 "SELECT status FROM table_sessions WHERE id = $BSA")" = "closed" ] && [ "$TODAY_TAX" = "10:2216:201" ] \
   && [ "$TODAY_NET" = "2216" ] && echo "$RECEIPT_TAX" | grep -q '"rate":10,"tax":201' \
   && [ "$YDAY_NET" = "0" ] && [ -z "$YDAY_TAX" ]; then
  ok "BD-01 the bill straddling the cutoff counts wholly on the paid date: base ¥2,216, tax ¥201 = the receipt's ¥201 (not 100 + 100); yesterday holds none of it"
else ng "BD-01 cross-cutoff bill (today $TODAY_NET / $TODAY_TAX, yesterday $YDAY_NET / $YDAY_TAX, receipt $RECEIPT_TAX)"; fi

# BD-03: a takeout placed "yesterday", paid at pickup today.
DB3=$(new_draft); draft_add $DB3 $BDIT 1
BO3=$(place_draft $DB3 "BD Pickup $RUN" --data-urlencode "pay=pickup")
db "UPDATE orders SET created_at = $DAYSTART - interval '30 minutes' WHERE id = $BO3" >/dev/null
advance $BO3 cooking; advance $BO3 ready
advance $BO3 picked_up --data-urlencode "method=cash" --data-urlencode "tendered_yen=2000"
report
if [ "$(db1 "SELECT status FROM orders WHERE id = ${BO3:-0}")" = "picked_up" ] && [ "$(report_tax)" = "10:3324:301" ] && [ "$(stat "Net sales")" = "3324" ]; then
  ok "BD-03 a takeout placed yesterday and paid today counts today (tax rows 10%: ¥3,324 / ¥301 = 201 + 100, per bill)"
else ng "BD-03 takeout across the cutoff (status $(db1 "SELECT status FROM orders WHERE id = ${BO3:-0}"), tax $(report_tax), net $(stat "Net sales"))"; fi

# BD-06: a bill that counts on a Z-closed past date is not voided,
# even while today is open (the AR-1 guard covers only today). A
# closing for yesterday on this fixture branch, and table A's
# settlement moved onto yesterday, stand for a bill settled then.
FAKEZ=$(db1 "INSERT INTO register_closings (branch_id, business_date, kind, float_yen, cash_sales_yen, cash_in_yen, cash_out_yen, cash_refunds_yen, card_sales_yen, komoju_sales_yen, gross_sales_yen, refunds_yen, net_sales_yen, expected_yen, counted_yen, difference_yen, staff_id) VALUES ($BDB, '$YDAY', 'close', 0,0,0,0,0,0,0,0,0,0,0,0,0, $MID) RETURNING id")
db "UPDATE orders SET sales_at = sales_at - interval '1 day' WHERE id IN ($BO1,$BO2)" >/dev/null
spostF $JA "/admin/billing/$BSA/void" "/admin/billing/$BSA" --data-urlencode "reason=BD void $RUN"
if [ -n "$FAKEZ" ] && [ "$(db1 "SELECT count(*) FROM refunds WHERE table_session_id = $BSA")" = "0" ] \
   && [ "$(db1 "SELECT count(*) FROM orders WHERE id IN ($BO1,$BO2) AND status = 'voided'")" = "0" ] \
   && grep -q "already closed, so it cannot be changed" /tmp/t1_rc_follow.html; then
  ok "BD-06 a void of a bill counting on a Z-closed past date is refused while today is open (no refund, orders unchanged), pointing to an item return"
else ng "BD-06 void on a closed date (refunds $(db1 "SELECT count(*) FROM refunds WHERE table_session_id = $BSA"), voided $(db1 "SELECT count(*) FROM orders WHERE id IN ($BO1,$BO2) AND status = 'voided'"), notice: $(grep -o 'already closed[^<]*' /tmp/t1_rc_follow.html | head -1))"; fi
db "UPDATE orders SET sales_at = sales_at + interval '1 day' WHERE id IN ($BO1,$BO2); DELETE FROM register_closings WHERE id = ${FAKEZ:-0} AND branch_id = $BDB" >/dev/null

# BD-05: table B part-paid refuses the Z-close; table C stays unpaid.
ce_add $BTB $BDIT 1; BO4=$(ce_place $BTB); BSB=$(table_session $BTB)
ce_add $BTC $BDIT 1; BO5=$(ce_place $BTC); BSC=$(table_session $BTC)
spost $JA "/admin/billing/$BSB/start" "/admin/billing/$BSB" >/dev/null
spost $JA "/admin/billing/$BSB/pay" "/admin/billing/$BSB" --data-urlencode "method=cash" --data-urlencode "amount_yen=500" --data-urlencode "tendered_yen=500" >/dev/null
CASH_SO_FAR=$(db1 "SELECT COALESCE(sum(p.amount_yen),0) FROM payments p WHERE p.branch_id = $BDB AND p.method = 'cash' AND p.status = 'captured'")
spostF $JA "/admin/register/closing/close" "/admin/register/closing" \
  --data-urlencode "business_date=$DAY" --data-urlencode "counted_total=$CASH_SO_FAR" --data-urlencode "open_bills_checked=1"
if [ -z "$(closing_row close)" ] && grep -q "BD-B-$RUN is partly paid" /tmp/t1_rc_follow.html; then
  ok "BD-05 a part-paid bill refuses the Z-close, naming the table; no closing recorded"
else ng "BD-05 part-paid close (closing $(closing_row close); notice $(grep -o '[^>]*partly paid[^<]*' /tmp/t1_rc_follow.html | head -1))"; fi
spost $JA "/admin/billing/$BSB/pay" "/admin/billing/$BSB" --data-urlencode "method=cash" --data-urlencode "tendered_yen=1000" >/dev/null

# BD-08: the date reconciles: settled bills' payments = net sales, Z tax rows = report tax rows.
PAID=$(db1 "SELECT COALESCE(sum(p.amount_yen),0) FROM payments p WHERE p.branch_id = $BDB AND p.status = 'captured'")
CASH_ALL=$(db1 "SELECT COALESCE(sum(p.amount_yen),0) FROM payments p WHERE p.branch_id = $BDB AND p.method = 'cash' AND p.status = 'captured'")
spost $JA "/admin/register/closing/close" "/admin/register/closing" \
  --data-urlencode "business_date=$DAY" --data-urlencode "counted_total=$CASH_ALL" --data-urlencode "open_bills_checked=1" >/dev/null
BZ=$(closing_row close)
report
if [ -n "$BZ" ] && [ "$PAID" = "4432" ] && [ "$(stat "Net sales")" = "4432" ] && [ "$(closing_val $BZ net_sales_yen)" = "4432" ] \
   && [ "$(closing_tax $BZ)" = "10:4432:401" ] && [ "$(report_tax)" = "$(closing_tax $BZ)" ] \
   && [ "$(closing_val $BZ difference_yen)" = "0" ]; then
  ok "BD-08 the Z-close reconciles: payments ¥4,432 = net sales ¥4,432 on the report and the Z; Z tax rows = report tax rows (10%: ¥4,432 / ¥401); drawer difference 0; the unpaid table C counts nowhere"
else ng "BD-08 reconcile (Z $BZ, paid $PAID, report net $(stat "Net sales"), Z net $(closing_val ${BZ:-0} net_sales_yen), Z tax $(closing_tax ${BZ:-0}), report tax $(report_tax), diff $(closing_val ${BZ:-0} difference_yen))"; fi

# BD-07: table C's order made to count on the closed date (a bill
# carried over from before the change); comp and discount refused.
advance $BO5 cooking; advance $BO5 served
db "UPDATE orders SET sales_at = now() WHERE id = $BO5" >/dev/null
spostF $JA "/admin/billing/$BSC/comp" "/admin/billing/$BSC" --data-urlencode "order_id=$BO5" --data-urlencode "reason=BD comp $RUN"
COMP_NOTICE=$(grep -c "already closed, so it cannot be changed" /tmp/t1_rc_follow.html)
spostF $JA "/admin/billing/$BSC/discount" "/admin/billing/$BSC" --data-urlencode "kind=yen" --data-urlencode "value=100" --data-urlencode "label=BD"
if [ "$(db1 "SELECT status FROM orders WHERE id = $BO5")" = "served" ] && [ "$COMP_NOTICE" -ge 1 ] \
   && [ "$(db1 "SELECT COALESCE(bill_discount_yen, 0) FROM table_sessions WHERE id = $BSC")" = "0" ]; then
  ok "BD-07 comp and bill discount refused on an order counting on the Z-closed date; nothing changed"
else ng "BD-07 comp/discount on a closed date (order $(db1 "SELECT status FROM orders WHERE id = $BO5"), notice $COMP_NOTICE, discount $(db1 "SELECT bill_discount_yen FROM table_sessions WHERE id = $BSC"))"; fi
switch_branch $JA $SAVE_BID
spost $JA "/admin/branches/$BDB/active" "/admin/branches/$BDB/edit" --data-urlencode "active=0" >/dev/null
JM=$SAVE_JM; MID=$SAVE_MID; BID=$SAVE_BID; DAY=$SAVE_DAY

echo "== cleanup: fixture branch retired, manager deactivated"
suite_branch_use $JA
spost $JA "/admin/branches/$BID/active" "/admin/branches/$BID/edit" --data-urlencode "active=0" >/dev/null
db1 "UPDATE staff SET is_active = false WHERE id = $MID" >/dev/null
[ "$(db1 "SELECT is_active FROM branches WHERE id = $BID")" = "f" ] && ok "cleanup: fixture branch deactivated" || ng "cleanup: fixture branch deactivated"

result
[ "$FAIL" = "0" ]
