#!/bin/bash
# Bill, payment, refund and register fixes (workbook:
# docs/workbooks/WORKBOOK_CAMPAIGN_FIXES.md section 5). Runs on
# its own throwaway branch, against the fake printer on :9100.
# What only a browser can show (the discount that waits for its
# save, the double tap, emptied fields) is in the browser proof.
BASE=http://127.0.0.1:3200
. "$(dirname "$0")/lib.sh"

RUN=$(date +%Y%m%d-%H%M%S)
T=/tmp/t1_fxc
JA=${T}_admin.txt
JM=${T}_mgr.txt
CAP=/tmp/t1_print_cap_fxc_$RUN
mkdir -p "$CAP"
FP_PID=""
stop_printer() { [ -n "$FP_PID" ] && kill $FP_PID 2>/dev/null; FP_PID=""; }
trap stop_printer EXIT

post() { # out-file jar url referrer [curl/data args...]
  local out=$1 jar=$2 url=$3 ref=$4; shift 4
  curl -s -b "$jar" "$BASE$ref" -o ${T}_page.html
  local C=$(csrf ${T}_page.html)
  curl -s -b "$jar" -c "$jar" -o "$out" -w '%{http_code}' -X POST "$BASE$url" "$@" \
    --data-urlencode "$CTF=$C" $(order_confirm "$url" ${T}_page.html)
}
bill() { # action [data args...]: a plain form post on the current bill
  local act=$1; shift
  post ${T}_resp.html $JM "/admin/billing/$SID/$act" "/admin/billing/$SID" "$@" >/dev/null
}
hxbill() { # action [data args...]: the same as the page's script sends it
  local act=$1; shift
  post ${T}_hx.html $JM "/admin/billing/$SID/$act" "/admin/billing/$SID" -H 'HX-Request: true' "$@" >/dev/null
}
page() { curl -s -b $JM "$BASE/admin/billing/$SID$1" -o ${T}_bill.html; }
new_visit() { # label
  local token=$(create_table $JA "$1"); JG=${T}_guest.txt; rm -f $JG
  curl -s -c $JG -o /dev/null "$BASE/t/$token"
  TID=$(db1 "SELECT id FROM dining_tables WHERE label = '$1' ORDER BY id DESC LIMIT 1")
  SID=$(db1 "SELECT id FROM table_sessions WHERE table_id = $TID ORDER BY id DESC LIMIT 1")
}
order() { # item qty -> sets OID, LINE
  post /dev/null $JG "/item/$1/add" "/item/$1" --data-urlencode "quantity=$2" >/dev/null
  post /dev/null $JG /order /cart >/dev/null
  OID=$(db1 "SELECT id FROM orders WHERE table_session_id = $SID ORDER BY id DESC LIMIT 1")
  LINE=$(db1 "SELECT id FROM order_items WHERE order_id = $OID ORDER BY id LIMIT 1")
}
visit() { db1 "SELECT $1 FROM table_sessions WHERE id = $SID"; }
paid() { db1 "SELECT count(*) || '/' || COALESCE(sum(amount_yen), 0) FROM payments WHERE table_session_id = $SID AND status = 'captured'"; }
refunds() { db1 "SELECT count(*) || '/' || COALESCE(sum(amount_yen), 0) FROM refunds WHERE table_session_id = $SID"; }
discount_of() { visit "COALESCE(bill_discount_kind, '-') || '/' || COALESCE(bill_discount_value::text, '-') || '/' || bill_discount_yen || '/' || COALESCE(bill_discount_label, '-')"; }
shares() { db1 "SELECT count(*) FROM order_discount_shares WHERE order_id IN (SELECT id FROM orders WHERE table_session_id = $SID)"; }
capture() { # job-id -> its text in SLIP (the newest capture once it is printed)
  SLIP=""
  wait_db "SELECT status FROM print_jobs WHERE id = ${1:-0}" printed 30 || return 1
  sleep 0.4
  SLIP=$(ls -t "$CAP"/conn_*.txt 2>/dev/null | head -8 | while read -r f; do grep -aqF -- "$2" "$f" && { echo "$f"; break; }; done)
  [ -n "$SLIP" ]
}

echo "== setup"
if fuser 9100/tcp >/dev/null 2>&1; then
  echo "port 9100 is in use (another fake printer?); stop it first" >&2
  exit 2
fi
python3 "$ROOT/scripts/fake_printer.py" "$CAP" > ${T}_printer.log 2>&1 &
FP_PID=$!
admin_login $JA
make_register_admin $JA $JM "fxc$RUN" >/dev/null
CAT=$(create_category $JA "T1 FixCounter $RUN" "T1 FixCounter $RUN")
IA=$(create_item $JA "$CAT" "FXC A $RUN" "FXC A EN $RUN" 1000 10 kitchen)
IB=$(create_item $JA "$CAT" "FXC B $RUN" "FXC B EN $RUN" 1080 10 kitchen)
[ -n "$IA" ] && [ -n "$IB" ] && ok "setup" || ng "setup (items '$IA' '$IB')"

echo "== CF-COUNTER-B1: unlock clears the discount"
new_visit "FXC1-$RUN"; order $IA 2
bill start
bill discount --data-urlencode "kind=percent" --data-urlencode "value=10" --data-urlencode "label=Lunch"
BEFORE="$(discount_of) $(visit frozen_total_yen) $(shares)"
bill unlock --data-urlencode "reason=fxc unlock"
AUD=$(db1 "SELECT count(*) FROM staff_audit_logs WHERE action = 'billing.discount' AND target_id = $SID AND detail = 'discount cleared'")
[ "$BEFORE" = "percent/10/200/Lunch 1800 1" ] && [ "$(visit status)" = "open" ] && [ "$(discount_of)" = "-/-/0/-" ] && [ "$(shares)" = "0" ] && [ "$AUD" = "1" ] \
  && ok "CF-COUNTER-B1a the discount goes with the unlock, and the audit says so" \
  || ng "CF-COUNTER-B1a (before '$BEFORE', after '$(discount_of)' shares $(shares), audit $AUD)"
bill start
[ "$(visit frozen_total_yen)" = "2000" ] && ok "CF-COUNTER-B1a the bill starts again at the full ¥2,000" \
  || ng "CF-COUNTER-B1a second bill ($(visit frozen_total_yen))"

echo "== CF-COUNTER-B4: how a discount may be typed"
R=""
for V in "yen|1,000|1000" "yen|１０００|1000" "percent|10%|10" "percent|１０％|10"; do
  IFS='|' read -r K TYPED WANT <<< "$V"
  hxbill discount --data-urlencode "kind=$K" --data-urlencode "value=$TYPED" --data-urlencode "label="
  [ "$(visit "bill_discount_kind || '/' || bill_discount_value")" = "$K/$WANT" ] || R="$R $TYPED"
done
[ -z "$R" ] && ok "CF-COUNTER-B4a 1,000, １０００, 10% and １０％ are applied" || ng "CF-COUNTER-B4a not applied:$R"
R=""
for V in "yen|abc" "yen|12.5" "percent|101"; do
  IFS='|' read -r K TYPED <<< "$V"
  hxbill discount --data-urlencode "kind=$K" --data-urlencode "value=$TYPED" --data-urlencode "label="
  grep -q 'id="bill-discount-error"[^>]*><p class="form-error"' ${T}_hx.html \
    && [ "$(visit "bill_discount_kind || '/' || bill_discount_value")" = "percent/10" ] || R="$R $TYPED"
done
[ -z "$R" ] && ok "CF-COUNTER-B4b abc, 12.5 and 101% are refused beside the field; the saved 10% stands" || ng "CF-COUNTER-B4b$R"

echo "== CF-COUNTER-B9: a discount to zero can be corrected"
bill discount --data-urlencode "kind=percent" --data-urlencode "value=100" --data-urlencode "label="
page ""
[ "$(visit frozen_total_yen)" = "0" ] && grep -q "action=\"/admin/billing/$SID/discount\"" ${T}_bill.html \
  && ok "CF-COUNTER-B9 the ￥0 bill still offers the discount form" || ng "CF-COUNTER-B9 form at ￥0 (total $(visit frozen_total_yen))"
bill discount --data-urlencode "kind=percent" --data-urlencode "value=10" --data-urlencode "label=Lunch"

echo "== CF-COUNTER-B3 / B8: only what the cashier saw is recorded"
page ""
grep -q 'name="seen_yen" value="1800"' ${T}_bill.html && ok "CF-COUNTER-B3b the payment form carries the balance shown" || ng "CF-COUNTER-B3b seen balance in the form"
hxbill pay --data-urlencode "method=cash" --data-urlencode "tendered_yen=2000" --data-urlencode "seen_yen=2000"
[ "$(paid)" = "0/0" ] && grep -q "The bill has changed: ￥1,800 is due now" ${T}_hx.html \
  && ok "CF-COUNTER-B3b a payment against another balance is refused; nothing recorded" || ng "CF-COUNTER-B3b (paid $(paid))"
hxbill pay --data-urlencode "method=cash" --data-urlencode "tendered_yen=2000" --data-urlencode "seen_yen=1800" \
  --data-urlencode "unsaved_discount_kind=percent" --data-urlencode "unsaved_discount_value=20"
[ "$(paid)" = "0/0" ] && grep -q "had not been applied yet" ${T}_hx.html \
  && ok "CF-COUNTER-B3c a payment with an unapplied discount is refused; nothing recorded" || ng "CF-COUNTER-B3c (paid $(paid))"
R=""
for V in 12345678901234567890 12.5 abc; do
  hxbill pay --data-urlencode "method=cash" --data-urlencode "tendered_yen=$V"
  [ "$(paid)" = "0/0" ] && grep -q 'id="bill-pay-error"[^>]*><p class="form-error"' ${T}_hx.html || R="$R $V"
done
[ -z "$R" ] && ok "CF-COUNTER-B8 a tender of 20 digits, 12.5 or abc is refused beside the field" || ng "CF-COUNTER-B8$R (paid $(paid))"

echo "== CF-COUNTER-B13 / B6: the bill and the receipt in words"
hxbill pay --data-urlencode "method=cash" --data-urlencode "tendered_yen=2,000" --data-urlencode "seen_yen=1800"
db "UPDATE payments SET created_at = created_at - interval '1 day' WHERE table_session_id = $SID" >/dev/null
db "UPDATE order_items SET tax_rate = 8 WHERE id = $LINE" >/dev/null
DAY=$(db1 "SELECT to_char((created_at AT TIME ZONE 'Asia/Tokyo'), 'YYYY') || '|' || to_char((created_at AT TIME ZONE 'Asia/Tokyo'), 'HH24:MI') || '|' || to_char((created_at AT TIME ZONE 'Asia/Tokyo'), 'DD') FROM payments WHERE table_session_id = $SID")
page ""
[ "$(paid)" = "1/1800" ] && ! grep -q '>cash<\|>captured<' ${T}_bill.html && grep -q '>Cash<' ${T}_bill.html && grep -q '>Paid</td>' ${T}_bill.html \
  && ok "CF-COUNTER-B13 a tender of 2,000 reads; method and status are words" || ng "CF-COUNTER-B13 (paid $(paid))"
page "/receipt"
R=$(tr -d '\n' < ${T}_bill.html | grep -o 'class="receipt-sheet.*')
WHEN=$(grep -o 'receipt-meta">20[^<]*' <<< "$R" | head -1)
IFS='|' read -r Y HM D <<< "$DAY"
grep -q "$Y.*$D.*$HM" <<< "$WHEN" && ok "CF-COUNTER-B6 the receipt screen carries the payment's date" || ng "CF-COUNTER-B6 date ('$WHEN', paid $DAY)"
grep -q '現金' <<< "$R" && grep -q '×2 ※' <<< "$R" && grep -q '※は軽減税率対象です' <<< "$R" && grep -q '小計 (2点)' <<< "$R" && grep -q 'お会計値引き Lunch' <<< "$R" \
  && ok "CF-COUNTER-B6 ※ and its note, subtotal, the discount's label, the method" || ng "CF-COUNTER-B6 rows (${R:0:700})"

echo "== CF-COUNTER-B5: a return is read whole or refused"
new_visit "FXC2-$RUN"; order $IA 3; LA=$LINE; order $IB 1; LB=$LINE
db "UPDATE order_items SET tax_rate = 8 WHERE id = $LB" >/dev/null
bill start
bill pay --data-urlencode "method=card_external"
PAY=$(db1 "SELECT id FROM payments WHERE table_session_id = $SID LIMIT 1")
R=""
for V in x -1 1.5; do
  hxbill refund --data-urlencode "payment_id=$PAY" --data-urlencode "qty_$LA=$V" --data-urlencode "qty_$LB=1" --data-urlencode "reason=fxc"
  [ "$(refunds)" = "0/0" ] && grep -q 'id="bill-return-error"[^>]*><p class="form-error"' ${T}_hx.html || R="$R $V"
done
[ -z "$R" ] && ok "CF-COUNTER-B5a one quantity of x, -1 or 1.5 refuses the whole return" || ng "CF-COUNTER-B5a$R (refunds $(refunds))"
hxbill refund --data-urlencode "payment_id=$PAY" --data-urlencode "qty_$LA=１ " --data-urlencode "qty_$LB=0" --data-urlencode "reason=fxc one"
[ "$(refunds)" = "1/1000" ] && ok "CF-COUNTER-B5b １ with a space is one unit" || ng "CF-COUNTER-B5b (refunds $(refunds))"

echo "== CF-COUNTER-B2: the formal receipt's rates are net"
formal() { bill formal-receipt --data-urlencode "recipient_name=FXC $1" --data-urlencode "description="
  db1 "SELECT id FROM print_jobs WHERE table_session_id = $SID AND kind = 'formal_receipt' ORDER BY id DESC LIMIT 1"; }
# A slip mixes text and printer commands: read it as text.
grep() { command grep -a "$@"; }
row() { grep -F "$1" "$SLIP" | head -1 | tr -d ' \r'; }
F1=$(formal one); capture "$F1" "FXC one"
[ -n "$SLIP" ] && grep -q '3,080' "$SLIP" && [[ "$(row '10%対象')" = *2,000 ]] && [[ "$(row '8%対象')" = *1,080 ]] && grep -q '内消費税.*181' "$SLIP" \
  && ok "CF-COUNTER-B2a after a ¥1,000 return: ¥3,080, 10% ¥2,000 (tax ¥181) and 8% ¥1,080" || ng "CF-COUNTER-B2a (job $F1, 10% '$(row '10%対象')', 8% '$(row '8%対象')')"
hxbill refund --data-urlencode "payment_id=$PAY" --data-urlencode "qty_$LB=1" --data-urlencode "reason=fxc two"
F2=$(formal two); capture "$F2" "FXC two"
[ -n "$SLIP" ] && [[ "$(row '10%対象')" = *2,000 ]] && ! grep -q '8%対象' "$SLIP" \
  && ok "CF-COUNTER-B2b everything at 8% returned: the 8% row is gone" || ng "CF-COUNTER-B2b (job $F2, 10% '$(row '10%対象')', 8% '$(row '8%対象')')"

echo "== CF-COUNTER-B11 / B7: the void slip and the voided receipt"
bill void --data-urlencode "reason=fxc void"
VJ=$(db1 "SELECT j.id FROM print_jobs j JOIN refunds r ON r.id = j.refund_id WHERE r.table_session_id = $SID AND r.kind = 'void' ORDER BY j.id DESC LIMIT 1")
capture "$VJ" "fxc void"
[ -n "$SLIP" ] && grep -q "FXC A $RUN ×2" "$SLIP" && ! grep -q "FXC B $RUN" "$SLIP" \
  && ok "CF-COUNTER-B11 one of three was returned: the void slip lists ×2" || ng "CF-COUNTER-B11 (job $VJ, $(grep 'FXC A' "$SLIP" 2>/dev/null))"
page "/receipt"
grep -q '取消済み' ${T}_bill.html && ! grep -q 'data-print-page' ${T}_bill.html && ! grep -q 'ありがとうございました' ${T}_bill.html \
  && ok "CF-COUNTER-B7 a voided bill's receipt is marked, with no thanks and nothing to print" || ng "CF-COUNTER-B7"
grep -q "FXC A $RUN ×" ${T}_bill.html && ! grep -q '小計 (0点)' ${T}_bill.html \
  && ok "CF-COUNTER-B7 the voided receipt still lists what had been sold" || ng "CF-COUNTER-B7 the voided receipt lists no dishes"

echo "== CF-ADMIN-B2t: a deactivated table with a visit keeps its tile"
new_visit "FXC3-$RUN"; order $IA 1; T3=$TID; S3=$SID
db "UPDATE dining_tables SET is_active = false WHERE id = $T3" >/dev/null
curl -s -b $JM -H 'HX-Request: true' "$BASE/admin/billing?view=tiles" | tr -d '\n' > ${T}_tiles.html
TILE=$(grep -o "<a class=\"billing-tile[^>]*href=\"/admin/billing/$S3\".\{0,500\}" ${T}_tiles.html)
ACTIVE=$(db "SELECT id FROM dining_tables WHERE branch_id = $SUITE_BID AND is_active ORDER BY id DESC" | paste -sd,)
ONPAGE=$(grep -o 'data-table-id="[0-9]*"' ${T}_tiles.html | grep -c .)
CODE=$(post /dev/null $JM /admin/billing/tiles/reorder "/admin/billing?view=tiles" --data-urlencode "order=$ACTIVE")
[ -n "$TILE" ] && grep -q '>Inactive<' <<< "$TILE" && [ "$ONPAGE" = "$(tr ',' '\n' <<< "$ACTIVE" | grep -c .)" ] && [ "$CODE" = "200" ] \
  && ok "CF-ADMIN-B2t the tile stays, marked Inactive; the others can be rearranged" || ng "CF-ADMIN-B2t (tile '${TILE:0:120}', on page $ONPAGE, reorder $CODE)"

echo "== CF-L-B2 / CF-L-B1: closing the day"
bill start
BDAY=$(db1 "SELECT ((now() AT TIME ZONE 'Asia/Tokyo') - COALESCE((SELECT business_day_start FROM shop_profile WHERE branch_id = $SUITE_BID), '00:00'::time)::interval)::date")
post /dev/null $JM /admin/register/closing/close /admin/register/closing --data-urlencode "business_date=$BDAY" \
  --data-urlencode "counted_total=0" --data-urlencode "open_bills_checked=1" >/dev/null
Z=$(db1 "SELECT id FROM register_closings WHERE branch_id = $SUITE_BID AND kind = 'close'")
reports() { db1 "SELECT count(*) || '/' || count(reprint_of) FROM print_jobs WHERE closing_id = ${Z:-0} AND kind = 'report'"; }
[ -n "$Z" ] && [ "$(reports)" = "1/0" ] && ok "CF-L-B2 the close queues one closing report" || ng "CF-L-B2 (closing '$Z', reports $(reports))"
post /dev/null $JM "/admin/register/closing/${Z:-0}/print" /admin/register/closing >/dev/null
[ "$(reports)" = "2/1" ] && ok "CF-L-B2 printing it again is a marked copy" || ng "CF-L-B2 copy (reports $(reports))"
hxbill pay --data-urlencode "method=card_external"
N=$(grep -o 'no more payments can be recorded today' ${T}_hx.html | grep -c .)
[ "$(paid)" = "0/0" ] && [ "$N" = "1" ] && ! grep -q 'refunds for it' ${T}_hx.html \
  && ok "CF-L-B1 a payment after the close is refused in payment words, once" || ng "CF-L-B1 (paid $(paid), said $N times)"

stop_printer
result
[ "$FAIL" = "0" ]
