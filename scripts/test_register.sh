#!/bin/bash
# Register programme surfaces (register functional programme,
# migrations 24-29): hold/recall drafts, register cash,
# day closing, discounts on a live bill, refunds ledger,
# per-line tax toggle, custom items. Checks RG-01..RG-08.
# Expected figures are hand-computed from the fixture prices
# below, never echoed from the app. The closing section runs
# against a shifted business date (the shop's changeover
# setting) so the real business day is never closed by a
# suite; the setting is restored on exit.
BASE=http://127.0.0.1:3200
. "$(dirname "$0")/lib.sh"

RUN=$(date +%Y%m%d-%H%M%S)
JA=/tmp/t1_rg_admin.txt
JM=/tmp/t1_rg_manager.txt
JC=/tmp/t1_rg_customer.txt

restore_cutoff() {
  local NAME_NOW=$(db1 "SELECT shop_name FROM shop_profile WHERE branch_id = $SUITE_BID")
  curl -s -b $JA $BASE/admin/content/shop -o /tmp/t1_rg_shop.html
  local C=$(csrf /tmp/t1_rg_shop.html)
  local T=$(grep -o 'name="form_ticket" value="[^"]*"' /tmp/t1_rg_shop.html | head -1 | sed 's/.*value="//;s/"$//')
  curl -s -b $JA -c $JA -o /dev/null -X POST $BASE/admin/content/shop \
    --data-urlencode "shop_name=$NAME_NOW" --data-urlencode "phone=" \
    --data-urlencode "address=" --data-urlencode "opening_hours=" \
    --data-urlencode "invoice_registration_number=" \
    --data-urlencode "business_day_start=00:00" \
    --data-urlencode "form_ticket=$T" --data-urlencode "$CTF=$C"
}
cleanup() {
  restore_cutoff >/dev/null 2>&1
}
trap cleanup EXIT

spost() { # jar url referrer-page [data args...]
  local jar=$1 url=$2 ref=$3; shift 3
  curl -s -b "$jar" "$BASE$ref" -o /tmp/t1_rg_spage.html
  local C=$(csrf /tmp/t1_rg_spage.html)
  local T=$(grep -o 'name="form_ticket" value="[^"]*"' /tmp/t1_rg_spage.html | head -1 | sed 's/.*value="//;s/"$//')
  local ARGS=("$@")
  [ -n "$T" ] && ARGS+=(--data-urlencode "form_ticket=$T")
  curl -s -b "$jar" -c "$jar" -o /tmp/t1_rg_sresp.html -w '%{http_code}' -X POST "$BASE$url" "${ARGS[@]}" --data-urlencode "$CTF=$C"
}
cpost() { # jar url referrer-page [data args...]
  local jar=$1 url=$2 ref=$3; shift 3
  curl -s -b "$jar" "$BASE$ref" -o /tmp/t1_rg_cpage.html
  local C=$(csrf /tmp/t1_rg_cpage.html)
  curl -s -b "$jar" -c "$jar" -o /tmp/t1_rg_cresp.html -w '%{http_code}' -X POST "$BASE$url" "$@" --data-urlencode "$CTF=$C" $(order_confirm "$url" /tmp/t1_rg_cpage.html)
}

echo "== setup: fixtures and a register_admin manager"
admin_login $JA
CAT=$(create_category $JA "RG Cat $RUN" "RG Cat $RUN")
RA=$(create_item $JA "$CAT" "RG A $RUN" "RG A EN $RUN" 800 10 kitchen)
RB=$(create_item $JA "$CAT" "RG B $RUN" "RG B EN $RUN" 500 8 kitchen)
RC=$(create_item $JA "$CAT" "RG C $RUN" "RG C EN $RUN" 400 10 kitchen)
curl -s -b $JA $BASE/admin/staff/new -o /tmp/t1_rg_page.html
C=$(csrf /tmp/t1_rg_page.html)
curl -s -b $JA -c $JA -o /dev/null -X POST $BASE/admin/staff \
  --data-urlencode "home_branch_id=$SUITE_BID" \
  --data-urlencode "display_name=RG Manager $RUN" --data-urlencode "email=rg-mgr-$RUN@example.com" \
  --data-urlencode "$PWF=ManagerPass-$RUN" --data-urlencode "$CTF=$C"
MID=$(db1 "SELECT id FROM staff WHERE email = 'rg-mgr-$RUN@example.com' ORDER BY id DESC LIMIT 1")
# Grant order_update + register_admin through the real edit form.
# W2 added perm_billing: the manager below pays at the billing
# screen (RG flows POST /admin/billing/{id}/pay), and billing
# now gates on its own billing permission. The manager also
# holds orders: RG-03 advances its controlled sale on the
# orders board, and board advance gates on that permission.
curl -s -b $JA $BASE/admin/staff/$MID/edit -o /tmp/t1_rg_page.html
C=$(csrf /tmp/t1_rg_page.html)
T=$(grep -o 'name="form_ticket" value="[^"]*"' /tmp/t1_rg_page.html | head -1 | sed 's/.*value="//;s/"$//')
curl -s -b $JA -c $JA -o /dev/null -X POST $BASE/admin/staff/$MID \
  --data-urlencode "home_branch_id=$SUITE_BID" \
  --data-urlencode "display_name=RG Manager $RUN" --data-urlencode "email=rg-mgr-$RUN@example.com" \
  --data-urlencode "$PWF=" --data-urlencode "is_active=1" \
  --data-urlencode "perm_order_update=1" --data-urlencode "perm_register_admin=1" \
  --data-urlencode "perm_billing=1" --data-urlencode "perm_orders=1" \
  --data-urlencode "form_ticket=$T" --data-urlencode "$CTF=$C"
staff_login $JM "rg-mgr-$RUN@example.com" "ManagerPass-$RUN"
PERMS=$(db1 "SELECT permissions FROM staff WHERE id = $MID")
if [ -n "$RA" ] && echo "$PERMS" | grep -q "register_admin" && echo "$PERMS" | grep -q "orders"; then
  ok "setup fixtures ready; manager holds register_admin + orders ($PERMS)"
else ng "setup fixtures ready (perms=$PERMS)"; fi
# The gate checks (RG-02, RG-07) need an account that can bill
# but lacks register_admin. The install account may hold it
# (owner decision 2026-12-12), so a cashier fixture is used.
JB=/tmp/t1_rg_cashier.txt
curl -s -b $JA $BASE/admin/staff/new -o /tmp/t1_rg_page.html
C=$(csrf /tmp/t1_rg_page.html)
curl -s -b $JA -c $JA -o /dev/null -X POST $BASE/admin/staff \
  --data-urlencode "home_branch_id=$SUITE_BID" \
  --data-urlencode "display_name=RG Cashier $RUN" --data-urlencode "email=rg-cash-$RUN@example.com" \
  --data-urlencode "$PWF=CashierPass-$RUN" --data-urlencode "$CTF=$C"
BID=$(db1 "SELECT id FROM staff WHERE email = 'rg-cash-$RUN@example.com' ORDER BY id DESC LIMIT 1")
curl -s -b $JA $BASE/admin/staff/$BID/edit -o /tmp/t1_rg_page.html
C=$(csrf /tmp/t1_rg_page.html)
T=$(grep -o 'name="form_ticket" value="[^"]*"' /tmp/t1_rg_page.html | head -1 | sed 's/.*value="//;s/"$//')
curl -s -b $JA -c $JA -o /dev/null -X POST $BASE/admin/staff/$BID \
  --data-urlencode "home_branch_id=$SUITE_BID" \
  --data-urlencode "display_name=RG Cashier $RUN" --data-urlencode "email=rg-cash-$RUN@example.com" \
  --data-urlencode "$PWF=" --data-urlencode "is_active=1" \
  --data-urlencode "perm_order_update=1" --data-urlencode "perm_billing=1" \
  --data-urlencode "form_ticket=$T" --data-urlencode "$CTF=$C"
staff_login $JB "rg-cash-$RUN@example.com" "CashierPass-$RUN"
BPERMS=$(db1 "SELECT permissions FROM staff WHERE id = $BID")
if echo "$BPERMS" | grep -q "billing" && ! echo "$BPERMS" | grep -q "register_admin"; then
  ok "setup cashier fixture bills but lacks register_admin ($BPERMS)"
else ng "setup cashier fixture (perms=$BPERMS)"; fi

echo "== RG-01: hold, recall, discard a takeout draft"
curl -s -b $JM "$BASE/admin/counter-entry?mode=takeout" -o /dev/null
ensure_takeout_draft $MID
D1=$(db1 "SELECT id FROM register_drafts WHERE staff_id = $MID ORDER BY id DESC LIMIT 1")
spost $JM "/admin/counter-entry/item/$RA/add" "/admin/counter-entry/item/$RA?mode=takeout&draft_id=$D1" \
  --data-urlencode "mode=takeout" --data-urlencode "draft_id=$D1" --data-urlencode "quantity=1" >/dev/null
spost $JM "/admin/counter-entry/hold" "/admin/counter-entry?mode=takeout&draft_id=$D1" \
  --data-urlencode "draft_id=$D1" --data-urlencode "label=RG Hold $RUN" >/dev/null
D2=$(db1 "SELECT id FROM register_drafts WHERE staff_id = $MID ORDER BY id DESC LIMIT 1")
HELD_LINES=$(db1 "SELECT count(*) FROM cart_lines WHERE draft_id = $D1")
HELD_LABEL=$(db1 "SELECT label FROM register_drafts WHERE id = $D1")
curl -s -b $JM $BASE/admin/counter-entry/drafts -o /tmp/t1_rg_drafts.html
if [ -n "$D1" ] && [ "$D2" != "$D1" ] && [ "$HELD_LINES" = "1" ] && [ "$HELD_LABEL" = "RG Hold $RUN" ] \
   && grep -q "RG Hold $RUN" /tmp/t1_rg_drafts.html; then
  ok "RG-01 hold keeps the lines under the label, starts a fresh draft, lists on the drafts page"
else ng "RG-01 hold (d1=$D1 d2=$D2 lines=$HELD_LINES label=$HELD_LABEL)"; fi
curl -s -b $JM "$BASE/admin/counter-entry?mode=takeout&draft_id=$D1" -o /tmp/t1_rg_recall.html
grep -q "RG A EN $RUN" /tmp/t1_rg_recall.html \
  && ok "RG-01 recall reopens the held draft with its lines" || ng "RG-01 recall shows the held lines"
spost $JM "/admin/counter-entry/discard" "/admin/counter-entry?mode=takeout&draft_id=$D1" \
  --data-urlencode "mode=takeout" --data-urlencode "draft_id=$D1" >/dev/null
[ "$(db1 "SELECT count(*) FROM register_drafts WHERE id = $D1")" = "0" ] \
  && [ "$(db1 "SELECT count(*) FROM cart_lines WHERE draft_id = $D1")" = "0" ] \
  && ok "RG-01 discard deletes the held draft and its lines" || ng "RG-01 discard deletes the draft"

echo "== RG-02: register cash — gate, float, in/out, drawer"
F777_0=$(db1 "SELECT count(*) FROM cash_movements WHERE kind = 'float' AND amount_yen = 777777")
CODE=$(curl -s -b $JB -o /dev/null -w '%{http_code}' $BASE/admin/register/cash)
spost $JB "/admin/register/cash/float" "/admin/register/cash" --data-urlencode "amount_yen=777777" >/dev/null
FLOAT777=$(( $(db1 "SELECT count(*) FROM cash_movements WHERE kind = 'float' AND amount_yen = 777777") - F777_0 ))
if [ "$CODE" = "403" ] && [ "$FLOAT777" = "0" ]; then
  ok "RG-02 a cashier without register_admin is refused 403 and records nothing"
else ng "RG-02 register_admin gate (code=$CODE stray=$FLOAT777)"; fi
spost $JM "/admin/register/cash/float" "/admin/register/cash" --data-urlencode "amount_yen=10000" >/dev/null
spost $JM "/admin/register/cash/in" "/admin/register/cash" \
  --data-urlencode "amount_yen=1000" --data-urlencode "reason=RG in $RUN" >/dev/null
spost $JM "/admin/register/cash/out" "/admin/register/cash" \
  --data-urlencode "amount_yen=300" --data-urlencode "reason=RG out $RUN" >/dev/null
spost $JM "/admin/register/cash/out" "/admin/register/cash" \
  --data-urlencode "amount_yen=999" --data-urlencode "reason=" >/dev/null
MOVES=$(db1 "SELECT count(*) FROM cash_movements WHERE staff_id = $MID AND ((kind = 'float' AND amount_yen = 10000) OR (kind = 'in' AND amount_yen = 1000) OR (kind = 'out' AND amount_yen = 300))")
NOREASON=$(db1 "SELECT count(*) FROM cash_movements WHERE amount_yen = 999 AND staff_id = $MID")
if [ "$MOVES" = "3" ] && [ "$NOREASON" = "0" ]; then
  ok "RG-02 float/in/out recorded; a movement without a reason is refused"
else ng "RG-02 cash movements (moves=$MOVES noreason=$NOREASON)"; fi
DRAWER_BEFORE=$(db1 "SELECT count(*) FROM print_jobs WHERE kind = 'drawer'")
spost $JM "/admin/register/cash/drawer" "/admin/register/cash" >/dev/null
DRAWER_AFTER=$(db1 "SELECT count(*) FROM print_jobs WHERE kind = 'drawer'")
[ "$DRAWER_AFTER" = "$((DRAWER_BEFORE + 1))" ] \
  && ok "RG-02 the drawer action queues exactly one drawer job" || ng "RG-02 drawer job queued"

echo "== RG-05 / SA-2-05: per-line eat-in/takeout tax toggle"
create_table $JA "RG5-$RUN" >/dev/null
TID5=$(db1 "SELECT id FROM dining_tables WHERE label = 'RG5-$RUN' ORDER BY id DESC LIMIT 1")
curl -s -b $JM "$BASE/admin/counter-entry?mode=dine_in&table_id=$TID5" -o /dev/null
spost $JM "/admin/counter-entry/item/$RB/add" "/admin/counter-entry/item/$RB?mode=dine_in&table_id=$TID5" \
  --data-urlencode "mode=dine_in" --data-urlencode "table_id=$TID5" --data-urlencode "quantity=1" >/dev/null
SID5=$(db1 "SELECT id FROM table_sessions WHERE table_id = $TID5 ORDER BY id DESC LIMIT 1")
LINE5=$(db1 "SELECT id FROM cart_lines WHERE table_session_id = $SID5 AND item_id = $RB ORDER BY id DESC LIMIT 1")
KIND0=$(db1 "SELECT coalesce(tax_kind, 'NULL') FROM cart_lines WHERE id = $LINE5")
curl -s -b $JM "$BASE/admin/counter-entry?mode=dine_in&table_id=$TID5" -o /tmp/t1_rg_tax0.html
spost $JM "/admin/counter-entry/line-tax-kind" "/admin/counter-entry?mode=dine_in&table_id=$TID5" \
  --data-urlencode "mode=dine_in" --data-urlencode "table_id=$TID5" \
  --data-urlencode "line_id=$LINE5" --data-urlencode "tax_kind=takeout" >/dev/null
KIND1=$(db1 "SELECT tax_kind FROM cart_lines WHERE id = $LINE5")
curl -s -b $JM "$BASE/admin/counter-entry?mode=dine_in&table_id=$TID5" -o /tmp/t1_rg_tax1.html
# SA-2-05: a reduced-eligible item on a table's slip starts
# eat-in at 10% (the Eat-in segment active, no "Takeout"
# state on it); toggled to takeout it is 8%.
if [ "$KIND0" = "NULL" ] && grep -q '10% items: ￥500 (incl. tax ￥45)' /tmp/t1_rg_tax0.html \
   && grep -q 'value="eat_in" class="pos-seg is-active"' /tmp/t1_rg_tax0.html \
   && ! grep -q 'value="takeout" class="pos-seg is-active"' /tmp/t1_rg_tax0.html \
   && [ "$KIND1" = "takeout" ] && grep -q '8% items: ￥500 (incl. tax ￥37)' /tmp/t1_rg_tax1.html \
   && grep -q 'value="takeout" class="pos-seg is-active"' /tmp/t1_rg_tax1.html; then
  ok "SA-2-05 a table line starts eat-in (10%, tax 45, Eat-in shown); toggled to takeout it is 8% (tax 37)"
else ng "SA-2-05 tax toggle (kind0=$KIND0 kind1=$KIND1)"; fi
spost $JM "/admin/counter-entry/place" "/admin/counter-entry?mode=dine_in&table_id=$TID5" \
  --data-urlencode "mode=dine_in" --data-urlencode "table_id=$TID5" >/dev/null
SNAP=$(db1 "SELECT tax_kind || '/' || tax_rate || '/' || total_yen FROM orders o JOIN order_items oi ON oi.order_id = o.id WHERE o.table_session_id = $SID5 ORDER BY oi.id DESC LIMIT 1")
[ "$SNAP" = "takeout/8/500" ] \
  && ok "RG-05 placement snapshots the toggled kind and the effective rate (takeout, 8%, 500)" \
  || ng "RG-05 placement snapshot ($SNAP)"

echo "== RG-06: custom items"
curl -s -b $JM "$BASE/admin/counter-entry?mode=takeout" -o /dev/null
ensure_takeout_draft $MID
D6=$(db1 "SELECT id FROM register_drafts WHERE staff_id = $MID ORDER BY id DESC LIMIT 1")
spost $JM "/admin/counter-entry/custom" "/admin/counter-entry?mode=takeout&draft_id=$D6" \
  --data-urlencode "mode=takeout" --data-urlencode "draft_id=$D6" \
  --data-urlencode "name=RG Custom $RUN" --data-urlencode "price_yen=450" \
  --data-urlencode "tax_class=reduced" --data-urlencode "quantity=2" >/dev/null
CLINE=$(db1 "SELECT coalesce(item_id::text, 'NULL') || '/' || custom_price_yen || '/' || quantity FROM cart_lines WHERE draft_id = $D6 AND custom_name = 'RG Custom $RUN' ORDER BY id DESC LIMIT 1")
curl -s -b $JM "$BASE/admin/counter-entry?mode=takeout&draft_id=$D6" -o /tmp/t1_rg_custom.html
if [ "$CLINE" = "NULL/450/2" ] && grep -q "RG Custom $RUN" /tmp/t1_rg_custom.html && grep -q "Custom" /tmp/t1_rg_custom.html; then
  ok "RG-06 a custom line rides the draft with its keyed price and rate, badged Custom"
else ng "RG-06 custom line (row=$CLINE)"; fi
spost $JM "/admin/counter-entry/place" "/admin/counter-entry?mode=takeout&draft_id=$D6" \
  --data-urlencode "mode=takeout" --data-urlencode "draft_id=$D6" \
  --data-urlencode "name=RG Guest $RUN" --data-urlencode "phone=09012345678" >/dev/null
OID6=$(db1 "SELECT id FROM orders WHERE kind = 'takeout' AND entered_by_staff_id = $MID ORDER BY id DESC LIMIT 1")
TOT6=$(db1 "SELECT total_yen FROM orders WHERE id = $OID6")
ITEM6=$(db1 "SELECT coalesce(item_id::text, 'NULL') || '/' || name || '/' || tax_rate FROM order_items WHERE order_id = $OID6 ORDER BY id DESC LIMIT 1")
JOBS6=$(db1 "SELECT count(*) FROM print_jobs WHERE order_id = $OID6 AND kind = 'kitchen'")
if [ "$TOT6" = "900" ] && [ "$ITEM6" = "NULL/RG Custom $RUN/8" ] && [ "$JOBS6" -ge 1 ]; then
  ok "RG-06 placement snapshots the custom line (450x2=900, keyed 8%) and queues its kitchen ticket"
else ng "RG-06 custom placement (total=$TOT6 item=$ITEM6 jobs=$JOBS6)"; fi

echo "== SA-2-06 / SA-2-07: draft default mode; custom class per context"
# SA-2-06: a takeout draft's reduced line starts takeout at 8%;
# toggled to eat-in it is 10%.
curl -s -b $JM "$BASE/admin/counter-entry?mode=takeout" -o /dev/null
ensure_takeout_draft $MID
D7=$(db1 "SELECT id FROM register_drafts WHERE staff_id = $MID ORDER BY id DESC LIMIT 1")
spost $JM "/admin/counter-entry/item/$RB/add" "/admin/counter-entry/item/$RB?mode=takeout&draft_id=$D7" \
  --data-urlencode "mode=takeout" --data-urlencode "draft_id=$D7" --data-urlencode "quantity=1" >/dev/null
LINE7=$(db1 "SELECT id FROM cart_lines WHERE draft_id = $D7 AND item_id = $RB ORDER BY id DESC LIMIT 1")
curl -s -b $JM "$BASE/admin/counter-entry?mode=takeout&draft_id=$D7" -o /tmp/t1_rg_sa206a.html
spost $JM "/admin/counter-entry/line-tax-kind" "/admin/counter-entry?mode=takeout&draft_id=$D7" \
  --data-urlencode "mode=takeout" --data-urlencode "draft_id=$D7" \
  --data-urlencode "line_id=$LINE7" --data-urlencode "tax_kind=eat_in" >/dev/null
curl -s -b $JM "$BASE/admin/counter-entry?mode=takeout&draft_id=$D7" -o /tmp/t1_rg_sa206b.html
if [ -n "$LINE7" ] && grep -q '8% items: ￥500 (incl. tax ￥37)' /tmp/t1_rg_sa206a.html \
   && grep -q 'value="takeout" class="pos-seg is-active"' /tmp/t1_rg_sa206a.html \
   && grep -q '10% items: ￥500 (incl. tax ￥45)' /tmp/t1_rg_sa206b.html; then
  ok "SA-2-06 a draft line starts takeout (8%, tax 37); toggled to eat-in it is 10% (tax 45)"
else ng "SA-2-06 draft default mode (line=$LINE7)"; fi
spost $JM "/admin/counter-entry/discard" "/admin/counter-entry?mode=takeout&draft_id=$D7" \
  --data-urlencode "mode=takeout" --data-urlencode "draft_id=$D7" >/dev/null
# SA-2-07: a custom reduced line at a table is eaten in (10%);
# on a draft it is 8% (RG-06 above).
create_table $JA "RGSA7-$RUN" >/dev/null
TID7=$(db1 "SELECT id FROM dining_tables WHERE label = 'RGSA7-$RUN' ORDER BY id DESC LIMIT 1")
curl -s -b $JM "$BASE/admin/counter-entry?mode=dine_in&table_id=$TID7" -o /dev/null
spost $JM "/admin/counter-entry/custom" "/admin/counter-entry?mode=dine_in&table_id=$TID7" \
  --data-urlencode "mode=dine_in" --data-urlencode "table_id=$TID7" \
  --data-urlencode "name=RG TCustom $RUN" --data-urlencode "price_yen=550" \
  --data-urlencode "tax_class=reduced" --data-urlencode "quantity=1" >/dev/null
SID7=$(db1 "SELECT id FROM table_sessions WHERE table_id = $TID7 ORDER BY id DESC LIMIT 1")
spost $JM "/admin/counter-entry/place" "/admin/counter-entry?mode=dine_in&table_id=$TID7" \
  --data-urlencode "mode=dine_in" --data-urlencode "table_id=$TID7" >/dev/null
SNAP7=$(db1 "SELECT oi.tax_rate || '/' || oi.tax_kind FROM order_items oi JOIN orders o ON o.id = oi.order_id WHERE o.table_session_id = $SID7 AND oi.name = 'RG TCustom $RUN' ORDER BY oi.id DESC LIMIT 1")
[ "$SNAP7" = "10/eat_in" ] && [ "$ITEM6" = "NULL/RG Custom $RUN/8" ] \
  && ok "SA-2-07 a custom reduced line is 10% at a table and 8% on a takeout draft" \
  || ng "SA-2-07 custom class per context (table=$SNAP7 draft=$ITEM6)"

set_cutoff() { # HH:MM — posts the shop form with every other
  # field carried at its current stored value.
  local NAME_NOW=$(db1 "SELECT shop_name FROM shop_profile WHERE branch_id = $SUITE_BID")
  curl -s -b $JA $BASE/admin/content/shop -o /tmp/t1_rg_shop.html
  local C=$(csrf /tmp/t1_rg_shop.html)
  local T=$(grep -o 'name="form_ticket" value="[^"]*"' /tmp/t1_rg_shop.html | head -1 | sed 's/.*value="//;s/"$//')
  curl -s -b $JA -c $JA -o /dev/null -X POST $BASE/admin/content/shop \
    --data-urlencode "shop_name=$NAME_NOW" --data-urlencode "phone=" \
    --data-urlencode "address=" --data-urlencode "opening_hours=" \
    --data-urlencode "invoice_registration_number=" \
    --data-urlencode "business_day_start=$1" \
    --data-urlencode "form_ticket=$T" --data-urlencode "$CTF=$C"
}

echo "== RG-04: discounts on a live bill"
TOK4=$(create_table $JA "RG4-$RUN")
curl -s -c $JC -o /dev/null $BASE/t/$TOK4
SID4=$(db1 "SELECT s.id FROM table_sessions s JOIN dining_tables t ON t.id = s.table_id WHERE t.label = 'RG4-$RUN' ORDER BY s.id DESC LIMIT 1")
cpost $JC "/item/$RA/add" "/item/$RA" --data-urlencode "quantity=1" >/dev/null
cpost $JC "/item/$RB/add" "/item/$RB" --data-urlencode "quantity=1" >/dev/null
cpost $JC /order /cart >/dev/null
cpost $JC /bill/request /bill >/dev/null
FROZEN0=$(db1 "SELECT frozen_total_yen FROM table_sessions WHERE id = $SID4")
spost $JM "/admin/billing/$SID4/discount" "/admin/billing/$SID4" \
  --data-urlencode "kind=percent" --data-urlencode "value=10" \
  --data-urlencode "label=RG discount $RUN" >/dev/null
FROZEN1=$(db1 "SELECT frozen_total_yen FROM table_sessions WHERE id = $SID4")
DTAX=$(db1 "SELECT frozen_tax_json FROM table_sessions WHERE id = $SID4")
# Hand-computed (DV-2: both items are eaten in, so one 10%
# group): 1300 loses 130 -> base 1170, tax
# floor(1170*10/110) = 106; discount total 130.
if [ "$FROZEN0" = "1300" ] && [ "$FROZEN1" = "1170" ] \
   && echo "$DTAX" | grep -q '"discount_total":130' \
   && echo "$DTAX" | grep -q '"base":1170' && echo "$DTAX" | grep -q '"rate":10,"tax":106' \
   && ! echo "$DTAX" | grep -q '"rate":8'; then
  ok "RG-04 a 10% bill discount re-freezes at 1170 with the tax on the discounted base (one 10% group, 106)"
else ng "RG-04 bill discount (frozen $FROZEN0 -> $FROZEN1, json $DTAX)"; fi
# An empty discount value refuses with a human message
# and changes nothing (never a raw framework error page).
curl -s -b $JM "$BASE/admin/billing/$SID4" -o /tmp/t1_rg_spage.html
C=$(csrf /tmp/t1_rg_spage.html)
T=$(grep -o 'name="form_ticket" value="[^"]*"' /tmp/t1_rg_spage.html | head -1 | sed 's/.*value="//;s/"$//')
ARGS=(--data-urlencode "kind=yen" --data-urlencode "value=" --data-urlencode "label=RG empty $RUN" --data-urlencode "$CTF=$C")
[ -n "$T" ] && ARGS+=(--data-urlencode "form_ticket=$T")
ECODE=$(curl -s -b $JM -H 'HX-Request: true' -o /tmp/t1_rg_empty.html -w '%{http_code}' -X POST "$BASE/admin/billing/$SID4/discount" "${ARGS[@]}")
FROZEN1B=$(db1 "SELECT frozen_total_yen FROM table_sessions WHERE id = $SID4")
DVAL=$(db1 "SELECT bill_discount_value FROM table_sessions WHERE id = $SID4")
if [ "$ECODE" != "400" ] && ! grep -q 'Failed to deserialize' /tmp/t1_rg_empty.html \
   && grep -q 'Enter a yen amount over 0' /tmp/t1_rg_empty.html \
   && [ "$FROZEN1B" = "1170" ] && [ "$DVAL" = "10" ]; then
  ok "RG-04 an empty discount value refuses in-shell; the applied discount and total do not move"
else ng "RG-04 empty discount value (code=$ECODE frozen=$FROZEN1B value=$DVAL)"; fi
spost $JM "/admin/billing/$SID4/pay" "/admin/billing/$SID4" \
  --data-urlencode "method=cash" --data-urlencode "tendered_yen=1170" >/dev/null
PAID4=$(db1 "SELECT COALESCE(sum(amount_yen),0) FROM payments WHERE table_session_id = $SID4 AND status = 'captured'")
spost $JM "/admin/billing/$SID4/discount" "/admin/billing/$SID4" \
  --data-urlencode "kind=yen" --data-urlencode "value=100" --data-urlencode "label=RG late $RUN" >/dev/null
FROZEN2=$(db1 "SELECT frozen_total_yen FROM table_sessions WHERE id = $SID4")
if [ "$PAID4" = "1170" ] && [ "$FROZEN2" = "1170" ]; then
  ok "RG-04 the discounted total is what gets paid; a discount after payment changes nothing"
else ng "RG-04 discount-after-payment guard (paid=$PAID4 frozen=$FROZEN2)"; fi
curl -s -b $JM "$BASE/admin/counter-entry?mode=takeout" -o /dev/null
ensure_takeout_draft $MID
D4=$(db1 "SELECT id FROM register_drafts WHERE staff_id = $MID ORDER BY id DESC LIMIT 1")
spost $JM "/admin/counter-entry/item/$RA/add" "/admin/counter-entry/item/$RA?mode=takeout&draft_id=$D4" \
  --data-urlencode "mode=takeout" --data-urlencode "draft_id=$D4" --data-urlencode "quantity=1" >/dev/null
LINE4=$(db1 "SELECT id FROM cart_lines WHERE draft_id = $D4 AND item_id = $RA ORDER BY id DESC LIMIT 1")
spost $JM "/admin/counter-entry/line-discount" "/admin/counter-entry?mode=takeout&draft_id=$D4" \
  --data-urlencode "mode=takeout" --data-urlencode "draft_id=$D4" \
  --data-urlencode "line_id=$LINE4" --data-urlencode "discount_kind=yen" --data-urlencode "discount_value=100" >/dev/null
LDISC=$(db1 "SELECT discount_yen FROM cart_lines WHERE id = $LINE4")
spost $JM "/admin/counter-entry/place" "/admin/counter-entry?mode=takeout&draft_id=$D4" \
  --data-urlencode "mode=takeout" --data-urlencode "draft_id=$D4" \
  --data-urlencode "name=RG Disc $RUN" --data-urlencode "phone=09012345678" >/dev/null
OID4=$(db1 "SELECT id FROM orders WHERE kind = 'takeout' AND entered_by_staff_id = $MID ORDER BY id DESC LIMIT 1")
TOT4=$(db1 "SELECT total_yen FROM orders WHERE id = $OID4")
ODISC=$(db1 "SELECT discount_yen FROM order_items WHERE order_id = $OID4 ORDER BY id DESC LIMIT 1")
if [ "$LDISC" = "100" ] && [ "$TOT4" = "700" ] && [ "$ODISC" = "100" ]; then
  ok "RG-04 a 100-yen line discount prices the placed order at 700 and snapshots onto the order line"
else ng "RG-04 line discount (line=$LDISC total=$TOT4 order=$ODISC)"; fi

echo "== RG-08: slip quantity steppers"
create_table $JA "RGST-$RUN" >/dev/null
TIDST=$(db1 "SELECT id FROM dining_tables WHERE label = 'RGST-$RUN' ORDER BY id DESC LIMIT 1")
curl -s -b $JM "$BASE/admin/counter-entry?mode=dine_in&table_id=$TIDST" -o /dev/null
spost $JM "/admin/counter-entry/item/$RB/add" "/admin/counter-entry/item/$RB?mode=dine_in&table_id=$TIDST" \
  --data-urlencode "mode=dine_in" --data-urlencode "table_id=$TIDST" --data-urlencode "quantity=1" >/dev/null
SIDST=$(db1 "SELECT id FROM table_sessions WHERE table_id = $TIDST ORDER BY id DESC LIMIT 1")
LINEST=$(db1 "SELECT id FROM cart_lines WHERE table_session_id = $SIDST AND item_id = $RB ORDER BY id DESC LIMIT 1")
curl -s -b $JM "$BASE/admin/counter-entry?mode=dine_in&table_id=$TIDST" -o /tmp/t1_rg_step1.html
if grep -q 'data-qty-step="-1"' /tmp/t1_rg_step1.html && grep -q 'data-qty-step="1"' /tmp/t1_rg_step1.html \
   && grep -q 'aria-label="Decrease quantity"' /tmp/t1_rg_step1.html && grep -q 'aria-label="Increase quantity"' /tmp/t1_rg_step1.html; then
  ok "RG-08 the slip line renders - and + steppers with catalogue labels"
else ng "RG-08 stepper markup on the slip"; fi
# A stepper tap posts exactly this: the line endpoint with the
# quantity the stepper set, answered by the slip fragment.
C=$(csrf /tmp/t1_rg_step1.html)
curl -s -b $JM -H 'HX-Request: true' -X POST "$BASE/admin/counter-entry/line" \
  --data-urlencode "mode=dine_in" --data-urlencode "table_id=$TIDST" \
  --data-urlencode "line_id=$LINEST" --data-urlencode "quantity=2" \
  --data-urlencode "$CTF=$C" -o /tmp/t1_rg_step2.html
Q8=$(db1 "SELECT quantity FROM cart_lines WHERE id = $LINEST")
if [ "$Q8" = "2" ] && grep -q '10% items: ￥1,000 (incl. tax ￥90)' /tmp/t1_rg_step2.html; then
  ok "RG-08 a stepper-shaped + update lands quantity 2 and the fragment re-totals (1,000 eaten in, tax 90)"
else ng "RG-08 stepper + update (qty=$Q8)"; fi
curl -s -b $JM -H 'HX-Request: true' -X POST "$BASE/admin/counter-entry/line" \
  --data-urlencode "mode=dine_in" --data-urlencode "table_id=$TIDST" \
  --data-urlencode "line_id=$LINEST" --data-urlencode "quantity=1" \
  --data-urlencode "$CTF=$C" -o /dev/null
curl -s -b $JM -H 'HX-Request: true' -X POST "$BASE/admin/counter-entry/line" \
  --data-urlencode "mode=dine_in" --data-urlencode "table_id=$TIDST" \
  --data-urlencode "line_id=$LINEST" --data-urlencode "quantity=0" \
  --data-urlencode "$CTF=$C" -o /tmp/t1_rg_step3.html
N8=$(db1 "SELECT count(*) FROM cart_lines WHERE id = $LINEST")
[ "$N8" = "0" ] \
  && ok "RG-08 a stepper-shaped - at quantity 1 (posts 0) removes the line" \
  || ng "RG-08 stepper - at 1 removes the line (rows=$N8)"

echo "== RG-07: refunds ledger — gate, item returns, caps"
TOK7=$(create_table $JA "RG7-$RUN")
JC7=/tmp/t1_rg_c7.txt
curl -s -c $JC7 -o /dev/null $BASE/t/$TOK7
SID7=$(db1 "SELECT s.id FROM table_sessions s JOIN dining_tables t ON t.id = s.table_id WHERE t.label = 'RG7-$RUN' ORDER BY s.id DESC LIMIT 1")
cpost $JC7 "/item/$RA/add" "/item/$RA" --data-urlencode "quantity=1" >/dev/null
cpost $JC7 "/item/$RC/add" "/item/$RC" --data-urlencode "quantity=1" >/dev/null
cpost $JC7 /order /cart >/dev/null
cpost $JC7 /bill/request /bill >/dev/null
spost $JM "/admin/billing/$SID7/pay" "/admin/billing/$SID7" \
  --data-urlencode "method=cash" --data-urlencode "tendered_yen=1200" >/dev/null
PAY7=$(db1 "SELECT id FROM payments WHERE table_session_id = $SID7 AND method = 'cash' AND status = 'captured' ORDER BY id DESC LIMIT 1")
OID7=$(db1 "SELECT id FROM orders WHERE table_session_id = $SID7 ORDER BY id DESC LIMIT 1")
OI7A=$(db1 "SELECT id FROM order_items WHERE order_id = $OID7 AND item_id = $RA ORDER BY id LIMIT 1")
OI7C=$(db1 "SELECT id FROM order_items WHERE order_id = $OID7 AND item_id = $RC ORDER BY id LIMIT 1")
spost $JB "/admin/billing/$SID7/refund" "/admin/billing/$SID7" \
  --data-urlencode "payment_id=$PAY7" --data-urlencode "reason=RG gate $RUN" \
  --data-urlencode "qty_$OI7A=1" >/dev/null
GATECOUNT=$(db1 "SELECT count(*) FROM refunds WHERE payment_id = $PAY7")
[ "$GATECOUNT" = "0" ] \
  && ok "RG-07 refunds are refused without register_admin (no ledger row)" \
  || ng "RG-07 register_admin gate on refunds"
spost $JM "/admin/billing/$SID7/refund" "/admin/billing/$SID7" \
  --data-urlencode "payment_id=$PAY7" --data-urlencode "reason=RG return A $RUN" \
  --data-urlencode "qty_$OI7A=1" >/dev/null
R1=$(db1 "SELECT amount_yen || '/' || kind FROM refunds WHERE payment_id = $PAY7 ORDER BY id DESC LIMIT 1")
RJOBS=$(db1 "SELECT count(*) FROM print_jobs WHERE table_session_id = $SID7 AND kind = 'refund'")
if [ "$R1" = "800/return" ] && [ "$RJOBS" -ge 1 ]; then
  ok "RG-07 returning the 800 line writes an 800 'return' ledger row and queues the refund slip"
else ng "RG-07 item return (row=$R1 jobs=$RJOBS)"; fi
spost $JM "/admin/billing/$SID7/refund" "/admin/billing/$SID7" \
  --data-urlencode "payment_id=$PAY7" --data-urlencode "reason=RG over $RUN" \
  --data-urlencode "qty_$OI7A=1" >/dev/null
spost $JM "/admin/billing/$SID7/refund" "/admin/billing/$SID7" \
  --data-urlencode "payment_id=$PAY7" --data-urlencode "reason=RG return C $RUN" \
  --data-urlencode "qty_$OI7C=1" >/dev/null
RCOUNT=$(db1 "SELECT count(*) FROM refunds WHERE payment_id = $PAY7")
RSUM=$(db1 "SELECT COALESCE(sum(amount_yen),0) FROM refunds WHERE payment_id = $PAY7")
if [ "$RCOUNT" = "2" ] && [ "$RSUM" = "1200" ]; then
  ok "RG-07 re-returning a fully returned line is refused; the second line completes the 1200"
else ng "RG-07 cumulative cap (count=$RCOUNT sum=$RSUM)"; fi

echo "== RG-07b: a historical online payment is hard-refused"
# Online payment was removed (DV-18); a captured one can
# only exist as history, so the fixture is written to the
# database the way the old flow left it: paid, closed.
TOK8=$(create_table $JA "RG8-$RUN")
JC8=/tmp/t1_rg_c8.txt
curl -s -c $JC8 -o /dev/null $BASE/t/$TOK8
SID8=$(db1 "SELECT s.id FROM table_sessions s JOIN dining_tables t ON t.id = s.table_id WHERE t.label = 'RG8-$RUN' ORDER BY s.id DESC LIMIT 1")
cpost $JC8 "/item/$RA/add" "/item/$RA" --data-urlencode "quantity=1" >/dev/null
cpost $JC8 /order /cart >/dev/null
cpost $JC8 /bill/request /bill >/dev/null
TOT8=$(db1 "SELECT frozen_total_yen FROM table_sessions WHERE id = $SID8")
PAYROW8=$(db1 "INSERT INTO payments (table_session_id, method, amount_yen, status, branch_id) SELECT $SID8, 'komoju', $TOT8, 'captured', branch_id FROM table_sessions WHERE id = $SID8 RETURNING id")
db1 "UPDATE table_sessions SET status = 'closed', closed_at = now() WHERE id = $SID8" >/dev/null
CAP8=$(db1 "SELECT status FROM payments WHERE id = $PAYROW8")
OI8=$(db1 "SELECT id FROM order_items WHERE order_id = (SELECT id FROM orders WHERE table_session_id = $SID8 ORDER BY id DESC LIMIT 1) ORDER BY id LIMIT 1")
curl -s -b $JM $BASE/admin/billing/$SID8 -o /tmp/t1_rg_kpage.html
C=$(csrf /tmp/t1_rg_kpage.html)
LOC=$(curl -s -b $JM -o /dev/null -D - -X POST $BASE/admin/billing/$SID8/refund \
  --data-urlencode "payment_id=$PAYROW8" --data-urlencode "reason=RG online $RUN" \
  --data-urlencode "qty_$OI8=1" --data-urlencode "$CTF=$C" | grep -i '^location:' | tr -d '\r')
REF8=$(db1 "SELECT count(*) FROM refunds WHERE payment_id = $PAYROW8")
DECODED=$(python3 -c 'import sys, urllib.parse; print(urllib.parse.unquote(sys.argv[1]))' "$LOC")
if [ "$CAP8" = "captured" ] && [ "$REF8" = "0" ] && echo "$DECODED" | grep -q "payment provider's dashboard"; then
  ok "RG-07 a historical online payment refuses the in-app refund with the provider message, no ledger row"
else ng "RG-07 online-payment hard-refusal (cap=$CAP8 refunds=$REF8 loc=$DECODED)"; fi

# --- Spec alignment Phase 4 (DV-19 Pay now) and Phase 3 (DV-1) ---
# (A refused draft stays the manager's current draft, so a
# later new_draft can return it with its lines still on.)
new_draft() { # -> draft id (a fresh takeout draft for the manager)
  curl -s -b $JM "$BASE/admin/counter-entry?mode=takeout" -o /dev/null
  ensure_takeout_draft $MID
  db1 "SELECT id FROM register_drafts WHERE staff_id = $MID ORDER BY id DESC LIMIT 1"
}
draft_add() { # draft item qty
  spost $JM "/admin/counter-entry/item/$2/add" "/admin/counter-entry/item/$2?mode=takeout&draft_id=$1" \
    --data-urlencode "mode=takeout" --data-urlencode "draft_id=$1" --data-urlencode "quantity=$3" >/dev/null
}
place_draft() { # draft name [extra data args...]
  local d=$1 n=$2; shift 2
  spost $JM "/admin/counter-entry/place" "/admin/counter-entry?mode=takeout&draft_id=$d" \
    --data-urlencode "mode=takeout" --data-urlencode "draft_id=$d" \
    --data-urlencode "name=$n" --data-urlencode "phone=09012345678" "$@" >/dev/null
}
order_named() { db1 "SELECT id FROM orders WHERE kind = 'takeout' AND customer_name = '$1' ORDER BY id DESC LIMIT 1"; }
jobs_of() { db1 "SELECT count(*) FROM print_jobs WHERE order_id = $1 AND kind = '$2'"; }

echo "== SA-19-01: Pay now with cash ¥3,000 on ¥2,500"
D19=$(new_draft); draft_add $D19 $RA 2; draft_add $D19 $RB 1; draft_add $D19 $RC 1
place_draft $D19 "RG PayNow Cash $RUN" --data-urlencode "pay=now" --data-urlencode "pay_method=cash" --data-urlencode "tendered_yen=3000"
O19=$(order_named "RG PayNow Cash $RUN")
P19=$(db1 "SELECT method || '/' || amount_yen || '/' || tendered_yen || '/' || change_yen || '/' || status FROM payments WHERE order_id = $O19")
curl -s -b $JM "$BASE/admin/counter-entry?mode=takeout&placed=$O19&pickup=$(db1 "SELECT pickup_number FROM orders WHERE id = $O19")" -o /tmp/t1_rg_sa191.html
if [ -n "$O19" ] && [ "$(db1 "SELECT total_yen || '/' || status FROM orders WHERE id = $O19")" = "2500/placed" ] \
   && [ "$P19" = "cash/2500/3000/500/captured" ] && [ "$(jobs_of $O19 receipt)" = "1" ] && [ "$(jobs_of $O19 drawer)" = "1" ] \
   && sed 's/,//g' /tmp/t1_rg_sa191.html | grep -q "￥500"; then
  ok "SA-19-01 one placed order, one captured cash payment ¥2,500 (change ¥500 shown), receipt and drawer jobs queued"
else ng "SA-19-01 Pay now cash (order $O19, payment $P19, receipt $(jobs_of ${O19:-0} receipt), drawer $(jobs_of ${O19:-0} drawer))"; fi

echo "== SA-19-02: Pay now with card"
D192=$(new_draft); draft_add $D192 $RA 1
place_draft $D192 "RG PayNow Card $RUN" --data-urlencode "pay=now" --data-urlencode "pay_method=card_external" --data-urlencode "tendered_yen="
O192=$(order_named "RG PayNow Card $RUN")
P192=$(db1 "SELECT method || '/' || amount_yen || '/' || status FROM payments WHERE order_id = $O192")
if [ "$P192" = "card_external/800/captured" ] && [ "$(jobs_of $O192 receipt)" = "1" ] && [ "$(jobs_of $O192 drawer)" = "0" ]; then
  ok "SA-19-02 one captured card_external payment ¥800, receipt queued, no drawer kick"
else ng "SA-19-02 Pay now card (payment $P192, receipt $(jobs_of ${O192:-0} receipt), drawer $(jobs_of ${O192:-0} drawer))"; fi

echo "== SA-19-03: an item sold out in between -> no order and no payment"
D193=$(new_draft); draft_add $D193 $RC 1
spost $JA "/admin/items/$RC/sold-out" "/admin/items" --data-urlencode "sold_out=true" >/dev/null
NPAY0=$(db1 "SELECT count(*) FROM payments")
place_draft $D193 "RG PayNow SoldOut $RUN" --data-urlencode "pay=now" --data-urlencode "pay_method=cash" --data-urlencode "tendered_yen=1000"
spost $JA "/admin/items/$RC/sold-out" "/admin/items" --data-urlencode "sold_out=false" >/dev/null
[ -z "$(order_named "RG PayNow SoldOut $RUN")" ] && [ "$(db1 "SELECT count(*) FROM payments")" = "$NPAY0" ] \
  && ok "SA-19-03 a sold-out item refuses Pay now: no order, no payment row" \
  || ng "SA-19-03 sold out in between (order $(order_named "RG PayNow SoldOut $RUN"))"

echo "== SA-19-03b: short cash refuses the whole placement"
D193B=$(new_draft); draft_add $D193B $RA 1
place_draft $D193B "RG PayNow Short $RUN" --data-urlencode "pay=now" --data-urlencode "pay_method=cash" --data-urlencode "tendered_yen=500"
[ -z "$(order_named "RG PayNow Short $RUN")" ] && [ "$(db1 "SELECT count(*) FROM cart_lines WHERE draft_id = $D193B AND item_id = $RA")" = "1" ] \
  && ok "SA-19-03b tendered ¥500 on ¥800: no order, the slip keeps its line" \
  || ng "SA-19-03b short cash (order $(order_named "RG PayNow Short $RUN"))"

echo "== SA-19-05: Pay at pickup still places the order unpaid"
D195=$(new_draft); draft_add $D195 $RA 1
place_draft $D195 "RG PayLater $RUN" --data-urlencode "pay=pickup" --data-urlencode "pay_method=cash" --data-urlencode "tendered_yen=5000"
O195=$(order_named "RG PayLater $RUN")
[ -n "$O195" ] && [ "$(db1 "SELECT count(*) FROM payments WHERE order_id = $O195")" = "0" ] \
   && [ "$(jobs_of $O195 receipt)" = "0" ] && [ "$(db1 "SELECT payment_method FROM orders WHERE id = $O195")" = "pickup" ] \
  && ok "SA-19-05 Pay at pickup: order placed, no payment, no receipt (tender fields ignored)" \
  || ng "SA-19-05 Pay at pickup (order $O195)"

echo "== SA-1-06: the closing's gross, net and tax per rate equal the Day report"
TODAY_B=$(db1 "SELECT ((now() AT TIME ZONE 'Asia/Tokyo') - COALESCE((SELECT business_day_start FROM shop_profile WHERE branch_id = $SUITE_BID), '00:00'::time)::interval)::date")
spost $JM "/admin/register/closing/check" "/admin/register/closing" \
  --data-urlencode "business_date=$TODAY_B" --data-urlencode "counted_total=0" >/dev/null
CK=$(db1 "SELECT gross_sales_yen || '/' || net_sales_yen FROM register_closings WHERE branch_id = $SUITE_BID AND business_date = '$TODAY_B' AND kind = 'check' ORDER BY id DESC LIMIT 1")
CKTAX=$(db1 "SELECT string_agg((r->>'rate_percent') || ':' || (r->>'base_yen') || ':' || (r->>'tax_yen'), ',' ORDER BY (r->>'rate_percent')::int) FROM register_closings c, jsonb_array_elements(c.tax_rows) r WHERE c.id = (SELECT max(id) FROM register_closings WHERE branch_id = $SUITE_BID AND business_date = '$TODAY_B' AND kind = 'check')")
curl -s -b $JA "$BASE/admin/reports?date=$TODAY_B" -o /tmp/t1_rg_sa16.html
RNET=$(tr -d '\n' < /tmp/t1_rg_sa16.html | sed -E 's/.*>Net sales<\/p>[^<]*<p class="admin-stat-value">([^<]*)<.*/\1/' | tr -cd '0-9-')
RTAX=$(tr -d '\n' < /tmp/t1_rg_sa16.html | sed -E 's/.*aria-label="Tax by rate"(.*)<\/section>.*/\1/' | sed -E 's/<\/tr>/\n/g' \
  | sed -nE 's/.*<td>([0-9]+)%<\/td>[^<]*<td class="num">([^<]*)<\/td>[^<]*<td class="num">([^<]*)<\/td>.*/\1:\2:\3/p' | tr -d '￥,' | paste -sd, -)
if [ -n "$CK" ] && [ "${CK#*/}" = "$RNET" ] && [ -n "$CKTAX" ] && [ "$CKTAX" = "$RTAX" ]; then
  ok "SA-1-06 X-check net ($RNET) and tax rows ($CKTAX) equal the Day report"
else ng "SA-1-06 closing vs Day report (check $CK tax $CKTAX; report net $RNET tax $RTAX)"; fi

echo "== RG-03: day closing — X/Z on a shifted business date"
YDAY=$(date -d 'yesterday' +%F)
set_cutoff "23:59"
# Closings are per-branch: every count/read below is scoped to
# branch 1, the branch this suite's manager operates on. Other
# suites close their own fixture branches, and an unscoped count
# once mistook those closes for this branch being closed.
PRECLOSED=$(db1 "SELECT count(*) FROM register_closings WHERE business_date = '$YDAY' AND kind = 'close' AND branch_id = $SUITE_BID")
if [ "$PRECLOSED" = "0" ]; then
  spost $JM "/admin/register/closing/check" "/admin/register/closing" \
    --data-urlencode "business_date=$YDAY" --data-urlencode "counted_total=0" >/dev/null
  E1=$(db1 "SELECT expected_yen FROM register_closings WHERE business_date = '$YDAY' AND kind = 'check' AND branch_id = $SUITE_BID ORDER BY id DESC LIMIT 1")
  F1=$(db1 "SELECT float_yen FROM register_closings WHERE business_date = '$YDAY' AND kind = 'check' AND branch_id = $SUITE_BID ORDER BY id DESC LIMIT 1")
  if [ -z "$E1" ]; then
    ng "RG-03 shifted business date accepted for an X-check (cutoff shift did not take?)"
  else
    spost $JM "/admin/register/cash/float" "/admin/register/cash" \
      --data-urlencode "amount_yen=$((F1 + 10000))" >/dev/null
    spost $JM "/admin/register/cash/in" "/admin/register/cash" \
      --data-urlencode "amount_yen=500" --data-urlencode "reason=RG close in $RUN" >/dev/null
    spost $JM "/admin/register/cash/out" "/admin/register/cash" \
      --data-urlencode "amount_yen=200" --data-urlencode "reason=RG close out $RUN" >/dev/null
    curl -s -b $JM "$BASE/admin/counter-entry?mode=takeout" -o /dev/null
    ensure_takeout_draft $MID
    D3=$(db1 "SELECT id FROM register_drafts WHERE staff_id = $MID ORDER BY id DESC LIMIT 1")
    spost $JM "/admin/counter-entry/item/$RA/add" "/admin/counter-entry/item/$RA?mode=takeout&draft_id=$D3" \
      --data-urlencode "mode=takeout" --data-urlencode "draft_id=$D3" --data-urlencode "quantity=1" >/dev/null
    spost $JM "/admin/counter-entry/item/$RC/add" "/admin/counter-entry/item/$RC?mode=takeout&draft_id=$D3" \
      --data-urlencode "mode=takeout" --data-urlencode "draft_id=$D3" --data-urlencode "quantity=1" >/dev/null
    spost $JM "/admin/counter-entry/place" "/admin/counter-entry?mode=takeout&draft_id=$D3" \
      --data-urlencode "mode=takeout" --data-urlencode "draft_id=$D3" \
      --data-urlencode "name=RG Close $RUN" --data-urlencode "phone=09012345678" >/dev/null
    OID3=$(db1 "SELECT id FROM orders WHERE kind = 'takeout' AND entered_by_staff_id = $MID ORDER BY id DESC LIMIT 1")
    spost $JM "/admin/orders/$OID3/advance" "/admin/orders" --data-urlencode "to=cooking" >/dev/null
    spost $JM "/admin/orders/$OID3/advance" "/admin/orders" --data-urlencode "to=ready" >/dev/null
    spost $JM "/admin/orders/$OID3/advance" "/admin/orders" \
      --data-urlencode "to=picked_up" --data-urlencode "method=cash" --data-urlencode "tendered_yen=1200" >/dev/null
    PAY3=$(db1 "SELECT id FROM payments WHERE order_id = $OID3 AND method = 'cash' AND status = 'captured' ORDER BY id DESC LIMIT 1")
    ST3=$(db1 "SELECT status FROM orders WHERE id = $OID3")
    AMT3=$(db1 "SELECT amount_yen FROM payments WHERE id = $PAY3")
    if [ "$ST3" = "picked_up" ] && [ "$AMT3" = "1200" ]; then
      ok "RG-03 the controlled sale is picked up against a captured 1200 cash payment"
    else ng "RG-03 controlled sale (status=$ST3 amount=$AMT3)"; fi
    OI3C=$(db1 "SELECT id FROM order_items WHERE order_id = $OID3 AND item_id = $RC ORDER BY id LIMIT 1")
    spost $JM "/admin/orders/$OID3/refund" "/admin/orders" \
      --data-urlencode "payment_id=$PAY3" --data-urlencode "reason=RG close refund $RUN" \
      --data-urlencode "qty_$OI3C=1" >/dev/null
    REF3=$(db1 "SELECT amount_yen || '/' || business_date FROM refunds WHERE payment_id = $PAY3 ORDER BY id DESC LIMIT 1")
    [ "$REF3" = "400/$YDAY" ] \
      && ok "RG-03 the controlled refund is a 400 ledger row on the shifted business date" \
      || ng "RG-03 controlled refund (row=$REF3)"
    spost $JM "/admin/register/closing/check" "/admin/register/closing" \
      --data-urlencode "business_date=$YDAY" --data-urlencode "counted_total=0" >/dev/null
    E2=$(db1 "SELECT expected_yen FROM register_closings WHERE business_date = '$YDAY' AND kind = 'check' AND branch_id = $SUITE_BID ORDER BY id DESC LIMIT 1")
    # Hand-computed delta: float +10000, in +500, out -200,
    # cash sale +1200, cash refund -400 => +11100.
    if [ "$E2" = "$((E1 + 11100))" ]; then
      ok "RG-03 expected cash = float + cash sales + in - out - cash refunds (delta exactly 11100)"
    else ng "RG-03 closing formula (E1=$E1 E2=$E2 want $((E1 + 11100)))"; fi
    spost $JM "/admin/register/closing/close" "/admin/register/closing" \
      --data-urlencode "business_date=$YDAY" --data-urlencode "counted_total=$E2" \
  --data-urlencode "open_bills_checked=1" >/dev/null
    CLOSEROW=$(db1 "SELECT counted_yen || '/' || difference_yen FROM register_closings WHERE business_date = '$YDAY' AND kind = 'close' AND branch_id = $SUITE_BID ORDER BY id DESC LIMIT 1")
    [ "$CLOSEROW" = "$E2/0" ] \
      && ok "RG-03 the Z-close records the counted total with a zero difference" \
      || ng "RG-03 Z-close row ($CLOSEROW vs $E2/0)"
    spost $JM "/admin/register/closing/close" "/admin/register/closing" \
      --data-urlencode "business_date=$YDAY" --data-urlencode "counted_total=$E2" \
  --data-urlencode "open_bills_checked=1" >/dev/null
    spost $JM "/admin/register/cash/in" "/admin/register/cash" \
      --data-urlencode "amount_yen=111" --data-urlencode "reason=RG after close $RUN" >/dev/null
    NCLOSE=$(db1 "SELECT count(*) FROM register_closings WHERE business_date = '$YDAY' AND kind = 'close' AND branch_id = $SUITE_BID")
    NLATE=$(db1 "SELECT count(*) FROM cash_movements WHERE business_date = '$YDAY' AND amount_yen = 111 AND branch_id = $SUITE_BID AND reason = 'RG after close $RUN'")
    if [ "$NCLOSE" = "1" ] && [ "$NLATE" = "0" ]; then
      ok "RG-03 a second close and any movement on the closed date are both refused"
    else ng "RG-03 closed-date refusals (closes=$NCLOSE late=$NLATE)"; fi
  fi
else
  spost $JM "/admin/register/cash/in" "/admin/register/cash" \
    --data-urlencode "amount_yen=111" --data-urlencode "reason=RG preclosed $RUN" >/dev/null
  NLATE=$(db1 "SELECT count(*) FROM cash_movements WHERE business_date = '$YDAY' AND amount_yen = 111 AND branch_id = $SUITE_BID AND reason = 'RG preclosed $RUN'")
  [ "$NLATE" = "0" ] \
    && ok "RG-03 the shifted date was already closed by an earlier run; movements on it are refused" \
    || ng "RG-03 pre-closed date refusal"
fi
set_cutoff "00:00"

echo "== SA-10-01: Hold refuses an empty receipt (DV-10)"
D101=$(new_draft)
L101=$(db1 "SELECT COALESCE(label, '') FROM register_drafts WHERE id = $D101")
CODE=$(spost $JM "/admin/counter-entry/hold" "/admin/counter-entry?mode=takeout&draft_id=$D101" \
  --data-urlencode "draft_id=$D101" --data-urlencode "label=RG Empty $RUN")
NEMPTY=$(db1 "SELECT count(*) FROM register_drafts WHERE label = 'RG Empty $RUN'")
LOC=$(curl -s -b $JM -o /dev/null -w '%{redirect_url}' -X POST "$BASE/admin/counter-entry/hold" \
  --data-urlencode "draft_id=$D101" --data-urlencode "$CTF=$(csrf /tmp/t1_rg_spage.html)")
if [ "$NEMPTY" = "0" ] && [ "$(db1 "SELECT count(*) FROM cart_lines WHERE draft_id = $D101")" = "0" ] \
   && python3 -c "import sys,urllib.parse;sys.exit(0 if 'Nothing to hold' in urllib.parse.unquote_plus(sys.argv[1]) else 1)" "$LOC"; then
  ok "SA-10-01 Hold on an empty receipt is refused with the reason; no held receipt is stored"
else ng "SA-10-01 empty hold (held rows $NEMPTY, code $CODE, redirect $LOC)"; fi

echo "== SA-PD-04: a held receipt can be deleted after a confirm (PD-11)"
D104=$(new_draft); draft_add $D104 $RA 1
spost $JM "/admin/counter-entry/hold" "/admin/counter-entry?mode=takeout&draft_id=$D104" \
  --data-urlencode "draft_id=$D104" --data-urlencode "label=RG Del $RUN" >/dev/null
curl -s -b $JM "$BASE/admin/counter-entry/drafts" | tr -d '\n' > /tmp/t1_rg_pd04.html
grep -o "action=\"/admin/counter-entry/drafts/$D104/delete\".\{0,400\}" /tmp/t1_rg_pd04.html | grep -q 'data-confirm="'; CONF=$?
spost $JM "/admin/counter-entry/drafts/$D104/delete" "/admin/counter-entry/drafts" >/dev/null
if [ "$CONF" = "0" ] && [ "$(db1 "SELECT count(*) FROM register_drafts WHERE id = $D104")" = "0" ] \
   && [ "$(db1 "SELECT count(*) FROM cart_lines WHERE draft_id = $D104")" = "0" ] \
   && [ "$(db1 "SELECT count(*) FROM staff_audit_logs WHERE action = 'counter_entry.draft_delete' AND target_id = $D104")" = "1" ]; then
  ok "SA-PD-04 the held receipt's Delete carries a confirm; the draft and its lines are gone and audited"
else ng "SA-PD-04 held receipt delete (confirm $CONF)"; fi

echo "== SA-PD-06: the Z-close uses the shared confirm pattern; no inline confirm anywhere"
curl -s -b $JM "$BASE/admin/register/closing" | tr -d '\n' > /tmp/t1_rg_pd06.html
LINT=$(python3 "$(dirname "$0")/lint_templates.py" 2>&1 | grep -c "G5")
if grep -q 'data-confirm="' /tmp/t1_rg_pd06.html && ! grep -qi 'onclick="[^"]*confirm(' /tmp/t1_rg_pd06.html && [ "$LINT" = "0" ]; then
  ok "SA-PD-06 the Z button uses data-confirm; lint G5 finds no inline confirm"
else ng "SA-PD-06 confirm pattern (G5 findings $LINT)"; fi

echo "== SA-PD-10: item and category reports carry the bill-discount row (PD-31)"
TD=$(TZ=Asia/Tokyo date +%F)
yen() { echo "$1" | sed 's/[^0-9−-]//g; s/−/-/'; }
curl -s -b $JA "$BASE/admin/reports/items?from=$TD&to=$TD" | tr -d '\n' > /tmp/t1_rg_pd10i.html
curl -s -b $JA "$BASE/admin/reports/categories?from=$TD&to=$TD" | tr -d '\n' > /tmp/t1_rg_pd10c.html
curl -s -b $JA "$BASE/admin/reports/range?from=$TD&to=$TD" | tr -d '\n' > /tmp/t1_rg_pd10r.html
foot() { grep -o '<tfoot>.*</tfoot>' "$1"; }
INET=$(yen "$(foot /tmp/t1_rg_pd10i.html | grep -o '<tr><th>Total</th>.\{0,400\}' | grep -o '<th class="num">[^<]*</th></tr>' | head -1)")
IBD=$(yen "$(foot /tmp/t1_rg_pd10i.html | grep -o 'data-report-bill-discounts>.\{0,200\}' | grep -o 'class="num">[^<]*' | head -1)")
IAFT=$(yen "$(foot /tmp/t1_rg_pd10i.html | grep -o 'data-report-net-after>.\{0,200\}' | grep -o 'class="num">[^<]*' | head -1)")
CAFT=$(yen "$(foot /tmp/t1_rg_pd10c.html | grep -o 'data-report-net-after>.\{0,200\}' | grep -o 'class="num">[^<]*' | head -1)")
RNET=$(yen "$(foot /tmp/t1_rg_pd10r.html | grep -o '<th class="num">[^<]*</th></tr>' | tail -1)")
SHARES=$(db1 "SELECT COALESCE(SUM(s.discount_yen),0) FROM order_discount_shares s JOIN orders o ON o.id = s.order_id WHERE o.branch_id = $SUITE_BID AND (o.created_at AT TIME ZONE 'Asia/Tokyo')::date = '$TD' AND o.status NOT IN ('cancelled','voided')")
# Range Net deducts returns only (voids leave gross instead,
# DV-22), and returns are itemised: the identity is exact.
if [ -n "$INET" ] && [ "$IBD" = "-$SHARES" -o \( "$SHARES" = "0" -a "$IBD" = "0" \) ] && [ "$IAFT" = "$((INET - SHARES))" ] \
   && [ "$CAFT" = "$IAFT" ] && [ "$IAFT" = "$RNET" ]; then
  ok "SA-PD-10 items and categories show bill discounts (¥$SHARES); Σ item net − bill discounts = range Net ¥$RNET"
else ng "SA-PD-10 tie-out (item net $INET, bill disc $IBD vs shares $SHARES, after $IAFT / cat $CAFT, range net $RNET)"; fi

echo "== SF-14/SF-15: a paid takeout order is returned and voided from the board (WORKBOOK_SAFETY_FIXES)"
D14=$(new_draft); draft_add $D14 $RA 2
place_draft $D14 "RG SF14 $RUN" --data-urlencode "pay=now" --data-urlencode "pay_method=cash" --data-urlencode "tendered_yen=2000"
O14=$(order_named "RG SF14 $RUN")
PN14=$(db1 "SELECT pickup_number FROM orders WHERE id = $O14")
PAY14=$(db1 "SELECT id FROM payments WHERE order_id = $O14 AND status = 'captured'")
OI14=$(db1 "SELECT id FROM order_items WHERE order_id = $O14 ORDER BY id LIMIT 1")
curl -s -b $JM "$BASE/admin/orders?q=$PN14" -o /tmp/t1_rg_sf14m.html
curl -s -b $JB "$BASE/admin/orders?q=$PN14" -o /tmp/t1_rg_sf14c.html
if grep -q "action=\"/admin/orders/$O14/refund\"" /tmp/t1_rg_sf14m.html && grep -q "action=\"/admin/orders/$O14/void\"" /tmp/t1_rg_sf14m.html \
   && grep -q "name=\"payment_id\" value=\"$PAY14\"" /tmp/t1_rg_sf14m.html && grep -q "name=\"qty_$OI14\"" /tmp/t1_rg_sf14m.html; then
  ok "SF-14 the board card of a paid takeout order offers Return items and Void order to register_admin"
else ng "SF-14 board correction controls for order $O14"; fi
grep -q "/admin/orders/$O14/refund\|/admin/orders/$O14/void" /tmp/t1_rg_sf14c.html \
  && ng "SF-15 a cashier's board card offers no return or void" \
  || ok "SF-15 a cashier's board card offers no return or void"
spost $JM "/admin/orders/$O14/refund" "/admin/orders?q=$PN14" --data-urlencode "payment_id=$PAY14" \
  --data-urlencode "qty_$OI14=1" --data-urlencode "reason=SF14 return $RUN" >/dev/null
spost $JM "/admin/orders/$O14/void" "/admin/orders?q=$PN14" --data-urlencode "reason=SF14 void $RUN" >/dev/null
R14=$(db "SELECT kind || ':' || amount_yen FROM refunds WHERE order_id = $O14 ORDER BY id" | paste -sd, -)
SLIPS14=$(db1 "SELECT count(*) FROM print_jobs WHERE order_id = $O14 AND kind = 'refund'")
if [ "$R14" = "return:800,void:800" ] && [ "$SLIPS14" = "2" ] && [ "$(db1 "SELECT status FROM orders WHERE id = $O14")" = "voided" ]; then
  ok "SF-14 board return of one ¥800 unit, then the void refunds the other ¥800; two refund slips, order voided"
else ng "SF-14 board return/void (refunds $R14, slips $SLIPS14, status $(db1 "SELECT status FROM orders WHERE id = $O14"))"; fi

result
