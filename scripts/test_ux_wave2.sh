#!/bin/bash
# UX Wave 2 (workbook: docs/workbooks/WORKBOOK_UX_WAVE2.md).
# Batch A: one feedback system (X3), number fields (X4),
# empty states that lead (X7). Batch B: the payment panel
# (C1), Take payment on the floor tile (C3), Popular today
# (C6). Batch C: board presets (K6), grouped Home with
# badges (M1), the sold-outs list (M6). Markup, catalogue
# and server checks; the timing,
# keypad and placement checks run in the browser rig.
BASE=http://127.0.0.1:3200
. "$(dirname "$0")/lib.sh"
ROOT=$(cd "$(dirname "$0")/.." && pwd)

J=/tmp/t1_uw2_admin.txt
ORIG_LANG=$(db1 "SELECT COALESCE(lang, '') FROM staff WHERE email = '$ADMIN_EMAIL'")
restore_lang() {
  if [ -z "$ORIG_LANG" ]; then
    db "UPDATE staff SET lang = NULL WHERE email = '$ADMIN_EMAIL'" >/dev/null
  else
    db "UPDATE staff SET lang = '$ORIG_LANG' WHERE email = '$ADMIN_EMAIL'" >/dev/null
  fi
}
trap restore_lang EXIT

has() { grep -q -- "$1" "$2"; }
get() { curl -s -b "$J" "$BASE$1" -o "$2"; }
lang_post() { # lang referrer-path
  curl -s -b "$J" "$BASE$2" -o /tmp/t1_uw2_page.html
  local C=$(csrf /tmp/t1_uw2_page.html)
  curl -s -b "$J" -c "$J" -o /dev/null -w '%{http_code}' -X POST $BASE/admin/lang \
    -H "Referer: $BASE$2" --data-urlencode "lang=$1" --data-urlencode "$CTF=$C"
}

admin_login $J
lang_post en /admin >/dev/null

echo "== X3 one feedback system =="
get /admin /tmp/t1_uw2_home.html
if has 'data-toast-host' /tmp/t1_uw2_home.html \
   && has "data-toast-conn-error=\"Couldn&#39;t reach the server. Nothing was changed.\"" /tmp/t1_uw2_home.html \
   && has 'data-toast-dismiss="Dismiss"' /tmp/t1_uw2_home.html; then
  ok "UW2-04 the toast host carries the connection and dismiss texts (EN)"
else ng "UW2-04 toast host (EN)"; grep -o 'admin-toast-host[^>]*' /tmp/t1_uw2_home.html | head -1; fi

get "/admin/content/shop?saved=1" /tmp/t1_uw2_shop.html
if has '<p class="admin-flash" role="status" data-toast>Saved.</p>' /tmp/t1_uw2_shop.html; then
  ok "UW2-01 a save result renders as a toast line (role=status, data-toast)"
else ng "UW2-01 save toast line"; grep -o '<p class="admin-flash[^<]*' /tmp/t1_uw2_shop.html | head -2; fi

if grep -q 'oob_flash' "$ROOT/app/src/controllers/staff/mod.rs" \
   && ! grep -rq --exclude=mod.rs 'hx-swap-oob=\\"true\\"><p class=\\"' "$ROOT/app/src/controllers/staff/"; then
  ok "UW2-03 every out-of-band success flash goes through oob_flash (errors stay inline, role=alert)"
else ng "UW2-03 hand-built oob flashes remain"; fi

echo "== X4 number fields =="
N=$(grep -rl 'type="number"' "$ROOT/views/staff" | wc -l)
[ "$N" = "0" ] && ok "UW2-07 no staff template has type=number" || ng "UW2-07 $N templates still use type=number"

Y=$(grep -rho '<input data-yen[^>]*' "$ROOT/views/staff" | wc -l)
NY=$(grep -rho '<input data-yen[^>]*' "$ROOT/views/staff" | grep -c 'inputmode="numeric"')
if [ "$Y" -ge 12 ] && [ "$Y" = "$NY" ]; then
  ok "UW2-08 $Y yen fields carry data-yen and the numeric keyboard"
else ng "UW2-08 yen fields: $Y marked, $NY numeric"; fi

if grep -q 'aria-label="{{ text.register_qty_decrease_label }}"' "$ROOT/views/staff/parts/item_sheet.html" \
   && grep -q 'aria-label="{{ text.register_qty_increase_label }}"' "$ROOT/views/staff/pages/counter_entry_item.html" \
   && ! grep -rq 'aria-label="[+-]"' "$ROOT/views/staff"; then
  ok "UW2-10 every stepper button has a catalogued name"
else ng "UW2-10 stepper names"; fi

echo "== X7 empty states =="
get "/admin/orders?q=zzuw2nomatch" /tmp/t1_uw2_board.html
if has 'No orders match.' /tmp/t1_uw2_board.html && ! has 'Clear the filters' /tmp/t1_uw2_board.html; then
  ok "UW2-12 board empty (search only): catalogue text, no Clear link"
else ng "UW2-12 board empty EN"; fi
get "/admin/orders?kind=takeout&q=zzuw2nomatch" /tmp/t1_uw2_board2.html
if has 'No orders match.' /tmp/t1_uw2_board2.html && has '<a href="/admin/orders">Clear the filters</a>' /tmp/t1_uw2_board2.html; then
  ok "UW2-13 board empty with a filter offers Clear the filters"
else ng "UW2-13 board Clear link"; fi
get "/admin/options?q=zzuw2nomatch" /tmp/t1_uw2_opts.html
if has 'No option groups match.' /tmp/t1_uw2_opts.html && has 'href="/admin/options/new">New option group' /tmp/t1_uw2_opts.html; then
  ok "UW2-13 options empty offers New option group"
else ng "UW2-13 options empty"; fi

lang_post ja /admin >/dev/null
get "/admin/orders?kind=takeout&q=zzuw2nomatch" /tmp/t1_uw2_board_ja.html
get "/admin/options?q=zzuw2nomatch" /tmp/t1_uw2_opts_ja.html
get "/admin/audit?q=zzuw2nomatch" /tmp/t1_uw2_audit_ja.html
get "/admin/content/shop?saved=1" /tmp/t1_uw2_shop_ja.html
if has '該当する注文はありません。' /tmp/t1_uw2_board_ja.html && has '絞り込みを解除' /tmp/t1_uw2_board_ja.html \
   && has '該当するオプションはありません。' /tmp/t1_uw2_opts_ja.html && has 'オプションを追加' /tmp/t1_uw2_opts_ja.html \
   && has '該当する記録はありません。' /tmp/t1_uw2_audit_ja.html; then
  ok "UW2-12 empty states render in JA (board, options, audit)"
else ng "UW2-12 JA empty states"; fi
if has 'data-toast>保存しました。</p>' /tmp/t1_uw2_shop_ja.html \
   && has 'data-toast-conn-error="サーバーに接続できませんでした。変更は行われていません。"' /tmp/t1_uw2_shop_ja.html; then
  ok "UW2-01/04 toast texts in JA"
else ng "UW2-01/04 JA toast texts"; fi
lang_post en /admin >/dev/null

LEFT=$(grep -rn 'class="admin-empty[^"]*">[A-Z]' "$ROOT/views/staff" | wc -l)
[ "$LEFT" = "0" ] && ok "UW2-12 no English literal empty state left in staff templates" \
  || { ng "UW2-12 $LEFT English empty states left"; grep -rn 'class="admin-empty[^"]*">[A-Z]' "$ROOT/views/staff" | head -3; }

echo "== Batch B setup =="
RUN=$(date +%Y%m%d-%H%M%S)
spost() { # url referrer-page [data args...]
  local url=$1 ref=$2; shift 2
  curl -s -b "$J" "$BASE$ref" -o /tmp/t1_uw2_spage.html
  local C=$(csrf /tmp/t1_uw2_spage.html)
  curl -s -b "$J" -c "$J" -D /tmp/t1_uw2_shdr.txt -o /tmp/t1_uw2_sresp.html -w '%{http_code}' -X POST "$BASE$url" "$@" --data-urlencode "$CTF=$C"
}
cpost() { # jar url referrer-page [data args...]
  local jar=$1 url=$2 ref=$3; shift 3
  curl -s -b "$jar" "$BASE$ref" -o /tmp/t1_uw2_cpage.html
  local C=$(csrf /tmp/t1_uw2_cpage.html)
  curl -s -b "$jar" -c "$jar" -o /tmp/t1_uw2_cresp.html -w '%{http_code}' -X POST "$BASE$url" "$@" --data-urlencode "$CTF=$C" $(order_confirm "$url" /tmp/t1_uw2_cpage.html)
}
CUR_SID=""
new_session() { # label jarfile
  local TOKEN_X=$(create_table $J "$1")
  curl -s -c $2 -o /dev/null $BASE/t/$TOKEN_X
  local TID=$(db1 "SELECT id FROM dining_tables WHERE label = '$1' ORDER BY id DESC LIMIT 1")
  CUR_SID=$(db1 "SELECT id FROM table_sessions WHERE table_id = $TID ORDER BY id DESC LIMIT 1")
}
order() { # jar item qty
  cpost $1 "/item/$2/add" "/item/$2" --data-urlencode "quantity=$3" >/dev/null
  cpost $1 /order /cart >/dev/null
}
CAT=$(create_category $J "T1 UW2 $RUN" "T1 UW2 $RUN")
PA=$(create_item $J "$CAT" "T1 UW2 Alpha $RUN" "T1 UW2 Alpha EN $RUN" 800 10 kitchen)
PB=$(create_item $J "$CAT" "T1 UW2 Beta $RUN" "T1 UW2 Beta EN $RUN" 500 10 kitchen)
[ -n "$PA" ] && [ -n "$PB" ] && ok "setup items created" || ng "setup items created"

echo "== C3 Take payment on the floor tile =="
JB=/tmp/t1_uw2_bill.txt; new_session "T1UW2B-$RUN" $JB; SID_B=$CUR_SID
order $JB $PA 1
cpost $JB /bill/request /bill >/dev/null
JO=/tmp/t1_uw2_open.txt; new_session "T1UW2O-$RUN" $JO; SID_O=$CUR_SID
order $JO $PB 1
curl -s -b $J -H "HX-Request: true" "$BASE/admin/billing?view=tiles" -o /tmp/t1_uw2_tiles.html
python3 - "$SID_B" "$SID_O" <<'PY' > /tmp/t1_uw2_tilecheck.txt
import re,sys
html=open('/tmp/t1_uw2_tiles.html').read()
b,o=sys.argv[1],sys.argv[2]
def tile(sid):
    i=html.find('/admin/billing/%s"'%sid)
    if i<0: return ''
    start=html.rfind('class="billing-tile',0,i)
    end=html.find('data-table-id',i)
    nxt=html.find('class="billing-tile tile-',i)
    return html[start:nxt if nxt>0 else len(html)]
tb,to=tile(b),tile(o)
print('bill_has_pay', 'href="/admin/billing/%s#bill-pay"'%b in tb and 'Take payment' in tb)
print('open_has_pay', 'Take payment' in to or '#bill-pay' in to)
print('nested_a', bool(re.search(r'<a [^>]*>(?:(?!</a>).)*<a ',html,re.S)))
PY
if grep -q "bill_has_pay True" /tmp/t1_uw2_tilecheck.txt && grep -q "open_has_pay False" /tmp/t1_uw2_tilecheck.txt; then
  ok "UW2-25/26 a Bill requested tile has Take payment to #bill-pay; an Occupied tile has none"
else ng "UW2-25 Take payment"; cat /tmp/t1_uw2_tilecheck.txt; fi
grep -q "nested_a False" /tmp/t1_uw2_tilecheck.txt && ok "UW2-27 no link inside a link on the floor" || ng "UW2-27 nested link"

echo "== C1 payment panel (S-12) =="
curl -s -b $J "$BASE/admin/billing/$SID_B" -o /tmp/t1_uw2_bill.html
if has 'data-pay-panel' /tmp/t1_uw2_bill.html && has '>To collect<' /tmp/t1_uw2_bill.html \
   && has 'data-pay-collect aria-live="polite">￥800<' /tmp/t1_uw2_bill.html \
   && has 'data-pay-submit' /tmp/t1_uw2_bill.html && has 'data-text-short="Short by {}"' /tmp/t1_uw2_bill.html \
   && has '<summary>Pay part of the bill</summary>' /tmp/t1_uw2_bill.html && has 'id="bill-pay"' /tmp/t1_uw2_bill.html; then
  ok "UW2-14 the bill shows the panel: To collect ¥800, toggles' texts, part-pay disclosure, record button"
else ng "UW2-14 panel markup"; fi
spost "/admin/billing/$SID_B/pay" "/admin/billing/$SID_B" --data-urlencode "method=cash" --data-urlencode "tendered_yen=500" >/dev/null
[ "$(db1 "SELECT count(*) FROM payments WHERE table_session_id = $SID_B")" = "0" ] \
  && ok "UW2-17 a crafted short cash tender is still refused by the server" || ng "UW2-17 short tender recorded"
spost "/admin/billing/$SID_B/pay" "/admin/billing/$SID_B" --data-urlencode "method=card_external" --data-urlencode "amount_yen=300" >/dev/null
P1=$(db1 "SELECT COALESCE(sum(amount_yen),0) FROM payments WHERE table_session_id = $SID_B AND status = 'captured'")
ST=$(db1 "SELECT status FROM table_sessions WHERE id = $SID_B")
curl -s -b $J "$BASE/admin/billing/$SID_B" -o /tmp/t1_uw2_bill2.html
if [ "$P1" = "300" ] && [ "$ST" = "bill_requested" ] && has 'data-pay-collect aria-live="polite">￥500<' /tmp/t1_uw2_bill2.html; then
  ok "UW2-19 part payment ¥300 by card leaves ¥500 to collect; the session stays open (DV-20)"
else ng "UW2-19 part payment (paid $P1, state $ST)"; fi
spost "/admin/billing/$SID_B/pay" "/admin/billing/$SID_B" --data-urlencode "method=cash" --data-urlencode "tendered_yen=1000" >/dev/null
[ "$(db1 "SELECT status FROM table_sessions WHERE id = $SID_B")" = "closed" ] \
  && ok "UW2-20 the rest in cash closes the bill as before" || ng "UW2-20 cash close"

echo "== C1 payment panel (S-08 Pay now) =="
curl -s -b $J "$BASE/admin/counter-entry?mode=takeout" -o /tmp/t1_uw2_reg.html
if has 'data-pay-panel data-method-field="pay_method" data-collect-yen=' /tmp/t1_uw2_reg.html \
   && has 'id="pos-pay-change"' /tmp/t1_uw2_reg.html; then
  ok "UW2-21 the register's Pay now fields are the payment panel"
else ng "UW2-21 Pay now panel markup"; fi

echo "== C6 Popular today =="
JP=/tmp/t1_uw2_pop.txt; new_session "T1UW2P-$RUN" $JP
order $JP $PA 20; order $JP $PA 20; order $JP $PB 20; order $JP $PB 10
popular_names() {
  curl -s -b $J "$BASE/admin/counter-entry?mode=takeout" -o /tmp/t1_uw2_reg2.html
  python3 - <<'PY'
import re
h=open('/tmp/t1_uw2_reg2.html').read()
m=re.search(r'data-pos-popular.*?</section>',h,re.S)
print('\n'.join(re.findall(r'data-name="([^"]*)"',m.group(0))) if m else '')
PY
}
NAMES=$(popular_names)
IA=$(echo "$NAMES" | grep -n "T1 UW2 Alpha EN $RUN" | cut -d: -f1)
IB=$(echo "$NAMES" | grep -n "T1 UW2 Beta EN $RUN" | cut -d: -f1)
CNT=$(echo "$NAMES" | grep -c .)
if [ -n "$IA" ] && [ -n "$IB" ] && [ "$IA" -lt "$IB" ] && [ "$CNT" -le 8 ]; then
  ok "UW2-29/36 Popular today lists Alpha (40) before Beta (30), at most 8 tiles ($CNT)"
else ng "UW2-29 popular order (Alpha $IA, Beta $IB, $CNT tiles)"; echo "$NAMES" | head -10; fi
spost "/admin/items/$PA/sold-out" "/admin/items" --data-urlencode "sold_out=true" >/dev/null
NAMES=$(popular_names)
if ! echo "$NAMES" | grep -q "T1 UW2 Alpha EN $RUN" && echo "$NAMES" | grep -q "T1 UW2 Beta EN $RUN"; then
  ok "UW2-31 a sold-out item leaves the Popular row"
else ng "UW2-31 sold-out item still popular"; fi
# Beta is this run's own item: cancelling every order that holds it
# leaves it with nothing sold today.
db "UPDATE orders SET status = 'cancelled' WHERE id IN (SELECT order_id FROM order_items WHERE item_id = $PB)" >/dev/null
NAMES=$(popular_names)
! echo "$NAMES" | grep -q "T1 UW2 Beta EN $RUN" && ok "UW2-30 cancelled orders do not count" || ng "UW2-30 cancelled orders still count"
echo "== Batch B: the rest of Popular today =="
# UW2-32: an earlier business day does not count. Epsilon sells
# 60 (more than anything else this run), then its order is moved
# two days back; Zeta sells 45 today as the control.
PE=$(create_item $J "$CAT" "T1 UW2 Epsilon $RUN" "T1 UW2 Epsilon EN $RUN" 300 10 kitchen)
PZ=$(create_item $J "$CAT" "T1 UW2 Zeta $RUN" "T1 UW2 Zeta EN $RUN" 300 10 kitchen)
JE=/tmp/t1_uw2_e.txt; new_session "T1UW2E-$RUN" $JE
# A guest line takes at most 20, so the sales go in several orders.
order $JE $PE 20; order $JE $PE 20; order $JE $PE 20
db "UPDATE orders SET created_at = created_at - interval '2 days' WHERE id IN (SELECT order_id FROM order_items WHERE item_id = $PE)" >/dev/null
order $JE $PZ 20; order $JE $PZ 20; order $JE $PZ 5
NAMES=$(popular_names)
if echo "$NAMES" | grep -q "T1 UW2 Zeta EN $RUN" && ! echo "$NAMES" | grep -q "T1 UW2 Epsilon EN $RUN"; then
  ok "UW2-32 an earlier day's sale does not count (Epsilon 60, two days back, absent; Zeta 45 today listed)"
else ng "UW2-32 earlier day ($NAMES)"; fi
# UW2-32/33: another branch's sales do not count, and a branch with
# no sale today shows no row at all (no heading, no empty box).
QB=$(db1 "SELECT b.id FROM branches b WHERE b.id <> 1 AND b.is_active AND NOT EXISTS (SELECT 1 FROM orders o WHERE o.branch_id = b.id AND o.created_at > now() - interval '3 days') ORDER BY b.id LIMIT 1")
# With every older fixture branch retired by cleanup_fixtures, make a
# quiet one (its stamped name lets the next cleanup retire it too).
if [ -z "$QB" ]; then
  QB=$(db1 "INSERT INTO branches (name, public_code) VALUES ('UW2-Quiet-$RUN', 'tmp-$RUN') RETURNING id")
  db "UPDATE branches SET public_code = 'b' || id WHERE id = $QB" >/dev/null
  # Takeout is off by default, and the register needs it on here.
  db "INSERT INTO shop_profile (id, branch_id, shop_name, takeout_enabled) SELECT (SELECT COALESCE(MAX(id), 0) + 1 FROM shop_profile), $QB, 'UW2-Quiet', true;
      INSERT INTO printer_settings (id, branch_id) SELECT (SELECT COALESCE(MAX(id), 0) + 1 FROM printer_settings), $QB" >/dev/null
fi
if [ -n "$QB" ]; then
  spost /admin/branch /admin --data-urlencode "branch_id=$QB" >/dev/null
  curl -s -b $J "$BASE/admin/counter-entry?mode=takeout" -o /tmp/t1_uw2_reg_qb.html
  spost /admin/branch /admin --data-urlencode "branch_id=$SUITE_BID" >/dev/null
  if has "<option value=\"$QB\" selected" /tmp/t1_uw2_reg_qb.html && has 'data-pos-search' /tmp/t1_uw2_reg_qb.html \
     && ! has 'data-pos-popular' /tmp/t1_uw2_reg_qb.html \
     && ! has 'Popular today' /tmp/t1_uw2_reg_qb.html; then
    ok "UW2-32/33 after switching to branch $QB (no sale in 3 days; branch 1 has sales today) there is no Popular row and no heading"
  else ng "UW2-33 quiet branch $QB: not switched, or a Popular row shows"; grep -o "<option value=\"[0-9]*\" selected" /tmp/t1_uw2_reg_qb.html; fi
else ng "UW2-33 no quiet branch to test with"; fi
# UW2-35: a tile with options opens the item sheet; a tile
# without adds one line in place.
spost /admin/options /admin/options --data-urlencode "name=T1 UW2 Size $RUN" --data-urlencode "name_en=Size" >/dev/null
OG=$(db1 "SELECT id FROM option_groups WHERE name = 'T1 UW2 Size $RUN' ORDER BY id DESC LIMIT 1")
spost "/admin/options/$OG/values" "/admin/options/$OG/edit" --data-urlencode "name=Large" --data-urlencode "name_en=Large" \
  --data-urlencode "price_delta_yen=100" --data-urlencode "display_order=1" >/dev/null
spost "/admin/items/$PZ/options/attach" "/admin/items/$PZ/options" --data-urlencode "group_id=$OG" --data-urlencode "display_order=1" >/dev/null
curl -s -b $J "$BASE/admin/counter-entry?mode=takeout" -o /tmp/t1_uw2_reg_opt.html
python3 - "$PZ" "$PB" "$RUN" > /tmp/t1_uw2_tiles.txt <<'PY'
import re, sys
h = open('/tmp/t1_uw2_reg_opt.html').read()
m = re.search(r'data-pos-popular.*?</section>', h, re.S)
sec = m.group(0) if m else ''
z = re.search(r'<(a|form)[^>]*data-name="T1 UW2 Zeta EN %s"[^>]*>' % sys.argv[3], sec)
print(z.group(0) if z else 'NONE')
PY
ZT=$(cat /tmp/t1_uw2_tiles.txt)
if echo "$ZT" | grep -q "^<a .*hx-get=\"/admin/counter-entry/item/$PZ?mode=takeout" && echo "$ZT" | grep -q 'hx-target="#item-sheet"' \
   && grep -q "<form method=\"post\" action=\"/admin/counter-entry/item/$PG/add\"\|pos-tile-form" /tmp/t1_uw2_reg_opt.html; then
  ok "UW2-35 Zeta (has options) opens the item sheet from Popular; plain tiles post one line"
else ng "UW2-35 option tile: $ZT"; fi

echo "== X4 quantity fields, server parsers, test prints =="
# UW2-09: no quantity field carries the yen formatter.
BADQ=$(grep -rhoE '<input[^>]*name="(quantity|qty_[^"]*|stock_quantity|low_stock_threshold|initial_stock)"[^>]*>' "$ROOT/views/staff" | grep -c 'data-yen')
QN=$(grep -rhoE '<input[^>]*name="(quantity|qty_[^"]*)"[^>]*>' "$ROOT/views/staff" | grep -c 'inputmode="numeric"')
[ "$BADQ" = "0" ] && [ "$QN" -ge 5 ] && ok "UW2-09 $QN quantity fields are numeric text with no yen separators" \
  || ng "UW2-09 quantity fields with data-yen: $BADQ (numeric: $QN)"
# UW2-11: Wave 2 changed no server parser (only the client strips separators).
PCHG=$(git -C "$ROOT" diff 94291b0 -- app/src | grep -E '^[-+].*fn (parse_amount|parse_yen|empty_as_none_i64)' | wc -l)
[ "$PCHG" = "0" ] && ok "UW2-11 parse_amount, parse_yen and empty_as_none_i64 are unchanged since Wave 1" \
  || ng "UW2-11 a yen parser changed ($PCHG lines)"
# UW2-51: a failed test print never adds to the Printers badge.
curl -s -b $J "$BASE/admin" -o /tmp/t1_uw2_h51a.html
F0=$(grep -o '[0-9]* failed</span>' /tmp/t1_uw2_h51a.html | head -1 | grep -o '^[0-9]*'); F0=${F0:-0}
TJ=$(db1 "INSERT INTO print_jobs (target, kind, status, attempts, branch_id, last_error) VALUES ('kitchen', 'test', 'failed', 5, $SUITE_BID, 'T1 UW2 test print $RUN') RETURNING id")
curl -s -b $J "$BASE/admin" -o /tmp/t1_uw2_h51b.html
F1=$(grep -o '[0-9]* failed</span>' /tmp/t1_uw2_h51b.html | head -1 | grep -o '^[0-9]*'); F1=${F1:-0}
db "DELETE FROM print_jobs WHERE id = $TJ" >/dev/null
[ -n "$TJ" ] && [ "$F0" = "$F1" ] && ok "UW2-51 a failed test print leaves the Printers badge at $F1" \
  || ng "UW2-51 test print moved the badge ($F0 → $F1, job $TJ)"

lang_post ja /admin >/dev/null
curl -s -b $J "$BASE/admin/counter-entry?mode=takeout" -o /tmp/t1_uw2_reg_ja.html
if has '請求額' /tmp/t1_uw2_reg_ja.html && has 'data-text-short="{}不足"' /tmp/t1_uw2_reg_ja.html; then
  ok "UW2-21 the panel texts render in JA"
else ng "UW2-21 JA panel texts"; fi
lang_post en /admin >/dev/null

echo "== Batch C setup =="
make_role_account() { # tag role perms(csv) jar
  curl -s -b $J $BASE/admin/staff/new -o /tmp/t1_uw2_staffnew.html
  local c=$(csrf /tmp/t1_uw2_staffnew.html)
  curl -s -b $J -c $J -o /dev/null -X POST $BASE/admin/staff --data-urlencode "home_branch_id=$SUITE_BID" \
    --data-urlencode "display_name=UW2 $1 $RUN" --data-urlencode "email=uw2-$1-$RUN@example.com" \
    --data-urlencode "$PWF=Uw2Pass-$1-$RUN" --data-urlencode "$CTF=$c"
  db "UPDATE staff SET role = '$2', permissions = string_to_array('$3', ',') WHERE email = 'uw2-$1-$RUN@example.com'" >/dev/null
  staff_login $4 "uw2-$1-$RUN@example.com" "Uw2Pass-$1-$RUN"
}
JK=/tmp/t1_uw2_kitchen.txt; make_role_account kitchen kitchen "kitchen,orders" $JK
JC=/tmp/t1_uw2_cashier.txt; make_role_account cashier cashier "order_update,billing" $JC
PG=$(create_item $J "$CAT" "T1 UW2 Gamma $RUN" "T1 UW2 Gamma EN $RUN" 600 10 kitchen)
PD=$(create_item $J "$CAT" "T1 UW2 Delta $RUN" "T1 UW2 Delta EN $RUN" 400 10 kitchen)
JG=/tmp/t1_uw2_g.txt; new_session "T1UW2G-$RUN" $JG
order $JG $PG 1

echo "== K6 board presets =="
curl -s -b $J "$BASE/admin/orders" -o /tmp/t1_uw2_board_admin.html
curl -s -b $JK "$BASE/admin/orders" -o /tmp/t1_uw2_board_kitchen.html
if has 'data-board-presets data-role-preset="all"' /tmp/t1_uw2_board_admin.html \
   && grep -q 'data-board-row data-status="placed" data-kind="dine_in"' /tmp/t1_uw2_board_admin.html; then
  ok "UW2-37/40 rows carry status and kind; the owner account starts from All"
else ng "UW2-37/40 board preset markup"; fi
if has 'data-board-presets data-role-preset="kitchen"' /tmp/t1_uw2_board_kitchen.html \
   && has 'data-board-preset="kitchen" aria-pressed="true"' /tmp/t1_uw2_board_kitchen.html; then
  ok "UW2-38 a Kitchen-role account starts from the Kitchen preset"
else ng "UW2-38 kitchen role preset"; fi
grep -q 'data-board-section="calls"' "$ROOT/views/staff/parts/orders_board.html" \
  && ok "UW2-39 the staff-calls section is marked for the presets" || ng "UW2-39 calls marker"

echo "== M1 grouped Home with badges =="
curl -s -b $J "$BASE/admin" -o /tmp/t1_uw2_home2.html
HEADS=$(grep -o 'class="home-group-title" id="home-group-[0-9]*">[^<]*' /tmp/t1_uw2_home2.html | sed 's/.*">//' | paste -sd'|')
[ "$HEADS" = "Register|Sales|Products|Settings" ] && ok "UW2-45 Home groups follow the sidebar: $HEADS" || ng "UW2-45 groups: $HEADS"
TODAY="$(biz_date_of o.created_at $SUITE_BID) = $(biz_date_of 'now()' $SUITE_BID) AND o.branch_id = $SUITE_BID"
INFL=$(db1 "SELECT count(*) FROM orders o WHERE $TODAY AND o.status IN ('placed','cooking','ready')")
PLACED=$(db1 "SELECT count(*) FROM orders o WHERE $TODAY AND o.status = 'placed'")
if has "$INFL in flight</span>" /tmp/t1_uw2_home2.html && has "$PLACED new</span>" /tmp/t1_uw2_home2.html; then
  ok "UW2-47/49 Orders shows $INFL in flight and Kitchen $PLACED new (the board's own counts)"
else ng "UW2-47 badges (want $INFL in flight, $PLACED new)"; grep -o 'home-op-badge[^<]*<[^<]*<[^<]*' /tmp/t1_uw2_home2.html | head; fi
BILLS=$(db1 "SELECT count(*) FROM table_sessions s JOIN dining_tables t ON t.id = s.table_id WHERE t.branch_id = $SUITE_BID AND s.status = 'bill_requested'")
if [ "$BILLS" = "0" ]; then ! has 'waiting</span>' /tmp/t1_uw2_home2.html && ok "UW2-48 no Billing badge with no bill waiting" || ng "UW2-48 billing badge at 0"
else has "$BILLS waiting</span>" /tmp/t1_uw2_home2.html && ok "UW2-47 Billing shows $BILLS waiting" || ng "UW2-47 billing badge ($BILLS)"; fi
has '<span class="sr-only">, </span>' /tmp/t1_uw2_home2.html && ok "UW2-52 the badge is part of the tile's accessible name" || ng "UW2-52 badge name"
curl -s -b $J -H "HX-Request: true" "$BASE/admin/home/tiles" -o /tmp/t1_uw2_hometiles.html
if has 'id="home-groups" hx-get="/admin/home/tiles" hx-trigger="every 30s" data-poll' /tmp/t1_uw2_hometiles.html \
   && has "$INFL in flight</span>" /tmp/t1_uw2_hometiles.html; then
  ok "UW2-50 the badges refresh through /admin/home/tiles every 30 s (a polled region)"
else ng "UW2-50 home tiles fragment"; fi
curl -s -b $JC "$BASE/admin" -o /tmp/t1_uw2_home_cashier.html
CH=$(grep -o 'class="home-group-title" id="home-group-[0-9]*">[^<]*' /tmp/t1_uw2_home_cashier.html | sed 's/.*">//' | paste -sd'|')
CT=$(grep -o '<a class="home-op" href="[^"]*"' /tmp/t1_uw2_home_cashier.html | sed 's/.*href="//;s/"$//' | paste -sd' ')
# Phase 6 (SEC-4): the audit log needs `reports`, so a Cashier's
# Home no longer carries it (nor the Settings group it sat in).
if [ "$CH" = "Register" ] && echo "$CT" | grep -q "/admin/billing" && ! echo "$CT" | grep -q "/admin/orders" \
   && ! echo "$CT" | grep -q "/admin/audit"; then
  ok "UW2-46 a Cashier sees Register (order entry, held, billing) and no audit log: $CT"
else ng "UW2-46 cashier groups: $CH / $CT"; fi

echo "== M6 sold-outs list =="
db "UPDATE menu_items SET stock_quantity = 0 WHERE id = $PD" >/dev/null
curl -s -b $J "$BASE/admin/items/sold-outs" -o /tmp/t1_uw2_so.html
if has "name=\"w_$PG\" value=\"0\"" /tmp/t1_uw2_so.html && has "name=\"w_$PA\" value=\"1\"" /tmp/t1_uw2_so.html \
   && has "id=\"so-$PD\" checked disabled" /tmp/t1_uw2_so.html && ! has "name=\"w_$PD\"" /tmp/t1_uw2_so.html \
   && has 'Out of stock — adjust stock' /tmp/t1_uw2_so.html; then
  ok "UW2-53/55 the list shows each item's flag; a stock-0 item is ticked, locked and not posted"
else ng "UW2-53/55 list markup"; fi
A0=$(db1 "SELECT count(*) FROM staff_audit_logs WHERE action = 'menu_item.sold_out' AND target_id IN ($PA, $PG)")
CODE=$(spost /admin/items/sold-outs /admin/items/sold-outs --data-urlencode "w_$PG=0" --data-urlencode "s_$PG=1" --data-urlencode "w_$PA=1" --data-urlencode "w_$PB=0")
LOC=$(grep -io 'updated=[0-9]*' /tmp/t1_uw2_shdr.txt | head -1)
A1=$(db1 "SELECT count(*) FROM staff_audit_logs WHERE action = 'menu_item.sold_out' AND target_id IN ($PA, $PG)")
FG=$(db1 "SELECT is_sold_out FROM menu_items WHERE id = $PG"); FA=$(db1 "SELECT is_sold_out FROM menu_items WHERE id = $PA"); FB=$(db1 "SELECT is_sold_out FROM menu_items WHERE id = $PB")
if [ "$FG" = "t" ] && [ "$FA" = "f" ] && [ "$FB" = "f" ] && [ $((A1 - A0)) = "2" ] && [ "$LOC" = "updated=2" ]; then
  ok "UW2-54 one save: Gamma sold out, Alpha back on sale, Beta untouched; two audit rows"
else ng "UW2-54 save (G $FG, A $FA, B $FB, audit +$((A1 - A0)), $CODE $LOC)"; fi
curl -s -b $J "$BASE/admin/items/sold-outs?updated=2" -o /tmp/t1_uw2_so2.html
has 'data-toast>Changes saved: 2</p>' /tmp/t1_uw2_so2.html && ok "UW2-59 the save result is a toast" || ng "UW2-59 toast"
spost /admin/items/sold-outs /admin/items/sold-outs --data-urlencode "w_$PG=0" --data-urlencode "s_$PG=1" --data-urlencode "w_$PB=0" --data-urlencode "s_$PB=1" >/dev/null
FB2=$(db1 "SELECT is_sold_out FROM menu_items WHERE id = $PB")
curl -s -b $J "$BASE/admin/items/sold-outs?stale=1" -o /tmp/t1_uw2_so3.html
if [ "$FB2" = "f" ] && grep -qi 'location: /admin/items/sold-outs?stale=1' /tmp/t1_uw2_shdr.txt \
   && has 'Changed by someone else — reopen the list. Nothing was saved.' /tmp/t1_uw2_so3.html; then
  ok "UW2-56 a stale list (Gamma changed since it was loaded) saves nothing, not even Beta"
else ng "UW2-56 stale (Beta $FB2)"; fi
OTHER=$(db1 "SELECT id FROM menu_items WHERE branch_id NOT IN (1, $SUITE_BID) ORDER BY id DESC LIMIT 1")
if [ -n "$OTHER" ]; then
  CODE=$(spost /admin/items/sold-outs /admin/items/sold-outs --data-urlencode "w_$OTHER=0" --data-urlencode "s_$OTHER=1")
  FO=$(db1 "SELECT is_sold_out FROM menu_items WHERE id = $OTHER")
  [ "$CODE" = "404" ] && [ "$FO" = "f" ] && ok "UW2-57 another branch's item → 404, nothing changed" || ng "UW2-57 foreign item ($CODE, $FO)"
else ok "UW2-57 skipped: no item outside branch 1 and the suite branch"; fi
curl -s -b $JC "$BASE/admin/items/sold-outs" -o /tmp/t1_uw2_so_c.html -w '%{http_code}' > /tmp/t1_uw2_so_c.code
curl -s -b $JC "$BASE/admin/items" -o /tmp/t1_uw2_items_c.html
if [ "$(cat /tmp/t1_uw2_so_c.code)" = "403" ]; then ok "UW2-58 a Cashier (no menu) is refused the list (403)"
else ng "UW2-58 cashier code $(cat /tmp/t1_uw2_so_c.code)"; fi

result
