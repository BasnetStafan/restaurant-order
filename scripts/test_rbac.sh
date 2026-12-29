#!/bin/bash
# Named roles & RBAC verification (workbook:
# docs/workbooks/WORKBOOK_ROLES.md, checks RB-01..RB-29).
#
# Creates one fixture account per role through the real
# staff form (role picker included), then proves the
# page matrix role by role, the POST refusals with
# database no-write proofs, Branch Manager branch
# pinning, the last-settings guard, the self-service
# password change and the admin session view.
#
# Throttle discipline: the suite logs many accounts in
# but fails exactly ONE login on purpose (the old
# password in RB-23). Fixture accounts use dated RUN
# names and are left deactivated at the end, never
# deleted. Restart the app before re-running back to
# back if earlier suites burned the login budget.
BASE=http://127.0.0.1:3200
. "$(dirname "$0")/lib.sh"

RUN=$(date +%Y%m%d-%H%M%S)
JA=/tmp/t1_rb_admin.txt
JS=/tmp/t1_rb_super.txt; JO=/tmp/t1_rb_owner.txt; JMG=/tmp/t1_rb_mgr.txt
JAD=/tmp/t1_rb_adm.txt; JC=/tmp/t1_rb_cash.txt; JK=/tmp/t1_rb_kit.txt
JV=/tmp/t1_rb_serv.txt; JU=/tmp/t1_rb_cust.txt
FIXPW=$(printf "RbSuite%s" "Pass-2026x")
FIXPW2=$(printf "RbSuite%s" "Pass-2027y")
ADMIN_ID=$(db1 "SELECT id FROM staff WHERE email = '$ADMIN_EMAIL' ORDER BY id DESC LIMIT 1")

E_SUPER="rb-super-$RUN@example.com"; E_OWNER="rb-owner-$RUN@example.com"
E_MGR="rb-mgr-$RUN@example.com";     E_ADM="rb-adm-$RUN@example.com"
E_CASH="rb-cash-$RUN@example.com";   E_KIT="rb-kit-$RUN@example.com"
E_SERV="rb-serv-$RUN@example.com";   E_CUST="rb-cust-$RUN@example.com"
E_GUARD="rb-guard-$RUN@example.com"

code() { curl -s -o /dev/null -w '%{http_code}' "$@"; }

spost() { # jar url referrer-page [data args...]
  local jar=$1 url=$2 ref=$3; shift 3
  curl -s -b "$jar" "$BASE$ref" -o /tmp/t1_rb_spage.html
  local C=$(csrf /tmp/t1_rb_spage.html)
  local T=$(grep -o 'name="form_ticket" value="[^"]*"' /tmp/t1_rb_spage.html | head -1 | sed 's/.*value="//;s/"$//')
  local ARGS=("$@")
  [ -n "$T" ] && ARGS+=(--data-urlencode "form_ticket=$T")
  curl -s -b "$jar" -c "$jar" -o /tmp/t1_rb_sresp.html -w '%{http_code}' -X POST "$BASE$url" "${ARGS[@]}" --data-urlencode "$CTF=$C"
}
cpost() { # jar url referrer-page [data args...] (CSRF only, no ticket)
  local jar=$1 url=$2 ref=$3; shift 3
  curl -s -b "$jar" "$BASE$ref" -o /tmp/t1_rb_cpage.html
  local C=$(csrf /tmp/t1_rb_cpage.html)
  curl -s -b "$jar" -c "$jar" -o /tmp/t1_rb_cresp.html -w '%{http_code}' -X POST "$BASE$url" "$@" --data-urlencode "$CTF=$C" $(order_confirm "$url" /tmp/t1_rb_cpage.html)
}
switch_branch() { # jar branch_id
  spost "$1" "/admin/branch" "/admin" --data-urlencode "branch_id=$2" >/dev/null
}
# Creates one account through the real form. Args: name email pw role home_branch
acct_create() {
  curl -s -b $JA $BASE/admin/staff/new -o /tmp/t1_rb_form.html
  local C=$(csrf /tmp/t1_rb_form.html)
  local ARGS=(--data-urlencode "display_name=$1" --data-urlencode "email=$2" --data-urlencode "$PWF=$3")
  [ -n "$4" ] && ARGS+=(--data-urlencode "role=$4")
  # Home defaults to the suite branch ("main" here; never branch 1).
  ARGS+=(--data-urlencode "home_branch_id=${5:-$SUITE_BID}")
  curl -s -b $JA -c $JA -o /tmp/t1_rb_resp.html -w '%{http_code}' -X POST $BASE/admin/staff \
    "${ARGS[@]}" --data-urlencode "$CTF=$C"
}
# Edits one account through the real form as the admin,
# keeping it active with a blank password. Args: id name email [extra data...]
acct_edit() {
  local id=$1 name=$2 email=$3; shift 3
  curl -s -b $JA $BASE/admin/staff/$id/edit -o /tmp/t1_rb_form.html
  local C=$(csrf /tmp/t1_rb_form.html)
  local T=$(grep -o 'name="form_ticket" value="[^"]*"' /tmp/t1_rb_form.html | head -1 | sed 's/.*value="//;s/"$//')
  fixture_home "$id" "$@"
  curl -s -b $JA -c $JA -o /tmp/t1_rb_resp.html -w '%{http_code}' -X POST $BASE/admin/staff/$id \
    --data-urlencode "display_name=$name" --data-urlencode "email=$email" \
    --data-urlencode "$PWF=" --data-urlencode "is_active=1" "${FIXHOME[@]}" "$@" \
    --data-urlencode "form_ticket=$T" --data-urlencode "$CTF=$C"
}
# Deactivates one account through the real form. Args: id name email
acct_deactivate() {
  curl -s -b $JA $BASE/admin/staff/$1/edit -o /tmp/t1_rb_form.html
  local C=$(csrf /tmp/t1_rb_form.html)
  local T=$(grep -o 'name="form_ticket" value="[^"]*"' /tmp/t1_rb_form.html | head -1 | sed 's/.*value="//;s/"$//')
  fixture_home "$1"
  curl -s -b $JA -c $JA -o /dev/null -X POST $BASE/admin/staff/$1 "${FIXHOME[@]}" \
    --data-urlencode "display_name=$2" --data-urlencode "email=$3" \
    --data-urlencode "$PWF=" --data-urlencode "form_ticket=$T" --data-urlencode "$CTF=$C"
}
staff_id() { db1 "SELECT id FROM staff WHERE email = '$1' ORDER BY id DESC LIMIT 1"; }
perms_of() { db1 "SELECT permissions::text FROM staff WHERE id = $1"; }

echo "== setup: annex branch + one account per role"
admin_login $JA
CODE=$(spost $JA "/admin/branches" "/admin/branches/new" \
  --data-urlencode "name=RB Annex $RUN" --data-urlencode "name_en=RB Annex $RUN" \
  --data-urlencode "address=1-1 Annex" --data-urlencode "phone=03-0000-0000" \
  --data-urlencode "display_order=5")
BID2=$(db1 "SELECT id FROM branches WHERE name = 'RB Annex $RUN'")
[ -n "$BID2" ] && ok "setup annex branch created ($BID2)" || ng "setup annex branch created (code $CODE)"

acct_create "RB Super $RUN"   "$E_SUPER" "$FIXPW" super_admin ""    >/dev/null
acct_create "RB Owner $RUN"   "$E_OWNER" "$FIXPW" owner ""          >/dev/null
acct_create "RB Manager $RUN" "$E_MGR"   "$FIXPW" branch_manager "$BID2" >/dev/null
acct_create "RB Admin $RUN"   "$E_ADM"   "$FIXPW" administrator ""  >/dev/null
acct_create "RB Cashier $RUN" "$E_CASH"  "$FIXPW" cashier ""        >/dev/null
acct_create "RB Kitchen $RUN" "$E_KIT"   "$FIXPW" kitchen ""        >/dev/null
acct_create "RB Service $RUN" "$E_SERV"  "$FIXPW" service ""        >/dev/null
# The Custom fixture: no role, a single hand-ticked grant.
spost $JA "/admin/staff" "/admin/staff/new" --data-urlencode "home_branch_id=$SUITE_BID" \
  --data-urlencode "display_name=RB Custom $RUN" --data-urlencode "email=$E_CUST" \
  --data-urlencode "$PWF=$FIXPW" --data-urlencode "perm_menu=1" >/dev/null
ID_SUPER=$(staff_id "$E_SUPER"); ID_OWNER=$(staff_id "$E_OWNER")
ID_MGR=$(staff_id "$E_MGR");     ID_ADM=$(staff_id "$E_ADM")
ID_CASH=$(staff_id "$E_CASH");   ID_KIT=$(staff_id "$E_KIT")
ID_SERV=$(staff_id "$E_SERV");   ID_CUST=$(staff_id "$E_CUST")
if [ -n "$ID_SUPER" ] && [ -n "$ID_OWNER" ] && [ -n "$ID_MGR" ] && [ -n "$ID_ADM" ] \
   && [ -n "$ID_CASH" ] && [ -n "$ID_KIT" ] && [ -n "$ID_SERV" ] && [ -n "$ID_CUST" ]; then
  ok "setup all eight role fixtures registered"
else ng "setup all eight role fixtures registered"; fi

staff_login $JS "$E_SUPER" "$FIXPW"; staff_login $JO "$E_OWNER" "$FIXPW"
staff_login $JMG "$E_MGR" "$FIXPW";  staff_login $JAD "$E_ADM" "$FIXPW"
staff_login $JC "$E_CASH" "$FIXPW";  staff_login $JK "$E_KIT" "$FIXPW"
staff_login $JV "$E_SERV" "$FIXPW";  staff_login $JU "$E_CUST" "$FIXPW"

echo "== RB-01..RB-08: the page matrix, role by role"
PAGES=(/admin/orders /admin/billing /admin/counter-entry /admin/tables /admin/register/cash /admin/reports /admin/categories /admin/content/shop /admin/staff /admin/printers /admin/branches)
matrix() { # jar rb spec(11 x A|D)
  local jar=$1 rb=$2 spec=$3 i want got
  for i in $(seq 0 10); do
    want=403; [ "${spec:$i:1}" = "A" ] && want=200
    got=$(code -b "$jar" "$BASE${PAGES[$i]}")
    [ "$got" = "$want" ] && ok "$rb ${PAGES[$i]} -> $want" || ng "$rb ${PAGES[$i]} -> $want (got $got)"
  done
}
matrix $JS  RB-01 AAAAAAAAAAA
matrix $JO  RB-02 AAAAAAAAAAA
matrix $JMG RB-03 AAAAAAAADDD
matrix $JAD RB-04 AAAAAAAADDD
matrix $JC  RB-05 DAADDDDDDDD
matrix $JK  RB-06 ADDDDDDDDDD
matrix $JV  RB-07 ADDDDDDDDDD
matrix $JU  RB-08 DDDDDDADDDD

echo "== RB-09/RB-10: login-only pages, the settings trio"
# Phase 6 (SEC-4, decision D5): Home stays open to every role;
# the audit log and its export need `reports`.
for jar in $JS $JO $JMG $JAD $JC $JK $JV $JU; do
  [ "$(code -b $jar $BASE/admin)" = "200" ] \
    && ok "RB-09 Home open to every role" || ng "RB-09 Home open to every role ($jar)"
done
for jar in $JS $JO $JMG $JAD; do
  [ "$(code -b $jar $BASE/admin/audit)" = "200" ] && [ "$(code -b $jar $BASE/admin/audit/export)" = "200" ] \
    && ok "GL-02 audit log and export open with reports" || ng "GL-02 audit with reports ($jar)"
done
for jar in $JC $JK $JV $JU; do
  if [ "$(code -b $jar $BASE/admin/audit)" = "403" ] && [ "$(code -b $jar $BASE/admin/audit/export)" = "403" ] \
     && ! curl -s -b $jar $BASE/admin | grep -q 'href="/admin/audit"'; then
    ok "GL-01 audit log and export refused without reports; no Home tile or link"
  else ng "GL-01 audit without reports ($jar)"; fi
done
# RB-10 is the staff/printers/branches tail of RB-03/RB-04 above.

echo "== UW1-57: a test print needs settings"
TBEFORE=$(db1 "SELECT count(*) FROM print_jobs WHERE kind = 'test'")
C_ADM=$(spost $JAD "/admin/printers/test" "/admin" --data-urlencode "station=kitchen")
C_CASH=$(spost $JC "/admin/printers/test" "/admin" --data-urlencode "station=counter")
C_KIT=$(spost $JK "/admin/printers/test" "/admin" --data-urlencode "station=kitchen")
C_STATE=$(code -b $JC "$BASE/admin/printers/test/1")
TAFTER=$(db1 "SELECT count(*) FROM print_jobs WHERE kind = 'test'")
if [ "$C_ADM$C_CASH$C_KIT$C_STATE" = "403403403403" ] && [ "$TBEFORE" = "$TAFTER" ]; then
  ok "UW1-57 Administrator, Cashier and Kitchen (no settings) get 403 on the test post and state route; no test job queued"
else ng "UW1-57 test print gate (adm $C_ADM cash $C_CASH kit $C_KIT state $C_STATE; jobs $TBEFORE -> $TAFTER)"; fi

echo "== RB-13: nav visibility follows the gates"
curl -s -b $JK $BASE/admin/orders -o /tmp/t1_rb_nav.html
if grep -q 'href="/admin/orders"' /tmp/t1_rb_nav.html && ! grep -q 'href="/admin/billing"' /tmp/t1_rb_nav.html \
   && ! grep -q 'href="/admin/staff"' /tmp/t1_rb_nav.html && ! grep -q 'href="/admin/register/cash"' /tmp/t1_rb_nav.html; then
  ok "RB-13 kitchen nav shows Orders only of the gated sections"
else ng "RB-13 kitchen nav shows Orders only of the gated sections"; fi
curl -s -b $JC $BASE/admin/billing -o /tmp/t1_rb_nav.html
if grep -q 'href="/admin/billing"' /tmp/t1_rb_nav.html && grep -q 'href="/admin/counter-entry"' /tmp/t1_rb_nav.html \
   && ! grep -q 'href="/admin/staff"' /tmp/t1_rb_nav.html && ! grep -q 'href="/admin/reports"' /tmp/t1_rb_nav.html; then
  ok "RB-13 cashier nav shows Billing + Counter Entry, hides Staff + Reports"
else ng "RB-13 cashier nav shows Billing + Counter Entry, hides Staff + Reports"; fi

echo "== RB-12: Branch Manager pinned to the home branch"
spost $JA "/admin/tables" "/admin/tables" --data-urlencode "label=RB-B1-$RUN" >/dev/null
switch_branch $JA $BID2
spost $JA "/admin/tables" "/admin/tables" --data-urlencode "label=RB-B2-$RUN" >/dev/null
suite_branch_use $JA
curl -s -b $JMG $BASE/admin/tables -o /tmp/t1_rb_mgr_tables.html
if grep -q "RB-B2-$RUN" /tmp/t1_rb_mgr_tables.html && ! grep -q "RB-B1-$RUN" /tmp/t1_rb_mgr_tables.html; then
  ok "RB-12 manager's tables are the home branch's"
else ng "RB-12 manager's tables are the home branch's"; fi
RB12CODE=$(spost $JMG "/admin/branch" "/admin" --data-urlencode "branch_id=$SUITE_BID")
curl -s -b $JMG $BASE/admin/tables -o /tmp/t1_rb_mgr_tables.html
if grep -q "RB-B2-$RUN" /tmp/t1_rb_mgr_tables.html && ! grep -q "RB-B1-$RUN" /tmp/t1_rb_mgr_tables.html; then
  [ "$RB12CODE" = "403" ] && ok "RB-12 a switch attempt away from home is refused (403) and changes nothing" \
    || ng "RB-12 switch away from home answered $RB12CODE, want 403"
else ng "RB-12 a switch attempt away from home is ignored"; fi
curl -s -b $JMG $BASE/admin -o /tmp/t1_rb_mgr_dash.html
grep -q 'name="branch_id"' /tmp/t1_rb_mgr_dash.html \
  && ng "RB-12 manager is offered no branch switcher" || ok "RB-12 manager is offered no branch switcher"

echo "== SA-4: branch reach by role (DV-4)"
spost $JA "/admin/branches" "/admin/branches/new" \
  --data-urlencode "name=RB Annex C $RUN" --data-urlencode "name_en=RB Annex C $RUN" \
  --data-urlencode "display_order=6" >/dev/null
BID3=$(db1 "SELECT id FROM branches WHERE name = 'RB Annex C $RUN'")
table_branch() { db1 "SELECT branch_id FROM dining_tables WHERE label = '$1'"; }
[ "$(db1 "SELECT role FROM staff WHERE id = 1")" = "super_admin" ] \
  && ok "SA-4-08 the install account (id 1) is Super Administrator" \
  || ng "SA-4-08 install account role ($(db1 "SELECT coalesce(role,'custom') FROM staff WHERE id = 1"))"
# SA-4-01 / SA-4-07: a Cashier (home = main) cannot switch away.
NREF0=$(db1 "SELECT count(*) FROM staff_audit_logs WHERE staff_id = $ID_CASH AND action = 'branch.switch_refused' AND target_id = $BID2")
CODE=$(spost $JC "/admin/branch" "/admin" --data-urlencode "branch_id=$BID2")
# The draft is born on the first add (BUG-1), in the working branch.
# A fixture item of the suite branch (a fresh branch has no menu).
RBCAT=$(create_category $JA "RB Draft Cat $RUN" "RB Draft Cat $RUN")
RBI=$(create_item $JA "$RBCAT" "RB Draft Item $RUN" "RB Draft Item $RUN" 500 10 kitchen)
spost $JC "/admin/counter-entry/item/$RBI/add" "/admin/counter-entry/item/$RBI?mode=takeout" \
  --data-urlencode "mode=takeout" --data-urlencode "quantity=1" >/dev/null
CDB=$(db1 "SELECT branch_id FROM register_drafts WHERE staff_id = $ID_CASH ORDER BY id DESC LIMIT 1")
NREF1=$(db1 "SELECT count(*) FROM staff_audit_logs WHERE staff_id = $ID_CASH AND action = 'branch.switch_refused' AND target_id = $BID2")
[ "$CODE" = "403" ] && [ "$CDB" = "$SUITE_BID" ] \
  && ok "SA-4-01 cashier switch to the annex answers 403; working branch stays main" \
  || ng "SA-4-01 cashier switch (code $CODE, draft branch $CDB)"
[ "$NREF1" = "$((NREF0 + 1))" ] \
  && ok "SA-4-07 the refused switch is audited (branch.switch_refused)" \
  || ng "SA-4-07 refused-switch audit ($NREF0 -> $NREF1)"
curl -s -b $JC $BASE/admin -o /tmp/t1_rb_cash_dash.html
! grep -q 'name="branch_id"' /tmp/t1_rb_cash_dash.html \
  && ok "SA-4-04 the cashier is offered no branch switcher (3+ active branches)" \
  || ng "SA-4-04 cashier switcher rendered"
# SA-4-02 / SA-4-06: an Administrator with the annex assigned.
acct_edit $ID_ADM "RB Admin $RUN" "$E_ADM" --data-urlencode "role=administrator" \
  --data-urlencode "home_branch_id=$SUITE_BID" --data-urlencode "extra_branch_$BID2=1" \
  --data-urlencode "extra_branch_$BID3=1" >/dev/null
acct_edit $ID_ADM "RB Admin $RUN" "$E_ADM" --data-urlencode "role=administrator" \
  --data-urlencode "home_branch_id=$SUITE_BID" --data-urlencode "extra_branch_$BID2=1" >/dev/null
ASSIGNED=$(db1 "SELECT string_agg(branch_id::text, ',' ORDER BY branch_id) FROM staff_branches WHERE staff_id = $ID_ADM")
NAUD=$(db1 "SELECT count(*) FROM staff_audit_logs WHERE target_id = $ID_ADM AND action = 'staff.update' AND detail LIKE '%branches updated%'")
[ "$ASSIGNED" = "$BID2" ] && [ "$NAUD" -ge 2 ] \
  && ok "SA-4-06 assignments replaced wholesale on edit ($ASSIGNED) and audited ($NAUD rows)" \
  || ng "SA-4-06 assignments ($ASSIGNED, audit rows $NAUD)"
curl -s -b $JAD $BASE/admin -o /tmp/t1_rb_adm_dash.html
SW=$(grep -o "<option value=\"[0-9]*\"" /tmp/t1_rb_adm_dash.html | grep -c -E "\"($BID2|$SUITE_BID|$BID3)\"")
CODE_B=$(spost $JAD "/admin/branch" "/admin" --data-urlencode "branch_id=$BID2")
spost $JAD "/admin/tables" "/admin/tables" --data-urlencode "label=RB-ADM-B-$RUN" >/dev/null
CODE_C=$(spost $JAD "/admin/branch" "/admin" --data-urlencode "branch_id=$BID3")
spost $JAD "/admin/tables" "/admin/tables" --data-urlencode "label=RB-ADM-C-$RUN" >/dev/null
[ "$CODE_C" = "403" ] && [ "$(table_branch "RB-ADM-B-$RUN")" = "$BID2" ] \
   && [ "$(table_branch "RB-ADM-C-$RUN")" = "$BID2" ] && [ "$SW" = "2" ] \
  && ok "SA-4-02 administrator: switch to the assigned annex works, to branch C answers 403 (switcher lists 2 of 3)" \
  || ng "SA-4-02 administrator (annex code $CODE_B, C code $CODE_C, tables $(table_branch "RB-ADM-B-$RUN")/$(table_branch "RB-ADM-C-$RUN"), switcher $SW)"
# GL-03/GL-04 (phase 6, SEC-4): the administrator, working in
# the assigned annex, exports only entries by staff of that
# annex; the owner's export holds every branch.
curl -s -b $JAD "$BASE/admin/audit/export" -o /tmp/t1_rb_adm_audit.csv
curl -s -b $JO "$BASE/admin/audit/export" -o /tmp/t1_rb_own_audit.csv
ADM_NAME=$(db1 "SELECT display_name FROM staff WHERE id = $ID_ADM")
OUT_NAME=$(db1 "SELECT display_name FROM staff s WHERE s.home_branch_id <> $BID2 AND NOT EXISTS (SELECT 1 FROM staff_branches b WHERE b.staff_id = s.id AND b.branch_id = $BID2) AND EXISTS (SELECT 1 FROM staff_audit_logs a WHERE a.staff_id = s.id AND a.id > (SELECT max(id) - 4000 FROM staff_audit_logs)) ORDER BY s.id LIMIT 1")
if grep -qF "$ADM_NAME" /tmp/t1_rb_adm_audit.csv && [ -n "$OUT_NAME" ] && ! grep -qF ",$OUT_NAME," /tmp/t1_rb_adm_audit.csv \
   && grep -qF ",$OUT_NAME," /tmp/t1_rb_own_audit.csv; then
  ok "GL-03/GL-04 the annex administrator's export holds annex staff only; the owner's holds every branch"
else ng "GL-03/GL-04 audit scope (admin '$ADM_NAME', outsider '$OUT_NAME')"; fi
# SA-4-05: the stored selection stops counting once unassigned.
acct_edit $ID_ADM "RB Admin $RUN" "$E_ADM" --data-urlencode "role=administrator" \
  --data-urlencode "home_branch_id=$SUITE_BID" >/dev/null
spost $JAD "/admin/tables" "/admin/tables" --data-urlencode "label=RB-ADM-H-$RUN" >/dev/null
[ "$(table_branch "RB-ADM-H-$RUN")" = "$SUITE_BID" ] \
  && ok "SA-4-05 a stale selection of a no-longer-assigned branch resolves to home" \
  || ng "SA-4-05 stale selection (table landed in $(table_branch "RB-ADM-H-$RUN"))"
# SA-4-03: the owner reaches every active branch.
CODE=$(spost $JO "/admin/branch" "/admin" --data-urlencode "branch_id=$BID3")
spost $JO "/admin/tables" "/admin/tables" --data-urlencode "label=RB-OWN-C-$RUN" >/dev/null
[ "$(table_branch "RB-OWN-C-$RUN")" = "$BID3" ] \
  && ok "SA-4-03 owner switches to any active branch" \
  || ng "SA-4-03 owner switch (code $CODE, table in $(table_branch "RB-OWN-C-$RUN"))"
suite_branch_use $JO
# Custom role: home only, even with the settings permission.
CODE=$(spost $JU "/admin/branch" "/admin" --data-urlencode "branch_id=$BID2")
[ "$CODE" = "403" ] && ok "SA-4-01b a Custom account cannot switch away from home (403)" \
  || ng "SA-4-01b custom switch (code $CODE)"

echo "== RB-14..RB-18: POST refusals write nothing; the granted write lands"
CODE=$(cpost $JK "/admin/staff" "/admin/orders" --data-urlencode "home_branch_id=$SUITE_BID" \
  --data-urlencode "display_name=RB Rogue $RUN" --data-urlencode "email=rb-rogue-$RUN@example.com" \
  --data-urlencode "$PWF=$FIXPW")
[ "$CODE" = "403" ] && [ "$(db1 "SELECT count(*) FROM staff WHERE email = 'rb-rogue-$RUN@example.com'")" = "0" ] \
  && ok "RB-14 kitchen cannot create staff (403, no row)" || ng "RB-14 kitchen cannot create staff (got $CODE)"
CODE=$(cpost $JC "/admin/staff/$ID_KIT" "/admin/billing" --data-urlencode "home_branch_id=$SUITE_BID" \
  --data-urlencode "display_name=RB Hacked $RUN" --data-urlencode "email=$E_KIT" --data-urlencode "$PWF=")
[ "$CODE" = "403" ] && [ "$(db1 "SELECT display_name FROM staff WHERE id = $ID_KIT")" = "RB Kitchen $RUN" ] \
  && ok "RB-15 cashier cannot edit staff (403, unchanged)" || ng "RB-15 cashier cannot edit staff (got $CODE)"
CODE=$(cpost $JC "/admin/tables" "/admin/billing" --data-urlencode "label=RB-NOPE-$RUN")
[ "$CODE" = "403" ] && [ "$(db1 "SELECT count(*) FROM dining_tables WHERE label = 'RB-NOPE-$RUN'")" = "0" ] \
  && ok "RB-16 cashier cannot create tables (403, no row)" || ng "RB-16 cashier cannot create tables (got $CODE)"
CODE=$(cpost $JK "/admin/register/cash/in" "/admin/orders" \
  --data-urlencode "amount_yen=100" --data-urlencode "reason=RB-NOPE-$RUN")
[ "$CODE" = "403" ] && [ "$(db1 "SELECT count(*) FROM cash_movements WHERE reason = 'RB-NOPE-$RUN'")" = "0" ] \
  && ok "RB-17 kitchen cannot move register cash (403, no row)" || ng "RB-17 kitchen cannot move register cash (got $CODE)"
CODE=$(spost $JU "/admin/categories" "/admin/categories" \
  --data-urlencode "name=RB-CAT-$RUN" --data-urlencode "name_en=" --data-urlencode "display_order=")
[ "$CODE" != "403" ] && [ "$(db1 "SELECT count(*) FROM menu_categories WHERE name = 'RB-CAT-$RUN'")" = "1" ] \
  && ok "RB-18 the menu grant opens the category write path" || ng "RB-18 the menu grant opens the category write path (got $CODE)"

echo "== RB-19..RB-21: role mechanics"
[ "$(db1 "SELECT role FROM staff WHERE id = $ID_CASH")" = "cashier" ] \
  && [ "$(perms_of $ID_CASH)" = "{order_update,billing}" ] \
  && ok "RB-19 the cashier role stored its bundle at create" || ng "RB-19 the cashier role stored its bundle at create ($(perms_of $ID_CASH))"
# UQ5-9 (Wave 5): the full catalogue includes the preset-only qr_reset.
[ "$(perms_of $ID_SUPER)" = "{order_update,billing,orders,kitchen,service,menu,tables,content,reports,register_admin,settings,qr_reset}" ] \
  && ok "RB-19 super_admin holds the full catalogue" || ng "RB-19 super_admin holds the full catalogue ($(perms_of $ID_SUPER))"
acct_edit $ID_CUST "RB Custom $RUN" "$E_CUST" --data-urlencode "role=kitchen" >/dev/null
[ "$(db1 "SELECT role FROM staff WHERE id = $ID_CUST")" = "kitchen" ] \
  && [ "$(perms_of $ID_CUST)" = "{kitchen}" ] \
  && ok "RB-20 applying a role at edit replaces the grants with its bundle" \
  || ng "RB-20 applying a role at edit replaces the grants ($(perms_of $ID_CUST))"
acct_edit $ID_CUST "RB Custom $RUN" "$E_CUST" --data-urlencode "role=" --data-urlencode "perm_menu=1" >/dev/null
[ -z "$(db1 "SELECT role FROM staff WHERE id = $ID_CUST")" ] \
  && [ "$(perms_of $ID_CUST)" = "{menu}" ] \
  && ok "RB-21 back to Custom: role cleared, ticked grants rule" \
  || ng "RB-21 back to Custom ($(perms_of $ID_CUST))"

echo "== RB-22: the last-settings guard"
# Precondition hygiene: earlier suites leave active
# settings-holding fixture accounts behind (the locking
# suite's targets). Deactivate those leftovers so the
# bootstrap admin + this suite's guard fixture are the
# only active settings holders, as on a real shop floor.
# The bootstrap admin is never touched; this suite's
# own settings fixtures (super, owner) are deactivated
# through the real form just below.
db "UPDATE staff SET is_active = false WHERE is_active AND 'settings' = ANY(permissions) AND email LIKE '%@example.com' AND email NOT LIKE 'rb-%' AND id <> $ADMIN_ID" >/dev/null
acct_deactivate $ID_SUPER "RB Super $RUN" "$E_SUPER"
acct_deactivate $ID_OWNER "RB Owner $RUN" "$E_OWNER"
spost $JA "/admin/staff" "/admin/staff/new" --data-urlencode "home_branch_id=$SUITE_BID" \
  --data-urlencode "display_name=RB Guard $RUN" --data-urlencode "email=$E_GUARD" \
  --data-urlencode "$PWF=$FIXPW" --data-urlencode "perm_settings=1" >/dev/null
ID_GUARD=$(staff_id "$E_GUARD")
acct_edit $ID_GUARD "RB Guard $RUN" "$E_GUARD" >/dev/null
[ "$(perms_of $ID_GUARD)" = "{}" ] \
  && ok "RB-22 stripping one of two settings holders is allowed" \
  || ng "RB-22 stripping one of two settings holders is allowed ($(perms_of $ID_GUARD))"
acct_edit $ID_GUARD "RB Guard $RUN" "$E_GUARD" --data-urlencode "perm_settings=1" >/dev/null
acct_deactivate $ID_GUARD "RB Guard $RUN" "$E_GUARD"
[ "$(db1 "SELECT is_active FROM staff WHERE id = $ID_GUARD")" = "f" ] \
  && ok "RB-22 deactivating a settings holder is allowed while another remains" \
  || ng "RB-22 deactivating a settings holder is allowed while another remains"
acct_edit $ID_GUARD "RB Guard $RUN" "$E_GUARD" >/dev/null  # reactivates, now without settings
APERMS_BEFORE=$(perms_of $ADMIN_ID)
AROLE_BEFORE=$(db1 "SELECT coalesce(role, '') FROM staff WHERE id = $ADMIN_ID")
ANAME=$(db1 "SELECT display_name FROM staff WHERE id = $ADMIN_ID")
CODE=$(acct_edit $ADMIN_ID "$ANAME" "$ADMIN_EMAIL" --data-urlencode "role=cashier")
if [ "$CODE" = "200" ] && grep -q "must keep the settings permission" /tmp/t1_rb_resp.html \
   && [ "$(perms_of $ADMIN_ID)" = "$APERMS_BEFORE" ] \
   && [ "$(db1 "SELECT coalesce(role, '') FROM staff WHERE id = $ADMIN_ID")" = "$AROLE_BEFORE" ]; then
  ok "RB-22 the last settings holder cannot be roled out of settings"
else ng "RB-22 the last settings holder cannot be roled out of settings (code $CODE)"; fi
CODE=$(acct_edit $ADMIN_ID "$ANAME" "$ADMIN_EMAIL" --data-urlencode "perm_order_update=1")
if [ "$CODE" = "200" ] && [ "$(perms_of $ADMIN_ID)" = "$APERMS_BEFORE" ]; then
  ok "RB-22 the last settings holder cannot be unticked out of settings"
else ng "RB-22 the last settings holder cannot be unticked out of settings (code $CODE)"; fi

echo "== RB-24/RB-23: self-service password change"
KHASH_BEFORE=$(db1 "SELECT password_hash FROM staff WHERE id = $ID_KIT")
CODE=$(cpost $JK "/admin/account/password" "/admin/account/password" \
  --data-urlencode "current_password=WrongCurrent-123" --data-urlencode "$PWF=$FIXPW2" \
  --data-urlencode "password_confirm=$FIXPW2")
[ "$CODE" = "200" ] && grep -q "current password is not correct" /tmp/t1_rb_cresp.html \
  && ok "RB-24 a wrong current password is refused" || ng "RB-24 a wrong current password is refused (got $CODE)"
CODE=$(cpost $JK "/admin/account/password" "/admin/account/password" \
  --data-urlencode "current_password=$FIXPW" --data-urlencode "$PWF=$FIXPW2" \
  --data-urlencode "password_confirm=Different-2026x")
[ "$CODE" = "200" ] && grep -q "do not match" /tmp/t1_rb_cresp.html \
  && ok "RB-24 a mismatched confirmation is refused" || ng "RB-24 a mismatched confirmation is refused (got $CODE)"
CODE=$(cpost $JK "/admin/account/password" "/admin/account/password" \
  --data-urlencode "current_password=$FIXPW" --data-urlencode "$PWF=Short-26" \
  --data-urlencode "password_confirm=Short-26")
[ "$CODE" = "200" ] && grep -q "at least 12 characters" /tmp/t1_rb_cresp.html \
  && ok "RB-24 a short new password is refused" || ng "RB-24 a short new password is refused (got $CODE)"
CODE=$(cpost $JK "/admin/account/password" "/admin/account/password" \
  --data-urlencode "current_password=$FIXPW" --data-urlencode "$PWF=$FIXPW" \
  --data-urlencode "password_confirm=$FIXPW")
[ "$CODE" = "200" ] && grep -q "must differ" /tmp/t1_rb_cresp.html \
  && ok "RB-24 reusing the current password is refused" || ng "RB-24 reusing the current password is refused (got $CODE)"
[ "$(db1 "SELECT password_hash FROM staff WHERE id = $ID_KIT")" = "$KHASH_BEFORE" ] \
  && ok "RB-24 the refusals changed no hash" || ng "RB-24 the refusals changed no hash"
CODE=$(cpost $JK "/admin/account/password" "/admin/account/password" \
  --data-urlencode "current_password=$FIXPW" --data-urlencode "$PWF=$FIXPW2" \
  --data-urlencode "password_confirm=$FIXPW2")
[ "$CODE" = "303" ] && [ "$(db1 "SELECT password_hash FROM staff WHERE id = $ID_KIT")" != "$KHASH_BEFORE" ] \
  && ok "RB-23 the correct change saves and redirects" || ng "RB-23 the correct change saves and redirects (got $CODE)"
JK2=/tmp/t1_rb_kit2.txt
staff_login $JK2 "$E_KIT" "$FIXPW2"
[ "$(code -b $JK2 $BASE/admin/orders)" = "200" ] \
  && ok "RB-23 the new password signs in" || ng "RB-23 the new password signs in"
JK3=/tmp/t1_rb_kit3.txt
staff_login $JK3 "$E_KIT" "$FIXPW"
[ "$(code -b $JK3 $BASE/admin/orders)" != "200" ] \
  && ok "RB-23 the old password no longer signs in" || ng "RB-23 the old password no longer signs in"
[ "$(db1 "SELECT count(*) FROM staff_audit_logs WHERE action = 'staff.password_change' AND target_id = $ID_KIT AND staff_id = $ID_KIT")" = "1" ] \
  && ok "RB-23 the change is audited as the member's own action" || ng "RB-23 the change is audited"
# Retire the pre-change jar so exactly one kitchen
# session (the new-password one) remains for RB-25.
cpost $JK "/admin/logout" "/admin/orders" >/dev/null

echo "== RB-25..RB-27: the admin session view"
curl -s -b $JA $BASE/admin/staff/sessions -o /tmp/t1_rb_sessions.html
grep -q "RB Kitchen $RUN" /tmp/t1_rb_sessions.html \
  && ok "RB-25 the sessions page lists the kitchen sign-in" || ng "RB-25 the sessions page lists the kitchen sign-in"
[ "$(code -b $JK2 $BASE/admin/staff/sessions)" = "403" ] \
  && ok "RB-25 the sessions page itself is settings-gated" || ng "RB-25 the sessions page itself is settings-gated"
KIT_SID=$(awk '$6 == "staff_session" { print $7 }' $JK2 | tail -1)
grep -q 'name="session_id"' /tmp/t1_rb_sessions.html && [ -n "$KIT_SID" ] \
  && ok "RB-25 the kitchen session's revoke control is offered" || ng "RB-25 the kitchen session's revoke control is offered"
ADMIN_SID=$(awk '$6 == "staff_session" { print $7 }' $JA | tail -1)
LOC=$(curl -s -b $JA -c $JA -D - -o /dev/null -X POST $BASE/admin/staff/sessions/revoke \
  --data-urlencode "session_id=$ADMIN_SID" --data-urlencode "$CTF=$(curl -s -b $JA $BASE/admin/staff/sessions -o /tmp/t1_rb_spage.html; csrf /tmp/t1_rb_spage.html)" \
  | grep -i '^location:' | tr -d '\r')
echo "$LOC" | grep -q "revoke%20your%20own%20current%20session" \
  && ok "RB-26 revoking your own current session is refused" || ng "RB-26 revoking your own current session is refused ($LOC)"
[ "$(code -b $JA $BASE/admin/orders)" = "200" ] \
  && ok "RB-26 the admin session survives the refused revocation" || ng "RB-26 the admin session survives the refused revocation"
CODE=$(cpost $JA "/admin/staff/sessions/revoke" "/admin/staff/sessions" --data-urlencode "session_id=$KIT_SID")
[ "$CODE" = "303" ] && ok "RB-27 revoking the kitchen session redirects" || ng "RB-27 revoking the kitchen session redirects (got $CODE)"
[ "$(code -b $JK2 $BASE/admin/orders)" != "200" ] \
  && ok "RB-27 the revoked session is signed out on its next request" || ng "RB-27 the revoked session is signed out on its next request"
[ "$(db1 "SELECT count(*) FROM staff_audit_logs WHERE action = 'staff.session_revoke' AND target_id = $ID_KIT AND staff_id = $ADMIN_ID")" = "1" ] \
  && ok "RB-27 the revocation is audited against the session's account" || ng "RB-27 the revocation is audited"

echo "== RB-28/RB-29: audit + the bootstrap admin intact"
[ "$(db1 "SELECT count(*) FROM staff_audit_logs WHERE action = 'staff.update' AND target_id = $ID_CUST AND detail LIKE '%role updated%'")" -ge "1" ] \
  && ok "RB-28 role changes land in the audit trail" || ng "RB-28 role changes land in the audit trail"
[ "$(perms_of $ADMIN_ID)" = "$APERMS_BEFORE" ] && [ "$(code -b $JA $BASE/admin/staff)" = "200" ] \
  && ok "RB-29 the bootstrap admin's grants are untouched" || ng "RB-29 the bootstrap admin's grants are untouched"

echo "== SA-3-01: an orders-only account cannot cancel a served order (DV-3)"
E_ORD="rb-orders-$RUN@example.com"; JORD=/tmp/t1_rb_ord.txt
spost $JA "/admin/staff" "/admin/staff/new" --data-urlencode "home_branch_id=$SUITE_BID" \
  --data-urlencode "display_name=RB Orders $RUN" --data-urlencode "email=$E_ORD" \
  --data-urlencode "$PWF=$FIXPW" --data-urlencode "perm_orders=1" >/dev/null
ID_ORD=$(staff_id "$E_ORD")
staff_login $JORD "$E_ORD" "$FIXPW"
RCAT=$(create_category $JA "RB Comp $RUN" "RB Comp $RUN")
RITEM=$(create_item $JA "$RCAT" "RB CompItem $RUN" "RB CompItem EN $RUN" 600 10 kitchen)
RTOK=$(create_table $JA "RB-C1-$RUN")
JCUST=/tmp/t1_rb_cust_c1.txt
curl -s -c $JCUST -o /dev/null $BASE/t/$RTOK
cpost $JCUST "/item/$RITEM/add" "/item/$RITEM" --data-urlencode "quantity=1" >/dev/null
cpost $JCUST /order /cart >/dev/null
ROID=$(db1 "SELECT o.id FROM orders o JOIN table_sessions ts ON ts.id = o.table_session_id JOIN dining_tables t ON t.id = ts.table_id WHERE t.label = 'RB-C1-$RUN' ORDER BY o.id DESC LIMIT 1")
spost $JORD "/admin/orders/$ROID/advance" "/admin/orders" --data-urlencode "to=cooking" >/dev/null
spost $JORD "/admin/orders/$ROID/advance" "/admin/orders" --data-urlencode "to=served" >/dev/null
curl -s -b $JORD "$BASE/admin/orders" -o /tmp/t1_rb_board.html
CANCEL_FORMS=$(grep -c "/admin/orders/$ROID/cancel" /tmp/t1_rb_board.html)
CODE=$(spost $JORD "/admin/orders/$ROID/cancel" "/admin/orders" --data-urlencode "reason=RB served cancel $RUN")
if [ -n "$ROID" ] && [ "$(db1 "SELECT status FROM orders WHERE id = $ROID")" = "served" ] && [ "$CANCEL_FORMS" = "0" ] && [ "$CODE" = "403" ]; then
  ok "SA-3-01 orders-only: no Cancel control on a served order; a posted cancel answers 403 and the order stays served"
else ng "SA-3-01 served cancel (order $ROID status $(db1 "SELECT status FROM orders WHERE id = $ROID"), cancel forms $CANCEL_FORMS, code $CODE)"; fi
CODE=$(spost $JORD "/admin/billing/$(db1 "SELECT table_session_id FROM orders WHERE id = $ROID")/comp" "/admin/orders" \
  --data-urlencode "order_id=$ROID" --data-urlencode "reason=RB comp $RUN")
[ "$CODE" = "403" ] && [ "$(db1 "SELECT status FROM orders WHERE id = $ROID")" = "served" ] \
  && ok "SA-3-01 orders-only: the comp (Remove from bill) answers 403" \
  || ng "SA-3-01 comp without register_admin (code $CODE)"

echo "== SF-01: unlocking a frozen bill needs register_admin (WORKBOOK_SAFETY_FIXES)"
# RB-23 changed the kitchen password and RB-25 revoked that sign-in.
staff_login $JK "$E_KIT" "$FIXPW2"
UTOK=$(create_table $JA "RB-U1-$RUN")
JCU=/tmp/t1_rb_cust_u1.txt
curl -s -c $JCU -o /dev/null $BASE/t/$UTOK
cpost $JCU "/item/$RITEM/add" "/item/$RITEM" --data-urlencode "quantity=2" >/dev/null
cpost $JCU /order /cart >/dev/null
USID=$(db1 "SELECT ts.id FROM table_sessions ts JOIN dining_tables t ON t.id = ts.table_id WHERE t.label = 'RB-U1-$RUN' ORDER BY ts.id DESC LIMIT 1")
UOID=$(db1 "SELECT id FROM orders WHERE table_session_id = $USID ORDER BY id DESC LIMIT 1")
spost $JA "/admin/orders/$UOID/advance" "/admin/orders" --data-urlencode "to=cooking" >/dev/null
spost $JA "/admin/orders/$UOID/advance" "/admin/orders" --data-urlencode "to=served" >/dev/null
cpost $JCU /bill/request /bill >/dev/null
UFROZEN=$(db1 "SELECT frozen_total_yen FROM table_sessions WHERE id = $USID")
UREFUSED=0
for jar in $JK $JV $JC $JORD; do
  # Signed in, or a guest's 403 would pass for a refusal.
  [ "$(code -b $jar $BASE/admin)" = "200" ] || UREFUSED=1
  UC=$(spost $jar "/admin/billing/$USID/unlock" "/admin/orders" --data-urlencode "reason=RB unlock $RUN")
  [ "$UC" = "403" ] || UREFUSED=1
done
if [ -n "$USID" ] && [ "$UREFUSED" = "0" ] && [ "$(db1 "SELECT status FROM table_sessions WHERE id = $USID")" = "bill_requested" ] \
   && [ "$(db1 "SELECT frozen_total_yen FROM table_sessions WHERE id = $USID")" = "$UFROZEN" ] \
   && [ "$(db1 "SELECT count(*) FROM staff_audit_logs WHERE action = 'billing.unlock' AND target_id = $USID")" = "0" ]; then
  ok "SF-01 kitchen, service, cashier and orders-only unlock answer 403; the bill stays frozen at ¥$UFROZEN, nothing audited"
else ng "SF-01 unlock without register_admin (refused flag $UREFUSED, status $(db1 "SELECT status FROM table_sessions WHERE id = $USID"))"; fi
curl -s -b $JC "$BASE/admin/billing/$USID" | grep -q "action=\"/admin/billing/$USID/unlock\"" \
  && ng "SF-01 the cashier's bill page offers no unlock form" \
  || ok "SF-01 the cashier's bill page offers no unlock form"
spost $JA "/admin/billing/$USID/unlock" "/admin/billing/$USID" --data-urlencode "reason=RB cleanup $RUN" >/dev/null

echo "== SF-17/SF-18: the paper decides who may reprint it (WORKBOOK_SAFETY_FIXES)"
BJ=$(db1 "SELECT id FROM print_jobs WHERE table_session_id = $USID AND kind = 'bill' ORDER BY id DESC LIMIT 1")
KJ=$(db1 "SELECT id FROM print_jobs WHERE order_id = $UOID AND kind = 'kitchen' ORDER BY id LIMIT 1")
NJOBS=$(db1 "SELECT count(*) FROM print_jobs WHERE reprint_of = ${BJ:-0}")
[ "$(code -b $JK $BASE/admin)" = "200" ] || echo "  .. SF-17: the kitchen jar is not signed in"
C17=$(spost $JK "/admin/print-jobs/${BJ:-0}/reprint" "/admin/orders")
if [ -n "$BJ" ] && [ "$C17" = "403" ] && grep -qE "needs the billing permission|会計の権限が必要" /tmp/t1_rb_sresp.html \
   && [ "$(db1 "SELECT count(*) FROM print_jobs WHERE reprint_of = $BJ")" = "$NJOBS" ]; then
  ok "SF-17 a kitchen account reprinting a bill slip answers 403 and queues nothing"
else ng "SF-17 kitchen reprint of customer paper (job $BJ, code $C17)"; fi
CK17=$(spost $JK "/admin/print-jobs/${KJ:-0}/reprint" "/admin/orders")
[ -n "$KJ" ] && [ "$(db1 "SELECT count(*) FROM print_jobs WHERE reprint_of = $KJ AND kind = 'reprint'")" = "1" ] \
  && ok "SF-17 a kitchen account still reprints a kitchen ticket" \
  || ng "SF-17 kitchen ticket reprint by kitchen (job $KJ, code $CK17)"
spost $JA "/admin/register/cash/drawer" "/admin/register/cash" >/dev/null
DJ=$(db1 "SELECT id FROM print_jobs WHERE kind = 'drawer' AND branch_id = $SUITE_BID ORDER BY id DESC LIMIT 1")
C18=$(spost $JA "/admin/print-jobs/${DJ:-0}/reprint" "/admin/orders")
[ -n "$DJ" ] && { [ "$C18" = "303" ] || [ "$C18" = "200" ]; } && [ "$(db1 "SELECT count(*) FROM print_jobs WHERE reprint_of = $DJ")" = "0" ] \
  && [ "$(db1 "SELECT count(*) FROM print_jobs WHERE kind = 'reprint' AND order_id IS NULL AND id > $DJ")" = "0" ] \
  && ok "SF-18 a drawer job is never reprinted, even by the admin (refused, nothing queued)" \
  || ng "SF-18 drawer reprint refused (job $DJ)"

echo "== TA-09: the phone tools need service or billing; another branch's visit reads as absent (KR-1)"
TA_TOK=$(create_table $JA "RB-TA-$RUN")
TA_JAR=/tmp/t1_rb_taphone.txt; rm -f $TA_JAR
curl -s -c $TA_JAR -o /dev/null $BASE/t/$TA_TOK
TA_SID=$(db1 "SELECT ts.id FROM table_sessions ts JOIN dining_tables t ON t.id = ts.table_id WHERE t.label = 'RB-TA-$RUN' ORDER BY ts.id DESC LIMIT 1")
ta_live() { db1 "SELECT count(*) FROM table_session_phones WHERE table_session_id = ${TA_SID:-0} AND removed_at IS NULL"; }
TA_GOT=""
for pair in "$JS|super|303" "$JO|owner|303" "$JAD|administrator|303" "$JC|cashier|303" "$JV|service|303" \
            "$JK|kitchen|403" "$JU|custom|403" "$JMG|manager-annex|404"; do
  IFS='|' read -r jar role want <<< "$pair"
  got=$(spost "$jar" "/admin/table-sessions/${TA_SID:-0}/phones/99/remove" "/admin")
  TA_GOT="$TA_GOT $role=$got"
  [ "$got" = "$want" ] && ok "TA-09 $role: remove a phone -> $want" || ng "TA-09 $role: remove a phone -> $want (got $got)"
done
K1=$(spost $JK "/admin/table-sessions/${TA_SID:-0}/phones/1/remove" "/admin")
K2=$(spost $JU "/admin/table-sessions/${TA_SID:-0}/phones/reset" "/admin")
K3=$(spost $JMG "/admin/table-sessions/${TA_SID:-0}/phones/reset" "/admin")
if [ -n "$TA_SID" ] && [ "$K1 $K2 $K3" = "403 403 404" ] && [ "$(ta_live)" = "1" ] \
   && [ "$(db1 "SELECT count(*) FROM staff_audit_logs WHERE action LIKE 'table.phone_%' AND target_id = $TA_SID")" = "0" ]; then
  ok "TA-09 refused and cross-branch posts change nothing and write no audit row (the unknown phone 99 neither)"
else ng "TA-09 refusals ($K1 $K2 $K3 live $(ta_live))"; fi
V1=$(spost $JV "/admin/table-sessions/${TA_SID:-0}/phones/reset" "/admin")
if [ "$V1" = "303" ] && [ "$(ta_live)" = "0" ] \
   && [ "$(db1 "SELECT count(*) FROM staff_audit_logs WHERE action = 'table.phone_reset' AND target_id = $TA_SID AND staff_id = $ID_SERV")" = "1" ]; then
  ok "TA-09 a service account resets the phones (audited as theirs)"
else ng "TA-09 service reset ($V1 live $(ta_live))"; fi
TA_TID=$(db1 "SELECT id FROM dining_tables WHERE label = 'RB-TA-$RUN'")
spost $JA "/admin/tables/${TA_TID:-0}/active" "/admin/tables" --data-urlencode "active=0" >/dev/null

echo "== cleanup: fixtures deactivated, annex branch retired"
for pair in "$ID_SUPER|$E_SUPER|RB Super $RUN" "$ID_OWNER|$E_OWNER|RB Owner $RUN" \
            "$ID_MGR|$E_MGR|RB Manager $RUN" "$ID_ADM|$E_ADM|RB Admin $RUN" \
            "$ID_CASH|$E_CASH|RB Cashier $RUN" "$ID_KIT|$E_KIT|RB Kitchen $RUN" \
            "$ID_SERV|$E_SERV|RB Service $RUN" "$ID_CUST|$E_CUST|RB Custom $RUN" \
            "$ID_GUARD|$E_GUARD|RB Guard $RUN" "$ID_ORD|$E_ORD|RB Orders $RUN"; do
  IFS='|' read -r fid femail fname <<< "$pair"
  [ -n "$fid" ] && acct_deactivate "$fid" "$fname" "$femail"
done
spost $JA "/admin/branches/$BID2/active" "/admin/branches/$BID2/edit" --data-urlencode "active=0" >/dev/null
[ -n "$BID3" ] && spost $JA "/admin/branches/$BID3/active" "/admin/branches/$BID3/edit" --data-urlencode "active=0" >/dev/null
[ "$(db1 "SELECT is_active FROM branches WHERE id = $BID2")" = "f" ] \
  && ok "cleanup: annex branch deactivated" || ng "cleanup: annex branch deactivated"

result
[ "$FAIL" = "0" ]
