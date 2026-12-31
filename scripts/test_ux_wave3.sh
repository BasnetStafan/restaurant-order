#!/bin/bash
# UX Wave 3 (workbook: docs/workbooks/WORKBOOK_UX_WAVE3.md).
# X1 one language per screen, X5 contrast and focus, M8 the
# audit log in sentences, M9 report notes and the closing
# check. Server, catalogue and markup checks; the visible-text
# scans, contrast sweep, keyboard and ⓘ behaviour run in the
# browser rig.
BASE=http://127.0.0.1:3200
. "$(dirname "$0")/lib.sh"
ROOT=$(cd "$(dirname "$0")/.." && pwd)
RUN=$(date +%Y%m%d-%H%M%S)

J=/tmp/t1_uw3_admin.txt
FIXDATE=2025-01-15
ORIG_LANG=$(db1 "SELECT COALESCE(lang, '') FROM staff WHERE email = '$ADMIN_EMAIL'")
ADMIN_ID=$(db1 "SELECT id FROM staff WHERE email = '$ADMIN_EMAIL'")
AUDMARK=$(db1 "SELECT coalesce(max(id), 0) FROM staff_audit_logs")
finish() {
  if [ -z "$ORIG_LANG" ]; then
    db "UPDATE staff SET lang = NULL WHERE email = '$ADMIN_EMAIL'" >/dev/null
  else
    db "UPDATE staff SET lang = '$ORIG_LANG' WHERE email = '$ADMIN_EMAIL'" >/dev/null
  fi
  db "DELETE FROM staff_audit_logs WHERE id > $AUDMARK AND detail LIKE '%uw3-$RUN%'" >/dev/null
  db "DELETE FROM staff_audit_logs WHERE id > $AUDMARK AND action LIKE 'uw3.%'" >/dev/null
  db "DELETE FROM register_closings WHERE branch_id = $SUITE_BID AND business_date = '$FIXDATE'" >/dev/null
}
trap finish EXIT

has() { grep -q -- "$1" "$2"; }
get() { curl -s -b "$J" "$BASE$1" -o "$2"; }
lang_post() { # lang referrer-path
  curl -s -b "$J" "$BASE$2" -o /tmp/t1_uw3_page.html
  local C=$(csrf /tmp/t1_uw3_page.html)
  curl -s -b "$J" -c "$J" -o /dev/null -X POST $BASE/admin/lang \
    -H "Referer: $BASE$2" --data-urlencode "lang=$1" --data-urlencode "$CTF=$C"
}
spost() { # url referrer-page [data args...] -> response in /tmp/t1_uw3_resp.html
  local url=$1 ref=$2; shift 2
  curl -s -b "$J" "$BASE$ref" -o /tmp/t1_uw3_spage.html
  local C=$(csrf /tmp/t1_uw3_spage.html)
  local T=$(grep -o 'name="form_ticket" value="[^"]*"' /tmp/t1_uw3_spage.html | head -1 | sed 's/.*value="//;s/"$//')
  local TK=(); [ -n "$T" ] && TK=(--data-urlencode "form_ticket=$T")
  curl -s -b "$J" -c "$J" -L -o /tmp/t1_uw3_resp.html -w '%{http_code}' "$BASE$url" \
    -H "Referer: $BASE$ref" "$@" "${TK[@]}" --data-urlencode "$CTF=$C"
}
text_of() { sed -e 's/<[^>]*>/ /g' "$1" | tr -s ' \n' ' '; }

admin_login $J

echo "== X1 handler messages and error pages follow the account language"
lang_post ja /admin
spost /admin/register/cash/in /admin/register/cash --data-urlencode "amount_yen=100" --data-urlencode "reason=" >/dev/null
JA_MSG=$(grep -c '入出金には理由が必要です。' /tmp/t1_uw3_resp.html)
lang_post en /admin
spost /admin/register/cash/in /admin/register/cash --data-urlencode "amount_yen=100" --data-urlencode "reason=" >/dev/null
EN_MSG=$(grep -c 'A reason is required for cash in/out.' /tmp/t1_uw3_resp.html)
if [ "$JA_MSG" -ge 1 ] && [ "$EN_MSG" -ge 1 ]; then
  ok "UW3-03 a register refusal reads in the account's language (JA, then EN)"
else ng "UW3-03 register refusal language (ja=$JA_MSG en=$EN_MSG)"; fi

lang_post ja /admin
get /admin/no-such-page-uw3 /tmp/t1_uw3_404ja.html
lang_post en /admin
get /admin/no-such-page-uw3 /tmp/t1_uw3_404en.html
rm -f /tmp/t1_uw3_anon.txt
curl -s -c /tmp/t1_uw3_anon.txt $BASE/admin/no-such-page-uw3 -o /tmp/t1_uw3_404anon.html
curl -s -b /tmp/t1_uw3_anon.txt -c /tmp/t1_uw3_anon.txt $BASE/admin -o /tmp/t1_uw3_login.html
C=$(csrf /tmp/t1_uw3_login.html)
curl -s -b /tmp/t1_uw3_anon.txt -c /tmp/t1_uw3_anon.txt -o /dev/null -X POST $BASE/admin/lang \
  -H "Referer: $BASE/admin" --data-urlencode "lang=ja" --data-urlencode "$CTF=$C"
curl -s -b /tmp/t1_uw3_anon.txt $BASE/admin/no-such-page-uw3 -o /tmp/t1_uw3_404anonja.html
if has 'ページが見つかりません' /tmp/t1_uw3_404ja.html && has 'Page not found' /tmp/t1_uw3_404en.html \
   && has 'Page not found' /tmp/t1_uw3_404anon.html && has 'ページが見つかりません' /tmp/t1_uw3_404anonja.html \
   && has '<html lang="ja"' /tmp/t1_uw3_404ja.html; then
  ok "UW3-04 the 404 page follows the account, and a signed-out visitor's sign-in language"
else ng "UW3-04 error page language"; fi
if grep -q 'text.err_server_heading' "$ROOT/app/src/controllers/staff/mod.rs" \
   && grep -q 'msg_kitchen_forbidden' "$ROOT/app/src/controllers/staff/kitchen.rs" \
   && grep -q 'msg_service_forbidden' "$ROOT/app/src/controllers/staff/service.rs"; then
  ok "UW3-04 the 500 page and the 403 messages come from the catalogue"
else ng "UW3-04 500/403 catalogue"; fi

echo "== X1 glossary and data"
BAD=$(python3 - "$ROOT/app/src/staff_text.rs" <<'EOF'
import re, sys
src = open(sys.argv[1], encoding="utf-8").read()
ja = re.findall(r'p\(\s*"(?:[^"\\]|\\.)*",\s*"((?:[^"\\]|\\.)*)"', src)
bad = [r"カテゴリ(?!ー)", r"注文済(?!み)", r"提供済(?!み)", r"受取済(?!み)", r"至急", r"ドロア"]
hits = [(b, s) for s in ja for b in bad if re.search(b, s)]
print(len(hits)); [print(" ", b, s[:60]) for b, s in hits[:5]]
EOF
)
[ "$(echo "$BAD" | head -1)" = "0" ] && ok "UW3-06 no replaced glossary form remains in the JA catalogue" \
  || { ng "UW3-06 replaced forms remain"; echo "$BAD"; }

lang_post ja /admin
CAT=$(create_category $J "UW3 Cat $RUN" "UW3 Cat EN $RUN")
ITEM=$(create_item $J "$CAT" "UW3 English Name $RUN" "UW3 English Name EN $RUN" 300 10 kitchen)
get "/admin/items?q=UW3+English+Name+$RUN" /tmp/t1_uw3_items.html
if has "UW3 English Name $RUN" /tmp/t1_uw3_items.html && has '<html lang="ja"' /tmp/t1_uw3_items.html; then
  ok "UW3-07 an English menu name stays as typed on a JA screen"
else ng "UW3-07 typed data on a JA screen"; fi

echo "== X1 lint G7"
python3 "$ROOT/scripts/lint_templates.py" > /tmp/t1_uw3_lint.txt 2>&1 && R1=0 || R1=1
PROBE="$ROOT/views/staff/parts/zz_uw3_probe.html"
printf '<p>Hard coded words</p>\n<input placeholder="Search here">\n<p>{{ text.ui_audit_intro }} TIMuRu CSV</p>\n' > "$PROBE"
python3 "$ROOT/scripts/lint_templates.py" > /tmp/t1_uw3_lint2.txt 2>&1 && R2=0 || R2=1
rm -f "$PROBE"
if grep -q 'lint_templates.py' "$ROOT/scripts/check.sh" && [ $R1 = 0 ] && [ $R2 = 1 ] \
   && grep -q 'zz_uw3_probe.html.*Hard' /tmp/t1_uw3_lint2.txt && grep -q 'zz_uw3_probe.html.*Search' /tmp/t1_uw3_lint2.txt \
   && ! grep -q 'zz_uw3_probe.html:3' /tmp/t1_uw3_lint2.txt; then
  ok "UW3-09 G7 runs in check.sh: the tree passes, a hard-coded probe fails"
else ng "UW3-09 lint G7 (tree=$R1 probe=$R2)"; head -5 /tmp/t1_uw3_lint2.txt; fi
if grep -q 'placeholder|aria-label|title|alt|data-label|data-confirm' "$ROOT/scripts/lint_templates.py" \
   && grep -q 'hx-confirm' <(sed -n '/^G7_ATTRS/,/)/p' "$ROOT/scripts/lint_templates.py"); then
  ok "UW3-10 G7 covers placeholder, aria-label, title, alt, data-label, data-confirm* and hx-confirm; {{ }} values and allowlisted words pass"
else ng "UW3-10 G7 attribute coverage"; fi

echo "== X1 CSV and audit filter"
curl -s -b $J "$BASE/admin/audit/export" | head -1 > /tmp/t1_uw3_csvhead.txt
if grep -q 'timestamp_jst,staff,action,target_type,target_id,detail' /tmp/t1_uw3_csvhead.txt; then
  ok "UW3-12 CSV headers stay English on a JA account (UQ3-7 (b))"
else ng "UW3-12 CSV header $(cat /tmp/t1_uw3_csvhead.txt)"; fi
get /admin/audit /tmp/t1_uw3_auditja.html
if has '<option value="order"[^>]*>注文<' /tmp/t1_uw3_auditja.html || grep -qP '<option value="order"[^>]*>注文</option>' /tmp/t1_uw3_auditja.html; then
  if grep -qP '<option value="register"[^>]*>レジ' /tmp/t1_uw3_auditja.html; then
    ok "UW3-13 the audit kind-of-action names are catalogued (JA)"
  else ng "UW3-13 register family name"; fi
else ng "UW3-13 audit family names"; grep -o '<option value="order"[^<]*' /tmp/t1_uw3_auditja.html | head -2; fi

echo "== M8 the audit log in sentences"
# A visit and an order of the suite branch for the audit rows to
# name (a fresh branch has none): a scanned table and its order.
UW3_TOKEN=$(create_table $J "UW3-M8-$RUN")
rm -f /tmp/t1_uw3_m8.txt; curl -s -c /tmp/t1_uw3_m8.txt -o /dev/null $BASE/t/$UW3_TOKEN
UW3_SID=$(db1 "SELECT s.id FROM table_sessions s JOIN dining_tables d ON d.id = s.table_id WHERE d.label = 'UW3-M8-$RUN' ORDER BY s.id DESC LIMIT 1")
db "INSERT INTO orders (kind, table_session_id, status, total_yen, branch_id) VALUES ('dine_in', $UW3_SID, 'placed', 300, $SUITE_BID)" >/dev/null
SID=$(db1 "SELECT s.id FROM table_sessions s JOIN dining_tables d ON d.id = s.table_id WHERE s.branch_id = $SUITE_BID ORDER BY s.id DESC LIMIT 1")
TLABEL=$(db1 "SELECT d.label FROM table_sessions s JOIN dining_tables d ON d.id = s.table_id WHERE s.id = $SID")
OID=$(db1 "SELECT id FROM orders WHERE branch_id = $SUITE_BID ORDER BY id DESC LIMIT 1")
DEAD=$(db1 "SELECT coalesce(max(id), 0) + 100000 FROM menu_items")
db "INSERT INTO staff_audit_logs (staff_id, action, target_type, target_id, detail) VALUES
  ($ADMIN_ID, 'billing.counter_payment', 'table_session', $SID, 'cash 2754 tendered 3000 change 246'),
  ($ADMIN_ID, 'billing.discount', 'table_session', $SID, 'percent 10 -> 130 yen'),
  ($ADMIN_ID, 'order.cancel', 'order', $OID, 'uw3-$RUN'),
  ($ADMIN_ID, 'register.close', 'register', NULL, 'close 2026-12-12: expected ￥23,700, counted ￥23,700, difference ￥0'),
  ($ADMIN_ID, 'menu_item.image', 'menu_item', $DEAD, 'x.jpg'),
  ($ADMIN_ID, 'uw3.made_up', NULL, NULL, 'uw3-$RUN odd detail')" >/dev/null
lang_post en /admin
get "/admin/audit" /tmp/t1_uw3_auden.html
lang_post ja /admin
get "/admin/audit" /tmp/t1_uw3_audja.html
TE=$(text_of /tmp/t1_uw3_auden.html); TJ=$(text_of /tmp/t1_uw3_audja.html)
c=0
echo "$TE" | grep -q "took a cash payment on the bill of Table $TLABEL — " && c=$((c+1))
echo "$TE" | grep -q "set a bill discount on the bill of Table $TLABEL — 10% (" && c=$((c+1))
echo "$TE" | grep -q "cancelled order #$OID" && c=$((c+1))
echo "$TE" | grep -q "closed the day (Z) for 2026-12-12 — expected ￥23,700, counted ￥23,700, difference ￥0" && c=$((c+1))
j=0
echo "$TJ" | grep -q "で現金の支払いを受けました — " && j=$((j+1))
echo "$TJ" | grep -q "に伝票割引を設定しました — 10%" && j=$((j+1))
echo "$TJ" | grep -q "注文 #$OID をキャンセルしました\|注文 #${OID}をキャンセルしました" && j=$((j+1))
echo "$TJ" | grep -q "の精算（Z）を行いました — " && j=$((j+1))
if [ $c = 4 ] && [ $j = 4 ]; then
  ok "UW3-21 cash payment, bill discount, order cancel and day close each read as one sentence (EN and JA)"
else ng "UW3-21 sentences (en $c/4, ja $j/4)"; fi
if echo "$TE" | grep -q "uploaded a photo for item #$DEAD"; then
  ok "UW3-24 a deleted target shows its kind and number"
else ng "UW3-24 deleted target"; fi
if grep -q 'audit-fallback' /tmp/t1_uw3_auden.html && echo "$TE" | grep -q "uw3-$RUN odd detail" \
   && grep -q 'uw3.made_up' /tmp/t1_uw3_auden.html; then
  ok "UW3-23 an unknown action renders the fallback row without an error"
else ng "UW3-23 fallback row"; fi
if grep -q '<span class="audit-code">[^<]*billing.counter_payment' /tmp/t1_uw3_auden.html \
   && curl -s -b $J "$BASE/admin/audit/export" | grep -q ",billing.counter_payment,table_session,$SID,cash 2754 tendered 3000 change 246"; then
  ok "UW3-25 the code and target stay on the second line and in the CSV rows unchanged"
else ng "UW3-25 code line / CSV row"; fi
FB=$(grep -c 'audit-fallback' /tmp/t1_uw3_auden.html)
if [ "$FB" = "1" ]; then
  ok "UW3-22 every action on the first page except the probe has a sentence template"
else ng "UW3-22 fallback rows on the first page: $FB"; grep -o 'audit-code">[^<]*' /tmp/t1_uw3_auden.html | head -60 | sort | uniq -c | sort -rn | head; fi
T=$(curl -s -b $J -o /dev/null -w '%{time_total}' "$BASE/admin/audit")
if awk "BEGIN{exit !($T < 1.5)}" && grep -q 'ANY(' "$ROOT/app/src/services/audit_text.rs" \
   && [ "$(grep -c 'audit_text::resolve' "$ROOT/app/src/controllers/staff/audit.rs")" = "1" ]; then
  ok "UW3-26 the 50-row page renders in ${T}s with targets resolved one batch per kind"
else ng "UW3-26 audit page speed/batching (${T}s)"; fi

echo "== M9 the closing check"
lang_post en /admin
db "INSERT INTO register_closings (business_date, kind, float_yen, cash_sales_yen, cash_in_yen, cash_out_yen, cash_refunds_yen,
  card_sales_yen, komoju_sales_yen, gross_sales_yen, refunds_yen, net_sales_yen, expected_yen, counted_yen, difference_yen,
  open_sessions, staff_id, branch_id, tax_rows)
  VALUES ('$FIXDATE', 'close', 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, $ADMIN_ID, $SUITE_BID, '[]')" >/dev/null
get "/admin/reports?date=$FIXDATE" /tmp/t1_uw3_rep1.html
lang_post ja /admin
get "/admin/reports?date=$FIXDATE" /tmp/t1_uw3_rep1ja.html
if has 'Matches the closing' /tmp/t1_uw3_rep1.html && has '精算と一致' /tmp/t1_uw3_rep1ja.html \
   && ! has 'Changed after the close' /tmp/t1_uw3_rep1.html; then
  ok "UW3-29 a closed date with no later change shows ✓ Matches the closing / 精算と一致"
else ng "UW3-29 matches mark"; fi
lang_post en /admin
db "UPDATE register_closings SET gross_sales_yen = 1200, net_sales_yen = 1200, card_sales_yen = 1200
    WHERE branch_id = $SUITE_BID AND business_date = '$FIXDATE'" >/dev/null
get "/admin/reports?date=$FIXDATE" /tmp/t1_uw3_rep2.html
R2=$(text_of /tmp/t1_uw3_rep2.html)
if has 'Changed after the close' /tmp/t1_uw3_rep2.html && echo "$R2" | grep -q 'Gross sales ￥1,200 ￥0 ￥-1,200' \
   && echo "$R2" | grep -q 'Card sales ￥1,200 ￥0 ￥-1,200' && ! echo "$R2" | grep -q 'Cash sales ￥0 ￥0' \
   && grep -q "href=\"/admin/audit?[^\"]*$FIXDATE" /tmp/t1_uw3_rep2.html \
   && grep -qP 'Gross sales.{0,400}￥1,200' /tmp/t1_uw3_rep2.html; then
  ok "UW3-30 a differing close shows ⚠ with figure, certified, live and difference; headline keeps the certified value; audit link for the date"
else ng "UW3-30 changed mark"; echo "$R2" | grep -o 'Changed after the close.\{0,300\}' | head -1; grep -o 'href="/admin/audit[^"]*' /tmp/t1_uw3_rep2.html | head -2; fi
# The latest past date with no close on branch 1 (a fixed date
# stops qualifying once a later run closes it).
UNCLOSED=$(db1 "SELECT d::date FROM generate_series('$(biz_today $SUITE_BID)'::date - 1, '$(biz_today $SUITE_BID)'::date - 400, interval '-1 day') d WHERE NOT EXISTS (SELECT 1 FROM register_closings WHERE branch_id = $SUITE_BID AND business_date = d::date AND kind = 'close') LIMIT 1")
get "/admin/reports?date=$UNCLOSED" /tmp/t1_uw3_rep3.html
OPEN12=$(db1 "SELECT count(*) FROM register_closings WHERE branch_id = $SUITE_BID AND business_date = '$UNCLOSED' AND kind = 'close'")
if [ "$OPEN12" = "0" ] && ! has 'closing-check' /tmp/t1_uw3_rep3.html; then
  ok "UW3-31 an unclosed date shows no mark"
else ng "UW3-31 unclosed date (closes=$OPEN12)"; fi

result
