#!/bin/bash
# Branches (platform programme W1, migrations 31-33):
# branch CRUD + audit, the settings gate, the sidebar
# switcher, menu/table/order/report/register isolation
# between two branches, home-branch sign-in context,
# cross-branch billing refusal, and post-migration
# integrity. Checks BR-01..BR-11 from
# docs/workbooks/WORKBOOK_BRANCHES.md (BR-12 is the
# full battery at its baselines).
#
# The suite leaves its branch deactivated and all of
# its rows in place (labelled with the run stamp), so
# re-runs and the other suites see a one-branch shop.
BASE=http://127.0.0.1:3200
. "$(dirname "$0")/lib.sh"

RUN=$(date +%Y%m%d-%H%M%S)
JA=/tmp/t1_br_admin.txt
JN=/tmp/t1_br_noperm.txt
JH=/tmp/t1_br_home.txt
JM=/tmp/t1_br_regmgr.txt
JC=/tmp/t1_br_customer.txt

spost() { # jar url referrer-page [data args...]
  local jar=$1 url=$2 ref=$3; shift 3
  curl -s -b "$jar" "$BASE$ref" -o /tmp/t1_br_spage.html
  local C=$(csrf /tmp/t1_br_spage.html)
  local T=$(grep -o 'name="form_ticket" value="[^"]*"' /tmp/t1_br_spage.html | head -1 | sed 's/.*value="//;s/"$//')
  local ARGS=("$@")
  [ -n "$T" ] && ARGS+=(--data-urlencode "form_ticket=$T")
  curl -s -b "$jar" -c "$jar" -o /tmp/t1_br_sresp.html -w '%{http_code}' -X POST "$BASE$url" "${ARGS[@]}" --data-urlencode "$CTF=$C"
}
cpost() { # jar url referrer-page [data args...]
  local jar=$1 url=$2 ref=$3; shift 3
  curl -s -b "$jar" "$BASE$ref" -o /tmp/t1_br_cpage.html
  local C=$(csrf /tmp/t1_br_cpage.html)
  curl -s -b "$jar" -c "$jar" -o /tmp/t1_br_cresp.html -w '%{http_code}' -X POST "$BASE$url" "$@" --data-urlencode "$CTF=$C" $(order_confirm "$url" /tmp/t1_br_cpage.html)
}
switch_branch() { # jar branch_id
  spost "$1" "/admin/branch" "/admin" --data-urlencode "branch_id=$2" >/dev/null
}

echo "== BR-01: branch CRUD + audit"
admin_login $JA
curl -s -b $JA $BASE/admin/branches -o /tmp/t1_br_list.html
grep -q 'Main' /tmp/t1_br_list.html && ok "BR-01 branch list shows Main" || ng "BR-01 branch list shows Main"
CODE=$(spost $JA "/admin/branches" "/admin/branches/new" \
  --data-urlencode "name=BR Annex $RUN" --data-urlencode "name_en=BR Annex $RUN" \
  --data-urlencode "address=1-1 Annex" --data-urlencode "phone=03-0000-0000" \
  --data-urlencode "display_order=5")
BID=$(db1 "SELECT id FROM branches WHERE name = 'BR Annex $RUN'")
TODAY=$(biz_today $BID)
# Takeout ships switched off (first-release scope): the annex fixture
# branch, a throwaway like the suite branch, switches it on for SA-5.
db "UPDATE shop_profile SET takeout_enabled = true WHERE branch_id = $BID" >/dev/null
[ "$CODE" = "303" ] && [ -n "$BID" ] && ok "BR-01 branch created ($BID)" || ng "BR-01 branch created (code $CODE id $BID)"
[ "$(db1 "SELECT count(*) FROM staff_audit_logs WHERE action = 'branch.create' AND target_id = $BID")" = "1" ] \
  && ok "BR-01 create audited" || ng "BR-01 create audited"
curl -s -b $JA $BASE/admin/branches/$BID/edit -o /tmp/t1_br_edit.html
grep -q "BR Annex $RUN" /tmp/t1_br_edit.html && ok "BR-01 edit page loads" || ng "BR-01 edit page loads"
spost $JA "/admin/branches/$BID" "/admin/branches/$BID/edit" \
  --data-urlencode "name=BR Annex2 $RUN" --data-urlencode "name_en=BR Annex2 $RUN" \
  --data-urlencode "address=1-1 Annex" --data-urlencode "phone=03-0000-0000" \
  --data-urlencode "display_order=5" >/dev/null
[ "$(db1 "SELECT name FROM branches WHERE id = $BID")" = "BR Annex2 $RUN" ] \
  && ok "BR-01 branch renamed" || ng "BR-01 branch renamed"
CODE=$(spost $JA "/admin/branches" "/admin/branches/new" --data-urlencode "name=" --data-urlencode "display_order=")
[ "$CODE" = "200" ] && [ "$(db1 "SELECT count(*) FROM branches WHERE name = ''")" = "0" ] \
  && ok "BR-01 blank name refused" || ng "BR-01 blank name refused (code $CODE)"

echo "== BR-02: the branches pages need the settings permission"
spost $JA "/admin/staff" "/admin/staff/new" --data-urlencode "home_branch_id=$SUITE_BID" \
  --data-urlencode "display_name=BR NoPerm $RUN" \
  --data-urlencode "email=br-noperm-$RUN@example.com" \
  --data-urlencode "$PWF=br-noperm-pass-123" >/dev/null
staff_login $JN "br-noperm-$RUN@example.com" "br-noperm-pass-123"
CODE=$(curl -s -b $JN -o /tmp/t1_br_gate.html -w '%{http_code}' $BASE/admin/branches)
[ "$CODE" = "403" ] && ok "BR-02 branches list forbidden without settings" || ng "BR-02 branches list forbidden without settings (code $CODE)"

echo "== BR-04: menu isolation (fixtures in both branches)"
MCAT=$(create_category $JA "BR Main Cat $RUN" "BR Main Cat $RUN")
MITEM=$(create_item $JA "$MCAT" "BR Main Item $RUN" "BR Main Item $RUN" 900 10 kitchen)
switch_branch $JA $BID
ACAT=$(create_category $JA "BR Annex Cat $RUN" "BR Annex Cat $RUN")
AITEM=$(create_item $JA "$ACAT" "BR Annex Item $RUN" "BR Annex Item $RUN" 800 10 kitchen)
[ "$(db1 "SELECT branch_id FROM menu_items WHERE id = $AITEM")" = "$BID" ] \
  && ok "BR-04 annex item stamped with the annex branch" || ng "BR-04 annex item stamped with the annex branch"
[ "$(db1 "SELECT branch_id FROM menu_items WHERE id = $MITEM")" = "$SUITE_BID" ] \
  && ok "BR-04 main item stays on branch 1" || ng "BR-04 main item stays on branch 1"
curl -s -b $JA "$BASE/admin/items?category=$ACAT" -o /tmp/t1_br_items_annex.html
grep -q "BR Annex Item $RUN" /tmp/t1_br_items_annex.html && ! grep -q "BR Main Item $RUN" /tmp/t1_br_items_annex.html \
  && ok "BR-04 annex item list shows only annex items" || ng "BR-04 annex item list shows only annex items"
suite_branch_use $JA
curl -s -b $JA "$BASE/admin/items?category=$MCAT" -o /tmp/t1_br_items_main.html
grep -q "BR Main Item $RUN" /tmp/t1_br_items_main.html && ! grep -q "BR Annex Item $RUN" /tmp/t1_br_items_main.html \
  && ok "BR-04 main item list shows only main items" || ng "BR-04 main item list shows only main items"

echo "== BR-05: cross-branch item edit reads as absent"
CODE=$(curl -s -b $JA -o /dev/null -w '%{http_code}' $BASE/admin/items/$AITEM/edit)
[ "$CODE" = "404" ] && ok "BR-05 annex item edit 404s from main" || ng "BR-05 annex item edit 404s from main (code $CODE)"
[ "$(db1 "SELECT name FROM menu_items WHERE id = $AITEM")" = "BR Annex Item $RUN" ] \
  && ok "BR-05 annex item untouched" || ng "BR-05 annex item untouched"

echo "== BR-06: table + QR isolation"
switch_branch $JA $BID
ATOKEN=$(create_table $JA "BR-ANNEX-T1-$RUN")
# SA-12-01 (DV-12): labels sort naturally — 2 before 10.
create_table $JA "BR-NS-10-$RUN" >/dev/null
create_table $JA "BR-NS-2-$RUN" >/dev/null
curl -s -b $JA $BASE/admin/tables | tr -d '\n' > /tmp/t1_br_ns.html
P2=$(grep -bo "BR-NS-2-$RUN" /tmp/t1_br_ns.html | head -1 | cut -d: -f1)
P10=$(grep -bo "BR-NS-10-$RUN" /tmp/t1_br_ns.html | head -1 | cut -d: -f1)
[ -n "$P2" ] && [ -n "$P10" ] && [ "$P2" -lt "$P10" ] \
  && ok "SA-12-01 the tables list sorts BR-NS-2 before BR-NS-10 (natural order)" \
  || ng "SA-12-01 natural sort (2 at $P2, 10 at $P10)"
curl -s -b $JA "$BASE/admin/counter-entry" -o /tmp/t1_br_ce_annex.html
grep -q "BR-ANNEX-T1-$RUN" /tmp/t1_br_ce_annex.html \
  && ok "BR-06 annex register picker shows the annex table" || ng "BR-06 annex register picker shows the annex table"
suite_branch_use $JA
curl -s -b $JA "$BASE/admin/counter-entry" -o /tmp/t1_br_ce_main.html
! grep -q "BR-ANNEX-T1-$RUN" /tmp/t1_br_ce_main.html \
  && ok "BR-06 main register picker hides the annex table" || ng "BR-06 main register picker hides the annex table"
curl -s -c $JC -o /dev/null $BASE/t/$ATOKEN
curl -s -b $JC $BASE/menu -o /tmp/t1_br_menu.html
grep -q "BR Annex Item $RUN" /tmp/t1_br_menu.html && ! grep -q "BR Main Item $RUN" /tmp/t1_br_menu.html \
  && ok "BR-06 annex table's customer menu is the annex menu" || ng "BR-06 annex table's customer menu is the annex menu"

echo "== BR-07: order + report isolation"
cpost $JC "/item/$AITEM/add" "/item/$AITEM" --data-urlencode "quantity=1" >/dev/null
cpost $JC /order /cart >/dev/null
ATABLE=$(db1 "SELECT id FROM dining_tables WHERE label = 'BR-ANNEX-T1-$RUN'")
ASID=$(db1 "SELECT id FROM table_sessions WHERE table_id = $ATABLE ORDER BY id DESC LIMIT 1")
AOID=$(db1 "SELECT id FROM orders WHERE table_session_id = $ASID ORDER BY id DESC LIMIT 1")
[ "$(db1 "SELECT branch_id FROM orders WHERE id = $AOID")" = "$BID" ] \
  && ok "BR-07 annex order stamped with the annex branch" || ng "BR-07 annex order stamped with the annex branch"
switch_branch $JA $BID
curl -s -b $JA "$BASE/admin/orders" -o /tmp/t1_br_board_annex.html
grep -q "BR-ANNEX-T1-$RUN" /tmp/t1_br_board_annex.html \
  && ok "BR-07 annex orders board shows the annex order" || ng "BR-07 annex orders board shows the annex order"

echo "== BR-10: cross-branch billing detail 404s; annex billing works in context"
suite_branch_use $JA
CODE=$(curl -s -b $JA -o /dev/null -w '%{http_code}' $BASE/admin/billing/$ASID)
[ "$CODE" = "404" ] && ok "BR-10 annex session billing 404s from main" || ng "BR-10 annex session billing 404s from main (code $CODE)"
switch_branch $JA $BID
spost $JA "/admin/billing/$ASID/start" "/admin/billing/$ASID" >/dev/null
spost $JA "/admin/billing/$ASID/pay" "/admin/billing/$ASID" \
  --data-urlencode "method=cash" --data-urlencode "tendered_yen=800" >/dev/null
[ "$(db1 "SELECT branch_id FROM payments WHERE table_session_id = $ASID ORDER BY id DESC LIMIT 1")" = "$BID" ] \
  && ok "BR-10 annex payment stamped with the annex branch" || ng "BR-10 annex payment stamped with the annex branch"
[ "$(db1 "SELECT status FROM table_sessions WHERE id = $ASID")" = "closed" ] \
  && ok "BR-10 annex session paid and closed in context" || ng "BR-10 annex session paid and closed in context"
# BR-07 report isolation, read once the annex bill is settled
# (MONEY-5: a bill counts on its settlement date, so an open
# bill is in no day's report yet).
curl -s -b $JA "$BASE/admin/reports/items?date=$TODAY" -o /tmp/t1_br_rep_annex.html
grep -q "BR Annex Item $RUN" /tmp/t1_br_rep_annex.html \
  && ok "BR-07 annex item-sales report shows annex sales" || ng "BR-07 annex item-sales report shows annex sales"
suite_branch_use $JA
curl -s -b $JA "$BASE/admin/reports/items?date=$TODAY" -o /tmp/t1_br_rep_main.html
! grep -q "BR Annex Item $RUN" /tmp/t1_br_rep_main.html \
  && ok "BR-07 main item-sales report hides annex sales" || ng "BR-07 main item-sales report hides annex sales"
switch_branch $JA $BID

echo "== BR-08: register isolation"
# The register pages gate on register_admin, which the
# bootstrap admin predates (the register suite's own
# workaround): work as an Administrator (register_admin in
# its bundle) with the annex assigned, since only Owner,
# Super Administrator and assigned Administrators may switch
# branches (DV-4).
spost $JA "/admin/staff" "/admin/staff/new" --data-urlencode "home_branch_id=$SUITE_BID" \
  --data-urlencode "display_name=BR RegMgr $RUN" \
  --data-urlencode "email=br-regmgr-$RUN@example.com" \
  --data-urlencode "$PWF=br-regmgr-pass-123" \
  --data-urlencode "role=administrator" --data-urlencode "extra_branch_$BID=1" >/dev/null
staff_login $JM "br-regmgr-$RUN@example.com" "br-regmgr-pass-123"
switch_branch $JM $BID
spost $JM "/admin/register/cash/float" "/admin/register/cash" --data-urlencode "amount_yen=5000" >/dev/null
spost $JM "/admin/register/cash/in" "/admin/register/cash" \
  --data-urlencode "amount_yen=1000" --data-urlencode "reason=BR-ANNEX-IN-$RUN" >/dev/null
[ "$(db1 "SELECT count(*) FROM cash_movements WHERE branch_id = $BID AND kind = 'in' AND reason = 'BR-ANNEX-IN-$RUN'")" = "1" ] \
  && ok "BR-08 annex cash-in stamped with the annex branch" || ng "BR-08 annex cash-in stamped with the annex branch"
curl -s -b $JM $BASE/admin/register/cash -o /tmp/t1_br_cash_annex.html
grep -q "BR-ANNEX-IN-$RUN" /tmp/t1_br_cash_annex.html \
  && ok "BR-08 annex cash page shows its movement" || ng "BR-08 annex cash page shows its movement"
suite_branch_use $JM
curl -s -b $JM $BASE/admin/register/cash -o /tmp/t1_br_cash_main.html
! grep -q "BR-ANNEX-IN-$RUN" /tmp/t1_br_cash_main.html \
  && ok "BR-08 main cash page hides the annex movement" || ng "BR-08 main cash page hides the annex movement"
switch_branch $JM $BID

echo "== SA-6-01/02: an open bill needs the confirmation at Z-close (DV-6)"
# A second guest at the annex table orders and has not paid:
# an open bill. The unpaid order moves no cash, so the
# expected drawer below is unchanged.
JC6=/tmp/t1_br_jar6.txt; rm -f $JC6
qr_reissue $ATOKEN
curl -s -c $JC6 -o /dev/null $BASE/t/$ATOKEN
cpost $JC6 "/item/$AITEM/add" "/item/$AITEM" --data-urlencode "quantity=1" >/dev/null
cpost $JC6 /order /cart >/dev/null
OSID=$(db1 "SELECT id FROM table_sessions WHERE table_id = $ATABLE AND status IN ('open', 'bill_requested') ORDER BY id DESC LIMIT 1")
NLIVE=$(db1 "SELECT count(*) FROM orders WHERE table_session_id = ${OSID:-0} AND status NOT IN ('cancelled', 'voided')")
# Expected drawer: float 5000 + cash sales 800 + cash-in 1000.
# Posted by hand to read the refusal's redirect (the notice
# rides on the redirect's query string).
curl -s -b $JM $BASE/admin/register/closing -o /tmp/t1_br_closing_pre.html
LOC=$(curl -s -b $JM -c $JM -o /dev/null -w '%{redirect_url}' -X POST $BASE/admin/register/closing/close \
  --data-urlencode "business_date=$TODAY" --data-urlencode "counted_total=6800" \
  --data-urlencode "note=BR close $RUN" --data-urlencode "$CTF=$(csrf /tmp/t1_br_closing_pre.html)")
NCLOSE=$(db1 "SELECT count(*) FROM register_closings WHERE branch_id = $BID AND business_date = '$TODAY' AND kind = 'close'")
curl -s -b $JM "${LOC:-$BASE/admin/register/closing}" | tr -d '\n' > /tmp/t1_br_closing_open.html
if [ -n "$OSID" ] && [ "$NLIVE" -ge 1 ] && [ "$NCLOSE" = "0" ] \
   && grep -q "The day was not closed" /tmp/t1_br_closing_open.html \
   && grep -qE "data-open-bill=\"$OSID\"> *<td[^>]*><a href=\"/admin/billing/$OSID\">BR-ANNEX-T1-$RUN</a></td> *<td[^>]*>[^<]*</td> *<td class=\"num\"[^>]*>￥800</td> *<td class=\"num\"[^>]*>￥800</td>" /tmp/t1_br_closing_open.html \
   && grep -q 'name="open_bills_checked"' /tmp/t1_br_closing_open.html; then
  ok "SA-6-01 Z-close refused while a bill is open and unconfirmed; the page lists the table with its balance and offers the box"
else ng "SA-6-01 unconfirmed close (session $OSID live orders $NLIVE closes $NCLOSE)"; fi
spost $JM "/admin/register/closing/close" "/admin/register/closing" \
  --data-urlencode "business_date=$TODAY" --data-urlencode "counted_total=6800" \
  --data-urlencode "note=BR close $RUN" --data-urlencode "open_bills_checked=1" >/dev/null
[ "$(db1 "SELECT count(*) FROM register_closings WHERE branch_id = $BID AND business_date = '$TODAY' AND kind = 'close'")" = "1" ] \
  && ok "BR-08 annex Z-close recorded for the annex" || ng "BR-08 annex Z-close recorded for the annex"
OPENREC=$(db1 "SELECT open_sessions FROM register_closings WHERE branch_id = $BID AND business_date = '$TODAY' AND kind = 'close'")
[ "${OPENREC:-0}" -ge 1 ] && [ "$(db1 "SELECT status FROM table_sessions WHERE id = ${OSID:-0}")" != "closed" ] \
  && ok "SA-6-02 with the box ticked the close succeeds; open_sessions $OPENREC recorded; the bill stays open" \
  || ng "SA-6-02 confirmed close (open_sessions $OPENREC)"
[ "$(db1 "SELECT count(*) FROM register_closings WHERE branch_id = $SUITE_BID AND business_date = '$TODAY' AND kind = 'close'")" = "0" ] \
  && ok "BR-08 main's date stays open" || ng "BR-08 main's date stays open"

echo "== BR-03: the switcher"
curl -s -b $JA $BASE/admin -o /tmp/t1_br_dash.html
grep -q 'name="branch_id"' /tmp/t1_br_dash.html && grep -q "BR Annex2 $RUN" /tmp/t1_br_dash.html \
  && ok "BR-03 switcher renders with both branches" || ng "BR-03 switcher renders with both branches"
switch_branch $JA 999999
curl -s -b $JA "$BASE/admin/counter-entry" -o /tmp/t1_br_ce_invalid.html
grep -q "BR-ANNEX-T1-$RUN" /tmp/t1_br_ce_invalid.html \
  && ok "BR-03 an invalid switch target is ignored (context stands)" || ng "BR-03 an invalid switch target is ignored (context stands)"
suite_branch_use $JA
curl -s -b $JA "$BASE/admin/counter-entry" -o /tmp/t1_br_ce_back.html
! grep -q "BR-ANNEX-T1-$RUN" /tmp/t1_br_ce_back.html \
  && ok "BR-03 switching back to main restores main context" || ng "BR-03 switching back to main restores main context"

echo "== BR-09: home branch is the fresh sign-in context"
spost $JA "/admin/staff" "/admin/staff/new" \
  --data-urlencode "display_name=BR Home $RUN" \
  --data-urlencode "email=br-home-$RUN@example.com" \
  --data-urlencode "$PWF=br-home-pass-123" \
  --data-urlencode "perm_order_update=on" \
  --data-urlencode "home_branch_id=$BID" >/dev/null
[ "$(db1 "SELECT home_branch_id FROM staff WHERE email = 'br-home-$RUN@example.com'")" = "$BID" ] \
  && ok "BR-09 home branch stored on the account" || ng "BR-09 home branch stored on the account"
staff_login $JH "br-home-$RUN@example.com" "br-home-pass-123"
curl -s -b $JH "$BASE/admin/counter-entry" -o /tmp/t1_br_ce_home.html
grep -q "BR-ANNEX-T1-$RUN" /tmp/t1_br_ce_home.html \
  && ok "BR-09 fresh sign-in starts in the home branch" || ng "BR-09 fresh sign-in starts in the home branch"
curl -s -b $JH $BASE/admin -o /tmp/t1_br_dash_home.html
# DV-4: a Custom account works in its home branch only, so it
# is offered no switcher at all.
! grep -q 'name="branch_id"' /tmp/t1_br_dash_home.html \
  && ok "BR-09 a home-only account is offered no switcher (DV-4)" || ng "BR-09 home-only account shows a switcher"

echo "== SA-5: takeout per branch (DV-5)"
JT=/tmp/t1_br_takeout_annex.txt; JT2=/tmp/t1_br_takeout_main.txt; JT3=/tmp/t1_br_takeout_off.txt
rm -f $JT $JT2 $JT3
TPHONE="0907${RUN: -6}1"
branch_edit() { # code -> http code of the branch edit save
  spost $JA "/admin/branches/$BID" "/admin/branches/$BID/edit" \
    --data-urlencode "name=BR Annex2 $RUN" --data-urlencode "name_en=BR Annex2 $RUN" \
    --data-urlencode "address=1-1 Annex" --data-urlencode "phone=03-0000-0000" \
    --data-urlencode "display_order=5" --data-urlencode "public_code=$1"
}
code_of() { db1 "SELECT public_code FROM branches WHERE id = $1"; }
[ "$(code_of $BID)" = "b$BID" ] && ok "SA-5-07 a blank code on create becomes b<id> (b$BID)" \
  || ng "SA-5-07 created code ($(code_of $BID))"
branch_edit "Bad Code!" >/dev/null
BAD=$(code_of $BID); BADMSG=$(grep -c 'field-error' /tmp/t1_br_sresp.html)
branch_edit "b1" >/dev/null
DUP=$(code_of $BID); DUPMSG=$(grep -c 'field-error' /tmp/t1_br_sresp.html)
[ "$BAD" = "b$BID" ] && [ "$DUP" = "b$BID" ] && [ "$BADMSG" -ge 1 ] && [ "$DUPMSG" -ge 1 ] \
  && ok "SA-5-07 a bad code and another branch's code are refused with a field error" \
  || ng "SA-5-07 refusals (bad -> $BAD [$BADMSG], dup -> $DUP [$DUPMSG])"
TCODE="br-${RUN//[^0-9]/}"
branch_edit "BR-${RUN//[^0-9]/}" >/dev/null
[ "$(code_of $BID)" = "$TCODE" ] && ok "SA-5-07 a valid code saves, lowercased ($TCODE)" \
  || ng "SA-5-07 valid code ($(code_of $BID), want $TCODE)"
CODE=$(curl -s -c $JT -b $JT -o /dev/null -w '%{http_code}' $BASE/takeout/b/$TCODE)
curl -s -b $JT -c $JT $BASE/takeout -o /tmp/t1_br_to_annex.html
[ "$CODE" = "303" ] && grep -q "BR Annex Item $RUN" /tmp/t1_br_to_annex.html \
   && ! grep -q "BR Main Item $RUN" /tmp/t1_br_to_annex.html && grep -q 'class="takeout-branch"' /tmp/t1_br_to_annex.html \
  && ok "SA-5-01 /takeout/b/<code> shows the annex menu only, naming the branch" \
  || ng "SA-5-01 annex takeout menu (entry $CODE)"
cpost $JT "/takeout/item/$AITEM/add" "/takeout/item/$AITEM" --data-urlencode "quantity=1" >/dev/null
cpost $JT /takeout/checkout /takeout/cart --data-urlencode "name=BR TO $RUN" --data-urlencode "phone=$TPHONE" >/dev/null
TOID=$(db1 "SELECT id FROM orders WHERE kind = 'takeout' AND customer_name = 'BR TO $RUN' ORDER BY id DESC LIMIT 1")
TPN=$(db1 "SELECT pickup_number FROM orders WHERE id = ${TOID:-0}")
[ "$(db1 "SELECT branch_id FROM orders WHERE id = ${TOID:-0}")" = "$BID" ] && [ "$TPN" = "T-001" ] \
  && ok "SA-5-02 the order belongs to the annex, pickup T-001 from the annex's own sequence" \
  || ng "SA-5-02 annex takeout order (id $TOID branch $(db1 "SELECT branch_id FROM orders WHERE id = ${TOID:-0}") pickup $TPN)"
curl -s -c $JT2 -b $JT2 $BASE/takeout -o /tmp/t1_br_to_main.html
# (Suites never write to branch 1, the default branch: "main" here
# is the suite branch. Branch 1 ships with takeout switched off, so a
# fresh session's /takeout is branch 1's not-available page, naming
# neither fixture branch.)
grep -q 'テイクアウトは現在ご利用いただけません' /tmp/t1_br_to_main.html && ! grep -q "BR Main Item $RUN" /tmp/t1_br_to_main.html \
   && ! grep -q "BR Annex Item $RUN" /tmp/t1_br_to_main.html \
   && ! grep -q 'class="takeout-branch"' /tmp/t1_br_to_main.html \
  && ok "SA-5-03 /takeout in a fresh session is still the default branch (its takeout is off: the not-available page)" \
  || ng "SA-5-03 default takeout page"
# SA-5-04 looks up from the suite branch's takeout ("main").
curl -s -c $JT2 -b $JT2 -o /dev/null $BASE/takeout/b/$SUITE_CODE
cpost $JT2 /takeout/status /takeout/status --data-urlencode "pickup=$TPN" --data-urlencode "phone=$TPHONE" >/dev/null
MISS=$(grep -c '該当するご注文が見つかりませんでした' /tmp/t1_br_cresp.html)
cpost $JT /takeout/status /takeout/status --data-urlencode "pickup=$TPN" --data-urlencode "phone=$TPHONE" >/dev/null
HIT=$(grep -c '該当するご注文が見つかりませんでした' /tmp/t1_br_cresp.html)
[ "$MISS" -ge 1 ] && [ "$HIT" = "0" ] \
  && ok "SA-5-04 the annex pickup number is not found from the main takeout page, found from the annex's" \
  || ng "SA-5-04 status lookup scope (main miss $MISS, annex miss $HIT)"
# SA-5-08: switching takeout branch empties the other branch's cart.
cpost $JT "/takeout/item/$AITEM/add" "/takeout/item/$AITEM" --data-urlencode "quantity=1" >/dev/null
curl -s -c $JT -b $JT -o /dev/null $BASE/takeout/b/$SUITE_CODE
curl -s -b $JT -c $JT $BASE/takeout/cart -o /tmp/t1_br_to_cart.html
ACODE=$(curl -s -b $JT -o /dev/null -w '%{http_code}' $BASE/takeout/item/$AITEM)
cpost $JT "/takeout/item/$MITEM/add" "/takeout/item/$MITEM" --data-urlencode "quantity=1" >/dev/null
curl -s -b $JT -c $JT $BASE/takeout/cart -o /tmp/t1_br_to_cart2.html
! grep -q "cart-line-name\">BR Annex Item $RUN" /tmp/t1_br_to_cart.html && [ "$ACODE" = "404" ] && grep -q "cart-line-name\">BR Main Item $RUN" /tmp/t1_br_to_cart2.html \
  && ok "SA-5-08 opening another branch's code empties the old cart; the new cart takes only that branch's items" \
  || ng "SA-5-08 cart switch (annex item page $ACODE)"
# SA-5-09: an annex order cannot be reordered into the main cart.
cpost $JT "/takeout/reorder/$TOID" /takeout/status --data-urlencode "phone=$TPHONE" >/dev/null
curl -s -b $JT -c $JT $BASE/takeout/cart -o /tmp/t1_br_to_cart3.html
! grep -q "BR Annex Item $RUN" /tmp/t1_br_to_cart3.html \
  && ok "SA-5-09 reorder of an annex order from the main takeout adds nothing" \
  || ng "SA-5-09 reorder crossed branches"
# SA-5-06: table labels are unique per branch.
suite_branch_use $JA
spost $JA "/admin/tables" "/admin/tables" --data-urlencode "label=BR-SAME-$RUN" >/dev/null
switch_branch $JA $BID
spost $JA "/admin/tables" "/admin/tables" --data-urlencode "label=BR-SAME-$RUN" >/dev/null
spost $JA "/admin/tables" "/admin/tables" --data-urlencode "label=BR-SAME-$RUN" >/dev/null
suite_branch_use $JA
SAME=$(db1 "SELECT string_agg(branch_id::text, ',' ORDER BY branch_id) FROM dining_tables WHERE label = 'BR-SAME-$RUN'")
[ "$SAME" = "$SUITE_BID,$BID" ] \
  && ok "SA-5-06 the same table label in two branches; a duplicate inside one branch refused" \
  || ng "SA-5-06 table labels per branch ($SAME)"

echo "== BR-11: post-migration integrity"
NULLS=$(db1 "SELECT (SELECT count(*) FROM orders WHERE branch_id IS NULL) + (SELECT count(*) FROM table_sessions WHERE branch_id IS NULL) + (SELECT count(*) FROM payments WHERE branch_id IS NULL) + (SELECT count(*) FROM dining_tables WHERE branch_id IS NULL) + (SELECT count(*) FROM menu_items WHERE branch_id IS NULL) + (SELECT count(*) FROM menu_categories WHERE branch_id IS NULL) + (SELECT count(*) FROM register_closings WHERE branch_id IS NULL) + (SELECT count(*) FROM cash_movements WHERE branch_id IS NULL) + (SELECT count(*) FROM refunds WHERE branch_id IS NULL) + (SELECT count(*) FROM print_jobs WHERE branch_id IS NULL) + (SELECT count(*) FROM register_drafts WHERE branch_id IS NULL)")
[ "$NULLS" = "0" ] && ok "BR-11 no scoped row lacks a branch" || ng "BR-11 no scoped row lacks a branch (nulls $NULLS)"
[ "$(db1 "SELECT name FROM branches WHERE id = 1")" = "Main" ] \
  && ok "BR-11 branch 1 is Main" || ng "BR-11 branch 1 is Main"

echo "== cleanup: deactivate the suite branch"
suite_branch_use $JA
echo "== SF-21/SF-22: every branch has printer settings, and a new one can print (WORKBOOK_SAFETY_FIXES)"
[ "$(db1 "SELECT count(*) FROM branches b WHERE NOT EXISTS (SELECT 1 FROM printer_settings p WHERE p.branch_id = b.id)")" = "0" ] \
  && ok "SF-22 every branch has a printer settings row (migration 0065 backfill)" \
  || ng "SF-22 branches without printer settings: $(db1 "SELECT string_agg(b.id::text, ',') FROM branches b WHERE NOT EXISTS (SELECT 1 FROM printer_settings p WHERE p.branch_id = b.id)")"
spost $JA "/admin/branches" "/admin/branches/new" \
  --data-urlencode "name=BR SF21 $RUN" --data-urlencode "name_en=BR SF21 $RUN" \
  --data-urlencode "address=1-1 SF" --data-urlencode "phone=03-0000-0000" --data-urlencode "display_order=8" >/dev/null
SFB=$(db1 "SELECT id FROM branches WHERE name = 'BR SF21 $RUN'")
SFROW=$(db1 "SELECT count(*) || '/' || COALESCE(max(kitchen_channel), '-') FROM printer_settings WHERE branch_id = ${SFB:-0}")
switch_branch $JA $SFB
SFCAT=$(create_category $JA "BR SF21 Cat $RUN" "BR SF21 Cat $RUN")
SFITEM=$(create_item $JA "$SFCAT" "BR SF21 Item $RUN" "BR SF21 Item EN $RUN" 500 10 kitchen)
SFTOK=$(create_table $JA "BR-SF21-T1-$RUN")
spost $JA "/admin/printers" "/admin/printers" \
  --data-urlencode "kitchen_channel=tcp" --data-urlencode "kitchen_host=127.0.0.1" --data-urlencode "kitchen_port=9100" \
  --data-urlencode "kitchen_mac=" --data-urlencode "kitchen_format=escpos" \
  --data-urlencode "counter_channel=tcp" --data-urlencode "counter_host=127.0.0.1" --data-urlencode "counter_port=9100" \
  --data-urlencode "counter_mac=" --data-urlencode "counter_format=escpos" \
  --data-urlencode "cloudprnt_username=" --data-urlencode "cloudprnt_credential=" >/dev/null
SFSAVED=$(db1 "SELECT kitchen_channel || '|' || kitchen_host || '|' || kitchen_port FROM printer_settings WHERE branch_id = ${SFB:-0}")
JSF=/tmp/t1_br_sf21c.txt
curl -s -c $JSF -o /dev/null $BASE/t/$SFTOK
cpost $JSF "/item/$SFITEM/add" "/item/$SFITEM" --data-urlencode "quantity=1" >/dev/null
cpost $JSF /order /cart >/dev/null
SFOID=$(db1 "SELECT o.id FROM orders o WHERE o.branch_id = ${SFB:-0} ORDER BY o.id DESC LIMIT 1")
[ -n "$SFB" ] && [ "$SFROW" = "1/-" ] \
  && ok "SF-21 a branch created through the form is born with an empty printer settings row" \
  || ng "SF-21 new branch row (branch $SFB, row $SFROW)"
[ "$SFSAVED" = "tcp|127.0.0.1|9100" ] && [ -n "$SFOID" ] \
   && [ "$(db1 "SELECT count(*) FROM print_jobs WHERE order_id = $SFOID AND kind = 'kitchen'")" = "1" ] \
  && ok "SF-21 its Printers form saves on first use, and its first order queues a kitchen ticket" \
  || ng "SF-21 new branch printers (saved '$SFSAVED', order $SFOID, kitchen jobs $(db1 "SELECT count(*) FROM print_jobs WHERE order_id = ${SFOID:-0} AND kind = 'kitchen'"))"
suite_branch_use $JA
spost $JA "/admin/branches/$SFB/active" "/admin/branches/$SFB/edit" --data-urlencode "active=0" >/dev/null

spost $JA "/admin/branches/$BID/active" "/admin/branches/$BID/edit" --data-urlencode "active=0" >/dev/null
[ "$(db1 "SELECT is_active FROM branches WHERE id = $BID")" = "f" ] \
  && ok "cleanup: suite branch deactivated" || ng "cleanup: suite branch deactivated"
# SA-5-05: the deactivated branch's code is not available.
NCART0=$(db1 "SELECT count(*) FROM takeout_carts WHERE branch_id = $BID")
CODE=$(curl -s -c $JT3 -b $JT3 -o /tmp/t1_br_to_off.html -w '%{http_code}' $BASE/takeout/b/$TCODE)
NCART=$(( $(db1 "SELECT count(*) FROM takeout_carts WHERE branch_id = $BID") - NCART0 ))
[ "$CODE" = "404" ] && [ "$NCART" = "0" ] \
  && ok "SA-5-05 an inactive branch's code shows not-available (404), no cart" \
  || ng "SA-5-05 inactive code (http $CODE, new carts $NCART)"

result
