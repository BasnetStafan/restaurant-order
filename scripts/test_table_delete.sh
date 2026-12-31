#!/bin/bash
# Deleting an inactive table
# (workbook: docs/workbooks/WORKBOOK_TABLE_DELETE.md, TD-01..TD-12).
BASE=${BASE:-http://127.0.0.1:3200}
. "$(dirname "$0")/lib.sh"

RUN=$(date +%Y%m%d-%H%M%S)
W=$(mktemp -d /tmp/t1_td.XXXXXX); trap 'rm -rf "$W"' EXIT
JA=$W/admin.txt; JC=$W/guest.txt; JM=$W/manager.txt

post() { # jar url referrer-page [data args...] -> status; body in $W/resp.html
  local jar=$1 url=$2 ref=$3; shift 3
  curl -s -b "$jar" "$BASE$ref" -o $W/page.html
  curl -s -b "$jar" -c "$jar" -o $W/resp.html -w '%{http_code}' -X POST "$BASE$url" "$@" \
    --data-urlencode "$CTF=$(csrf $W/page.html)" $(order_confirm "$url" $W/page.html)
}
tid() { db1 "SELECT id FROM dining_tables WHERE label = '$1' AND branch_id = $SUITE_BID ORDER BY id DESC LIMIT 1"; }
deactivate() { post $JA "/admin/tables/$1/active" /admin/tables --data-urlencode "active=false" >/dev/null; }
delete() { post $JA "/admin/tables/$1/delete" /admin/tables "${@:2}"; }
state() { db1 "SELECT is_active || ' ' || (deleted_at IS NOT NULL) FROM dining_tables WHERE id = $1"; }
check() { if eval "$2"; then ok "$1"; else ng "$1"; fi; }

echo "== setup"
admin_login $JA
CAT=$(create_category $JA "TD $RUN" "TD $RUN")
ITEM=$(create_item $JA "$CAT" "TD Soba $RUN" "TD Soba EN $RUN" 500 10 kitchen)
TOK1=$(create_table $JA "TD1-$RUN"); T1=$(tid "TD1-$RUN")
TOK2=$(create_table $JA "TD2-$RUN"); T2=$(tid "TD2-$RUN")
TOK3=$(create_table $JA "TD3-$RUN"); T3=$(tid "TD3-$RUN")
check "setup tables and item" '[ -n "$TOK1" ] && [ -n "$TOK3" ] && [ -n "$ITEM" ]'

echo "== TD-01..TD-05: an unused table"
CODE=$(delete $T1)
check "TD-02 an active table is not deleted, and the row says why" \
  '[ "$CODE" = 200 ] && [ "$(state $T1)" = "true false" ] && grep -q "Deactivate it before deleting" $W/resp.html'
deactivate $T1
curl -s -b $JA $BASE/admin/tables -o $W/list.html
check "TD-01 Delete is offered on the inactive row only" \
  'grep -q "/admin/tables/$T1/delete" $W/list.html && ! grep -q "/admin/tables/$T2/delete" $W/list.html'
CODE=$(delete $T1)
curl -s -b $JA $BASE/admin/tables -o $W/list.html
check "TD-03 an inactive table is deleted, its row kept" \
  '[ "$CODE" = 303 ] && [ "$(state $T1)" = "false true" ] && ! grep -q "table-row-$T1\"" $W/list.html'
check "TD-03 the audit log names it" \
  '[ "$(db1 "SELECT count(*) FROM staff_audit_logs WHERE action = '"'table.delete'"' AND target_id = $T1 AND detail = '"'TD1-$RUN'"'")" = 1 ]'
curl -s -b $JA $BASE/admin/audit -o $W/audit.html
check "TD-03 the audit page words it" 'grep -q "deleted Table TD1-$RUN" $W/audit.html'
curl -s -c $JC $BASE/t/$TOK1 -o $W/entry.html
check "TD-04 the deleted table's QR is refused as invalid" \
  'grep -q "このQRコードは無効です" $W/entry.html && [ "$(db1 "SELECT count(*) FROM table_sessions WHERE table_id = $T1")" = 0 ]'
create_table $JA "TD1-$RUN" >/dev/null; T1B=$(tid "TD1-$RUN")
check "TD-05 the label is free for a new table" '[ -n "$T1B" ] && [ "$T1B" != "$T1" ]'

echo "== TD-09: crafted posts at the deleted table"
C1=$(post $JA "/admin/tables/$T1/active" /admin/tables --data-urlencode "active=true")
C2=$(post $JA "/admin/tables/$T1/regenerate" /admin/tables)
C3=$(delete $T1)
curl -s -b $JA $BASE/admin/tables -o $W/list.html
FT=$(grep -A3 "/admin/tables/$T1B/rename" $W/list.html | grep -o 'name="form_ticket" value="[^"]*"' | head -1 | sed 's/.*value="//;s/"$//')
post $JA "/admin/tables/$T1/rename" /admin/tables --data-urlencode "label=TDX-$RUN" --data-urlencode "form_ticket=$FT" >/dev/null
check "TD-09 activate, regenerate, delete: not found; rename changes nothing" \
  '[ "$C1 $C2 $C3" = "404 404 404" ] && [ "$(state $T1)" = "false true" ] && [ "$(db1 "SELECT label FROM dining_tables WHERE id = $T1")" = "TD1-$RUN" ]'

echo "== TD-06, TD-08: a table with an order"
rm -f $JC; curl -s -c $JC -o /dev/null $BASE/t/$TOK2
post $JC "/item/$ITEM/add" "/item/$ITEM" --data-urlencode "quantity=1" >/dev/null
post $JC /order /cart >/dev/null
SID=$(db1 "SELECT id FROM table_sessions WHERE table_id = $T2 ORDER BY id DESC LIMIT 1")
OID=$(db1 "SELECT id FROM orders WHERE table_session_id = $SID ORDER BY id DESC LIMIT 1")
deactivate $T2
curl -s -b $JA $BASE/admin/tables -o $W/list.html
CODE=$(delete $T2)
check "TD-06 an unpaid order refuses the delete" \
  '[ -n "$OID" ] && [ "$CODE" = 200 ] && [ "$(state $T2)" = "false false" ] && grep -q "Settle it in Billing" $W/resp.html && [ "$(db1 "SELECT status FROM table_sessions WHERE id = $SID")" = open ]'
check "TD-06 the row gives the reason instead of the button" \
  '! grep -q "/admin/tables/$T2/delete" $W/list.html && grep -q "Settle it in Billing" $W/list.html'
post $JA "/admin/billing/$SID/start" "/admin/billing/$SID" >/dev/null
post $JA "/admin/billing/$SID/pay" "/admin/billing/$SID" --data-urlencode "method=cash" --data-urlencode "tendered_yen=1000" >/dev/null
MONEY="SELECT concat_ws('|', o.total_yen, o.status, p.amount_yen, p.status, s.status, s.closed_at, o.sales_at) FROM orders o JOIN table_sessions s ON s.id = o.table_session_id JOIN payments p ON p.table_session_id = s.id WHERE o.id = $OID"
BEFORE=$(db1 "$MONEY")
CODE=$(delete $T2)
curl -s -b $JA $BASE/admin/billing/$SID -o $W/bill.html
check "TD-08 after payment it is deleted; order and payment unchanged" \
  '[ "$CODE" = 303 ] && [ "$(state $T2)" = "false true" ] && [[ "$BEFORE" = *captured*closed* ]] && [ "$(db1 "$MONEY")" = "$BEFORE" ]'
check "TD-08 the closed bill still names the table" 'grep -q "TD2-$RUN" $W/bill.html'

echo "== TD-07: an open visit without orders"
rm -f $JC; curl -s -c $JC -o /dev/null $BASE/t/$TOK3
deactivate $T3
OPEN=$(db1 "SELECT count(*) FROM table_sessions WHERE table_id = $T3 AND status = 'open'")
CODE=$(delete $T3 -H "HX-Request: true")
check "TD-07 deleted, and the empty visit is closed" \
  '[ "$OPEN" = 1 ] && [ "$CODE" = 200 ] && [ "$(state $T3)" = "false true" ] && [ "$(db1 "SELECT status FROM table_sessions WHERE table_id = $T3")" = closed ]'
check "TD-07 the in-page answer is the list without it, and a message" \
  '! grep -q "table-row-$T3\"" $W/resp.html && grep -q "table-row-$T1B\"" $W/resp.html && grep -q "TD3-$RUN was deleted" $W/resp.html'

echo "== TD-10, TD-11: another branch, no permission"
OB=$(db1 "INSERT INTO branches (name, name_en, public_code, is_active) VALUES ('Suite TD other $RUN', 'Suite TD other $RUN', 'td-$RUN', false) RETURNING id")
db "INSERT INTO printer_settings (id, branch_id) SELECT (SELECT COALESCE(MAX(id), 0) + 1 FROM printer_settings), $OB" >/dev/null
OT=$(db1 "INSERT INTO dining_tables (branch_id, label, token_hash, is_active) VALUES (${OB:-0}, 'TDO-$RUN', md5('$RUN'), false) RETURNING id")
CODE=$(delete ${OT:-0})
check "TD-10 a table of another branch reads as not found" '[ -n "$OT" ] && [ "$CODE" = 404 ] && [ "$(state $OT)" = "false false" ]'
deactivate $T1B
make_register_admin $JA $JM "td-$RUN" >/dev/null
CODE=$(post $JM "/admin/tables/$T1B/delete" /admin/account)
check "TD-11 no tables permission: refused" '[ "$CODE" = 403 ] && [ "$(state $T1B)" = "false false" ]'

echo "== TD-12: the last table of the last page"
PER=$(grep -oP 'staff_per_page\s*=\s*\K[0-9]+' "$ROOT/config.toml")
HAVE=$(db1 "SELECT count(*) FROM dining_tables WHERE branch_id = $SUITE_BID AND deleted_at IS NULL")
db "INSERT INTO dining_tables (branch_id, label, token_hash, is_active) SELECT $SUITE_BID, 'TDZ-$RUN-' || lpad(n::text, 3, '0'), md5('$RUN' || n), false FROM generate_series(1, $PER + 1 - $HAVE) n" >/dev/null
LAST=$(db1 "SELECT id FROM dining_tables WHERE branch_id = $SUITE_BID AND deleted_at IS NULL ORDER BY label COLLATE natural_sort DESC, id DESC LIMIT 1")
CODE=$(delete $LAST --data-urlencode "page=2" -H "HX-Request: true")
N=$(grep -c 'id="table-row-' $W/resp.html)
check "TD-12 the list falls back to the page before ($N rows)" '[ "$CODE" = 200 ] && [ "$N" = "$PER" ] && ! grep -q admin-pager $W/resp.html'

result
