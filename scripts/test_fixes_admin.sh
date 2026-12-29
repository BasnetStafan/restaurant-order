#!/bin/bash
# Admin fixes (workbook: docs/workbooks/WORKBOOK_CAMPAIGN_FIXES.md
# section 6). Runs on its own throwaway branch. What only a browser
# can show (layout, focus, the unsaved warning, the delete mark) is
# in the browser proof.
BASE=http://127.0.0.1:3200
. "$(dirname "$0")/lib.sh"

RUN=$(date +%Y%m%d-%H%M%S)
T=/tmp/t1_fxa
JA=${T}_admin.txt
JG=${T}_guest.txt
JN=${T}_new.txt
ORIG_LANG=$(db1 "SELECT COALESCE(lang, '') FROM staff WHERE lower(email) = lower('$ADMIN_EMAIL')")
restore_lang() { db "UPDATE staff SET lang = NULLIF('$ORIG_LANG', '') WHERE lower(email) = lower('$ADMIN_EMAIL')" >/dev/null; }
trap restore_lang EXIT
admin_lang en

# The one line a value sits on, out of a saved page.
field() { grep -oP "name=\"$2\" value=\"\\K[^\"]*" "$1" | head -1; }
page() { curl -s -b $JA -c $JA "$BASE$1" -o ${T}_page.html; }
# Posts as the page's script does. Args: url page-with-the-token args...
# The answer is in RESP, the status is echoed.
RESP=${T}_resp.html
hx() {
  local url=$1 ref=$2; shift 2
  curl -s -b $JA -c $JA "$BASE$ref" -o ${T}_tok.html
  curl -s -b $JA -c $JA -o $RESP -w '%{http_code}' -X POST "$BASE$url" -H 'HX-Request: true' "$@" \
    --data-urlencode "$CTF=$(csrf ${T}_tok.html)"
}
upload() { # url page-with-the-token curl -F args...
  local url=$1 ref=$2; shift 2
  curl -s -b $JA -c $JA "$BASE$ref" -o ${T}_tok.html
  curl -s -b $JA -c $JA -o $RESP -w '%{http_code}' -X POST "$BASE$url" -H 'HX-Request: true' \
    -H "x-csrf-token: $(csrf ${T}_tok.html)" -F "$CTF=$(csrf ${T}_tok.html)" "$@"
}
check() { # condition-status text detail
  if [ "$1" = 0 ]; then ok "$2"; else ng "$2 ($3)"; fi
}
item() { db1 "SELECT $1 FROM menu_items WHERE id = $IID"; }
item_save() { # ticket name price
  hx "/admin/items/$IID" "/admin/items" \
    --data-urlencode "form_ticket=$1" --data-urlencode "category_id=$CAT" --data-urlencode "name=$2" \
    --data-urlencode "name_en=FXA EN" --data-urlencode "description=" --data-urlencode "description_en=" \
    --data-urlencode "price_yen=$3" --data-urlencode "tax_class=standard" --data-urlencode "printer_target=kitchen" \
    --data-urlencode "highlight=" --data-urlencode "display_order=0" --data-urlencode "is_active=1" >/dev/null
}

echo "== setup"
admin_login $JA
CAT=$(create_category $JA "FXA Cat $RUN" "FXA Cat $RUN")
CAT2=$(create_category $JA "FXA Cat2 $RUN" "FXA Cat2 $RUN")
IID=$(create_item $JA "$CAT" "FXA Dish $RUN" "FXA EN" 1000 10 kitchen)
[ -n "$CAT" ] && [ -n "$CAT2" ] && [ -n "$IID" ] && ok "setup" || ng "setup (cat '$CAT' '$CAT2' item '$IID')"
python3 - ${T}_48.jpg ${T}_72.jpg ${T}_small.jpg <<'PY'
# One-colour grey JPEGs written by hand: every block is two zero bits.
import struct, sys
def jpeg(path, w, h):
    seg = lambda m, b: b"\xff" + bytes([m]) + struct.pack(">H", len(b) + 2) + b
    one = lambda cls: bytes([cls, 1] + [0] * 15 + [0])
    blocks = ((w + 7) // 8) * ((h + 7) // 8)
    open(path, "wb").write(b"\xff\xd8" + seg(0xE0, b"JFIF\0\1\1\0\0\1\0\1\0\0") + seg(0xDB, b"\0" + b"\1" * 64)
        + seg(0xC0, struct.pack(">BHHB", 8, h, w, 1) + b"\1\x11\0") + seg(0xC4, one(0x00) + one(0x10))
        + seg(0xDA, b"\1\1\0\0\x3f\0") + b"\0" * ((blocks * 2 + 7) // 8) + b"\xff\xd9")
jpeg(sys.argv[1], 8064, 6048)
jpeg(sys.argv[2], 9000, 8000)
jpeg(sys.argv[3], 640, 480)
PY

echo "== CF-ADMIN-B3: a photo or a stock change of one's own keeps the open form"
page "/admin/items/$IID/edit"; TK=$(field ${T}_page.html form_ticket)
upload "/admin/items/$IID/image" /admin/items -F "image=@${T}_small.jpg;type=image/jpeg" >/dev/null
IMG=$(item "COALESCE(image_path, '')")
hx "/admin/items/$IID/stock" /admin/items --data-urlencode "from=edit" --data-urlencode "action=set" \
  --data-urlencode "quantity=7" --data-urlencode "reason=count $RUN" >/dev/null
item_save "$TK" "FXA Typed $RUN" 1000
[ -n "$IMG" ] && [ "$(item "name || '/' || stock_quantity")" = "FXA Typed $RUN/7" ]
check $? "CF-ADMIN-B3a/b the form opened before the photo and the stock change still saves" "$(item "name || '/' || COALESCE(stock_quantity::text,'-')") image '$IMG'"
page "/admin/items/$IID/edit"; TK=$(field ${T}_page.html form_ticket)
db "UPDATE menu_items SET name = 'FXA Other $RUN', updated_at = now() WHERE id = $IID" >/dev/null
hx "/admin/items/$IID/stock" /admin/items --data-urlencode "from=edit" --data-urlencode "action=set" \
  --data-urlencode "quantity=8" --data-urlencode "reason=count $RUN" >/dev/null
item_save "$TK" "FXA Mine $RUN" 1000
[ "$(item "name || '/' || stock_quantity")" = "FXA Other $RUN/8" ] && grep -q "value=\"FXA Mine $RUN\"" $RESP \
  && grep -q "changed after you opened" $RESP && grep -q "FXA Other $RUN" $RESP
check $? "CF-ADMIN-B3c a real change in between refuses the save and keeps the typed name" "stored $(item name)"
item_save "$(field $RESP form_ticket)" "FXA Mine $RUN" 1000
[ "$(item name)" = "FXA Mine $RUN" ]; check $? "CF-ADMIN-B3c saving again on purpose applies it" "$(item name)"

echo "== CF-ADMIN-B4: large photos"
upload "/admin/items/$IID/image" /admin/items -F "image=@${T}_48.jpg;type=image/jpeg" >/dev/null
BIG=$(item "COALESCE(image_path, '')")
page "/admin/items/$IID/edit"
THUMB=$(grep -oP 'class="item-image-preview" src="\K[^"?]*' ${T}_page.html | head -1)
CODE=$(curl -s -o ${T}_thumb.bin -w '%{http_code}' "$BASE$THUMB")
[ -n "$BIG" ] && [ "$BIG" != "$IMG" ] && [ -n "$THUMB" ] && [ "$THUMB" != "$BIG" ] && [ "$CODE" = 200 ]
check $? "CF-ADMIN-B4a a 48-megapixel photo is stored with its smaller copy and shown" "stored '$BIG' thumb '$THUMB' $CODE"
upload "/admin/items/$IID/image" /admin/items -F "image=@${T}_72.jpg;type=image/jpeg" >/dev/null
[ "$(item image_path)" = "$BIG" ] && grep -q "form-error" $RESP && grep -q "megapixels" $RESP
check $? "CF-ADMIN-B4b a 72-megapixel picture is refused with the limit; the old photo stays" "$(item image_path)"

echo "== CF-ADMIN-B5: typed prices"
BAD=0
for V in -100 12.5 abc; do
  page "/admin/items/$IID/edit"; item_save "$(field ${T}_page.html form_ticket)" "FXA Mine $RUN" "$V"
  [ "$(item price_yen)" = 1000 ] && grep -q "field-error" $RESP && grep -q "value=\"$V\"" $RESP || BAD="$BAD $V"
done
[ "$BAD" = 0 ]; check $? "CF-ADMIN-B5 -100, 12.5 and abc are refused beside the price, typed text kept" "failed:$BAD price $(item price_yen)"
page "/admin/items/$IID/edit"; item_save "$(field ${T}_page.html form_ticket)" "FXA Mine $RUN" "１２００"
P1=$(item price_yen)
page "/admin/items/$IID/edit"; item_save "$(field ${T}_page.html form_ticket)" "FXA Mine $RUN" "1,300"
[ "$P1/$(item price_yen)" = "1200/1300" ]; check $? "CF-ADMIN-B5 １２００ and 1,300 are read as numbers" "$P1/$(item price_yen)"

echo "== CF-ADMIN-B7: a refused stock change stays on its dish"
CODE=$(hx "/admin/items/$IID/stock" /admin/items --data-urlencode "action=subtract" --data-urlencode "quantity=99" --data-urlencode "reason=why $RUN")
[ "$CODE" = 200 ] && [ "$(item stock_quantity)" = 8 ] && grep -q "id=\"item-row-$IID\"" $RESP && grep -q "stock-refused" $RESP \
  && grep -q "value=\"99\"" $RESP && grep -q "why $RUN" $RESP
check $? "CF-ADMIN-B7 removing 99 of 8 is refused on the row; quantity and reason kept" "code $CODE stock $(item stock_quantity)"
CODE=$(hx "/admin/items/$IID/stock" /admin/items --data-urlencode "from=edit" --data-urlencode "action=set" --data-urlencode "quantity=abc" --data-urlencode "reason=why $RUN")
[ "$CODE" = 200 ] && [ "$(item stock_quantity)" = 8 ] && grep -q "form-error" $RESP && grep -q 'value="abc"' $RESP && grep -q "why $RUN" $RESP
check $? "CF-ADMIN-B7 abc is refused on the edit page; quantity and reason kept" "code $CODE stock $(item stock_quantity)"

echo "== CF-ADMIN-B8: quick register keeps every row"
Q=(--data-urlencode "qrow_count=3")
for i in 0 1 2; do
  PRICE=$((500 + i)); [ $i = 1 ] && PRICE=""
  Q+=(--data-urlencode "q_name_$i=FXA Q$i $RUN" --data-urlencode "q_price_$i=$PRICE" --data-urlencode "q_tax_$i=reduced" --data-urlencode "q_category_$i=$CAT")
done
hx /admin/items/quick-register /admin/items "${Q[@]}" >/dev/null
QN() { db1 "SELECT count(*) FROM menu_items WHERE category_id = $CAT AND name LIKE 'FXA Q_ $RUN'"; }
[ "$(QN)" = 0 ] && [ "$(grep -c 'class="quick-row-error"' $RESP)" = 1 ] && grep -q "value=\"FXA Q0 $RUN\"" $RESP \
  && grep -q "value=\"FXA Q1 $RUN\"" $RESP && grep -q "value=\"FXA Q2 $RUN\"" $RESP && grep -q 'value="502"' $RESP
check $? "CF-ADMIN-B8 one row without a price: nothing registered, three rows kept, one marked" "registered $(QN)"
hx /admin/items/quick-register /admin/items "${Q[@]/#q_price_1=/q_price_1=501}" >/dev/null
[ "$(QN)" = 3 ]; check $? "CF-ADMIN-B8 with the price typed all three are registered" "registered $(QN)"

echo "== CF-ADMIN-B9: an old message goes with the next action that works"
hx "/admin/items/$IID/sold-out" /admin/items --data-urlencode "sold_out=true" >/dev/null
grep -q "item-row-$IID" $RESP && grep -qP 'id="hx-flash"[^>]*hx-swap-oob[^>]*>\s*</div>' $RESP
check $? "CF-ADMIN-B9 the sold-out switch empties the page's message line" "no empty message slot"

echo "== CF-ADMIN-B22: separators"
db "UPDATE menu_items SET price_yen = 1234567, is_sold_out = false, updated_at = now() WHERE id = $IID" >/dev/null
page "/admin/items?q=FXA+Mine"
grep -q "1,234,567" ${T}_page.html && ! grep -q "￥1234567" ${T}_page.html
check $? "CF-ADMIN-B22 a ￥1234567 dish reads ￥1,234,567 in the list" "no separators"

echo "== CF-ADMIN-B12/B13: the category sheet"
# Posts the whole sheet as shown on a saved page, with changes.
cat > ${T}_sheet.py <<'PY'
# usage: sheet.py page.html out-file id:field=value ...
import re, sys, html
from urllib.parse import urlencode
src = open(sys.argv[1], encoding="utf-8").read()
start = src.index('class="cat-bulk-form"')
form = src[start:src.index("<template data-cat-row-template", start)]
rows = {}
data = {"row_count": re.search(r'name="row_count" value="(\d+)"', form).group(1)}
for tag in re.findall(r"<input\b[^>]*>|<select\b[^>]*>.*?</select>", form, re.S):
    head = tag[:tag.index(">") + 1]
    name = re.search(r'name="([^"]*)"', head)
    if not name:
        continue
    name = name.group(1)
    if not name.startswith("row_"):
        continue
    if head.startswith("<select"):
        sel = re.search(r'<option value="([^"]*)"[^>]*\bselected', tag)
        data[name] = html.unescape(sel.group(1)) if sel else ""
    elif 'type="checkbox"' in head:
        if re.search(r"\bchecked\b", head) and "disabled" not in head:
            data[name] = "1"
    else:
        data[name] = html.unescape(re.search(r'value="([^"]*)"', head).group(1))
    m = re.match(r"row_(\d+)_id$", name)
    if m:
        rows[data[name]] = m.group(1)
for change in sys.argv[3:]:
    key, value = change.split("=", 1)
    cid, fld = key.split(":")
    data[f"row_{rows[cid]}_{fld}"] = value
open(sys.argv[2], "w").write(urlencode(data))
PY
sheet() { # saved-page change...
  local src=$1; shift
  python3 ${T}_sheet.py "$src" ${T}_sheet.txt "$@" || return 1
  hx /admin/categories/bulk-save /admin/categories --data "@${T}_sheet.txt" >/dev/null
}
cname() { db1 "SELECT name FROM menu_categories WHERE id = $1"; }
page /admin/categories; cp ${T}_page.html ${T}_tab_a.html; cp ${T}_page.html ${T}_tab_b.html
sheet ${T}_tab_a.html "$CAT:name=FXA A1 $RUN"
sheet ${T}_tab_b.html "$CAT2:name=FXA B2 $RUN"
[ "$(cname $CAT)/$(cname $CAT2)" = "FXA A1 $RUN/FXA B2 $RUN" ]
check $? "CF-ADMIN-B12a two people, two rows: both changes stand" "$(cname $CAT)/$(cname $CAT2)"
page /admin/categories; cp ${T}_page.html ${T}_tab_a.html; cp ${T}_page.html ${T}_tab_b.html
sheet ${T}_tab_a.html "$CAT:name=FXA A3 $RUN"
sheet ${T}_tab_b.html "$CAT:name=FXA B3 $RUN" "$CAT2:name=FXA B4 $RUN"
[ "$(cname $CAT)/$(cname $CAT2)" = "FXA A3 $RUN/FXA B2 $RUN" ] && grep -q 'role="alert"' $RESP \
  && [ "$(grep -c 'cat-row-error' $RESP)" = 1 ] && grep -q "value=\"FXA B3 $RUN\"" $RESP \
  && grep -q "value=\"FXA B4 $RUN\"" $RESP && grep -q "FXA A3 $RUN" $RESP
check $? "CF-ADMIN-B12b the same row: nothing saved, the row is named, typed text kept" "$(cname $CAT)/$(cname $CAT2)"
cp $RESP ${T}_tab_b.html
sheet ${T}_tab_b.html
[ "$(cname $CAT)/$(cname $CAT2)" = "FXA B3 $RUN/FXA B4 $RUN" ]
check $? "CF-ADMIN-B12b saving again on purpose applies both" "$(cname $CAT)/$(cname $CAT2)"
page /admin/categories
grep -q "data-cat-undelete" ${T}_page.html && grep -q "data-cat-delete-pending" ${T}_page.html
check $? "CF-ADMIN-B13 the sheet's Delete marks the row, with Undo" "no mark on the page"
DELCAT=$(create_category $JA "FXA Del $RUN" "FXA Del $RUN")
page /admin/categories; sheet ${T}_page.html "$DELCAT:delete=1"
[ -n "$DELCAT" ] && [ "$(db1 "SELECT count(*) FROM menu_categories WHERE id = $DELCAT")" = 0 ]
check $? "CF-ADMIN-B13 a marked row is deleted by Save all" "still there"

echo "== CF-ADMIN-B2: deactivating a table with an unpaid visit"
db "UPDATE menu_items SET price_yen = 1800, updated_at = now() WHERE id = $IID" >/dev/null
TOKEN=$(create_table $JA "FXA-T1-$RUN"); create_table $JA "FXA-T2-$RUN" >/dev/null
tid() { db1 "SELECT id FROM dining_tables WHERE label = '$1' AND branch_id = $SUITE_BID"; }
T1=$(tid "FXA-T1-$RUN"); T2=$(tid "FXA-T2-$RUN")
trow() { # table-id: its row from the list, on one line
  page /admin/tables
  tr '\n' ' ' < ${T}_page.html | grep -oP "<tr id=\"table-row-$1\">.*?</tr>"
}
rm -f $JG; curl -s -c $JG -o /dev/null "$BASE/t/$TOKEN"
gpost() { # url page args...
  local url=$1 ref=$2; shift 2
  curl -s -b $JG -c $JG "$BASE$ref" -o ${T}_gp.html
  curl -s -b $JG -c $JG -o ${T}_gr.html -X POST "$BASE$url" "$@" --data-urlencode "$CTF=$(csrf ${T}_gp.html)" $(order_confirm "$url" ${T}_gp.html)
}
trow $T1 > ${T}_before.txt; ASKED=$(field ${T}_before.txt visit)
gpost "/item/$IID/add" "/item/$IID" --data-urlencode "quantity=1"; gpost /order /cart
VISIT=$(db1 "SELECT id FROM table_sessions WHERE table_id = $T1 ORDER BY id DESC LIMIT 1")
trow $T1 > ${T}_t1.txt; trow $T2 > ${T}_t2.txt
[ -n "$VISIT" ] && [ "$(field ${T}_t1.txt visit)" = "$VISIT" ] && grep -q "1,800" ${T}_t1.txt \
  && [ -s ${T}_t2.txt ] && ! grep -q "left to pay" ${T}_t2.txt
check $? "CF-ADMIN-B2 the question names the open visit and ￥1,800; an empty table keeps the short one" "visit '$VISIT'"
active() { db1 "SELECT is_active FROM dining_tables WHERE id = $T1"; }
hx "/admin/tables/$T1/active" /admin/tables --data-urlencode "active=false" --data-urlencode "visit=$ASKED" >/dev/null
[ "$(active)" = t ] && grep -q "field-error" $RESP && grep -q "1,800" $RESP
check $? "CF-ADMIN-B2 a visit that started after the page was opened: asked again" "active $(active)"
hx "/admin/tables/$T1/active" /admin/tables --data-urlencode "active=false" --data-urlencode "visit=$VISIT" >/dev/null
[ "$(active)" = f ]; check $? "CF-ADMIN-B2 confirmed, the table is deactivated" "active $(active)"

echo "== CF-ADMIN-B18: the new QR code is announced"
hx "/admin/tables/$T2/regenerate" /admin/tables >/dev/null
grep -q "data-focus-panel" $RESP && grep -q "FXA-T2-$RUN is ready" $RESP
check $? "CF-ADMIN-B18 the answer carries the panel to focus and a notice naming the table" "missing"

echo "== CF-ADMIN-B16: option values"
hx /admin/options /admin/options/new --data-urlencode "name=FXA Opt $RUN" --data-urlencode "name_en=FXA Opt" >/dev/null
GID=$(db1 "SELECT id FROM option_groups WHERE name = 'FXA Opt $RUN'")
hx "/admin/options/$GID/values" "/admin/options/$GID/edit" --data-urlencode "name=FXA Cheese" --data-urlencode "name_en=Cheese" \
  --data-urlencode "price_delta_yen=100" --data-urlencode "display_order=1" >/dev/null
VID=$(db1 "SELECT id FROM option_values WHERE group_id = ${GID:-0}")
val() { db1 "SELECT price_delta_yen || '/' || is_active FROM option_values WHERE id = ${VID:-0}"; }
vsave() { # price [is_active arg...]
  local price=$1; shift
  curl -s -b $JA "$BASE/admin/options/$GID/edit" -o ${T}_opt.html
  local stamp=$(tr '\n' ' ' < ${T}_opt.html | grep -oP "id=\"option-value-$VID\".*?</form>" | grep -oP 'name="stamp" value="\K[^"]*')
  hx "/admin/options/$GID/values/$VID" "/admin/options/$GID/edit" --data-urlencode "name=FXA Cheese" --data-urlencode "name_en=Cheese" \
    --data-urlencode "price_delta_yen=$price" --data-urlencode "display_order=1" --data-urlencode "stamp=$stamp" "$@" >/dev/null
}
vsave 150 --data-urlencode "is_active=1"
[ "$(val)" = "150/true" ]; check $? "CF-ADMIN-B16b a value's price can be corrected" "$(val)"
vsave abc --data-urlencode "is_active=1"
[ "$(val)" = "150/true" ] && grep -q "field-error" $RESP && grep -q 'value="abc"' $RESP
check $? "CF-ADMIN-B16b a price of abc is refused on its row, typed text kept" "$(val)"
vsave 150
[ "$(val)" = "150/false" ]; check $? "CF-ADMIN-B16b a value can be taken off offer" "$(val)"

echo "== CF-D8: a price moves after the bulk preview"
BC=$(create_category $JA "FXA Bulk $RUN" "FXA Bulk $RUN")
BI=$(create_item $JA "$BC" "FXA Bulk Dish $RUN" "FXA Bulk Dish" 500 10 kitchen)
bprice() { db1 "SELECT price_yen FROM menu_items WHERE id = $BI"; }
BARGS=(--data-urlencode "scope=$BC" --data-urlencode "op=price" --data-urlencode "mode=fixed" --data-urlencode "amount=50")
hx /admin/items/bulk/preview /admin/items/bulk "${BARGS[@]}" >/dev/null; SEEN=$(field $RESP seen)
db "UPDATE menu_items SET price_yen = 900, updated_at = now() WHERE id = $BI" >/dev/null
hx /admin/items/bulk/apply /admin/items/bulk "${BARGS[@]}" --data-urlencode "confirm=1" --data-urlencode "seen=$SEEN" >/dev/null
[ "$(bprice)" = 900 ] && grep -q "changed after the preview" $RESP && grep -q "950" $RESP
check $? "CF-D8 the apply is refused and the new preview shows 900 -> 950" "price $(bprice)"
hx /admin/items/bulk/apply /admin/items/bulk "${BARGS[@]}" --data-urlencode "confirm=1" --data-urlencode "seen=$(field $RESP seen)" >/dev/null
[ "$(bprice)" = 950 ]; check $? "CF-D8 applying the fresh preview works" "price $(bprice)"

echo "== CF-ADMIN-B20: paragraphs typed in a browser"
TOKEN3=$(create_table $JA "FXA-T3-$RUN"); rm -f $JN; curl -s -c $JN -o /dev/null "$BASE/t/$TOKEN3"
SLUG="fxa-$(echo "$RUN" | tr -d -)"
hx /admin/content/pages /admin/content/pages/new --data-urlencode "slug=$SLUG" --data-urlencode "title=FXA Page $RUN" \
  --data-urlencode "title_en=FXA Page" --data-urlencode "body=$(printf 'one\r\n\r\ntwo')" --data-urlencode "body_en=" \
  --data-urlencode "is_published=1" >/dev/null
paras() { curl -s -b $JN "$BASE/info/$SLUG" -o ${T}_info.html; echo "$(grep -cP '<p[^>]*>\s*one\s*</p>' ${T}_info.html)$(grep -cP '<p[^>]*>\s*two\s*</p>' ${T}_info.html)"; }
P1=$(paras)
db "UPDATE content_pages SET body = E'one\r\n\r\ntwo' WHERE slug = '$SLUG'" >/dev/null
[ "$P1/$(paras)" = "11/11" ]; check $? "CF-ADMIN-B20 two paragraphs, also for a page saved with CRLF before" "$P1/$(paras)"

echo "== CF-ADMIN-B19: a new account starts in the branch being worked in"
page /admin/staff/new
tr '\n' ' ' < ${T}_page.html | grep -oP '<select name="home_branch_id">.*?</select>' | grep -q "value=\"$SUITE_BID\" selected"
check $? "CF-ADMIN-B19 the form offers the home branch, set to the working branch" "not offered"

echo "== CF-ADMIN-B10/B17: refusals in Japanese"
_lib_post $JA /admin/lang /admin --data-urlencode "lang=ja" >/dev/null
head -c 4000 /dev/urandom > ${T}_random.csv; printf '\xff\xfe\x00' >> ${T}_random.csv
CODE=$(upload /admin/items/import /admin/items/import -F "kind=items" -F "file=@${T}_random.csv;type=text/csv")
[ "$CODE" = 200 ] && grep -q "このファイルはCSVではありません" $RESP
check $? "CF-ADMIN-B17 random bytes named .csv are refused in Japanese, not a 500" "code $CODE"
upload "/admin/items/$IID/image" /admin/items -F "image=@${T}_random.csv;type=image/jpeg" >/dev/null
grep -q "対応していない画像形式です" $RESP && ! grep -q "Unsupported" $RESP
check $? "CF-ADMIN-B10 a wrong picture is refused in Japanese" "no Japanese message"
hx /admin/categories /admin/categories/new --data-urlencode "name=" --data-urlencode "name_en=" --data-urlencode "display_order=abc" >/dev/null
grep -q "field-error" $RESP && ! grep -qP 'field-error">[A-Za-z ]+[.]?<' $RESP
check $? "CF-ADMIN-B10 a category's refusals are in Japanese" "English in $(grep -oP 'field-error">[^<]*' $RESP | head -2 | tr '\n' ' ')"
page "/admin/items?q=FXA+Mine"
STATION=$(tr '\n' ' ' < ${T}_page.html | grep -oP "<tr[^>]*id=\"item-row-$IID\".*?</tr>")
[ -n "$STATION" ] && ! echo "$STATION" | grep -qP '>\s*kitchen\s*<'
check $? "CF-ADMIN-B10 the printer column has no raw code" "kitchen shown"
_lib_post $JA /admin/lang /admin --data-urlencode "lang=en" >/dev/null

echo "== The branch switcher names branches in the account's language"
BNAME=$(db1 "SELECT name FROM branches WHERE id = $SUITE_BID")
db "UPDATE branches SET name = '店 $RUN', name_en = 'Shop $RUN' WHERE id = $SUITE_BID" >/dev/null
page /admin
grep -q "Shop $RUN" ${T}_page.html && ! grep -q "店 $RUN" ${T}_page.html
check $? "An English account sees the branch's English name" "Japanese name shown"
db "UPDATE branches SET name = '$BNAME', name_en = '$BNAME' WHERE id = $SUITE_BID" >/dev/null

result
[ "$FAIL" = "0" ]
