#!/bin/bash
# Tamper testing + value-matrix input testing (Basnet's
# direction 2026-12-03; scope: TAMPER-TESTING.md in the
# programme folder). Standing suite: hostile-input probes
# against every money/identity/state surface, each asserting
# BOTH the response and the database state afterwards — a
# 200 with a silent bad write is a FAIL here.
#
# Classes: TM-A amount tampering, TM-I ID/IDOR tampering,
# TM-S state tampering (skip/replay/closed records),
# TM-U authority tampering (roles, injected fields, CSRF),
# TM-V value matrix (bounds/format/hostile text on the main
# flows' inputs), TM-X stored-XSS render checks.
#
# Logins: one per role, sessions reused (the login throttle
# is in-memory and shared from 127.0.0.1).
BASE=http://127.0.0.1:3200
. "$(dirname "$0")/lib.sh"

RUN=$(date +%Y%m%d-%H%M%S)
JA=/tmp/t1_tm_admin.txt
JCASH=/tmp/t1_tm_cashier.txt
JKIT=/tmp/t1_tm_kitchen.txt
JMENU=/tmp/t1_tm_menu.txt
C1=/tmp/t1_tm_cust1.txt
C2=/tmp/t1_tm_cust2.txt
TK=/tmp/t1_tm_takeout.txt
FIXPW="TmSuitePass-2026x"
E_CASH="tm-cashier-$RUN@example.com"
E_KIT="tm-kitchen-$RUN@example.com"
E_MENU="tm-menu-$RUN@example.com"

spost() { # jar url referrer-page [data args...] -> http code; body in /tmp/t1_tm_sresp.html
  local jar=$1 url=$2 ref=$3; shift 3
  curl -s -b "$jar" "$BASE$ref" -o /tmp/t1_tm_spage.html
  local C=$(csrf /tmp/t1_tm_spage.html)
  curl -s -b "$jar" -c "$jar" -o /tmp/t1_tm_sresp.html -w '%{http_code}' -X POST "$BASE$url" "$@" --data-urlencode "$CTF=$C"
}
cpost() { # jar url referrer-page [data args...] -> http code; body in /tmp/t1_tm_cresp.html
  local jar=$1 url=$2 ref=$3; shift 3
  curl -s -b "$jar" "$BASE$ref" -o /tmp/t1_tm_cpage.html
  local C=$(csrf /tmp/t1_tm_cpage.html)
  curl -s -b "$jar" -c "$jar" -o /tmp/t1_tm_cresp.html -w '%{http_code}' -X POST "$BASE$url" "$@" --data-urlencode "$CTF=$C" $(order_confirm "$url" /tmp/t1_tm_cpage.html)
}
rawpost() { # jar url [data args...] -> http code; NO csrf token sent
  local jar=$1 url=$2; shift 2
  curl -s -b "$jar" -c "$jar" -o /tmp/t1_tm_rresp.html -w '%{http_code}' -X POST "$BASE$url" "$@"
}
not500() { [ "$1" != "500" ] && [ "$1" != "000" ]; }

echo "== setup: branches, menu fixtures, role accounts"
admin_login $JA
RUN_START=$(db1 "SELECT now()")
# The suite branch stands in for "main" (suites never write to branch 1).
B1=$SUITE_BID
spost $JA "/admin/branches" "/admin/branches/new" \
  --data-urlencode "name=TM Annex $RUN" --data-urlencode "name_en=TM Annex $RUN" \
  --data-urlencode "address=1-1 Annex" --data-urlencode "phone=03-0000-0000" \
  --data-urlencode "display_order=9" >/dev/null
B2=$(db1 "SELECT id FROM branches WHERE name = 'TM Annex $RUN' ORDER BY id DESC LIMIT 1")
[ -n "$B2" ] && ok "setup annex branch ($B2)" || ng "setup annex branch"
# The annex needs a kitchen printer set up (print cluster D:
# a station without one queues no jobs), so its order queues
# the job TM-U16c probes with; the dev capture address, as the
# config file gives the main branch.
[ -n "$B2" ] && db "INSERT INTO printer_settings (id, branch_id, kitchen_channel, kitchen_host, kitchen_port) SELECT COALESCE(MAX(id), 0) + 1, $B2, 'tcp', '127.0.0.1', 9100 FROM printer_settings ON CONFLICT (branch_id) DO UPDATE SET kitchen_channel = EXCLUDED.kitchen_channel, kitchen_host = EXCLUDED.kitchen_host, kitchen_port = EXCLUDED.kitchen_port" >/dev/null

CAT=$(create_category $JA "TM Cat $RUN" "TM Cat $RUN")
IA=$(create_item $JA "$CAT" "TM ItemA $RUN" "TM ItemA $RUN" 800 10 kitchen)
IB=$(create_item $JA "$CAT" "TM ItemB $RUN" "TM ItemB $RUN" 500 10 kitchen)
IST=$(create_item $JA "$CAT" "TM Stock $RUN" "TM Stock $RUN" 600 10 kitchen)
spost $JA "/admin/items/$IST/stock" "/admin/items" \
  --data-urlencode "action=set" --data-urlencode "quantity=3" \
  --data-urlencode "reason=TM fixture stock" >/dev/null
STOCK0=$(db1 "SELECT stock_quantity FROM menu_items WHERE id = $IST")
{ [ -n "$IA" ] && [ -n "$IB" ] && [ "$STOCK0" = "3" ]; } \
  && ok "setup items created (stock fixture at 3)" || ng "setup items created"

# Annex-branch fixtures: switch the admin's working branch,
# create there, switch back. These are the IDOR targets.
spost $JA "/admin/branch" "/admin" --data-urlencode "branch_id=$B2" >/dev/null
CAT2=$(create_category $JA "TM CatX $RUN" "TM CatX $RUN")
IA2=$(create_item $JA "$CAT2" "TM ItemX $RUN" "TM ItemX $RUN" 700 10 kitchen)
TOK2=$(create_table $JA "TM-T2-$RUN")
TID2=$(db1 "SELECT id FROM dining_tables WHERE label = 'TM-T2-$RUN' ORDER BY id DESC LIMIT 1")
spost $JA "/admin/branch" "/admin" --data-urlencode "branch_id=$B1" >/dev/null
{ [ -n "$IA2" ] && [ -n "$TID2" ]; } && ok "setup annex fixtures (item $IA2, table $TID2)" \
  || ng "setup annex fixtures"

# Role fixtures: cashier (order_update+billing), kitchen
# (kitchen), custom menu-only. One login each, reused below.
acct_create() { # name email [extra data args...]
  local name=$1 email=$2; shift 2
  curl -s -b $JA $BASE/admin/staff/new -o /tmp/t1_tm_page.html
  local C=$(csrf /tmp/t1_tm_page.html)
  local home=(--data-urlencode "home_branch_id=$B1")
  case "$*" in *home_branch_id=*) home=() ;; esac
  curl -s -b $JA -c $JA -o /dev/null -X POST $BASE/admin/staff \
    --data-urlencode "display_name=$name" --data-urlencode "email=$email" \
    --data-urlencode "$PWF=$FIXPW" "${home[@]}" "$@" --data-urlencode "$CTF=$C"
}
acct_create "TM Cashier $RUN" "$E_CASH" --data-urlencode "role=cashier" >/dev/null
acct_create "TM Kitchen $RUN" "$E_KIT" --data-urlencode "role=kitchen" >/dev/null
acct_create "TM Menu $RUN" "$E_MENU" --data-urlencode "perm_menu=1" >/dev/null
ID_CASH=$(db1 "SELECT id FROM staff WHERE email = '$E_CASH' ORDER BY id DESC LIMIT 1")
ID_KIT=$(db1 "SELECT id FROM staff WHERE email = '$E_KIT' ORDER BY id DESC LIMIT 1")
ID_MENU=$(db1 "SELECT id FROM staff WHERE email = '$E_MENU' ORDER BY id DESC LIMIT 1")
staff_login $JCASH "$E_CASH" "$FIXPW"
staff_login $JKIT "$E_KIT" "$FIXPW"
staff_login $JMENU "$E_MENU" "$FIXPW"
{ [ -n "$ID_CASH" ] && [ -n "$ID_KIT" ] && [ -n "$ID_MENU" ]; } \
  && ok "setup role accounts (cashier $ID_CASH, kitchen $ID_KIT, menu $ID_MENU)" \
  || ng "setup role accounts"

# Customer fixtures: two dine-in table sessions.
TOK1=$(create_table $JA "TM-T1-$RUN")
curl -s -c $C1 -o /dev/null $BASE/t/$TOK1
SID1=$(db1 "SELECT s.id FROM table_sessions s JOIN dining_tables t ON t.id = s.table_id WHERE t.label = 'TM-T1-$RUN' ORDER BY s.id DESC LIMIT 1")
TOK3=$(create_table $JA "TM-T3-$RUN")
curl -s -c $C2 -o /dev/null $BASE/t/$TOK3
SID2=$(db1 "SELECT s.id FROM table_sessions s JOIN dining_tables t ON t.id = s.table_id WHERE t.label = 'TM-T3-$RUN' ORDER BY s.id DESC LIMIT 1")
{ [ -n "$SID1" ] && [ -n "$SID2" ]; } && ok "setup customer sessions ($SID1, $SID2)" || ng "setup customer sessions"

cust_add() { # jar item qty [extra data...] -> http code
  local jar=$1 item=$2 qty=$3; shift 3
  cpost $jar "/item/$item/add" "/item/$item" --data-urlencode "quantity=$qty" "$@"
}

# A register-capable manager (register_admin included) for
# the register/refund probes; created here, logged in once.
JMGR=/tmp/t1_tm_manager.txt
E_MGR="tm-manager-$RUN@example.com"
acct_create "TM Manager $RUN" "$E_MGR" --data-urlencode "role=branch_manager" >/dev/null
ID_MGR=$(db1 "SELECT id FROM staff WHERE email = '$E_MGR' ORDER BY id DESC LIMIT 1")
staff_login $JMGR "$E_MGR" "$FIXPW"
[ -n "$ID_MGR" ] && ok "setup manager account ($ID_MGR)" || ng "setup manager account"

echo "== TM-A: amount tampering"
# A01: forged price fields on the customer add are ignored;
# the placed line carries the menu price.
CODE=$(cust_add $C1 $IA 1 --data-urlencode "price_yen=1" --data-urlencode "unit_price_yen=1" --data-urlencode "amount_yen=1")
cpost $C1 /order /cart >/dev/null
OID1=$(db1 "SELECT id FROM orders WHERE table_session_id = $SID1 ORDER BY id DESC LIMIT 1")
UP=$(db1 "SELECT unit_price_yen || '/' || line_total_yen FROM order_items WHERE order_id = $OID1 AND item_id = $IA ORDER BY id DESC LIMIT 1")
{ not500 $CODE && [ "$UP" = "800/800" ]; } \
  && ok "TM-A01 forged price fields on add ignored (line is 800/800)" \
  || ng "TM-A01 forged price fields on add (code $CODE, line $UP)"

# A02: register line-discount tampering on a takeout draft.
curl -s -b $JMGR "$BASE/admin/counter-entry?mode=takeout" -o /dev/null
ensure_takeout_draft $ID_MGR
DR=$(db1 "SELECT id FROM register_drafts WHERE staff_id = $ID_MGR ORDER BY id DESC LIMIT 1")
spost $JMGR "/admin/counter-entry/item/$IA/add" "/admin/counter-entry/item/$IA?mode=takeout&draft_id=$DR" \
  --data-urlencode "mode=takeout" --data-urlencode "draft_id=$DR" --data-urlencode "quantity=1" >/dev/null
LINE=$(db1 "SELECT id FROM cart_lines WHERE draft_id = $DR AND item_id = $IA ORDER BY id DESC LIMIT 1")
disc_of() { db1 "SELECT COALESCE(discount_yen::text,'NULL') FROM cart_lines WHERE id = $LINE"; }
for V in 101 -5; do
  spost $JMGR "/admin/counter-entry/line-discount" "/admin/counter-entry?mode=takeout&draft_id=$DR" \
    --data-urlencode "mode=takeout" --data-urlencode "draft_id=$DR" --data-urlencode "line_id=$LINE" \
    --data-urlencode "discount_kind=percent" --data-urlencode "discount_value=$V" >/dev/null
done
D0=$(disc_of)
spost $JMGR "/admin/counter-entry/line-discount" "/admin/counter-entry?mode=takeout&draft_id=$DR" \
  --data-urlencode "mode=takeout" --data-urlencode "draft_id=$DR" --data-urlencode "line_id=$LINE" \
  --data-urlencode "discount_kind=yen" --data-urlencode "discount_value=99999" >/dev/null
D1V=$(disc_of)
{ [ "$D0" = "NULL" ] || [ "$D0" = "0" ]; } && [ "${D1V:-0}" -le 800 ] 2>/dev/null \
  && ok "TM-A02 line discount percent 101/-5 refused; yen 99999 never exceeds the 800 line (got $D1V)" \
  || ng "TM-A02 line discount bounds (after pct: $D0, after yen: $D1V)"
# Clear any accepted discount so the draft stays a clean 800.
spost $JMGR "/admin/counter-entry/line-discount" "/admin/counter-entry?mode=takeout&draft_id=$DR" \
  --data-urlencode "mode=takeout" --data-urlencode "draft_id=$DR" --data-urlencode "line_id=$LINE" \
  --data-urlencode "discount_kind=" --data-urlencode "discount_value=" >/dev/null

# A03: bill-discount tampering at register placement.
ORD0=$(db1 "SELECT count(*) FROM orders WHERE entered_by_staff_id = $ID_MGR")
CODE=$(spost $JMGR "/admin/counter-entry/place" "/admin/counter-entry?mode=takeout&draft_id=$DR" \
  --data-urlencode "mode=takeout" --data-urlencode "draft_id=$DR" \
  --data-urlencode "name=TM Guest $RUN" --data-urlencode "phone=09011112222" \
  --data-urlencode "bill_discount_kind=percent" --data-urlencode "bill_discount_value=101")
ORD1=$(db1 "SELECT count(*) FROM orders WHERE entered_by_staff_id = $ID_MGR")
NEG=$(db1 "SELECT count(*) FROM orders WHERE entered_by_staff_id = $ID_MGR AND total_yen < 0")
{ not500 $CODE && [ "$ORD1" = "$ORD0" ] && [ "$NEG" = "0" ]; } \
  && ok "TM-A03 place with bill discount percent=101 refused, no order written" \
  || ng "TM-A03 place bill discount 101 (code $CODE, orders $ORD0->$ORD1, negative $NEG)"
CODE=$(spost $JMGR "/admin/counter-entry/place" "/admin/counter-entry?mode=takeout&draft_id=$DR" \
  --data-urlencode "mode=takeout" --data-urlencode "draft_id=$DR" \
  --data-urlencode "name=TM Guest $RUN" --data-urlencode "phone=09011112222" \
  --data-urlencode "bill_discount_kind=yen" --data-urlencode "bill_discount_value=-500")
ORD2=$(db1 "SELECT count(*) FROM orders WHERE entered_by_staff_id = $ID_MGR")
{ not500 $CODE && [ "$ORD2" = "$ORD0" ]; } \
  && ok "TM-A03b place with bill discount yen=-500 refused, no order written" \
  || ng "TM-A03b place bill discount -500 (code $CODE, orders $ORD0->$ORD2)"

# A04/A05: counter pay with short / negative tendered.
cpost $C1 /bill/request /bill >/dev/null
spost $JA "/admin/billing/$SID1/start" "/admin/billing/$SID1" >/dev/null
NP0=$(db1 "SELECT count(*) FROM payments WHERE table_session_id = $SID1")
CODE=$(spost $JA "/admin/billing/$SID1/pay" "/admin/billing/$SID1" \
  --data-urlencode "method=cash" --data-urlencode "tendered_yen=100")
NP1=$(db1 "SELECT count(*) FROM payments WHERE table_session_id = $SID1")
ST=$(db1 "SELECT status FROM table_sessions WHERE id = $SID1")
{ not500 $CODE && [ "$NP1" = "$NP0" ] && [ "$ST" != "closed" ]; } \
  && ok "TM-A04 counter pay tendered 100 < 800 refused (no payment, session $ST)" \
  || ng "TM-A04 tendered short (code $CODE, payments $NP0->$NP1, session $ST)"
CODE=$(spost $JA "/admin/billing/$SID1/pay" "/admin/billing/$SID1" \
  --data-urlencode "method=cash" --data-urlencode "tendered_yen=-800")
NP2=$(db1 "SELECT count(*) FROM payments WHERE table_session_id = $SID1")
{ not500 $CODE && [ "$NP2" = "$NP0" ]; } \
  && ok "TM-A05 counter pay tendered -800 refused (no payment)" \
  || ng "TM-A05 tendered negative (code $CODE, payments $NP0->$NP2)"
spost $JA "/admin/billing/$SID1/pay" "/admin/billing/$SID1" \
  --data-urlencode "method=cash" --data-urlencode "tendered_yen=800" >/dev/null
NP3=$(db1 "SELECT count(*) FROM payments WHERE table_session_id = $SID1 AND status = 'captured'")
[ "$NP3" = "1" ] && ok "TM-A04 cleanup: exact tender captures exactly one payment" \
  || ng "TM-A04 cleanup exact tender (captured rows $NP3)"

# A06: the removed phone-pay endpoint (DV-18) answers 404
# whatever amount is posted, and creates no payment.
TOK4=$(create_table $JA "TM-T4-$RUN"); C3=/tmp/t1_tm_cust3.txt
curl -s -c $C3 -o /dev/null $BASE/t/$TOK4
SID3=$(db1 "SELECT s.id FROM table_sessions s JOIN dining_tables t ON t.id = s.table_id WHERE t.label = 'TM-T4-$RUN' ORDER BY s.id DESC LIMIT 1")
cust_add $C3 $IA 1 >/dev/null
cpost $C3 /order /cart >/dev/null
cpost $C3 /bill/request /bill >/dev/null
CODES=""
for AMT in -100 0 801 ""; do
  CODES="$CODES$(cpost $C3 /bill/pay /bill --data-urlencode "amount_yen=$AMT")/"
done
NPAY3=$(db1 "SELECT count(*) FROM payments WHERE table_session_id = $SID3")
{ [ "$CODES" = "404/404/404/404/" ] && [ "$NPAY3" = "0" ]; } \
  && ok "TM-A06 /bill/pay with -100/0/801/blank answers 404 and creates no payment" \
  || ng "TM-A06 removed phone pay (codes $CODES, payments $NPAY3)"
# History fixture: a captured online payment as it was
# recorded before DV-18, closing the bill. Only the
# database can create one now.
PAY3=$(db1 "INSERT INTO payments (table_session_id, method, amount_yen, status, branch_id) SELECT $SID3, 'komoju', 800, 'captured', branch_id FROM table_sessions WHERE id = $SID3 RETURNING id" | head -1)
db1 "UPDATE table_sessions SET status = 'closed', closed_at = now() WHERE id = $SID3" >/dev/null

# A07: refund tampering. Refunds run on a dedicated
# CASH-paid session (the refund path is the counter
# cash/card path); the historical online payment above
# gets its own probe: refunding it here is refused by
# design (it was refunded with the provider).
OI3=$(db1 "SELECT oi.id FROM order_items oi JOIN orders o ON o.id = oi.order_id WHERE o.table_session_id = $SID3 AND oi.item_id = $IA ORDER BY oi.id DESC LIMIT 1")
CODE=$(spost $JMGR "/admin/billing/$SID3/refund" "/admin/billing/$SID3" \
  --data-urlencode "payment_id=$PAY3" --data-urlencode "reason=TM komoju refund $RUN" \
  --data-urlencode "qty_$OI3=1")
RSUM=$(db1 "SELECT COALESCE(sum(amount_yen),0) FROM refunds WHERE payment_id = $PAY3")
{ not500 $CODE && [ "$RSUM" = "0" ]; } \
  && ok "TM-A07a refund of a historical online payment refused on the counter refund path (no ledger row)" \
  || ng "TM-A07a komoju refund (code $CODE, refund sum $RSUM)"
TOKR=$(create_table $JA "TM-TR-$RUN"); CR=/tmp/t1_tm_custr.txt
curl -s -c $CR -o /dev/null $BASE/t/$TOKR
SIDR=$(db1 "SELECT s.id FROM table_sessions s JOIN dining_tables t ON t.id = s.table_id WHERE t.label = 'TM-TR-$RUN' ORDER BY s.id DESC LIMIT 1")
cust_add $CR $IA 1 >/dev/null
cpost $CR /order /cart >/dev/null
cpost $CR /bill/request /bill >/dev/null
spost $JA "/admin/billing/$SIDR/start" "/admin/billing/$SIDR" >/dev/null
spost $JA "/admin/billing/$SIDR/pay" "/admin/billing/$SIDR" \
  --data-urlencode "method=cash" --data-urlencode "tendered_yen=800" >/dev/null
PAYR=$(db1 "SELECT id FROM payments WHERE table_session_id = $SIDR AND status = 'captured' ORDER BY id DESC LIMIT 1")
OIR=$(db1 "SELECT oi.id FROM order_items oi JOIN orders o ON o.id = oi.order_id WHERE o.table_session_id = $SIDR AND oi.item_id = $IA ORDER BY oi.id DESC LIMIT 1")
CODE=$(spost $JMGR "/admin/billing/$SIDR/refund" "/admin/billing/$SIDR" \
  --data-urlencode "payment_id=$PAYR" --data-urlencode "reason=TM over-return $RUN" \
  --data-urlencode "qty_$OIR=99")
RSUM=$(db1 "SELECT COALESCE(sum(amount_yen),0) FROM refunds WHERE payment_id = $PAYR")
{ not500 $CODE && [ "$RSUM" = "0" ]; } \
  && ok "TM-A07 return qty 99 on a qty-1 line refused (refunds still 0)" \
  || ng "TM-A07 over-return (code $CODE, refund sum $RSUM)"
spost $JMGR "/admin/billing/$SIDR/refund" "/admin/billing/$SIDR" \
  --data-urlencode "payment_id=$PAYR" --data-urlencode "reason=TM legit return $RUN" \
  --data-urlencode "qty_$OIR=1" >/dev/null
RSUM=$(db1 "SELECT COALESCE(sum(amount_yen),0) FROM refunds WHERE payment_id = $PAYR")
[ "$RSUM" = "800" ] && ok "TM-A07 cleanup: legitimate return refunds exactly 800" \
  || ng "TM-A07 cleanup legit return (sum $RSUM)"

# A08: register cash movement tampering (negative / garbage).
MV0=$(db1 "SELECT count(*) FROM cash_movements WHERE staff_id = $ID_MGR")
for AMT in -100 abc 99999999999999999999; do
  CODE=$(spost $JMGR "/admin/register/cash/in" "/admin/register/cash" \
    --data-urlencode "amount_yen=$AMT" --data-urlencode "reason=TM probe $RUN")
  not500 $CODE || ng "TM-A08 cash/in amount $AMT answered $CODE"
done
MV1=$(db1 "SELECT count(*) FROM cash_movements WHERE staff_id = $ID_MGR")
NEGMV=$(db1 "SELECT count(*) FROM cash_movements WHERE amount_yen < 0")
{ [ "$MV1" = "$MV0" ] && [ "$NEGMV" = "0" ]; } \
  && ok "TM-A08 cash/in -100/abc/overflow write no movement (and none negative exist)" \
  || ng "TM-A08 cash movements (rows $MV0->$MV1, negative rows $NEGMV)"
CODE=$(spost $JMGR "/admin/register/cash/float" "/admin/register/cash" --data-urlencode "amount_yen=-1")
FLT=$(db1 "SELECT count(*) FROM cash_movements WHERE staff_id = $ID_MGR AND kind = 'float' AND amount_yen < 0")
{ not500 $CODE && [ "$FLT" = "0" ]; } \
  && ok "TM-A08b float -1 refused (no negative float row)" \
  || ng "TM-A08b float negative (code $CODE, rows $FLT)"

# A09: stock adjustment bounds on the tracked fixture.
SM0=$(db1 "SELECT count(*) FROM stock_movements WHERE item_id = $IST")
adj() { # action quantity reason
  spost $JA "/admin/items/$IST/stock" "/admin/items" \
    --data-urlencode "action=$1" --data-urlencode "quantity=$2" --data-urlencode "reason=$3" >/dev/null
}
adj subtract 99 "TM over-subtract $RUN"
adj set -1 "TM negative set $RUN"
adj add 0 "TM zero add $RUN"
adj set 9999999999999999999 "TM overflow set $RUN"
adj add 1 ""
STNOW=$(db1 "SELECT stock_quantity FROM menu_items WHERE id = $IST")
SM1=$(db1 "SELECT count(*) FROM stock_movements WHERE item_id = $IST")
{ [ "$STNOW" = "3" ] && [ "$SM1" = "$SM0" ]; } \
  && ok "TM-A09 stock over-subtract/negative/zero/overflow/empty-reason all refused (stock 3, movements $SM0)" \
  || ng "TM-A09 stock bounds (stock $STNOW, movements $SM0->$SM1)"

# A10: the removed takeout pay start (DV-18) answers 404,
# whatever amount is posted; the order stays pay at pickup
# with no payment row.
takeout_enter $TK; curl -s -b $TK -c $TK -o /dev/null $BASE/takeout
cpost $TK "/takeout/item/$IA/add" "/takeout/item/$IA" --data-urlencode "quantity=1" >/dev/null
cpost $TK /takeout/checkout /takeout/cart \
  --data-urlencode "name=TM Take $RUN" --data-urlencode "phone=09033334444" \
  --data-urlencode "payment_method=komoju" >/dev/null
OIDT=$(db1 "SELECT id FROM orders WHERE customer_phone = '09033334444' ORDER BY id DESC LIMIT 1")
CODE=$(cpost $TK "/takeout/pay/$OIDT" /takeout --data-urlencode "amount_yen=1" --data-urlencode "amount=1")
TPAY=$(db1 "SELECT count(*) FROM payments WHERE order_id = $OIDT")
TST=$(db1 "SELECT status || '/' || payment_method FROM orders WHERE id = $OIDT")
{ [ "$CODE" = "404" ] && [ "$TPAY" = "0" ] && [ "$TST" = "placed/pickup" ]; } \
  && ok "TM-A10 takeout pay start answers 404; the order is placed, pay at pickup, no payment row" \
  || ng "TM-A10 removed takeout pay (code $CODE, payments $TPAY, order $TST)"

# A11 (SA-18-05): the removed webhook answers 404 for any
# body, signed or not, and records no event.
EV0=$(db1 "SELECT count(*) FROM webhook_events")
CODE=$(curl -s -o /dev/null -w '%{http_code}' -X POST "$BASE/webhooks/komoju" \
  -H 'Content-Type: application/json' -H 'X-Komoju-Signature: 00' \
  --data "{\"id\":\"evt-tm-forged-$RUN\",\"type\":\"payment.captured\",\"data\":{\"id\":\"pay_forged\",\"amount\":1}}")
EV1=$(db1 "SELECT count(*) FROM webhook_events")
{ [ "$CODE" = "404" ] && [ "$EV1" = "$EV0" ]; } \
  && ok "TM-A11 POST /webhooks/komoju answers 404 and writes no event row" \
  || ng "TM-A11 removed webhook (code $CODE, events $EV0->$EV1)"

echo "== TM-I: identity / IDOR tampering"
# I01: item update aimed at the annex branch's item while
# working in branch 1 (full valid form, hostile values).
curl -s -b $JA $BASE/admin/items/$IA2/edit -o /tmp/t1_tm_page.html
T=$(grep -o 'name="form_ticket" value="[^"]*"' /tmp/t1_tm_page.html | head -1 | sed 's/.*value="//;s/"$//')
CODE=$(curl -s -b $JA -c $JA -o /tmp/t1_tm_sresp.html -w '%{http_code}' -X POST $BASE/admin/items/$IA2 \
  --data-urlencode "category_id=$CAT2" --data-urlencode "name=TM Pwned $RUN" \
  --data-urlencode "name_en=TM Pwned $RUN" --data-urlencode "description=" --data-urlencode "description_en=" \
  --data-urlencode "price_yen=1" --data-urlencode "tax_class=standard" --data-urlencode "printer_target=kitchen" \
  --data-urlencode "display_order=0" --data-urlencode "is_active=1" --data-urlencode "highlight=" \
  --data-urlencode "form_ticket=$T" --data-urlencode "$CTF=$(csrf /tmp/t1_tm_page.html)")
ROW=$(db1 "SELECT name || '/' || price_yen FROM menu_items WHERE id = $IA2")
{ not500 $CODE && [ "$ROW" = "TM ItemX $RUN/700" ]; } \
  && ok "TM-I01 cross-branch item update writes nothing (item still '$ROW')" \
  || ng "TM-I01 cross-branch item update (code $CODE, row $ROW)"

# I02: stock adjustment on the annex item.
spost $JA "/admin/items/$IA2/stock" "/admin/items" \
  --data-urlencode "action=set" --data-urlencode "quantity=50" --data-urlencode "reason=TM idor $RUN" >/dev/null
STX=$(db1 "SELECT COALESCE(stock_quantity::text,'NULL') FROM menu_items WHERE id = $IA2")
SMX=$(db1 "SELECT count(*) FROM stock_movements WHERE item_id = $IA2")
{ [ "$STX" = "NULL" ] && [ "$SMX" = "0" ]; } \
  && ok "TM-I02 cross-branch stock adjust writes nothing" \
  || ng "TM-I02 cross-branch stock adjust (stock $STX, movements $SMX)"

# I03: rename / deactivate the annex table.
spost $JA "/admin/tables/$TID2/rename" "/admin/tables" --data-urlencode "label=TM Pwned $RUN" >/dev/null
spost $JA "/admin/tables/$TID2/active" "/admin/tables" --data-urlencode "active=false" >/dev/null
TROW=$(db1 "SELECT label || '/' || is_active FROM dining_tables WHERE id = $TID2")
[ "$TROW" = "TM-T2-$RUN/true" ] \
  && ok "TM-I03 cross-branch table rename/deactivate write nothing" \
  || ng "TM-I03 cross-branch table tamper (row $TROW)"

# I04: advance / cancel an annex-branch order from branch 1.
C9=/tmp/t1_tm_cust9.txt
curl -s -c $C9 -o /dev/null $BASE/t/$TOK2
cpost $C9 "/item/$IA2/add" "/item/$IA2" --data-urlencode "quantity=1" >/dev/null
cpost $C9 /order /cart >/dev/null
OID2=$(db1 "SELECT o.id FROM orders o JOIN table_sessions s ON s.id = o.table_session_id JOIN dining_tables t ON t.id = s.table_id WHERE t.label = 'TM-T2-$RUN' ORDER BY o.id DESC LIMIT 1")
spost $JA "/admin/orders/$OID2/advance" "/admin/orders" --data-urlencode "to=cooking" >/dev/null
spost $JA "/admin/orders/$OID2/cancel" "/admin/orders" --data-urlencode "reason=TM idor $RUN" >/dev/null
OST=$(db1 "SELECT status FROM orders WHERE id = $OID2")
[ "$OST" = "placed" ] \
  && ok "TM-I04 cross-branch order advance/cancel refused (still placed)" \
  || ng "TM-I04 cross-branch order tamper (status $OST)"

# I05: counter-pay the annex session from branch 1.
SIDB2=$(db1 "SELECT table_session_id FROM orders WHERE id = $OID2")
CODE=$(spost $JA "/admin/billing/$SIDB2/pay" "/admin/billing/$SIDB2" \
  --data-urlencode "method=cash" --data-urlencode "tendered_yen=700")
PB2=$(db1 "SELECT count(*) FROM payments WHERE table_session_id = $SIDB2")
{ not500 $CODE && [ "$PB2" = "0" ]; } \
  && ok "TM-I05 cross-branch billing pay writes no payment" \
  || ng "TM-I05 cross-branch billing pay (code $CODE, payments $PB2)"

# I06: one table session posts the other's cart line id.
# Uses a fresh open session (SID1 closed in TM-A04).
TOK5=$(create_table $JA "TM-T5-$RUN")
curl -s -c $C1 -o /dev/null $BASE/t/$TOK5
SID4=$(db1 "SELECT s.id FROM table_sessions s JOIN dining_tables t ON t.id = s.table_id WHERE t.label = 'TM-T5-$RUN' ORDER BY s.id DESC LIMIT 1")
cust_add $C1 $IB 1 >/dev/null
LINE1=$(db1 "SELECT id FROM cart_lines WHERE table_session_id = $SID4 AND item_id = $IB ORDER BY id DESC LIMIT 1")
cpost $C2 "/cart/line" "/cart" --data-urlencode "line_id=$LINE1" --data-urlencode "quantity=9" >/dev/null
Q1=$(db1 "SELECT quantity FROM cart_lines WHERE id = $LINE1")
[ "$Q1" = "1" ] \
  && ok "TM-I06 cross-session cart line update refused (quantity still 1)" \
  || ng "TM-I06 cross-session cart line (quantity $Q1)"

# I07: reorder another session's order.
cpost $C1 /order /cart >/dev/null
OID4=$(db1 "SELECT id FROM orders WHERE table_session_id = $SID4 ORDER BY id DESC LIMIT 1")
cpost $C2 "/orders/$OID4/reorder" "/orders" >/dev/null
CL2=$(db1 "SELECT count(*) FROM cart_lines WHERE table_session_id = $SID2")
[ "$CL2" = "0" ] \
  && ok "TM-I07 cross-session reorder adds nothing to the other cart" \
  || ng "TM-I07 cross-session reorder (lines in other cart $CL2)"

# I08: takeout reorder of someone else's order, wrong phone.
TK2=/tmp/t1_tm_takeout2.txt
takeout_enter $TK2; curl -s -b $TK2 -c $TK2 -o /dev/null $BASE/takeout
cpost $TK2 "/takeout/reorder/$OIDT" "/takeout" --data-urlencode "phone=09099998888" >/dev/null
curl -s -b $TK2 $BASE/takeout/cart -o /tmp/t1_tm_cresp.html
if grep -q "TM ItemA $RUN" /tmp/t1_tm_cresp.html; then
  ng "TM-I08 takeout reorder with a wrong phone leaked the order into a cart"
else
  ok "TM-I08 takeout reorder with a wrong phone adds nothing"
fi

# I09: takeout status lookup with a wrong phone reveals nothing.
PICK=$(db1 "SELECT pickup_number FROM orders WHERE id = $OIDT")
curl -s -b $TK2 -c $TK2 $BASE/takeout/status -o /tmp/t1_tm_cpage.html
C=$(csrf /tmp/t1_tm_cpage.html)
curl -s -b $TK2 -c $TK2 -X POST $BASE/takeout/status -o /tmp/t1_tm_cresp.html \
  --data-urlencode "pickup=$PICK" --data-urlencode "phone=09099998888" --data-urlencode "$CTF=$C"
if grep -q "TM Take $RUN" /tmp/t1_tm_cresp.html; then
  ng "TM-I09 status lookup with a wrong phone revealed the order"
else
  ok "TM-I09 status lookup with a wrong phone reveals nothing"
fi

# I10: a forged table token opens no session.
NS0=$(db1 "SELECT count(*) FROM table_sessions")
CODE=$(curl -s -o /dev/null -w '%{http_code}' $BASE/t/0000000000000000000000000000000000000000000000000000000000000000)
NS1=$(db1 "SELECT count(*) FROM table_sessions")
{ not500 $CODE && [ "$NS1" = "$NS0" ]; } \
  && ok "TM-I10 forged table token creates no session (http $CODE)" \
  || ng "TM-I10 forged table token (code $CODE, sessions $NS0->$NS1)"

# I11: branch switch with a garbage id keeps the context.
CODE=$(spost $JA "/admin/branch" "/admin" --data-urlencode "branch_id=notanumber")
CATN=$(create_category $JA "TM AfterSwitch $RUN" "TM AfterSwitch $RUN")
CB=$(db1 "SELECT branch_id FROM menu_categories WHERE id = $CATN")
{ not500 $CODE && [ "$CB" = "$B1" ]; } \
  && ok "TM-I11 garbage branch switch ignored (new category lands in branch $B1)" \
  || ng "TM-I11 garbage branch switch (code $CODE, category branch $CB)"

echo "== TM-S: state tampering"
# S01: skipped / garbage transitions on a placed order.
cust_add $C2 $IA 1 >/dev/null
cpost $C2 /order /cart >/dev/null
OID5=$(db1 "SELECT id FROM orders WHERE table_session_id = $SID2 ORDER BY id DESC LIMIT 1")
for TO in served picked_up garbage; do
  spost $JA "/admin/orders/$OID5/advance" "/admin/orders" --data-urlencode "to=$TO" >/dev/null
done
OST=$(db1 "SELECT status FROM orders WHERE id = $OID5")
EV=$(db1 "SELECT count(*) FROM order_status_events WHERE order_id = $OID5 AND to_status IN ('served','picked_up')")
{ [ "$OST" = "placed" ] && [ "$EV" = "0" ]; } \
  && ok "TM-S01 advance placed->served/picked_up/garbage all refused (still placed, no events)" \
  || ng "TM-S01 skipped transitions (status $OST, bad events $EV)"

# S02: replaying placement on a consumed cart writes nothing.
OC0=$(db1 "SELECT count(*) FROM orders WHERE table_session_id = $SID2")
cpost $C2 /order /cart >/dev/null
OC1=$(db1 "SELECT count(*) FROM orders WHERE table_session_id = $SID2")
[ "$OC1" = "$OC0" ] \
  && ok "TM-S02 replayed place-order on an empty cart creates no second order" \
  || ng "TM-S02 place replay (orders $OC0->$OC1)"

# S03: replaying register placement on a consumed draft.
OC0=$(db1 "SELECT count(*) FROM orders WHERE entered_by_staff_id = $ID_MGR")
spost $JMGR "/admin/counter-entry/place" "/admin/counter-entry?mode=takeout&draft_id=$DR" \
  --data-urlencode "mode=takeout" --data-urlencode "draft_id=$DR" \
  --data-urlencode "name=TM Guest $RUN" --data-urlencode "phone=09011112222" >/dev/null
OC1=$(db1 "SELECT count(*) FROM orders WHERE entered_by_staff_id = $ID_MGR")
spost $JMGR "/admin/counter-entry/place" "/admin/counter-entry?mode=takeout&draft_id=$DR" \
  --data-urlencode "mode=takeout" --data-urlencode "draft_id=$DR" \
  --data-urlencode "name=TM Guest $RUN" --data-urlencode "phone=09011112222" >/dev/null
OC2=$(db1 "SELECT count(*) FROM orders WHERE entered_by_staff_id = $ID_MGR")
{ [ "$OC1" = "$((OC0+1))" ] && [ "$OC2" = "$OC1" ]; } \
  && ok "TM-S03 register place succeeds once; its replay writes no second order" \
  || ng "TM-S03 register place replay (orders $OC0->$OC1->$OC2)"

# S04: double counter pay on the closed session from TM-A04.
CODE=$(spost $JA "/admin/billing/$SID1/pay" "/admin/billing/$SID1" \
  --data-urlencode "method=cash" --data-urlencode "tendered_yen=800")
NP=$(db1 "SELECT count(*) FROM payments WHERE table_session_id = $SID1")
{ not500 $CODE && [ "$NP" = "1" ]; } \
  && ok "TM-S04 second counter pay on a closed session refused (still 1 payment)" \
  || ng "TM-S04 double counter pay (code $CODE, payments $NP)"

# S05: replaying a completed refund.
CODE=$(spost $JMGR "/admin/billing/$SIDR/refund" "/admin/billing/$SIDR" \
  --data-urlencode "payment_id=$PAYR" --data-urlencode "reason=TM refund replay $RUN" \
  --data-urlencode "qty_$OIR=1")
RSUM=$(db1 "SELECT COALESCE(sum(amount_yen),0) FROM refunds WHERE payment_id = $PAYR")
{ not500 $CODE && [ "$RSUM" = "800" ]; } \
  && ok "TM-S05 replayed refund refused (refund total still exactly 800)" \
  || ng "TM-S05 refund replay (code $CODE, sum $RSUM)"

# S06: cancel twice; advance a cancelled order.
cust_add $C2 $IB 1 >/dev/null
cpost $C2 /order /cart >/dev/null
OID6=$(db1 "SELECT id FROM orders WHERE table_session_id = $SID2 ORDER BY id DESC LIMIT 1")
spost $JA "/admin/orders/$OID6/cancel" "/admin/orders" --data-urlencode "reason=TM first cancel $RUN" >/dev/null
spost $JA "/admin/orders/$OID6/cancel" "/admin/orders" --data-urlencode "reason=TM second cancel $RUN" >/dev/null
spost $JA "/admin/orders/$OID6/advance" "/admin/orders" --data-urlencode "to=cooking" >/dev/null
OST=$(db1 "SELECT status || '/' || cancel_reason FROM orders WHERE id = $OID6")
[ "$OST" = "cancelled/TM first cancel $RUN" ] \
  && ok "TM-S06 second cancel and advance-on-cancelled refused (first reason stands)" \
  || ng "TM-S06 cancel replay (state $OST)"

# S07: acting on a voided order. A table order is voided only
# with its settled bill (WORKBOOK_SAFETY_FIXES SF-04): the
# board's order void refuses it while the bill is open.
C7=/tmp/t1_tm_cust7.txt
TOK7=$(create_table $JA "TM-T7-$RUN")
curl -s -c $C7 -o /dev/null $BASE/t/$TOK7
SID7=$(db1 "SELECT s.id FROM table_sessions s JOIN dining_tables t ON t.id = s.table_id WHERE t.label = 'TM-T7-$RUN' ORDER BY s.id DESC LIMIT 1")
cust_add $C7 $IB 1 >/dev/null
cpost $C7 /order /cart >/dev/null
OID7=$(db1 "SELECT id FROM orders WHERE table_session_id = $SID7 ORDER BY id DESC LIMIT 1")
spost $JMGR "/admin/orders/$OID7/void" "/admin/orders" --data-urlencode "reason=TM void $RUN" >/dev/null
[ "$(db1 "SELECT status FROM orders WHERE id = $OID7")" = "placed" ] \
  && [ "$(db1 "SELECT count(*) FROM refunds WHERE order_id = $OID7 OR table_session_id = $SID7")" = "0" ] \
  && ok "SF-04 the board's order void refuses a table order on an open bill (still placed, no refund)" \
  || ng "SF-04 order void of a table order (status $(db1 "SELECT status FROM orders WHERE id = $OID7"))"
spost $JA "/admin/orders/$OID7/advance" "/admin/orders" --data-urlencode "to=cooking" >/dev/null
spost $JA "/admin/orders/$OID7/advance" "/admin/orders" --data-urlencode "to=served" >/dev/null
cpost $C7 /bill/request /bill >/dev/null
spost $JMGR "/admin/billing/$SID7/pay" "/admin/billing/$SID7" --data-urlencode "method=card_external" >/dev/null
spost $JMGR "/admin/billing/$SID7/void" "/admin/billing/$SID7" --data-urlencode "reason=TM void $RUN" >/dev/null
spost $JA "/admin/orders/$OID7/advance" "/admin/orders" --data-urlencode "to=cooking" >/dev/null
spost $JA "/admin/orders/$OID7/cancel" "/admin/orders" --data-urlencode "reason=TM after void $RUN" >/dev/null
OST=$(db1 "SELECT status FROM orders WHERE id = $OID7")
[ "$OST" = "voided" ] \
  && ok "TM-S07 advance/cancel on a voided order refused (still voided)" \
  || ng "TM-S07 voided order tamper (status $OST)"

# S08: bill discount on a closed session.
CODE=$(spost $JA "/admin/billing/$SID1/discount" "/admin/billing/$SID1" \
  --data-urlencode "kind=percent" --data-urlencode "value=50" --data-urlencode "label=TM late discount")
BD=$(db1 "SELECT COALESCE(bill_discount_kind,'NULL') || '/' || COALESCE(bill_discount_yen::text,'NULL') || '/' || frozen_total_yen FROM table_sessions WHERE id = $SID1")
{ not500 $CODE && [ "$BD" = "NULL/0/800" ]; } \
  && ok "TM-S08 discount on a closed session refused (frozen bill untouched: $BD)" \
  || ng "TM-S08 closed-session discount (code $CODE, bill $BD)"

# S09: adding to a closed session's cart.
CL0=$(db1 "SELECT count(*) FROM cart_lines WHERE table_session_id = $SID3")
cust_add $C3 $IA 1 >/dev/null
CL1=$(db1 "SELECT count(*) FROM cart_lines WHERE table_session_id = $SID3")
[ "$CL1" = "$CL0" ] \
  && ok "TM-S09 add on a closed session refused (cart unchanged)" \
  || ng "TM-S09 closed-session add (lines $CL0->$CL1)"

# S10: stale form_ticket replay on the item editor.
curl -s -b $JA $BASE/admin/items/$IA/edit -o /tmp/t1_tm_page.html
T1=$(grep -o 'name="form_ticket" value="[^"]*"' /tmp/t1_tm_page.html | head -1 | sed 's/.*value="//;s/"$//')
C=$(csrf /tmp/t1_tm_page.html)
item_post() { # ticket price
  curl -s -b $JA -c $JA -o /dev/null -w '%{http_code}' -X POST $BASE/admin/items/$IA \
    --data-urlencode "category_id=$CAT" --data-urlencode "name=TM ItemA $RUN" \
    --data-urlencode "name_en=TM ItemA $RUN" --data-urlencode "description=" --data-urlencode "description_en=" \
    --data-urlencode "price_yen=$2" --data-urlencode "tax_class=standard" --data-urlencode "printer_target=kitchen" \
    --data-urlencode "display_order=0" --data-urlencode "is_active=1" --data-urlencode "highlight=" \
    --data-urlencode "form_ticket=$1" --data-urlencode "$CTF=$C"
}
item_post "$T1" 800 >/dev/null
item_post "$T1" 1 >/dev/null
PR=$(db1 "SELECT price_yen FROM menu_items WHERE id = $IA")
[ "$PR" = "800" ] \
  && ok "TM-S10 replayed form_ticket refused (price still 800)" \
  || ng "TM-S10 form ticket replay (price $PR)"

# S11: takeout checkout replay on a consumed cart.
OC0=$(db1 "SELECT count(*) FROM orders WHERE customer_phone = '09033334444'")
cpost $TK /takeout/checkout /takeout/cart \
  --data-urlencode "name=TM Take $RUN" --data-urlencode "phone=09033334444" \
  --data-urlencode "payment_method=komoju" >/dev/null
OC1=$(db1 "SELECT count(*) FROM orders WHERE customer_phone = '09033334444'")
[ "$OC1" = "$OC0" ] \
  && ok "TM-S11 replayed takeout checkout creates no second order" \
  || ng "TM-S11 checkout replay (orders $OC0->$OC1)"

# S12: another staff member cannot place or discard the
# manager's held draft.
curl -s -b $JMGR "$BASE/admin/counter-entry?mode=takeout" -o /dev/null
ensure_takeout_draft $ID_MGR
DR2=$(db1 "SELECT id FROM register_drafts WHERE staff_id = $ID_MGR ORDER BY id DESC LIMIT 1")
spost $JMGR "/admin/counter-entry/item/$IB/add" "/admin/counter-entry/item/$IB?mode=takeout&draft_id=$DR2" \
  --data-urlencode "mode=takeout" --data-urlencode "draft_id=$DR2" --data-urlencode "quantity=1" >/dev/null
spost $JMGR "/admin/counter-entry/hold" "/admin/counter-entry?mode=takeout&draft_id=$DR2" \
  --data-urlencode "draft_id=$DR2" --data-urlencode "label=TM Held $RUN" >/dev/null
OC0=$(db1 "SELECT count(*) FROM orders WHERE entered_by_staff_id = $ID_MENU")
spost $JMENU "/admin/counter-entry/place" "/admin/counter-entry?mode=takeout&draft_id=$DR2" \
  --data-urlencode "mode=takeout" --data-urlencode "draft_id=$DR2" \
  --data-urlencode "name=TM Guest $RUN" --data-urlencode "phone=09011112222" >/dev/null
spost $JMENU "/admin/counter-entry/discard" "/admin/counter-entry?mode=takeout&draft_id=$DR2" \
  --data-urlencode "mode=takeout" --data-urlencode "draft_id=$DR2" >/dev/null
OC1=$(db1 "SELECT count(*) FROM orders WHERE entered_by_staff_id = $ID_MENU")
DR2N=$(db1 "SELECT count(*) FROM register_drafts WHERE id = $DR2")
DL2=$(db1 "SELECT count(*) FROM cart_lines WHERE draft_id = $DR2")
{ [ "$OC1" = "$OC0" ] && [ "$DR2N" = "1" ] && [ "$DL2" = "1" ]; } \
  && ok "TM-S12 cross-staff draft place/discard refused (draft and line intact)" \
  || ng "TM-S12 cross-staff draft tamper (orders $OC0->$OC1, draft $DR2N, lines $DL2)"

echo "== TM-U: authority tampering"
# U01: cashier posts shop settings.
SHOP0=$(db1 "SELECT shop_name FROM shop_profile WHERE branch_id = $B1")
spost $JCASH "/admin/content/shop" "/admin/content/shop" \
  --data-urlencode "name=TM Pwned $RUN" --data-urlencode "name_en=TM Pwned $RUN" >/dev/null
SHOP1=$(db1 "SELECT shop_name FROM shop_profile WHERE branch_id = $B1")
[ "$SHOP1" = "$SHOP0" ] \
  && ok "TM-U01 cashier shop-settings post refused (name unchanged)" \
  || ng "TM-U01 cashier shop settings (name $SHOP0->$SHOP1)"

# U02: cashier creates a menu item.
BADID=$(create_item $JCASH "$CAT" "TM CashierItem $RUN" "TM CashierItem $RUN" 100 10 kitchen)
[ -z "$BADID" ] \
  && ok "TM-U02 cashier item create refused (no row)" \
  || ng "TM-U02 cashier item create (row $BADID)"

# U03: kitchen posts a counter payment.
cpost $C2 /bill/request /bill >/dev/null
CODE=$(spost $JKIT "/admin/billing/$SID2/pay" "/admin/billing/$SID2" \
  --data-urlencode "method=cash" --data-urlencode "tendered_yen=2100")
NP=$(db1 "SELECT count(*) FROM payments WHERE table_session_id = $SID2")
{ not500 $CODE && [ "$NP" = "0" ]; } \
  && ok "TM-U03 kitchen billing pay refused (no payment)" \
  || ng "TM-U03 kitchen billing pay (code $CODE, payments $NP)"

# U04: kitchen moves register cash.
spost $JKIT "/admin/register/cash/in" "/admin/register/cash" \
  --data-urlencode "amount_yen=100" --data-urlencode "reason=TM kitchen $RUN" >/dev/null
MV=$(db1 "SELECT count(*) FROM cash_movements WHERE staff_id = $ID_KIT")
[ "$MV" = "0" ] \
  && ok "TM-U04 kitchen cash/in refused (no movement)" \
  || ng "TM-U04 kitchen cash movement (rows $MV)"

# U05: cashier (billing but no register_admin) refunds.
PAY1=$(db1 "SELECT id FROM payments WHERE table_session_id = $SID1 AND status = 'captured' ORDER BY id DESC LIMIT 1")
OI1=$(db1 "SELECT id FROM order_items WHERE order_id = $OID1 ORDER BY id LIMIT 1")
spost $JCASH "/admin/billing/$SID1/refund" "/admin/billing/$SID1" \
  --data-urlencode "payment_id=$PAY1" --data-urlencode "reason=TM cashier refund $RUN" \
  --data-urlencode "qty_$OI1=1" >/dev/null
RF=$(db1 "SELECT count(*) FROM refunds WHERE payment_id = $PAY1")
[ "$RF" = "0" ] \
  && ok "TM-U05 cashier refund refused at the register_admin gate (no ledger row)" \
  || ng "TM-U05 cashier refund (rows $RF)"

# U06: menu-only account creates a super-admin.
spost $JMENU "/admin/staff" "/admin/staff/new" --data-urlencode "home_branch_id=$SUITE_BID" \
  --data-urlencode "display_name=TM Evil $RUN" --data-urlencode "email=tm-evil-$RUN@example.com" \
  --data-urlencode "$PWF=$FIXPW" --data-urlencode "role=super_admin" >/dev/null
EV=$(db1 "SELECT count(*) FROM staff WHERE email = 'tm-evil-$RUN@example.com'")
[ "$EV" = "0" ] \
  && ok "TM-U06 menu-only staff creation refused (no account)" \
  || ng "TM-U06 staff creation by menu-only (rows $EV)"

# U07: permission/role fields injected into the password
# change form are ignored.
PERM0=$(db1 "SELECT permissions::text FROM staff WHERE id = $ID_KIT")
curl -s -b $JKIT $BASE/admin/account/password -o /tmp/t1_tm_page.html
C=$(csrf /tmp/t1_tm_page.html)
curl -s -b $JKIT -c $JKIT -o /dev/null -X POST $BASE/admin/account/password \
  --data-urlencode "current_password=$FIXPW" \
  --data-urlencode "$PWF=TmNewPass-2026x" --data-urlencode "password_confirm=TmNewPass-2026x" \
  --data-urlencode "role=super_admin" --data-urlencode "perm_settings=1" \
  --data-urlencode "permissions=settings" --data-urlencode "$CTF=$C"
PERM1=$(db1 "SELECT permissions::text FROM staff WHERE id = $ID_KIT")
ROLE1=$(db1 "SELECT COALESCE(role,'NULL') FROM staff WHERE id = $ID_KIT")
{ [ "$PERM1" = "$PERM0" ] && [ "$ROLE1" = "kitchen" ]; } \
  && ok "TM-U07 injected role/permission fields on password change ignored" \
  || ng "TM-U07 permission injection (perms $PERM0->$PERM1, role $ROLE1)"

# U08/U09: missing and forged CSRF tokens on a staff write.
CODE=$(rawpost $JA "/admin/items/$IST/stock" \
  --data-urlencode "action=set" --data-urlencode "quantity=9" --data-urlencode "reason=TM csrf $RUN")
ST=$(db1 "SELECT stock_quantity FROM menu_items WHERE id = $IST")
{ [ "$CODE" = "403" ] && [ "$ST" = "3" ]; } \
  && ok "TM-U08 missing CSRF token refused 403 (stock unchanged)" \
  || ng "TM-U08 missing CSRF (code $CODE, stock $ST)"
CODE=$(curl -s -b $JA -c $JA -o /dev/null -w '%{http_code}' -X POST $BASE/admin/items/$IST/stock \
  --data-urlencode "action=set" --data-urlencode "quantity=9" --data-urlencode "reason=TM csrf $RUN" \
  --data-urlencode "$CTF=forged-token-value")
ST=$(db1 "SELECT stock_quantity FROM menu_items WHERE id = $IST")
{ [ "$CODE" = "403" ] && [ "$ST" = "3" ]; } \
  && ok "TM-U09 forged CSRF token refused 403 (stock unchanged)" \
  || ng "TM-U09 forged CSRF (code $CODE, stock $ST)"

# U10: a token from the manager's session used in the
# admin's session is refused.
curl -s -b $JMGR $BASE/admin/items -o /tmp/t1_tm_page.html
CTOK=$(csrf /tmp/t1_tm_page.html)
CODE=$(curl -s -b $JA -c $JA -o /dev/null -w '%{http_code}' -X POST $BASE/admin/items/$IST/stock \
  --data-urlencode "action=set" --data-urlencode "quantity=9" --data-urlencode "reason=TM csrf $RUN" \
  --data-urlencode "$CTF=$CTOK")
ST=$(db1 "SELECT stock_quantity FROM menu_items WHERE id = $IST")
{ [ "$CODE" = "403" ] && [ "$ST" = "3" ]; } \
  && ok "TM-U10 another session's CSRF token refused 403" \
  || ng "TM-U10 cross-session CSRF (code $CODE, stock $ST)"

# U11: missing CSRF token on a customer write.
CL0=$(db1 "SELECT count(*) FROM cart_lines WHERE table_session_id = $SID2")
CODE=$(rawpost $C2 "/item/$IA/add" --data-urlencode "quantity=1")
CL1=$(db1 "SELECT count(*) FROM cart_lines WHERE table_session_id = $SID2")
{ [ "$CODE" = "403" ] && [ "$CL1" = "$CL0" ]; } \
  && ok "TM-U11 customer add without CSRF token refused 403 (cart unchanged)" \
  || ng "TM-U11 customer CSRF (code $CODE, lines $CL0->$CL1)"

# U12: unauthenticated staff writes.
CODE=$(curl -s -o /dev/null -w '%{http_code}' -X POST $BASE/admin/register/cash/in \
  --data-urlencode "amount_yen=100" --data-urlencode "reason=TM anon $RUN")
MV=$(db1 "SELECT count(*) FROM cash_movements WHERE reason = 'TM anon $RUN'")
{ not500 $CODE && [ "$MV" = "0" ]; } \
  && ok "TM-U12 unauthenticated cash/in writes nothing (http $CODE)" \
  || ng "TM-U12 unauthenticated write (code $CODE, rows $MV)"

# U13: a branch manager pinned to the annex cannot switch
# to branch 1; their creates land in the annex.
E_PIN="tm-pinned-$RUN@example.com"
acct_create "TM Pinned $RUN" "$E_PIN" --data-urlencode "role=branch_manager" \
  --data-urlencode "home_branch_id=$B2" >/dev/null
JPIN=/tmp/t1_tm_pinned.txt
staff_login $JPIN "$E_PIN" "$FIXPW"
PINCODE=$(spost $JPIN "/admin/branch" "/admin" --data-urlencode "branch_id=$B1")
CATP=$(create_category $JPIN "TM PinnedCat $RUN" "TM PinnedCat $RUN")
CB=$(db1 "SELECT branch_id FROM menu_categories WHERE id = $CATP")
[ "$CB" = "$B2" ] && [ "$PINCODE" = "403" ] \
  && ok "TM-U13 pinned manager's switch to branch 1 refused (403; create lands in annex)" \
  || ng "TM-U13 pinned manager switch (http $PINCODE, category branch $CB, want 403 / $B2)"

# U14: CloudPRNT poll with no / wrong credentials claims
# no jobs.
PJ0=$(db1 "SELECT count(*) FROM print_jobs WHERE status IN ('claimed','done')")
CODE=$(curl -s -o /dev/null -w '%{http_code}' -X POST $BASE/cloudprnt \
  -H 'Content-Type: application/json' \
  --data '{"printerMAC":"00:11:62:0D:82:98","statusCode":"200 OK"}')
CODE2=$(curl -s -o /dev/null -w '%{http_code}' -X POST $BASE/cloudprnt \
  -u "forged:forged" -H 'Content-Type: application/json' \
  --data '{"printerMAC":"00:11:62:0D:82:98","statusCode":"200 OK"}')
PJ1=$(db1 "SELECT count(*) FROM print_jobs WHERE status IN ('claimed','done')")
{ [ "$PJ1" = "$PJ0" ] && not500 $CODE && not500 $CODE2; } \
  && ok "TM-U14 unauthenticated CloudPRNT polls claim no jobs (http $CODE/$CODE2)" \
  || ng "TM-U14 cloudprnt auth (codes $CODE/$CODE2, claimed $PJ0->$PJ1)"

# U15: kitchen cannot kick the drawer.
DJ0=$(db1 "SELECT count(*) FROM print_jobs WHERE kind = 'drawer'")
spost $JKIT "/admin/register/cash/drawer" "/admin/register/cash" >/dev/null
DJ1=$(db1 "SELECT count(*) FROM print_jobs WHERE kind = 'drawer'")
[ "$DJ1" = "$DJ0" ] \
  && ok "TM-U15 kitchen drawer-open refused (no drawer job)" \
  || ng "TM-U15 drawer by kitchen (jobs $DJ0->$DJ1)"

echo "== TM-V: value matrix"
# V01: item price matrix through the real create form.
item_create_raw() { # name price -> http code
  curl -s -b $JA $BASE/admin/items -o /tmp/t1_tm_page.html
  local C=$(csrf /tmp/t1_tm_page.html)
  curl -s -b $JA -c $JA -o /dev/null -w '%{http_code}' -X POST $BASE/admin/items \
    --data-urlencode "category_id=$CAT" --data-urlencode "name=$1" \
    --data-urlencode "name_en=$1" --data-urlencode "description=" --data-urlencode "description_en=" \
    --data-urlencode "price_yen=$2" --data-urlencode "tax_class=standard" --data-urlencode "printer_target=kitchen" \
    --data-urlencode "display_order=0" --data-urlencode "is_active=1" --data-urlencode "highlight=" \
    --data-urlencode "$CTF=$C"
}
price_of() { db1 "SELECT price_yen FROM menu_items WHERE name = '$1' ORDER BY id DESC LIMIT 1"; }
VFAIL=0
for V in -1 10.5 abc 9999999999999999999999 ""; do
  CODE=$(item_create_raw "TM PriceBad[$V] $RUN" "$V")
  not500 $CODE || VFAIL=1
  [ -z "$(price_of "TM PriceBad[$V] $RUN")" ] || VFAIL=1
done
CODE=$(item_create_raw "TM PriceFW $RUN" "１２３"); not500 $CODE || VFAIL=1
[ "$(price_of "TM PriceFW $RUN")" = "123" ] || VFAIL=1
item_create_raw "TM PriceZero $RUN" 0 >/dev/null
item_create_raw "TM PriceZeros $RUN" 007 >/dev/null
{ [ "$VFAIL" = "0" ] && [ "$(price_of "TM PriceZero $RUN")" = "0" ] && [ "$(price_of "TM PriceZeros $RUN")" = "7" ]; } \
  && ok "TM-V01 price matrix: -1/10.5/abc/overflow/empty refused; 0, 007 and full-width １２３ accepted as 0, 7 and 123" \
  || ng "TM-V01 price matrix (fail flag $VFAIL, zero=$(price_of "TM PriceZero $RUN"), zeros=$(price_of "TM PriceZeros $RUN"))"

# V02: item name matrix (empty, whitespace, 5000 chars).
LONG=$(printf 'A%.0s' $(seq 1 5000))
item_create_raw "" 100 >/dev/null
item_create_raw "   " 100 >/dev/null
item_create_raw "$LONG" 100 >/dev/null
BADN=$(db1 "SELECT count(*) FROM menu_items WHERE trim(name) = '' OR char_length(name) > 100")
[ "$BADN" = "0" ] \
  && ok "TM-V02 empty/whitespace/5000-char names refused (no row over the 100-char cap)" \
  || ng "TM-V02 name matrix (bad rows $BADN)"

# V03: customer add quantity matrix, on a fresh open
# session (SID2 was bill-frozen in TM-U03).
TOK6=$(create_table $JA "TM-T6-$RUN"); C4=/tmp/t1_tm_cust4.txt
curl -s -c $C4 -o /dev/null $BASE/t/$TOK6
SID5=$(db1 "SELECT s.id FROM table_sessions s JOIN dining_tables t ON t.id = s.table_id WHERE t.label = 'TM-T6-$RUN' ORDER BY s.id DESC LIMIT 1")
for Q in -1 0 21 9999999999999999999 abc 1.5; do
  CODE=$(cust_add $C4 $IA "$Q")
  not500 $CODE || ng "TM-V03 add quantity $Q answered $CODE"
done
QS=$(db1 "SELECT COALESCE(sum(quantity),0) FROM cart_lines WHERE table_session_id = $SID5 AND item_id = $IA")
QBAD=$(db1 "SELECT count(*) FROM cart_lines WHERE table_session_id = $SID5 AND (quantity <= 0 OR quantity > 20)")
{ [ "$QS" = "0" ] && [ "$QBAD" = "0" ]; } \
  && ok "TM-V03 add quantities -1/0/21/overflow/abc/1.5 all refused (no line)" \
  || ng "TM-V03 add quantity matrix (sum $QS, bad lines $QBAD)"
cust_add $C4 $IA 2 >/dev/null
QS=$(db1 "SELECT COALESCE(sum(quantity),0) FROM cart_lines WHERE table_session_id = $SID5 AND item_id = $IA")
[ "$QS" = "2" ] && ok "TM-V03 control: quantity 2 accepted" || ng "TM-V03 control add (sum $QS)"
# CF-F1: full-width digits read as the number they show.
cust_add $C4 $IA １２ >/dev/null
QS=$(db1 "SELECT COALESCE(sum(quantity),0) FROM cart_lines WHERE table_session_id = $SID5 AND item_id = $IA")
[ "$QS" = "14" ] && ok "TM-V03 full-width １２ adds 12" || ng "TM-V03 full-width add (sum $QS, want 14)"

# V04: cart line update quantity matrix on that line.
# App semantics (cart_repository::set_quantity): a positive
# quantity above the cap is CLAMPED to it (never stored above
# 20), an unparseable one is refused by the form layer, and
# quantity <= 0 removes the line (the same path as an
# explicit 0). The probes pin exactly those invariants, in an
# order that does not destroy the fixture line early.
LINE2=$(db1 "SELECT id FROM cart_lines WHERE table_session_id = $SID5 AND item_id = $IA ORDER BY id DESC LIMIT 1")
cpost $C4 "/cart/line" "/cart" --data-urlencode "line_id=$LINE2" --data-urlencode "quantity=21" >/dev/null
QCLAMP=$(db1 "SELECT quantity FROM cart_lines WHERE id = $LINE2")
cpost $C4 "/cart/line" "/cart" --data-urlencode "line_id=$LINE2" --data-urlencode "quantity=2" >/dev/null
CODE=$(cpost $C4 "/cart/line" "/cart" --data-urlencode "line_id=$LINE2" --data-urlencode "quantity=9999999999999999999")
QNOW=$(db1 "SELECT quantity FROM cart_lines WHERE id = $LINE2")
{ not500 $CODE && [ "$QCLAMP" = "20" ] && [ "$QNOW" = "2" ]; } \
  && ok "TM-V04 line update 21 clamps to the 20 cap; overflow refused (quantity still 2)" \
  || ng "TM-V04 line update matrix (clamp $QCLAMP, after overflow $QNOW, code $CODE)"
cpost $C4 "/cart/line" "/cart" --data-urlencode "line_id=$LINE2" --data-urlencode "quantity=-5" >/dev/null
GONE=$(db1 "SELECT count(*) FROM cart_lines WHERE id = $LINE2")
[ "$GONE" = "0" ] && ok "TM-V04 negative quantity removes the line (the <= 0 path; no negative row)" || ng "TM-V04 negative remove (rows $GONE)"
cust_add $C4 $IA 1 >/dev/null
LINE3=$(db1 "SELECT id FROM cart_lines WHERE table_session_id = $SID5 AND item_id = $IA ORDER BY id DESC LIMIT 1")
cpost $C4 "/cart/line" "/cart" --data-urlencode "line_id=$LINE3" --data-urlencode "quantity=0" >/dev/null
GONE3=$(db1 "SELECT count(*) FROM cart_lines WHERE id = $LINE3")
[ "$GONE3" = "0" ] && ok "TM-V04 control: quantity 0 removes the line" || ng "TM-V04 control remove"

# V05: takeout checkout name/phone matrix.
TK3=/tmp/t1_tm_takeout3.txt
takeout_enter $TK3; curl -s -b $TK3 -c $TK3 -o /dev/null $BASE/takeout
cpost $TK3 "/takeout/item/$IA/add" "/takeout/item/$IA" --data-urlencode "quantity=1" >/dev/null
for PH in abc 123 "09011112222
"; do
  cpost $TK3 /takeout/checkout /takeout/cart \
    --data-urlencode "name=TM Matrix $RUN" --data-urlencode "phone=$PH" \
    --data-urlencode "payment_method=pickup" >/dev/null
done
cpost $TK3 /takeout/checkout /takeout/cart \
  --data-urlencode "name=" --data-urlencode "phone=09044445555" \
  --data-urlencode "payment_method=pickup" >/dev/null
cpost $TK3 /takeout/checkout /takeout/cart \
  --data-urlencode "name=$LONG" --data-urlencode "phone=09044445555" \
  --data-urlencode "payment_method=pickup" >/dev/null
BADPH=$(db1 "SELECT count(*) FROM orders WHERE customer_phone IN ('abc','123') OR customer_phone LIKE '%[^0-9]%'")
BADNM=$(db1 "SELECT count(*) FROM orders WHERE customer_name = '' OR char_length(customer_name) > 100")
{ [ "$BADPH" = "0" ] && [ "$BADNM" = "0" ]; } \
  && ok "TM-V05 checkout phones abc/123/newline and empty/5000-char names write no order" \
  || ng "TM-V05 checkout matrix (bad phones $BADPH, bad names $BADNM)"

# V06: register closing count matrix (forged counts).
curl -s -b $JMGR $BASE/admin/register/closing -o /tmp/t1_tm_page.html
BD=$(grep -o 'name="business_date" value="[^"]*"' /tmp/t1_tm_page.html | head -1 | sed 's/.*value="//;s/"$//')
RC0=$(db1 "SELECT count(*) FROM register_closings WHERE staff_id = $ID_MGR")
CODE=$(spost $JMGR "/admin/register/closing/check" "/admin/register/closing" \
  --data-urlencode "business_date=$BD" --data-urlencode "counted_total=-5000" \
  --data-urlencode "count_10000=-1" --data-urlencode "count_5000=abc")
RC1=$(db1 "SELECT count(*) FROM register_closings WHERE staff_id = $ID_MGR AND counted_yen < 0")
{ not500 $CODE && [ "$RC1" = "0" ]; } \
  && ok "TM-V06 closing check with negative/garbage counts writes no negative closing (http $CODE)" \
  || ng "TM-V06 closing matrix (code $CODE, negative closings $RC1, rows $RC0)"

# V07: branch name matrix.
CODE=$(spost $JA "/admin/branches" "/admin/branches/new" \
  --data-urlencode "name=" --data-urlencode "name_en=" \
  --data-urlencode "address=x" --data-urlencode "phone=x" --data-urlencode "display_order=0")
BN=$(db1 "SELECT count(*) FROM branches WHERE trim(name) = ''")
{ not500 $CODE && [ "$BN" = "0" ]; } \
  && ok "TM-V07 empty branch name refused" \
  || ng "TM-V07 branch name matrix (code $CODE, empty-name branches $BN)"

# V08: table label matrix.
CODE=$(curl -s -b $JA $BASE/admin/tables -o /tmp/t1_tm_page.html; C=$(csrf /tmp/t1_tm_page.html); \
  curl -s -b $JA -c $JA -o /dev/null -w '%{http_code}' -X POST $BASE/admin/tables \
  --data-urlencode "label=" --data-urlencode "$CTF=$C")
TL=$(db1 "SELECT count(*) FROM dining_tables WHERE trim(label) = '' OR char_length(label) > 200")
{ not500 $CODE && [ "$TL" = "0" ]; } \
  && ok "TM-V08 empty table label refused (no blank/overlong labels)" \
  || ng "TM-V08 table label matrix (code $CODE, bad labels $TL)"

# V09: register custom-item matrix (staff free-price entry).
curl -s -b $JMGR "$BASE/admin/counter-entry?mode=takeout" -o /dev/null
ensure_takeout_draft $ID_MGR
DR3=$(db1 "SELECT id FROM register_drafts WHERE staff_id = $ID_MGR ORDER BY id DESC LIMIT 1")
for P in 0 1000000 -5; do
  spost $JMGR "/admin/counter-entry/custom" "/admin/counter-entry?mode=takeout&draft_id=$DR3" \
    --data-urlencode "mode=takeout" --data-urlencode "draft_id=$DR3" \
    --data-urlencode "name=TM Custom $RUN" --data-urlencode "price_yen=$P" \
    --data-urlencode "tax_class=standard" --data-urlencode "quantity=1" >/dev/null
done
spost $JMGR "/admin/counter-entry/custom" "/admin/counter-entry?mode=takeout&draft_id=$DR3" \
  --data-urlencode "mode=takeout" --data-urlencode "draft_id=$DR3" \
  --data-urlencode "name=TM Custom $RUN" --data-urlencode "price_yen=300" \
  --data-urlencode "tax_class=standard" --data-urlencode "quantity=21" >/dev/null
CBAD=$(db1 "SELECT count(*) FROM cart_lines WHERE draft_id = $DR3 AND custom_name = 'TM Custom $RUN'")
spost $JMGR "/admin/counter-entry/custom" "/admin/counter-entry?mode=takeout&draft_id=$DR3" \
  --data-urlencode "mode=takeout" --data-urlencode "draft_id=$DR3" \
  --data-urlencode "name=TM Custom $RUN" --data-urlencode "price_yen=300" \
  --data-urlencode "tax_class=standard" --data-urlencode "quantity=1" >/dev/null
COK=$(db1 "SELECT count(*) FROM cart_lines WHERE draft_id = $DR3 AND custom_name = 'TM Custom $RUN' AND custom_price_yen = 300 AND quantity = 1")
{ [ "$CBAD" = "0" ] && [ "$COK" = "1" ]; } \
  && ok "TM-V09 custom item prices 0/1000000/-5 and qty 21 refused; 300x1 accepted" \
  || ng "TM-V09 custom item matrix (bad lines $CBAD, good lines $COK)"

echo "== TM-X: stored-XSS / hostile text rendering"
XSS="<script>alert(1)</script>"
raw_script_leak() { grep -q "<script>alert(1)" "$1"; }
# X01: item name payload renders escaped everywhere.
XID=$(create_item $JA "$CAT" "$XSS $RUN" "$XSS $RUN" 100 10 kitchen)
curl -s -b $JA $BASE/admin/items -o /tmp/t1_tm_x1.html
takeout_enter /tmp/t1_tm_x2jar.txt; curl -s -b /tmp/t1_tm_x2jar.txt $BASE/takeout -o /tmp/t1_tm_x2.html
curl -s -b $JMGR "$BASE/admin/counter-entry/item/$XID?mode=takeout&draft_id=$DR3" -o /tmp/t1_tm_x3.html
if raw_script_leak /tmp/t1_tm_x1.html || raw_script_leak /tmp/t1_tm_x2.html || raw_script_leak /tmp/t1_tm_x3.html; then
  ng "TM-X01 item-name script payload rendered raw on a surface"
else
  ok "TM-X01 item-name script payload escaped on admin items, takeout menu, register"
fi
# X02: takeout customer name payload on the staff board.
TK4=/tmp/t1_tm_takeout4.txt
takeout_enter $TK4; curl -s -b $TK4 -c $TK4 -o /dev/null $BASE/takeout
cpost $TK4 "/takeout/item/$IB/add" "/takeout/item/$IB" --data-urlencode "quantity=1" >/dev/null
cpost $TK4 /takeout/checkout /takeout/cart \
  --data-urlencode "name=$XSS" --data-urlencode "phone=09055556666" \
  --data-urlencode "payment_method=pickup" >/dev/null
curl -s -b $JA $BASE/admin/orders -o /tmp/t1_tm_x4.html
curl -s -b $JKIT $BASE/admin/kitchen -o /tmp/t1_tm_x5.html
if raw_script_leak /tmp/t1_tm_x4.html || raw_script_leak /tmp/t1_tm_x5.html; then
  ng "TM-X02 customer-name script payload rendered raw on orders/kitchen board"
else
  ok "TM-X02 customer-name script payload escaped on orders and kitchen boards"
fi
# X03: order line note payload.
cust_add $C4 $IB 1 --data-urlencode "note=<img src=x onerror=alert(1)>" >/dev/null
cpost $C4 /order /cart >/dev/null
curl -s -b $JA $BASE/admin/orders -o /tmp/t1_tm_x6.html
if grep -q "onerror=alert(1)" /tmp/t1_tm_x6.html; then
  ng "TM-X03 line-note img/onerror payload rendered raw on the orders board"
else
  ok "TM-X03 line-note payload escaped on the orders board"
fi
# X04: bill discount label payload on the billing page.
spost $JA "/admin/billing/$SID2/discount" "/admin/billing/$SID2" \
  --data-urlencode "kind=yen" --data-urlencode "value=100" \
  --data-urlencode "label=<script>alert('tm')</script>" >/dev/null
curl -s -b $JA $BASE/admin/billing/$SID2 -o /tmp/t1_tm_x7.html
if raw_script_leak /tmp/t1_tm_x7.html; then
  ng "TM-X04 discount-label script payload rendered raw on the billing page"
else
  ok "TM-X04 discount-label payload escaped on the billing page"
fi
# X05: table label payload via rename.
TID3=$(db1 "SELECT id FROM dining_tables WHERE label = 'TM-T3-$RUN' ORDER BY id DESC LIMIT 1")
spost $JA "/admin/tables/$TID3/rename" "/admin/tables" \
  --data-urlencode "label=<script>alert('tm')</script>" >/dev/null
curl -s -b $JA $BASE/admin/tables -o /tmp/t1_tm_x8.html
LEAK=0; raw_script_leak /tmp/t1_tm_x8.html && LEAK=1
spost $JA "/admin/tables/$TID3/rename" "/admin/tables" \
  --data-urlencode "label=TM-T3-$RUN" >/dev/null
[ "$LEAK" = "0" ] \
  && ok "TM-X05 table-label payload escaped on the tables page (label restored)" \
  || ng "TM-X05 table-label payload rendered raw"
# X06: newline in an item name reaches a printed job safely.
NID=$(create_item $JA "$CAT" "TM NL $RUN" "TM NL $RUN" 100 10 kitchen)
db "UPDATE menu_items SET name = 'TM NL
$RUN' WHERE id = $NID" >/dev/null
cust_add $C4 $NID 1 >/dev/null
cpost $C4 /order /cart >/dev/null
OIDN=$(db1 "SELECT id FROM orders WHERE table_session_id = $SID5 ORDER BY id DESC LIMIT 1")
PJ=$(db1 "SELECT count(*) FROM print_jobs WHERE order_id = $OIDN")
[ "$PJ" -ge 1 ] \
  && ok "TM-X06 newline item name orders and queues print jobs ($PJ)" \
  || ng "TM-X06 newline name print path (jobs $PJ)"


echo "== TM-U16: print side channels (forged ids, cross-branch)"
PJ0=$(db1 "SELECT count(*) FROM print_jobs")
CODE=$(spost $JA "/admin/print-jobs/999999999/reprint" "/admin/orders")
PJ1=$(db1 "SELECT count(*) FROM print_jobs")
{ not500 $CODE && [ "$PJ1" = "$PJ0" ]; } \
  && ok "TM-U16a reprint of a nonexistent print job writes nothing (http $CODE)" \
  || ng "TM-U16a forged print job reprint (code $CODE, jobs $PJ0->$PJ1)"
CODE=$(spost $JA "/admin/billing/999999999/reprint-receipt" "/admin/orders")
PJ2=$(db1 "SELECT count(*) FROM print_jobs")
{ not500 $CODE && [ "$PJ2" = "$PJ0" ]; } \
  && ok "TM-U16b receipt reprint for a nonexistent session writes nothing (http $CODE)" \
  || ng "TM-U16b forged receipt reprint (code $CODE, jobs $PJ0->$PJ2)"
# Cross-branch: a customer order on the annex table (branch 2)
# queues a print job owned by branch 2; reprinting it while the
# admin works in branch 1 must refuse and queue nothing.
CANX=/tmp/t1_tm_custanx.txt
curl -s -c $CANX -o /dev/null $BASE/t/$TOK2
SIDANX=$(db1 "SELECT s.id FROM table_sessions s JOIN dining_tables t ON t.id = s.table_id WHERE t.label = 'TM-T2-$RUN' ORDER BY s.id DESC LIMIT 1")
cust_add $CANX $IA2 1 >/dev/null
cpost $CANX /order /cart >/dev/null
OIDANX=$(db1 "SELECT id FROM orders WHERE table_session_id = $SIDANX ORDER BY id DESC LIMIT 1")
JOBANX=$(db1 "SELECT id FROM print_jobs WHERE order_id = $OIDANX ORDER BY id DESC LIMIT 1")
if [ -n "$JOBANX" ]; then
  RJ0=$(db1 "SELECT count(*) FROM print_jobs WHERE order_id = $OIDANX AND kind = 'reprint'")
  spost $JA "/admin/print-jobs/$JOBANX/reprint" "/admin/orders" >/dev/null
  RJ1=$(db1 "SELECT count(*) FROM print_jobs WHERE order_id = $OIDANX AND kind = 'reprint'")
  [ "$RJ1" = "$RJ0" ] \
    && ok "TM-U16c reprint of the annex branch's print job refused from branch 1" \
    || ng "TM-U16c cross-branch reprint (reprints $RJ0->$RJ1)"
else
  ng "TM-U16c annex order queued no print job to probe with"
fi
# Cashier (billing, no register_admin) cannot kick the drawer.
DJ0=$(db1 "SELECT count(*) FROM print_jobs WHERE kind = 'drawer'")
spost $JCASH "/admin/register/cash/drawer" "/admin/register/cash" >/dev/null
DJ1=$(db1 "SELECT count(*) FROM print_jobs WHERE kind = 'drawer'")
[ "$DJ1" = "$DJ0" ] \
  && ok "TM-U16d cashier drawer-open refused (no drawer job)" \
  || ng "TM-U16d drawer by cashier (jobs $DJ0->$DJ1)"

echo "== TM-N: new read surfaces (receipt preview, audit export)"
# The receipt preview and the audit CSV export are
# read-only, but both render money/identity data: the
# same gate, branch and filter rules as the pages they
# mirror are probed here.
CODE=$(curl -s -o /dev/null -w '%{http_code}' "$BASE/admin/audit/export")
[ "$CODE" != "200" ] \
  && ok "TM-N1 audit export without a login is refused ($CODE)" \
  || ng "TM-N1 audit export served anonymously"
CODE=$(curl -s -b $JA -o /tmp/t1_tm_rcpt.html -w '%{http_code}' "$BASE/admin/billing/$SID1/receipt")
{ [ "$CODE" = "200" ] && grep -q 'receipt-sheet' /tmp/t1_tm_rcpt.html; } \
  && ok "TM-N2a receipt preview renders for the branch's own session" \
  || ng "TM-N2a receipt preview for own session ($CODE)"
if [ -n "$SIDANX" ]; then
  CODE=$(curl -s -b $JA -o /dev/null -w '%{http_code}' "$BASE/admin/billing/$SIDANX/receipt")
  [ "$CODE" = "404" ] \
    && ok "TM-N2b receipt preview of the annex branch's session is 404" \
    || ng "TM-N2b cross-branch receipt preview ($CODE)"
else
  ng "TM-N2b no annex session to probe with"
fi
curl -s -b $JKIT -o /tmp/t1_tm_rcpt2.html "$BASE/admin/billing/$SID1/receipt"
grep -q 'receipt-sheet' /tmp/t1_tm_rcpt2.html \
  && ng "TM-N3 receipt preview served without the billing permission" \
  || ok "TM-N3 receipt preview refused without the billing permission"
curl -s -b $JA -o /tmp/t1_tm_audit.csv -D /tmp/t1_tm_audit.hdr "$BASE/admin/audit/export?staff=999999"
LINES=$(wc -l < /tmp/t1_tm_audit.csv)
{ grep -qi 'text/csv' /tmp/t1_tm_audit.hdr && grep -q 'timestamp_jst' /tmp/t1_tm_audit.csv && [ "$LINES" = "1" ]; } \
  && ok "TM-N4 audit export with a forged staff filter returns a header-only CSV" \
  || ng "TM-N4 forged staff filter export (lines $LINES)"
CODE=$(curl -s -b $JA -o /dev/null -w '%{http_code}' "$BASE/admin/audit/export")
[ "$CODE" = "200" ] \
  && ok "TM-N5 audit export serves the signed-in admin" \
  || ng "TM-N5 audit export for admin ($CODE)"

echo "== TM-O: empty optional numeric fields refuse in-shell, never a raw framework page"
CODE=$(spost $JA "/admin/billing/999999/discount" "/admin/billing" \
  --data-urlencode "kind=yen" --data-urlencode "value=" --data-urlencode "label=TM empty")
{ [ "$CODE" = "404" ] && ! grep -q 'Failed to deserialize' /tmp/t1_tm_sresp.html; } \
  && ok "TM-O1 empty discount value on a missing bill is a clean 404, not a raw error page" \
  || ng "TM-O1 empty discount value (code $CODE)"
CODE=$(spost $JA "/admin/billing/999999/pay" "/admin/billing" \
  --data-urlencode "method=cash" --data-urlencode "tendered_yen=")
{ [ "$CODE" = "404" ] && ! grep -q 'Failed to deserialize' /tmp/t1_tm_sresp.html; } \
  && ok "TM-O2 empty tendered amount on a missing bill is a clean 404, not a raw error page" \
  || ng "TM-O2 empty tendered amount (code $CODE)"
SIDO=$(db1 "SELECT id FROM table_sessions WHERE branch_id = $SUITE_BID AND status IN ('open','bill_requested') ORDER BY id LIMIT 1")
if [ -n "$SIDO" ]; then
  BEFORE=$(db1 "SELECT COALESCE(bill_discount_value::text,'NULL') FROM table_sessions WHERE id = $SIDO")
  CODE=$(spost $JA "/admin/billing/$SIDO/discount" "/admin/billing/$SIDO" \
    --data-urlencode "kind=percent" --data-urlencode "value=" --data-urlencode "label=TM empty")
  AFTER=$(db1 "SELECT COALESCE(bill_discount_value::text,'NULL') FROM table_sessions WHERE id = $SIDO")
  { [ "$CODE" != "400" ] && ! grep -q 'Failed to deserialize' /tmp/t1_tm_sresp.html && [ "$BEFORE" = "$AFTER" ]; } \
    && ok "TM-O3 empty discount value on a live bill refuses and changes nothing" \
    || ng "TM-O3 empty discount on live bill (code $CODE, $BEFORE -> $AFTER)"
else
  ng "TM-O3 no live bill available for the empty-discount probe"
fi

echo "== TM-P: the error backstop themes framework refusals"
# A payment post without its method cannot be read as the form.
CODE=$(spost $JA "/admin/billing/999999/pay" "/admin/billing" --data-urlencode "amount_yen=100")
{ { [ "$CODE" = "400" ] || [ "$CODE" = "422" ]; } && ! grep -q 'Failed to deserialize' /tmp/t1_tm_sresp.html \
  && grep -qE 'That request could not be read|リクエストを読み取れませんでした' /tmp/t1_tm_sresp.html; } \
  && ok "TM-P1 a payment post without its method renders the styled error page (status kept)" \
  || ng "TM-P1 malformed payment post (code $CODE)"
CODE=$(curl -s -o /tmp/t1_tm_csrf.html -w '%{http_code}' -X POST "$BASE/admin/billing/999999/discount" \
  --data-urlencode "kind=yen" --data-urlencode "value=100")
{ [ "$CODE" = "403" ] && grep -qE 'That request could not be read|リクエストを読み取れませんでした' /tmp/t1_tm_csrf.html; } \
  && ok "TM-P2 a CSRF refusal renders the styled error page (403 kept)" \
  || ng "TM-P2 CSRF refusal page (code $CODE)"
CODE=$(curl -s -o /tmp/t1_tm_cust.html -w '%{http_code}' -X POST "$BASE/cart/line" \
  --data-urlencode "line_id=1" --data-urlencode "quantity=abc")
{ [ "$CODE" != "200" ] && ! grep -q 'Failed to deserialize' /tmp/t1_tm_cust.html \
  && grep -qE 'リクエストを読み取れませんでした|That request could not be read' /tmp/t1_tm_cust.html; } \
  && ok "TM-P3 a malformed customer submit renders the styled error page" \
  || ng "TM-P3 malformed customer submit (code $CODE)"

echo "== TM-Q: the tile reorder endpoint refuses foreign and partial orders"
IDS=$(db1 "SELECT string_agg(id::text, ',' ORDER BY floor_order, label, id) FROM dining_tables WHERE branch_id = $SUITE_BID AND is_active")
CODE=$(spost $JA "/admin/billing/tiles/reorder" "/admin/billing" --data-urlencode "order=999999")
{ [ "$CODE" = "400" ] || [ "$CODE" = "422" ]; } \
  && ok "TM-Q1 an order naming an unknown table is refused" \
  || ng "TM-Q1 unknown table order (code $CODE)"
FIRSTID=$(echo "$IDS" | awk -F, '{print $1}')
CODE=$(spost $JA "/admin/billing/tiles/reorder" "/admin/billing" --data-urlencode "order=$FIRSTID")
{ [ "$CODE" = "400" ] || [ "$CODE" = "422" ]; } \
  && ok "TM-Q2 a partial order (one table of many) is refused whole" \
  || ng "TM-Q2 partial order (code $CODE)"
NOW=$(db1 "SELECT string_agg(id::text, ',' ORDER BY floor_order, label, id) FROM dining_tables WHERE branch_id = $SUITE_BID AND is_active")
[ "$NOW" = "$IDS" ] && ok "TM-Q3 refused orders leave the floor order untouched" || ng "TM-Q3 floor order changed by a refused order"

echo "== SA-2-11: the server always computes the tax rate"
# A reduced-eligible item for the probes.
IRED=$(create_item $JA "$CAT" "TM Reduced $RUN" "TM Reduced $RUN" 1100 reduced kitchen)
# (a) The item form: a posted rate is never read; an unknown
# class is refused and the stored class is unchanged.
for BAD in "tax_rate=8" "tax_class=exempt" "tax_class=REDUCED" "tax_class=8%"; do
  curl -s -b $JA $BASE/admin/items/$IRED/edit -o /tmp/t1_tm_page.html
  T=$(grep -o 'name="form_ticket" value="[^"]*"' /tmp/t1_tm_page.html | head -1 | sed 's/.*value="//;s/"$//')
  curl -s -b $JA -c $JA -o /tmp/t1_tm_sresp.html -X POST $BASE/admin/items/$IRED \
    --data-urlencode "category_id=$CAT" --data-urlencode "name=TM Reduced $RUN" \
    --data-urlencode "name_en=TM Reduced $RUN" --data-urlencode "description=" --data-urlencode "description_en=" \
    --data-urlencode "price_yen=1100" --data-urlencode "$BAD" --data-urlencode "printer_target=kitchen" \
    --data-urlencode "display_order=0" --data-urlencode "is_active=1" --data-urlencode "highlight=" \
    --data-urlencode "form_ticket=$T" --data-urlencode "$CTF=$(csrf /tmp/t1_tm_page.html)"
done
ROWR=$(db1 "SELECT tax_class || '/' || tax_rate FROM menu_items WHERE id = $IRED")
[ "$ROWR" = "reduced/8" ] \
  && ok "SA-2-11 item form: a posted rate or an unknown class changes nothing (still $ROWR)" \
  || ng "SA-2-11 item form class tamper (now $ROWR)"
# (b) The register custom item: unknown classes refused.
curl -s -b $JMGR "$BASE/admin/counter-entry?mode=takeout" -o /dev/null
ensure_takeout_draft $ID_MGR
DR11=$(db1 "SELECT id FROM register_drafts WHERE staff_id = $ID_MGR ORDER BY id DESC LIMIT 1")
for BAD in "tax_class=exempt" "tax_class=" "tax_rate=8"; do
  spost $JMGR "/admin/counter-entry/custom" "/admin/counter-entry?mode=takeout&draft_id=$DR11" \
    --data-urlencode "mode=takeout" --data-urlencode "draft_id=$DR11" \
    --data-urlencode "name=TM TaxCustom $RUN" --data-urlencode "price_yen=300" \
    --data-urlencode "$BAD" --data-urlencode "quantity=1" >/dev/null
done
CBAD11=$(db1 "SELECT count(*) FROM cart_lines WHERE draft_id = $DR11 AND custom_name = 'TM TaxCustom $RUN'")
[ "$CBAD11" = "0" ] \
  && ok "SA-2-11 register custom item: an unknown, empty or rate-only class is refused" \
  || ng "SA-2-11 custom class tamper ($CBAD11 lines)"
spost $JMGR "/admin/counter-entry/discard" "/admin/counter-entry?mode=takeout&draft_id=$DR11" \
  --data-urlencode "mode=takeout" --data-urlencode "draft_id=$DR11" >/dev/null
# (c) The phone: forged rate / mode fields on a dine-in add
# are ignored; the placed line is eaten in at 10%.
TOK11=$(create_table $JA "TM-T11-$RUN"); C11=/tmp/t1_tm_cust11.txt; rm -f $C11
curl -s -c $C11 -o /dev/null $BASE/t/$TOK11
SID11=$(db1 "SELECT s.id FROM table_sessions s JOIN dining_tables t ON t.id = s.table_id WHERE t.label = 'TM-T11-$RUN' ORDER BY s.id DESC LIMIT 1")
cust_add $C11 $IRED 1 --data-urlencode "tax_rate=8" --data-urlencode "tax_kind=takeout" \
  --data-urlencode "tax_class=standard" --data-urlencode "mode=takeout" >/dev/null
cpost $C11 /order /cart >/dev/null
SNAP11=$(db1 "SELECT oi.tax_rate || '/' || oi.tax_kind FROM order_items oi JOIN orders o ON o.id = oi.order_id WHERE o.table_session_id = $SID11 ORDER BY oi.id DESC LIMIT 1")
[ "$SNAP11" = "10/eat_in" ] \
  && ok "SA-2-11 phone: forged rate / mode fields are ignored (placed at 10%, eat_in)" \
  || ng "SA-2-11 phone tax tamper (placed $SNAP11)"

echo "== TM-KR: table access probes (KR-1, WORKBOOK_TABLE_ACCESS §6)"
kr_loc() { # jar url [data args...] -> "code path"; CSRF from the read-only menu
  local jar=$1 url=$2; shift 2
  curl -s -b "$jar" "$BASE/menu" -o /tmp/t1_tm_krpage.html
  local C=$(csrf /tmp/t1_tm_krpage.html)
  curl -s -b "$jar" -c "$jar" -o /tmp/t1_tm_krresp.html -w '%{http_code} %{redirect_url}' -X POST "$BASE$url" "$@" --data-urlencode "$CTF=$C" | sed "s|$BASE||"
}
kr_enter() { curl -s -b "$1" -c "$1" -o /dev/null -w '%{http_code} %{redirect_url}' "$BASE/t/$2" | sed "s|$BASE||"; }
KRT=$(create_table $JA "TM-KR-$RUN"); KRTB=$(create_table $JA "TM-KRB-$RUN")
KRTID=$(db1 "SELECT id FROM dining_tables WHERE label = 'TM-KR-$RUN'")
KRP=/tmp/t1_tm_krp.txt; KRQ=/tmp/t1_tm_krq.txt; KRR=/tmp/t1_tm_krr.txt; KRB=/tmp/t1_tm_krb.txt
rm -f $KRP $KRQ $KRR $KRB
kr_enter $KRP "$KRT" >/dev/null
KRS=$(db1 "SELECT id FROM table_sessions WHERE table_id = $KRTID AND status <> 'closed' ORDER BY id DESC LIMIT 1")
cust_add $KRP $IA 1 >/dev/null
cpost $KRP /order /cart >/dev/null
KRO=$(db1 "SELECT id FROM orders WHERE table_session_id = ${KRS:-0} ORDER BY id DESC LIMIT 1")
spost $JA "/admin/billing/$KRS/start" "/admin/billing/$KRS" >/dev/null
spost $JA "/admin/billing/$KRS/pay" "/admin/billing/$KRS" --data-urlencode "method=cash" --data-urlencode "tendered_yen=100000" >/dev/null
sleep 2
kr_counts() { echo "$(db1 "SELECT count(*) FROM orders WHERE branch_id = $SUITE_BID")/$(db1 "SELECT count(*) FROM print_jobs WHERE branch_id = $SUITE_BID")"; }
kr_events() { db1 "SELECT count(*) FROM table_access_events WHERE table_id = $KRTID"; }
C0=$(kr_counts); E0=$(kr_events)
P1=$(kr_loc $KRP "/item/$IA/add" --data-urlencode "quantity=1")
P2=$(kr_loc $KRP /order)
P3=$(kr_loc $KRP "/orders/${KRO:-0}/reorder")
P4=$(kr_loc $KRP /cart/line --data-urlencode "line_id=1" --data-urlencode "quantity=5")
P5=$(kr_loc $KRP /bill/pay-at-register)
if [ "$(db1 "SELECT status FROM table_sessions WHERE id = ${KRS:-0}")" = "closed" ] \
   && [ "$P1|$P2|$P3|$P4|$P5" = "303 /visit-ended|303 /visit-ended|303 /visit-ended|303 /visit-ended|303 /visit-ended" ] \
   && [ "$(kr_counts)" = "$C0" ] && [ "$(kr_events)" = "$((E0 + 5))" ]; then
  ok "TM-KR-1a stale link, free table: crafted add, place, reorder, line change and pay-at-register are refused; nothing placed or printed; events written"
else ng "TM-KR-1a stale link at the free table ($P1|$P2|$P3|$P4|$P5 counts $C0 -> $(kr_counts))"; fi
qr_reissue "$KRT"
kr_enter $KRQ "$KRT" >/dev/null
KRS2=$(db1 "SELECT id FROM table_sessions WHERE table_id = $KRTID AND status <> 'closed' ORDER BY id DESC LIMIT 1")
cust_add $KRQ $IB 1 >/dev/null
Q0=$(db1 "SELECT coalesce(sum(quantity), 0) FROM cart_lines WHERE table_session_id = ${KRS2:-0}")
C1=$(kr_counts)
R1=$(kr_enter $KRP "$KRT")
R2=$(kr_loc $KRP "/item/$IA/add" --data-urlencode "quantity=3")
R3=$(kr_loc $KRP /order)
R4=$(kr_loc $KRP "/orders/${KRO:-0}/reorder")
if [ -n "$KRS2" ] && [ "$KRS2" != "$KRS" ] && [ "$R1|$R2|$R3|$R4" = "303 /visit-ended|303 /visit-ended|303 /visit-ended|303 /visit-ended" ] \
   && [ "$(db1 "SELECT coalesce(sum(quantity), 0) FROM cart_lines WHERE table_session_id = $KRS2")" = "$Q0" ] \
   && [ "$(db1 "SELECT count(*) FROM table_session_phones WHERE table_session_id = $KRS2")" = "1" ] \
   && [ "$(kr_counts)" = "$C1" ]; then
  ok "TM-KR-1b stale link during the next party's visit: the paid phone neither joins nor touches their cart or orders"
else ng "TM-KR-1b stale link, next party ($R1|$R2|$R3|$R4 sid $KRS2)"; fi

# TM-KR-2: replayed cookies from a removed phone; forged binding fields.
kr_enter $KRR "$KRT" >/dev/null
RNO=$(db1 "SELECT max(phone_no) FROM table_session_phones WHERE table_session_id = $KRS2")
cp $KRR /tmp/t1_tm_krr_copy.txt
spost $JA "/admin/table-sessions/$KRS2/phones/$RNO/remove" "/admin/billing/$KRS2" >/dev/null
X1=$(kr_loc /tmp/t1_tm_krr_copy.txt "/item/$IB/add" --data-urlencode "quantity=1")
X2=$(kr_enter /tmp/t1_tm_krr_copy.txt "$KRT")
kr_enter $KRB "$KRTB" >/dev/null
KRSB=$(db1 "SELECT ts.id FROM table_sessions ts JOIN dining_tables t ON t.id = ts.table_id WHERE t.label = 'TM-KRB-$RUN' AND ts.status <> 'closed' ORDER BY ts.id DESC LIMIT 1")
QB0=$(db1 "SELECT coalesce(sum(quantity), 0) FROM cart_lines WHERE table_session_id = ${KRSB:-0}")
QA0=$(db1 "SELECT coalesce(sum(quantity), 0) FROM cart_lines WHERE table_session_id = $KRS2")
cust_add $KRB $IB 1 --data-urlencode "table_session_id=$KRS2" --data-urlencode "table_phone_id=1" --data-urlencode "phone_id=1" >/dev/null
if [ "$X1" = "303 /visit-ended" ] && [ "$X2" = "303 /visit-ended" ] \
   && [ "$(db1 "SELECT coalesce(sum(quantity), 0) FROM cart_lines WHERE table_session_id = $KRS2")" = "$QA0" ] \
   && [ "$(db1 "SELECT coalesce(sum(quantity), 0) FROM cart_lines WHERE table_session_id = ${KRSB:-0}")" = "$((QB0 + 1))" ]; then
  ok "TM-KR-2 a removed phone's replayed cookies are refused (add and rescan); forged session/phone fields from table B land only in B's own visit"
else ng "TM-KR-2 replay/forgery (replay add $X1 rescan $X2 A $QA0 B $QB0)"; fi

# TM-KR-4: a removal that lands while the placement waits on the visit's
# lock wins: the round is refused inside the transaction.
kr_enter $KRQ "$KRT" >/dev/null
QNO=$(db1 "SELECT p.phone_no FROM table_session_phones p WHERE p.table_session_id = $KRS2 AND p.removed_at IS NULL ORDER BY p.phone_no LIMIT 1")
O0=$(db1 "SELECT count(*) FROM orders WHERE table_session_id = $KRS2")
E1=$(kr_events)
( docker exec -i agentic-db psql -U agentic -d restaurant_order -q >/dev/null 2>&1 <<SQL
BEGIN;
SELECT id FROM table_sessions WHERE id = $KRS2 FOR UPDATE;
SELECT pg_sleep(3);
UPDATE table_session_phones SET removed_at = now(), removal = 'removed' WHERE table_session_id = $KRS2 AND phone_no = $QNO;
COMMIT;
SQL
) &
LOCKER=$!
sleep 1
RACE=$(kr_loc $KRQ /order)
wait $LOCKER
if [ "$RACE" = "303 /visit-ended" ] && [ "$(db1 "SELECT count(*) FROM orders WHERE table_session_id = $KRS2")" = "$O0" ] \
   && [ "$(db1 "SELECT count(*) FROM table_access_events WHERE table_id = $KRTID AND kind = 'order_refused' AND id > 0")" -ge 1 ] \
   && [ "$(kr_events)" = "$((E1 + 1))" ]; then
  ok "TM-KR-4 a removal racing a placement wins inside the transaction: no order, one order_refused event"
else ng "TM-KR-4 race ($RACE orders $O0 -> $(db1 "SELECT count(*) FROM orders WHERE table_session_id = $KRS2"))"; fi
for T in "TM-KR-$RUN" "TM-KRB-$RUN"; do
  T_ID=$(db1 "SELECT id FROM dining_tables WHERE label = '$T'")
  spost $JA "/admin/tables/$T_ID/active" "/admin/tables" --data-urlencode "active=0" >/dev/null
done

echo "== TM-G: global money invariants after all probes"
echo "== SA-20-03: counter payment amounts are server-checked (DV-20)"
TOKP=$(create_table $JA "TM-TP-$RUN"); CP=/tmp/t1_tm_custp.txt
curl -s -c $CP -o /dev/null $BASE/t/$TOKP
SIDP=$(db1 "SELECT s.id FROM table_sessions s JOIN dining_tables t ON t.id = s.table_id WHERE t.label = 'TM-TP-$RUN' ORDER BY s.id DESC LIMIT 1")
cust_add $CP $IA 1 >/dev/null
cpost $CP /order /cart >/dev/null
cpost $CP /bill/request /bill >/dev/null
ALL_OK=1
for V in 0 -1 801 abc 99999999999999999999 1.5; do
  CODE=$(spost $JMGR "/admin/billing/$SIDP/pay" "/admin/billing/$SIDP" \
    --data-urlencode "method=card_external" --data-urlencode "amount_yen=$V")
  N=$(db1 "SELECT count(*) FROM payments WHERE table_session_id = $SIDP")
  if ! not500 $CODE || [ "$N" != "0" ]; then ALL_OK=0; echo "    amount $V -> code $CODE, payments $N"; fi
done
[ "$ALL_OK" = "1" ] && [ "$(db1 "SELECT status FROM table_sessions WHERE id = $SIDP")" = "bill_requested" ] \
  && ok "SA-20-03 amounts 0, -1, 801 (over the ¥800 due), abc, an overflow and 1.5 refused; nothing recorded" \
  || ng "SA-20-03 amount tampering"
spost $JMGR "/admin/billing/$SIDP/pay" "/admin/billing/$SIDP" --data-urlencode "method=card_external" --data-urlencode "amount_yen=800" >/dev/null
[ "$(db1 "SELECT COALESCE(sum(amount_yen),0) FROM payments WHERE table_session_id = $SIDP AND status = 'captured'")" = "800" ] \
  && ok "SA-20-03 the exact ¥800 still settles the bill" || ng "SA-20-03 exact amount settles"

echo "== SA-19-07: Pay now with a forged amount is refused"
curl -s -b $JMGR "$BASE/admin/counter-entry?mode=takeout" -o /dev/null
ensure_takeout_draft $ID_MGR
DRP=$(db1 "SELECT id FROM register_drafts WHERE staff_id = $ID_MGR ORDER BY id DESC LIMIT 1")
IPN=$(create_item $JA "$CAT" "TM PayNow Item $RUN" "TM PayNow Item $RUN" 800 10 kitchen)
spost $JMGR "/admin/counter-entry/item/$IPN/add" "/admin/counter-entry/item/$IPN?mode=takeout&draft_id=$DRP" \
  --data-urlencode "mode=takeout" --data-urlencode "draft_id=$DRP" --data-urlencode "quantity=1" >/dev/null
# The manager's current draft may still hold lines from the
# cases above; the true total is the draft's, read here.
DTOT=$(db1 "SELECT sum(COALESCE(c.custom_price_yen, i.price_yen) * c.quantity - COALESCE(c.discount_yen, 0)) FROM cart_lines c LEFT JOIN menu_items i ON i.id = c.item_id WHERE c.draft_id = $DRP")
NP0=$(db1 "SELECT count(*) FROM payments"); NO0=$(db1 "SELECT count(*) FROM orders WHERE customer_name = 'TM PayNow $RUN'")
for V in 1 $((DTOT - 1)) $((DTOT + 1)) -$DTOT abc; do
  CODE=$(spost $JMGR "/admin/counter-entry/place" "/admin/counter-entry?mode=takeout&draft_id=$DRP" \
    --data-urlencode "mode=takeout" --data-urlencode "draft_id=$DRP" \
    --data-urlencode "name=TM PayNow $RUN" --data-urlencode "phone=09012345678" \
    --data-urlencode "pay=now" --data-urlencode "pay_method=card_external" --data-urlencode "amount_yen=$V")
  not500 $CODE || echo "    amount $V -> code $CODE"
done
CODE=$(spost $JMGR "/admin/counter-entry/place" "/admin/counter-entry?mode=takeout&draft_id=$DRP" \
  --data-urlencode "mode=takeout" --data-urlencode "draft_id=$DRP" \
  --data-urlencode "name=TM PayNow $RUN" --data-urlencode "phone=09012345678" \
  --data-urlencode "pay=now" --data-urlencode "pay_method=bitcoin")
if [ "$(db1 "SELECT count(*) FROM payments")" = "$NP0" ] && [ "$(db1 "SELECT count(*) FROM orders WHERE customer_name = 'TM PayNow $RUN'")" = "$NO0" ] && not500 $CODE; then
  ok "SA-19-07 forged amounts (1, total ±1, -total, abc; total ¥$DTOT) and an unknown method refuse the whole placement: no order, no payment"
else ng "SA-19-07 Pay now tampering (payments $NP0 -> $(db1 "SELECT count(*) FROM payments"), orders $(db1 "SELECT count(*) FROM orders WHERE customer_name = 'TM PayNow $RUN'"))"; fi
spost $JMGR "/admin/counter-entry/place" "/admin/counter-entry?mode=takeout&draft_id=$DRP" \
  --data-urlencode "mode=takeout" --data-urlencode "draft_id=$DRP" \
  --data-urlencode "name=TM PayNow $RUN" --data-urlencode "phone=09012345678" \
  --data-urlencode "pay=now" --data-urlencode "pay_method=card_external" --data-urlencode "amount_yen=$DTOT" >/dev/null
OPN=$(db1 "SELECT id FROM orders WHERE customer_name = 'TM PayNow $RUN' ORDER BY id DESC LIMIT 1")
[ -n "$OPN" ] && [ "$(db1 "SELECT amount_yen FROM payments WHERE order_id = $OPN")" = "$DTOT" ] \
  && ok "SA-19-07 the matching amount (¥$DTOT) is accepted and recorded at the server's total" \
  || ng "SA-19-07 matching amount accepted (order $OPN)"

G1=$(db1 "SELECT count(*) FROM payments WHERE amount_yen <= 0")
G2=$(db1 "SELECT count(*) FROM (SELECT payment_id, sum(amount_yen) s FROM refunds GROUP BY payment_id) r JOIN payments p ON p.id = r.payment_id WHERE r.s > p.amount_yen")
G3=$(db1 "SELECT count(*) FROM orders WHERE total_yen < 0 AND created_at >= '$RUN_START'")
G4=$(db1 "SELECT count(*) FROM menu_items WHERE price_yen < 0")
{ [ "$G1" = "0" ] && [ "$G2" = "0" ] && [ "$G3" = "0" ] && [ "$G4" = "0" ]; } \
  && ok "TM-G no non-positive payments, no over-refunded payment, no negative orders or prices" \
  || ng "TM-G invariants (payments $G1, over-refund $G2, orders $G3, prices $G4)"


# SF-23 (WORKBOOK_SAFETY_FIXES): CF-Connecting-IP from a
# loopback peer is ignored unless the deployment turns it
# on, so forged addresses share one throttle bucket. The
# probe uses its own nonexistent email: the email+IP bucket
# it fills is never the admin's.
SFE="tm-sf23-$RUN@example.invalid"; JSF=/tmp/t1_tm_sf23.txt
for n in 1 2 3 4 5 6; do
  rm -f $JSF
  curl -s -c $JSF $BASE/admin -o /tmp/t1_tm_sf23.html
  C=$(csrf /tmp/t1_tm_sf23.html)
  LOC=$(curl -s -b $JSF -c $JSF -o /dev/null -w '%{redirect_url}' -X POST $BASE/admin \
    -H "CF-Connecting-IP: 198.51.100.$n" \
    --data-urlencode "email=$SFE" --data-urlencode "$PWF=wrong-$n" --data-urlencode "$CTF=$C")
done
echo "$LOC" | grep -q 'error=throttled' \
  && ok "SF-23 forged CF-Connecting-IP from loopback is ignored: the sixth failure is throttled in the one shared bucket" \
  || ng "SF-23 forged header got its own throttle bucket (last redirect $LOC)"

result
