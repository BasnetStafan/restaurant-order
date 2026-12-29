#!/bin/bash
# Menu completion (workbook: docs/workbooks/WORKBOOK_MENU.md,
# checks M-01..M-12). Availability windows are computed from
# the run's own JST clock — never a fixed date.
BASE=http://127.0.0.1:3200
. "$(dirname "$0")/lib.sh"

RUN=$(date +%Y%m%d-%H%M%S)
JA=/tmp/t1_mn_admin.txt; JC=/tmp/t1_mn_cust.txt

spost() { # jar url referrer-page [data args...]
  local jar=$1 url=$2 ref=$3; shift 3
  curl -s -b "$jar" "$BASE$ref" -o /tmp/t1_mn_spage.html
  local C=$(csrf /tmp/t1_mn_spage.html)
  local T=$(grep -o 'name="form_ticket" value="[^"]*"' /tmp/t1_mn_spage.html | head -1 | sed 's/.*value="//;s/"$//')
  curl -s -b "$jar" -c "$jar" -o /tmp/t1_mn_sresp.html -w '%{http_code}' -X POST "$BASE$url" "$@" --data-urlencode "form_ticket=$T" --data-urlencode "$CTF=$C"
}
cpost() { # jar url referrer-page [data args...]
  local jar=$1 url=$2 ref=$3; shift 3
  curl -s -b "$jar" "$BASE$ref" -o /tmp/t1_mn_cpage.html
  local C=$(csrf /tmp/t1_mn_cpage.html)
  curl -s -b "$jar" -c "$jar" -o /tmp/t1_mn_cresp.html -w '%{http_code}' -X POST "$BASE$url" "$@" --data-urlencode "$CTF=$C" $(order_confirm "$url" /tmp/t1_mn_cpage.html)
}
cpostl() { # like cpost but follows redirects (error pages land readable)
  local jar=$1 url=$2 ref=$3; shift 3
  curl -s -b "$jar" "$BASE$ref" -o /tmp/t1_mn_cpage.html
  local C=$(csrf /tmp/t1_mn_cpage.html)
  curl -s -L -b "$jar" -c "$jar" -o /tmp/t1_mn_cresp.html -w '%{http_code}' -X POST "$BASE$url" "$@" --data-urlencode "$CTF=$C" $(order_confirm "$url" /tmp/t1_mn_cpage.html)
}
mkcat() { # name parent_id -> id (direct admin POST)
  curl -s -b $JA $BASE/admin/categories -o /tmp/t1_mn_page.html
  local C=$(csrf /tmp/t1_mn_page.html)
  local args=(--data-urlencode "name=$1" --data-urlencode "name_en=$1" --data-urlencode "display_order=0" --data-urlencode "is_active=1" --data-urlencode "$CTF=$C")
  [ -n "$2" ] && args+=(--data-urlencode "parent_id=$2")
  curl -s -b $JA -c $JA -o /dev/null -X POST $BASE/admin/categories "${args[@]}"
  db1 "SELECT id FROM menu_categories WHERE name = '$1' ORDER BY id DESC LIMIT 1"
}
form_ticket_of() { grep -o 'name="form_ticket" value="[^"]*"' "$1" | head -1 | sed 's/.*value="//;s/"$//'; }
set_cat() { # id name parent_id is_active(1/0) [extra data args...]
  local id=$1 name=$2 parent=$3 active=$4; shift 4
  curl -s -b $JA "$BASE/admin/categories/$id/edit" -o /tmp/t1_mn_page.html
  local C=$(csrf /tmp/t1_mn_page.html)
  local args=(--data-urlencode "name=$name" --data-urlencode "name_en=$name" --data-urlencode "display_order=0" --data-urlencode "form_ticket=$(form_ticket_of /tmp/t1_mn_page.html)" --data-urlencode "$CTF=$C")
  [ -n "$parent" ] && args+=(--data-urlencode "parent_id=$parent")
  [ "$active" = "1" ] && args+=(--data-urlencode "is_active=1")
  curl -s -b $JA -c $JA -o /tmp/t1_mn_sresp.html -X POST "$BASE/admin/categories/$id" "${args[@]}" "$@"
}
set_item_window() { # id name cat price [extra data args...]
  local id=$1 name=$2 cat=$3 price=$4; shift 4
  curl -s -b $JA "$BASE/admin/items/$id/edit" -o /tmp/t1_mn_page.html
  local C=$(csrf /tmp/t1_mn_page.html)
  curl -s -b $JA -c $JA -o /tmp/t1_mn_sresp.html -X POST "$BASE/admin/items/$id" \
    --data-urlencode "category_id=$cat" --data-urlencode "name=$name" \
    --data-urlencode "name_en=$name" --data-urlencode "description=" --data-urlencode "description_en=" \
    --data-urlencode "price_yen=$price" --data-urlencode "tax_class=standard" --data-urlencode "printer_target=kitchen" \
    --data-urlencode "display_order=0" --data-urlencode "is_active=1" --data-urlencode "highlight=" \
    --data-urlencode "form_ticket=$(form_ticket_of /tmp/t1_mn_page.html)" \
    --data-urlencode "$CTF=$C" "$@"
}
mkgroup() { # name kind min max -> id
  spost $JA /admin/options /admin/options \
    --data-urlencode "name=$1" --data-urlencode "name_en=$1" \
    --data-urlencode "selection_kind=$2" --data-urlencode "min_select=$3" --data-urlencode "max_select=$4" >/dev/null
  db1 "SELECT id FROM option_groups WHERE name = '$1' ORDER BY id DESC LIMIT 1"
}
mkvalue() { # group name delta order
  spost $JA "/admin/options/$1/values" "/admin/options/$1/edit" \
    --data-urlencode "name=$2" --data-urlencode "name_en=$2" \
    --data-urlencode "price_delta_yen=$3" --data-urlencode "display_order=$4" >/dev/null
  db1 "SELECT id FROM option_values WHERE group_id = $1 AND name = '$2' ORDER BY id DESC LIMIT 1"
}
attach() { # item group required(1/0) — mirrors the real form (marker always sent)
  local args=(--data-urlencode "group_id=$2" --data-urlencode "display_order=1" --data-urlencode "is_required_marker=1")
  [ "$3" = "1" ] && args+=(--data-urlencode "is_required=1")
  spost $JA "/admin/items/$1/options/attach" "/admin/items/$1/options" "${args[@]}" >/dev/null
}
cart_lines() { db1 "SELECT count(*) FROM cart_lines WHERE table_session_id = $SID"; }
line_total() { db1 "SELECT COALESCE(SUM(cl.quantity * (mi.price_yen + COALESCE((SELECT SUM(clo.price_delta_yen) FROM cart_line_options clo WHERE clo.cart_line_id = cl.id), 0))), 0) FROM cart_lines cl JOIN menu_items mi ON mi.id = cl.item_id WHERE cl.table_session_id = $SID AND cl.item_id = $MITEM"; }
spostl() { # spost but follows redirects (register error pages land readable)
  local jar=$1 url=$2 ref=$3; shift 3
  curl -s -b "$jar" "$BASE$ref" -o /tmp/t1_mn_spage.html
  local C=$(csrf /tmp/t1_mn_spage.html)
  local T=$(form_ticket_of /tmp/t1_mn_spage.html)
  curl -s -L -b "$jar" -c "$jar" -o /tmp/t1_mn_sresp.html -w '%{http_code}' -X POST "$BASE$url" "$@" --data-urlencode "form_ticket=$T" --data-urlencode "$CTF=$C"
}

# JST clock facts for the window fixtures
DOW=$(TZ=Asia/Tokyo date +%u)                 # 1=Mon .. 7=Sun
TODAY_BIT=$((1 << (DOW - 1)))
EXCL_MASK=$((127 - TODAY_BIT))                # every day except today
wd_args_excl() { local i; for i in 0 1 2 3 4 5 6; do [ $((1 << i)) -ne $TODAY_BIT ] && echo "--data-urlencode avail_wd_$i=1"; done; }
HM_NOW=$(TZ=Asia/Tokyo date +%H:%M)
HM_MINUS1H=$(TZ=Asia/Tokyo date -d '-1 hour' +%H:%M)
HM_PLUS1H=$(TZ=Asia/Tokyo date -d '+1 hour' +%H:%M)
HM_MINUS2M=$(TZ=Asia/Tokyo date -d '-2 minutes' +%H:%M)

echo "== setup"
admin_login $JA
TOKEN=$(create_table $JA "T1M-$RUN")
curl -s -c $JC -o /dev/null $BASE/t/$TOKEN
SID=$(db1 "SELECT id FROM table_sessions WHERE table_id = (SELECT id FROM dining_tables WHERE label = 'T1M-$RUN' ORDER BY id DESC LIMIT 1) ORDER BY id DESC LIMIT 1")
[ -n "$SID" ] && ok "setup: table session open" || ng "setup: table session open"

echo "== M-01: parent + child + item renders nested and orders"
PARENT=$(mkcat "T1M Parent $RUN" "")
CHILD=$(mkcat "T1M Child $RUN" "$PARENT")
CITEM=$(create_item $JA "$CHILD" "T1M ChildDish $RUN" "T1M ChildDish EN $RUN" 600 10 kitchen)
[ "$(db1 "SELECT parent_id FROM menu_categories WHERE id = $CHILD")" = "$PARENT" ] \
  && ok "M-01 child category stored under the parent" || ng "M-01 child stored"
curl -s -b $JC $BASE/menu -o /tmp/t1_mn_menu.html
if grep -q "T1M ChildDish $RUN" /tmp/t1_mn_menu.html && grep -q "cat-$CHILD" /tmp/t1_mn_menu.html; then
  ok "M-01 customer menu shows the child subsection and its item"
else ng "M-01 customer menu nesting"; fi
cpost $JC "/item/$CITEM/add" "/item/$CITEM" --data-urlencode "quantity=1" >/dev/null
cpost $JC /order /cart >/dev/null
[ "$(db1 "SELECT count(*) FROM orders WHERE table_session_id = $SID")" -ge 1 ] \
  && ok "M-01 the child-category item adds and places" || ng "M-01 add+place"

echo "== M-02: third level and child-as-parent are refused"
set_cat "$PARENT" "T1M Parent $RUN" "$CHILD" 1
[ -z "$(db1 "SELECT parent_id FROM menu_categories WHERE id = $PARENT")" ] \
  && ok "M-02 a category with children cannot gain a parent" || ng "M-02 parent-of-parent refused"
OTHER=$(mkcat "T1M Other $RUN" "")
set_cat "$OTHER" "T1M Other $RUN" "$CHILD" 1
[ -z "$(db1 "SELECT parent_id FROM menu_categories WHERE id = $OTHER")" ] \
  && ok "M-02 a child category cannot be picked as a parent" || ng "M-02 child-as-parent refused"

echo "== M-03: register names the child row; deactivating the parent hides the subtree"
curl -s -b $JA "$BASE/admin/counter-entry?mode=takeout" -o /tmp/t1_mn_reg.html
grep -q "T1M Parent $RUN › T1M Child $RUN" /tmp/t1_mn_reg.html \
  && ok "M-03 register row is named Parent › Child" || ng "M-03 register child row name"
set_cat "$PARENT" "T1M Parent $RUN" "" 0
curl -s -b $JC $BASE/menu -o /tmp/t1_mn_menu2.html
# The card (plain link + subsection anchor) must be gone;
# the dish may still appear in the recent-orders rail as a
# classed chip link, which is order history, not the menu.
if ! grep -q "cat-$CHILD" /tmp/t1_mn_menu2.html && ! grep -q "<a href=\"/item/$CITEM\">" /tmp/t1_mn_menu2.html; then
  ok "M-03 inactive parent hides the subtree"
else ng "M-03 inactive parent hides the subtree"; fi
set_cat "$PARENT" "T1M Parent $RUN" "" 1

echo "== M-04: multi group min 1 / max 2 on the customer path"
MCAT=$(create_category $JA "T1M Mods $RUN" "T1M Mods $RUN")
MITEM=$(create_item $JA "$MCAT" "T1M ModDish $RUN" "T1M ModDish EN $RUN" 500 10 kitchen)
GID=$(mkgroup "T1M Multi $RUN" multi 1 2)
VA=$(mkvalue "$GID" "Top A" 0 1); VB=$(mkvalue "$GID" "Top B" 100 2); VC=$(mkvalue "$GID" "Top C" 200 3)
attach "$MITEM" "$GID" 1
BASE_LINES=$(cart_lines)
cpostl $JC "/item/$MITEM/add" "/item/$MITEM" --data-urlencode "quantity=1" >/dev/null
if [ "$(cart_lines)" = "$BASE_LINES" ] && grep -q "「T1M Multi $RUN」を選択してください" /tmp/t1_mn_cresp.html; then
  ok "M-04 zero picks refused with the required message"
else ng "M-04 zero picks refused (lines $(cart_lines), page: $(grep -o '「[^<]*選択[^<]*' /tmp/t1_mn_cresp.html | head -1))"; fi
cpost $JC "/item/$MITEM/add" "/item/$MITEM" --data-urlencode "quantity=1" --data-urlencode "opt_$GID=$VB" >/dev/null
[ "$(line_total)" = "600" ] && ok "M-04 one pick accepted, line = 500 + 100" || ng "M-04 one pick (total $(line_total))"
cpost $JC "/item/$MITEM/add" "/item/$MITEM" --data-urlencode "quantity=1" --data-urlencode "opt_$GID=$VA" --data-urlencode "opt_$GID=$VB" >/dev/null
[ "$(db1 "SELECT count(*) FROM cart_line_options WHERE cart_line_id IN (SELECT id FROM cart_lines WHERE table_session_id = $SID AND item_id = $MITEM)")" = "3" ] \
  && ok "M-04 two picks accepted with both snapshots" || ng "M-04 two picks"
cpostl $JC "/item/$MITEM/add" "/item/$MITEM" --data-urlencode "quantity=1" --data-urlencode "opt_$GID=$VA" --data-urlencode "opt_$GID=$VB" --data-urlencode "opt_$GID=$VC" >/dev/null
if grep -q "は2つまで選択できます" /tmp/t1_mn_cresp.html; then
  ok "M-04 three picks refused with the max message"
else ng "M-04 three picks refused (page: $(grep -o 'は[^<]*選択できます' /tmp/t1_mn_cresp.html | head -1))"; fi

echo "== M-05: optional single group — none and one both fine"
GID2=$(mkgroup "T1M Single $RUN" single "" "")
VS1=$(mkvalue "$GID2" "Sauce A" 0 1); VS2=$(mkvalue "$GID2" "Sauce B" 50 2)
attach "$MITEM" "$GID2" 0
N0=$(db1 "SELECT count(*) FROM cart_lines WHERE table_session_id = $SID AND item_id = $MITEM")
cpost $JC "/item/$MITEM/add" "/item/$MITEM" --data-urlencode "quantity=1" --data-urlencode "opt_$GID=$VA" >/dev/null
NOLINE=$(db1 "SELECT id FROM cart_lines WHERE table_session_id = $SID AND item_id = $MITEM ORDER BY id DESC LIMIT 1")
if [ "$(db1 "SELECT count(*) FROM cart_line_options WHERE cart_line_id = $NOLINE")" = "1" ]; then
  ok "M-05 optional single skipped: the line carries only the other group's pick"
else ng "M-05 optional single skipped"; fi
cpost $JC "/item/$MITEM/add" "/item/$MITEM" --data-urlencode "quantity=1" --data-urlencode "opt_$GID=$VA" --data-urlencode "opt_$GID2=$VS2" >/dev/null
[ "$(db1 "SELECT count(*) FROM cart_line_options WHERE cart_line_id = (SELECT id FROM cart_lines WHERE table_session_id = $SID AND item_id = $MITEM ORDER BY id DESC LIMIT 1)")" = "2" ] \
  && ok "M-05 optional single picked: snapshot lands" || ng "M-05 optional single picked"

echo "== M-06: optional multi with no minimum accepts zero picks"
GID3=$(mkgroup "T1M MultiOpt $RUN" multi "" "")
VM1=$(mkvalue "$GID3" "Extra 1" 30 1)
attach "$MITEM" "$GID3" 0
NB=$(cart_lines)
cpost $JC "/item/$MITEM/add" "/item/$MITEM" --data-urlencode "quantity=1" --data-urlencode "opt_$GID=$VA" --data-urlencode "opt_$GID2=$VS1" >/dev/null
[ "$(cart_lines)" = "$((NB + 1))" ] && ok "M-06 zero picks on an optional multi accepted" || ng "M-06 optional multi zero"

echo "== M-07: register path enforces the same bounds"
RTID=$(db1 "SELECT id FROM dining_tables WHERE label = 'T1M-$RUN' ORDER BY id DESC LIMIT 1")
# Register dine-in adds land on the table's own session
# cart (the same rows the phone flow uses).
curl -s -b $JA "$BASE/admin/counter-entry?mode=dine_in&table_id=$RTID" -o /dev/null
RN0=$(db1 "SELECT count(*) FROM cart_lines WHERE item_id = $MITEM AND table_session_id = $SID")
spostl $JA "/admin/counter-entry/item/$MITEM/add" "/admin/counter-entry/item/$MITEM?mode=dine_in&table_id=$RTID" \
  --data-urlencode "mode=dine_in" --data-urlencode "table_id=$RTID" --data-urlencode "quantity=1" \
  --data-urlencode "opt_$GID=$VA" --data-urlencode "opt_$GID=$VB" --data-urlencode "opt_$GID2=$VS1" >/dev/null
RN1=$(db1 "SELECT count(*) FROM cart_lines WHERE item_id = $MITEM AND table_session_id = $SID")
[ "$RN1" = "$((RN0 + 1))" ] && ok "M-07 register add with two multi picks accepted" || ng "M-07 register two picks (lines $RN0 -> $RN1)"
RN2=$(db1 "SELECT count(*) FROM cart_lines WHERE item_id = $MITEM AND table_session_id = $SID")
curl -s -b $JA "$BASE/admin/counter-entry/item/$MITEM?mode=dine_in&table_id=$RTID" -o /tmp/t1_mn_ritem.html
C=$(csrf /tmp/t1_mn_ritem.html)
LOC=$(curl -s -b $JA -c $JA -o /dev/null -D - -X POST "$BASE/admin/counter-entry/item/$MITEM/add" \
  --data-urlencode "mode=dine_in" --data-urlencode "table_id=$RTID" --data-urlencode "quantity=1" \
  --data-urlencode "opt_$GID=$VA" --data-urlencode "opt_$GID=$VB" --data-urlencode "opt_$GID=$VC" --data-urlencode "opt_$GID2=$VS1" \
  --data-urlencode "$CTF=$C" | grep -i '^location:' | tr -d '\r')
if echo "$LOC" | grep -q "no%20more%20than%202" && [ "$(db1 "SELECT count(*) FROM cart_lines WHERE item_id = $MITEM AND table_session_id = $SID")" = "$RN2" ]; then
  ok "M-07 register over-max refused with the staff wording, no line added"
else ng "M-07 register over-max refused (loc: $LOC)"; fi

echo "== M-08: item windows — excluded today vs live now; placement re-check"
WCAT=$(create_category $JA "T1M Win $RUN" "T1M Win $RUN")
WOUT=$(create_item $JA "$WCAT" "T1M OutDish $RUN" "T1M OutDish EN $RUN" 400 10 kitchen)
set_item_window "$WOUT" "T1M OutDish $RUN" "$WCAT" 400 $(wd_args_excl)
curl -s -b $JC $BASE/menu -o /tmp/t1_mn_menu3.html
grep -q "時間外" /tmp/t1_mn_menu3.html && ok "M-08 out-of-window item carries the badge" || ng "M-08 badge"
NB=$(cart_lines)
cpost $JC "/item/$WOUT/add" "/item/$WOUT" --data-urlencode "quantity=1" >/dev/null
[ "$(cart_lines)" = "$NB" ] && ok "M-08 out-of-window add refused" || ng "M-08 add refused"
WIN=$(create_item $JA "$WCAT" "T1M InDish $RUN" "T1M InDish EN $RUN" 400 10 kitchen)
set_item_window "$WIN" "T1M InDish $RUN" "$WCAT" 400 \
  --data-urlencode "available_start_time=$HM_MINUS1H" --data-urlencode "available_end_time=$HM_PLUS1H"
cpost $JC "/item/$WIN/add" "/item/$WIN" --data-urlencode "quantity=1" >/dev/null
[ "$(db1 "SELECT count(*) FROM cart_lines WHERE table_session_id = $SID AND item_id = $WIN")" = "1" ] \
  && ok "M-08 in-window item orderable" || ng "M-08 in-window orderable"
set_item_window "$WIN" "T1M InDish $RUN" "$WCAT" 400 \
  --data-urlencode "available_start_time=$HM_MINUS1H" --data-urlencode "available_end_time=$HM_MINUS2M"
OB=$(db1 "SELECT count(*) FROM orders WHERE table_session_id = $SID")
cpostl $JC /order /cart >/dev/null
if [ "$(db1 "SELECT count(*) FROM orders WHERE table_session_id = $SID")" = "$OB" ] && grep -q "T1M InDish $RUN" /tmp/t1_mn_cresp.html; then
  ok "M-08 placement refuses after the window closes, naming the item"
else ng "M-08 placement re-check (orders $OB, page names item: $(grep -c "T1M InDish" /tmp/t1_mn_cresp.html))"; fi

echo "== M-09: category window gates; start = end refused by the form"
CCAT=$(mkcat "T1M CatWin $RUN" "")
CWIN=$(create_item $JA "$CCAT" "T1M CatDish $RUN" "T1M CatDish EN $RUN" 400 10 kitchen)
set_cat "$CCAT" "T1M CatWin $RUN" "" 1 $(wd_args_excl | sed 's/avail_wd_/avail_wd_/')
NB=$(cart_lines)
cpost $JC "/item/$CWIN/add" "/item/$CWIN" --data-urlencode "quantity=1" >/dev/null
[ "$(cart_lines)" = "$NB" ] && ok "M-09 category window blocks its direct items" || ng "M-09 category gate"
set_item_window "$CWIN" "T1M CatDish $RUN" "$CCAT" 400 \
  --data-urlencode "available_start_time=10:00" --data-urlencode "available_end_time=10:00"
grep -q "must differ" /tmp/t1_mn_sresp.html \
  && ok "M-09 start = end refused by the admin form" || ng "M-09 start=end refusal"
[ -z "$(db1 "SELECT available_start_time FROM menu_items WHERE id = $CWIN")" ] \
  && ok "M-09 the refused window was not saved" || ng "M-09 window not saved"

echo "== M-10: bulk deactivate / price math / negative refusal / audit"
BCAT=$(create_category $JA "T1M Bulk $RUN" "T1M Bulk $RUN")
B1=$(create_item $JA "$BCAT" "T1M Bulk995 $RUN" "T1M Bulk995 EN $RUN" 995 10 kitchen)
B2=$(create_item $JA "$BCAT" "T1M Bulk500 $RUN" "T1M Bulk500 EN $RUN" 500 10 kitchen)
B3=$(create_item $JA "$BCAT" "T1M Bulk300 $RUN" "T1M Bulk300 EN $RUN" 300 10 kitchen)
bulk_post() { # path [args...]
  local path=$1; shift
  # A price change carries the prices its preview showed.
  local SEEN=$(grep -oP 'name="seen" value="\K[^"]*' /tmp/t1_mn_bresp.html 2>/dev/null | head -1)
  curl -s -b $JA $BASE/admin/items/bulk -o /tmp/t1_mn_page.html
  local C=$(csrf /tmp/t1_mn_page.html)
  curl -s -b $JA -c $JA -o /tmp/t1_mn_bresp.html -X POST "$BASE$path" "$@" --data-urlencode "seen=$SEEN" --data-urlencode "$CTF=$C"
}
bulk_post /admin/items/bulk/preview --data-urlencode "op=deactivate" --data-urlencode "scope=$BCAT"
grep -q "Affected items: 3" /tmp/t1_mn_bresp.html \
  && ok "M-10 deactivate preview counts the category's items" || ng "M-10 preview count"
bulk_post /admin/items/bulk/apply --data-urlencode "op=deactivate" --data-urlencode "scope=$BCAT" --data-urlencode "confirm=1"
[ "$(db1 "SELECT count(*) FROM menu_items WHERE category_id = $BCAT AND is_active")" = "0" ] \
  && ok "M-10 bulk deactivate applied" || ng "M-10 deactivate applied"
bulk_post /admin/items/bulk/apply --data-urlencode "op=activate" --data-urlencode "scope=$BCAT" --data-urlencode "confirm=1"
bulk_post /admin/items/bulk/preview --data-urlencode "op=price" --data-urlencode "scope=$BCAT" --data-urlencode "mode=percent" --data-urlencode "amount=10"
grep -q "1,095" /tmp/t1_mn_bresp.html && ok "M-10 preview shows the half-up result (995 -> 1,095)" || ng "M-10 preview math"
bulk_post /admin/items/bulk/apply --data-urlencode "op=price" --data-urlencode "scope=$BCAT" --data-urlencode "mode=percent" --data-urlencode "amount=10" --data-urlencode "confirm=1"
P995=$(db1 "SELECT price_yen FROM menu_items WHERE id = $B1")
[ "$P995" = "1095" ] && ok "M-10 percent +10% applied with round-half-up" || ng "M-10 percent applied (got $P995)"
bulk_post /admin/items/bulk/preview --data-urlencode "op=price" --data-urlencode "scope=$BCAT" --data-urlencode "mode=fixed" --data-urlencode "amount=-2000"
if grep -q "below ¥0" /tmp/t1_mn_bresp.html; then ok "M-10 negative-result preview warns"; else ng "M-10 negative warning"; fi
bulk_post /admin/items/bulk/apply --data-urlencode "op=price" --data-urlencode "scope=$BCAT" --data-urlencode "mode=fixed" --data-urlencode "amount=-2000" --data-urlencode "confirm=1"
[ "$(db1 "SELECT price_yen FROM menu_items WHERE id = $B1")" = "1095" ] \
  && ok "M-10 the negative apply is refused, prices unchanged" || ng "M-10 negative apply refused"
AU=$(db1 "SELECT count(*) FROM staff_audit_logs WHERE action IN ('menu_item.bulk_deactivate','menu_item.bulk_activate','menu_item.bulk_price') AND created_at > now() - interval '30 minutes'")
[ "$AU" -ge 3 ] && ok "M-10 each applied bulk op wrote an audit row" || ng "M-10 audit rows ($AU)"

echo "== M-11: CSV export -> edit -> import; bad file; branch guard"
curl -s -b $JA $BASE/admin/items/export -o /tmp/t1_mn_items.csv
if [ "$(head -c3 /tmp/t1_mn_items.csv | od -An -tx1 | tr -d ' \n')" = "efbbbf" ] \
   && head -1 /tmp/t1_mn_items.csv | grep -q "available_weekdays" \
   && grep -q "T1M Bulk500 $RUN" /tmp/t1_mn_items.csv; then
  ok "M-11 export carries the BOM, the exact header and the fixture rows"
else ng "M-11 export shape"; fi
python3 - "$B2" <<'PYEOF'
import csv, io, sys
rows = list(csv.reader(io.open('/tmp/t1_mn_items.csv', encoding='utf-8-sig')))
out = [rows[0]]
for r in rows[1:]:
    if r and r[0] == sys.argv[1]:
        r[7] = '777'
        out.append(r)
with io.open('/tmp/t1_mn_import.csv', 'w', encoding='utf-8', newline='') as f:
    csv.writer(f).writerows(out)
PYEOF
curl -s -b $JA $BASE/admin/items/import -o /tmp/t1_mn_page.html
C=$(csrf /tmp/t1_mn_page.html)
LOC=$(curl -s -b $JA -c $JA -o /dev/null -D - -X POST $BASE/admin/items/import \
  -H "x-csrf-token: $C" -F "kind=items" -F "file=@/tmp/t1_mn_import.csv" | grep -i '^location:' | tr -d '\r' | awk '{print $2}')
curl -s -b $JA "$BASE$LOC" -o /tmp/t1_mn_prev.html
grep -q "Updated: 1" /tmp/t1_mn_prev.html && ok "M-11 import preview reports the update" || ng "M-11 preview (loc: $LOC)"
BID=$(echo "$LOC" | sed 's|.*/||')
curl -s -b $JA "$BASE/admin/items/import/$BID" -o /tmp/t1_mn_page.html
C=$(csrf /tmp/t1_mn_page.html)
curl -s -b $JA -c $JA -o /dev/null -X POST "$BASE/admin/items/import/$BID/apply" --data-urlencode "$CTF=$C"
[ "$(db1 "SELECT price_yen FROM menu_items WHERE id = $B2")" = "777" ] \
  && ok "M-11 import apply changed the price" || ng "M-11 apply"
python3 - "$B2" <<'PYEOF'
import csv, io, sys
rows = list(csv.reader(io.open('/tmp/t1_mn_items.csv', encoding='utf-8-sig')))
out = [rows[0]]
for r in rows[1:]:
    if r and r[0] == sys.argv[1]:
        r[7] = 'not-a-price'
        out.append(r)
with io.open('/tmp/t1_mn_bad.csv', 'w', encoding='utf-8', newline='') as f:
    csv.writer(f).writerows(out)
PYEOF
curl -s -b $JA $BASE/admin/items/import -o /tmp/t1_mn_page.html
C=$(csrf /tmp/t1_mn_page.html)
LOC=$(curl -s -b $JA -c $JA -o /dev/null -D - -X POST $BASE/admin/items/import \
  -H "x-csrf-token: $C" -F "kind=items" -F "file=@/tmp/t1_mn_bad.csv" | grep -i '^location:' | tr -d '\r' | awk '{print $2}')
curl -s -b $JA "$BASE$LOC" -o /tmp/t1_mn_prev2.html
if grep -q "Errors: 1" /tmp/t1_mn_prev2.html && [ "$(db1 "SELECT price_yen FROM menu_items WHERE id = $B2")" = "777" ]; then
  ok "M-11 a bad row is reported and nothing is applied"
else ng "M-11 bad row handling"; fi
# Branch guard: upload a fresh (unapplied) batch, point it
# at another branch in the DB, and prove apply now refuses
# (applied_at stays NULL).
curl -s -b $JA $BASE/admin/items/import -o /tmp/t1_mn_page.html
C=$(csrf /tmp/t1_mn_page.html)
LOC=$(curl -s -b $JA -c $JA -o /dev/null -D - -X POST $BASE/admin/items/import \
  -H "x-csrf-token: $C" -F "kind=items" -F "file=@/tmp/t1_mn_import.csv" | grep -i '^location:' | tr -d '\r' | awk '{print $2}')
BID2=$(echo "$LOC" | sed 's|.*/||')
# Any branch but the upload branch proves the guard; never branch 1
# (suites do not write there): the newest other fixture branch.
OTHER_BRANCH=$(db1 "SELECT id FROM branches WHERE id NOT IN (1, (SELECT branch_id FROM menu_import_batches WHERE id = $BID2)) ORDER BY id DESC LIMIT 1")
db "UPDATE menu_import_batches SET branch_id = $OTHER_BRANCH WHERE id = $BID2" >/dev/null
curl -s -b $JA "$BASE/admin/items/import/$BID2" -o /tmp/t1_mn_page.html
C=$(csrf /tmp/t1_mn_page.html)
curl -s -b $JA -c $JA -o /dev/null -X POST "$BASE/admin/items/import/$BID2/apply" --data-urlencode "$CTF=$C"
[ -z "$(db1 "SELECT applied_at FROM menu_import_batches WHERE id = $BID2")" ] \
  && ok "M-11 a batch cannot apply outside its upload branch" || ng "M-11 branch guard"

echo "== SA-2-10: tax class in the item form and the CSV round trip"
# The form saved B3 as standard (create_item 10 -> standard).
# Export: the column is tax_class with class codes.
SA210_HDR=$(head -1 /tmp/t1_mn_items.csv | tr -d '\r' | sed 's/^\xef\xbb\xbf//' | cut -d, -f9)
SA210_ROW=$(grep "T1M Bulk300 $RUN" /tmp/t1_mn_items.csv | python3 -c "import csv,sys; print(next(csv.reader(sys.stdin))[8])")
[ "$SA210_HDR" = "tax_class" ] && [ "$SA210_ROW" = "standard" ] \
  && [ "$(db1 "SELECT tax_class || '/' || tax_rate FROM menu_items WHERE id = $B3")" = "standard/10" ] \
  && ok "SA-2-10 the form stored the class; export writes tax_class=standard" \
  || ng "SA-2-10 export column (header=$SA210_HDR row=$SA210_ROW)"
# A file exported before DV-2 (header tax_rate, value 8) still
# imports: 8 reads as reduced.
python3 - "$B3" <<'PYEOF'
import csv, io, sys
rows = list(csv.reader(io.open('/tmp/t1_mn_items.csv', encoding='utf-8-sig')))
head = list(rows[0]); head[8] = 'tax_rate'
out = [head]
for r in rows[1:]:
    if r and r[0] == sys.argv[1]:
        r[8] = '8'
        out.append(r)
with io.open('/tmp/t1_mn_legacy.csv', 'w', encoding='utf-8', newline='') as f:
    csv.writer(f).writerows(out)
PYEOF
curl -s -b $JA $BASE/admin/items/import -o /tmp/t1_mn_page.html
C=$(csrf /tmp/t1_mn_page.html)
LOC=$(curl -s -b $JA -c $JA -o /dev/null -D - -X POST $BASE/admin/items/import \
  -H "x-csrf-token: $C" -F "kind=items" -F "file=@/tmp/t1_mn_legacy.csv" | grep -i '^location:' | tr -d '\r' | awk '{print $2}')
BID3=$(echo "$LOC" | sed 's|.*/||')
curl -s -b $JA "$BASE/admin/items/import/$BID3" -o /tmp/t1_mn_page.html
C=$(csrf /tmp/t1_mn_page.html)
curl -s -b $JA -c $JA -o /dev/null -X POST "$BASE/admin/items/import/$BID3/apply" --data-urlencode "$CTF=$C"
[ "$(db1 "SELECT tax_class || '/' || tax_rate FROM menu_items WHERE id = $B3")" = "reduced/8" ] \
  && ok "SA-2-10 a legacy tax_rate file imports; 8 maps to reduced" \
  || ng "SA-2-10 legacy import (loc: $LOC, now $(db1 "SELECT tax_class FROM menu_items WHERE id = $B3"))"
# A class outside the two codes is refused on import.
python3 - "$B3" <<'PYEOF'
import csv, io, sys
rows = list(csv.reader(io.open('/tmp/t1_mn_items.csv', encoding='utf-8-sig')))
out = [rows[0]]
for r in rows[1:]:
    if r and r[0] == sys.argv[1]:
        r[8] = 'exempt'
        out.append(r)
with io.open('/tmp/t1_mn_badclass.csv', 'w', encoding='utf-8', newline='') as f:
    csv.writer(f).writerows(out)
PYEOF
curl -s -b $JA $BASE/admin/items/import -o /tmp/t1_mn_page.html
C=$(csrf /tmp/t1_mn_page.html)
LOC=$(curl -s -b $JA -c $JA -o /dev/null -D - -X POST $BASE/admin/items/import \
  -H "x-csrf-token: $C" -F "kind=items" -F "file=@/tmp/t1_mn_badclass.csv" | grep -i '^location:' | tr -d '\r' | awk '{print $2}')
curl -s -b $JA "$BASE$LOC" -o /tmp/t1_mn_badprev.html
grep -q "tax_class must be standard or reduced" /tmp/t1_mn_badprev.html \
  && [ "$(db1 "SELECT tax_class FROM menu_items WHERE id = $B3")" = "reduced" ] \
  && ok "SA-2-10 an unknown class on import is reported, not applied" \
  || ng "SA-2-10 bad class import (loc: $LOC)"

echo "== M-12: plain item regression"
PCAT=$(create_category $JA "T1M Plain $RUN" "T1M Plain $RUN")
PITEM=$(create_item $JA "$PCAT" "T1M PlainDish $RUN" "T1M PlainDish EN $RUN" 450 8 counter)
NB=$(cart_lines)
cpost $JC "/item/$PITEM/add" "/item/$PITEM" --data-urlencode "quantity=2" >/dev/null
[ "$(db1 "SELECT quantity FROM cart_lines WHERE table_session_id = $SID AND item_id = $PITEM ORDER BY id DESC LIMIT 1")" = "2" ] \
  && ok "M-12 a plain item adds exactly as before" || ng "M-12 plain add"

result
[ "$FAIL" = "0" ]
