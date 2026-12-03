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
TODAY=$(TZ=Asia/Tokyo date +%F)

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
  curl -s -b "$jar" -c "$jar" -o /tmp/t1_br_cresp.html -w '%{http_code}' -X POST "$BASE$url" "$@" --data-urlencode "$CTF=$C"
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
[ "$CODE" = "303" ] && [ -n "$BID" ] && ok "BR-01 branch created ($BID)" || ng "BR-01 branch created (code $CODE id $BID)"
[ "$(db1 "SELECT count(*) FROM staff_audit_logs WHERE action = 'branch.create' AND target_id = $BID")" = "1" ] \
  && ok "BR-01 create audited" || ng "BR-01 create audited"
curl -s -b $JA $BASE/admin/branches/$BID/edit -o /tmp/t1_br_edit.html
grep -q "BR Annex $RUN" /tmp/t1_br_edit.html && ok "BR-01 edit page loads" || ng "BR-01 edit page loads"
spost $JA "/admin/branches/$BID" "/admin/branches/$BID/edit" \
  --data-urlencode "name=BR Annex2 $RUN" --data-urlencode "name_en=BR Annex $RUN" \
  --data-urlencode "address=1-1 Annex" --data-urlencode "phone=03-0000-0000" \
  --data-urlencode "display_order=5" >/dev/null
[ "$(db1 "SELECT name FROM branches WHERE id = $BID")" = "BR Annex2 $RUN" ] \
  && ok "BR-01 branch renamed" || ng "BR-01 branch renamed"
CODE=$(spost $JA "/admin/branches" "/admin/branches/new" --data-urlencode "name=" --data-urlencode "display_order=")
[ "$CODE" = "200" ] && [ "$(db1 "SELECT count(*) FROM branches WHERE name = ''")" = "0" ] \
  && ok "BR-01 blank name refused" || ng "BR-01 blank name refused (code $CODE)"

echo "== BR-02: the branches pages need the settings permission"
spost $JA "/admin/staff" "/admin/staff/new" \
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
[ "$(db1 "SELECT branch_id FROM menu_items WHERE id = $MITEM")" = "1" ] \
  && ok "BR-04 main item stays on branch 1" || ng "BR-04 main item stays on branch 1"
curl -s -b $JA "$BASE/admin/items?category=$ACAT" -o /tmp/t1_br_items_annex.html
grep -q "BR Annex Item $RUN" /tmp/t1_br_items_annex.html && ! grep -q "BR Main Item $RUN" /tmp/t1_br_items_annex.html \
  && ok "BR-04 annex item list shows only annex items" || ng "BR-04 annex item list shows only annex items"
switch_branch $JA 1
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
curl -s -b $JA "$BASE/admin/counter-entry" -o /tmp/t1_br_ce_annex.html
grep -q "BR-ANNEX-T1-$RUN" /tmp/t1_br_ce_annex.html \
  && ok "BR-06 annex register picker shows the annex table" || ng "BR-06 annex register picker shows the annex table"
switch_branch $JA 1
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
curl -s -b $JA "$BASE/admin/reports/items?date=$TODAY" -o /tmp/t1_br_rep_main.html
! grep -q "BR Annex Item $RUN" /tmp/t1_br_rep_main.html \
  && ok "BR-07 main item-sales report hides annex sales" || ng "BR-07 main item-sales report hides annex sales"
switch_branch $JA $BID
curl -s -b $JA "$BASE/admin/reports/items?date=$TODAY" -o /tmp/t1_br_rep_annex.html
grep -q "BR Annex Item $RUN" /tmp/t1_br_rep_annex.html \
  && ok "BR-07 annex item-sales report shows annex sales" || ng "BR-07 annex item-sales report shows annex sales"
curl -s -b $JA "$BASE/admin/orders" -o /tmp/t1_br_board_annex.html
grep -q "BR-ANNEX-T1-$RUN" /tmp/t1_br_board_annex.html \
  && ok "BR-07 annex orders board shows the annex order" || ng "BR-07 annex orders board shows the annex order"

echo "== BR-10: cross-branch billing detail 404s; annex billing works in context"
switch_branch $JA 1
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

echo "== BR-08: register isolation"
# The register pages gate on register_admin, which the
# bootstrap admin predates (the register suite's own
# workaround): grant a manager and work as them.
spost $JA "/admin/staff" "/admin/staff/new" \
  --data-urlencode "display_name=BR RegMgr $RUN" \
  --data-urlencode "email=br-regmgr-$RUN@example.com" \
  --data-urlencode "$PWF=br-regmgr-pass-123" \
  --data-urlencode "perm_register_admin=1" >/dev/null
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
switch_branch $JM 1
curl -s -b $JM $BASE/admin/register/cash -o /tmp/t1_br_cash_main.html
! grep -q "BR-ANNEX-IN-$RUN" /tmp/t1_br_cash_main.html \
  && ok "BR-08 main cash page hides the annex movement" || ng "BR-08 main cash page hides the annex movement"
switch_branch $JM $BID
# Expected drawer: float 5000 + cash sales 800 + cash-in 1000.
spost $JM "/admin/register/closing/close" "/admin/register/closing" \
  --data-urlencode "business_date=$TODAY" --data-urlencode "counted_total=6800" \
  --data-urlencode "note=BR close $RUN" >/dev/null
[ "$(db1 "SELECT count(*) FROM register_closings WHERE branch_id = $BID AND business_date = '$TODAY' AND kind = 'close'")" = "1" ] \
  && ok "BR-08 annex Z-close recorded for the annex" || ng "BR-08 annex Z-close recorded for the annex"
[ "$(db1 "SELECT count(*) FROM register_closings WHERE branch_id = 1 AND business_date = '$TODAY' AND kind = 'close'")" = "0" ] \
  && ok "BR-08 main's date stays open" || ng "BR-08 main's date stays open"

echo "== BR-03: the switcher"
curl -s -b $JA $BASE/admin -o /tmp/t1_br_dash.html
grep -q 'name="branch_id"' /tmp/t1_br_dash.html && grep -q "BR Annex2 $RUN" /tmp/t1_br_dash.html \
  && ok "BR-03 switcher renders with both branches" || ng "BR-03 switcher renders with both branches"
switch_branch $JA 999999
curl -s -b $JA "$BASE/admin/counter-entry" -o /tmp/t1_br_ce_invalid.html
grep -q "BR-ANNEX-T1-$RUN" /tmp/t1_br_ce_invalid.html \
  && ok "BR-03 an invalid switch target is ignored (context stands)" || ng "BR-03 an invalid switch target is ignored (context stands)"
switch_branch $JA 1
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
grep -q "value=\"$BID\" selected" /tmp/t1_br_dash_home.html \
  && ok "BR-09 switcher shows the home branch selected" || ng "BR-09 switcher shows the home branch selected"

echo "== BR-11: post-migration integrity"
NULLS=$(db1 "SELECT (SELECT count(*) FROM orders WHERE branch_id IS NULL) + (SELECT count(*) FROM table_sessions WHERE branch_id IS NULL) + (SELECT count(*) FROM payments WHERE branch_id IS NULL) + (SELECT count(*) FROM dining_tables WHERE branch_id IS NULL) + (SELECT count(*) FROM menu_items WHERE branch_id IS NULL) + (SELECT count(*) FROM menu_categories WHERE branch_id IS NULL) + (SELECT count(*) FROM register_closings WHERE branch_id IS NULL) + (SELECT count(*) FROM cash_movements WHERE branch_id IS NULL) + (SELECT count(*) FROM refunds WHERE branch_id IS NULL) + (SELECT count(*) FROM print_jobs WHERE branch_id IS NULL) + (SELECT count(*) FROM register_drafts WHERE branch_id IS NULL)")
[ "$NULLS" = "0" ] && ok "BR-11 no scoped row lacks a branch" || ng "BR-11 no scoped row lacks a branch (nulls $NULLS)"
[ "$(db1 "SELECT name FROM branches WHERE id = 1")" = "Main" ] \
  && ok "BR-11 branch 1 is Main" || ng "BR-11 branch 1 is Main"

echo "== cleanup: deactivate the suite branch"
switch_branch $JA 1
spost $JA "/admin/branches/$BID/active" "/admin/branches/$BID/edit" --data-urlencode "active=0" >/dev/null
[ "$(db1 "SELECT is_active FROM branches WHERE id = $BID")" = "f" ] \
  && ok "cleanup: suite branch deactivated" || ng "cleanup: suite branch deactivated"

result
