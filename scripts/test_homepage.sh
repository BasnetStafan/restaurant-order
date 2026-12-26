#!/bin/bash
# Homepage pictures and the menu at a glance (workbook:
# docs/workbooks/WORKBOOK_MENU_HOMEPAGE.md, checks MH-07..MH-22 and
# MH-32..MH-36).
# Admin writes go to this run's throwaway branch; the public
# homepage renders the default branch (branch 1), which is only
# read here: the guard in result() fails the suite if branch 1
# changed.
BASE=http://127.0.0.1:3200
SUITE_NAME=homepage
. "$(dirname "$0")/lib.sh"

RUN=$(date +%Y%m%d-%H%M%S)
JA=/tmp/t1_hp_admin.txt
W=/tmp/t1_hp; mkdir -p $W

spost() { # jar url referrer-page [data args...] -> code; answer in $W/resp.html
  local jar=$1 url=$2 ref=$3; shift 3
  curl -s -b "$jar" "$BASE$ref" -o $W/spage.html
  local C=$(csrf $W/spage.html)
  local T=$(grep -o 'name="form_ticket" value="[^"]*"' $W/spage.html | head -1 | sed 's/.*value="//;s/"$//')
  curl -s -b "$jar" -c "$jar" -o $W/resp.html -w '%{http_code}' -X POST "$BASE$url" "$@" --data-urlencode "form_ticket=$T" --data-urlencode "$CTF=$C"
}
mpost() { # jar url [curl -F args...] -> code; htmx multipart like the page; headers in $W/hdr.txt
  local jar=$1 url=$2; shift 2
  curl -s -b "$jar" "$BASE/admin/content/shop" -o $W/mpage.html
  local C=$(csrf $W/mpage.html)
  curl -s -b "$jar" -c "$jar" -D $W/hdr.txt -o $W/mresp.html -w '%{http_code}' -X POST "$BASE$url" \
    -H "HX-Request: true" -H "x-csrf-token: $C" "$@"
}
hp_save() { # [field=value ...] the homepage form with every stored copy field
  local ARGS=() k
  declare -A F
  for k in landing_tagline landing_tagline_en landing_hero_title landing_hero_title_en landing_story_title landing_story_title_en landing_story_body landing_story_body_en landing_marquee landing_marquee_en landing_hero_image; do
    F[$k]=$(db "SELECT $k FROM shop_profile WHERE branch_id = $SUITE_BID")
  done
  F[landing_story_item_id]=$(db1 "SELECT coalesce(landing_story_item_id::text, '') FROM shop_profile WHERE branch_id = $SUITE_BID")
  local kv; for kv in "$@"; do F[${kv%%=*}]="${kv#*=}"; done
  for k in "${!F[@]}"; do ARGS+=(--data-urlencode "$k=${F[$k]}"); done
  spost $JA /admin/content/homepage /admin/content/homepage "${ARGS[@]}"
}
upfile() { # served path -> file on disk
  local dir=$(db1 "SELECT 1" >/dev/null; cd "$ROOT" && grep -E '^uploads_dir *=' config.toml | head -1 | sed 's/.*= *"\(.*\)"/\1/')
  [ -z "$dir" ] && dir="$ROOT/views/assets/images/uploads"
  case "$dir" in /*) ;; *) dir="$ROOT/$dir" ;; esac
  echo "$dir/${1#/assets/images/uploads/}"
}
hero() { db1 "SELECT landing_hero_image FROM shop_profile WHERE branch_id = $SUITE_BID"; }
map_row() { db1 "SELECT map_image_path || '|' || map_link_url FROM shop_profile WHERE branch_id = $SUITE_BID"; }

# Test pictures (made here, nothing external).
"$HOME/tools/img-venv/bin/python" -I -c "
from PIL import Image, ImageDraw
for name, colour in (('$W/dish.jpg', (190, 90, 40)), ('$W/map1.png', (230, 220, 200)), ('$W/map2.png', (200, 220, 230))):
    im = Image.new('RGB', (900, 600), colour); d = ImageDraw.Draw(im); d.rectangle((100, 100, 800, 500), outline=(120, 20, 40), width=12)
    im.save(name)
" || { echo "could not make the test pictures"; exit 2; }
printf 'not an image' > $W/fake.png

admin_login $JA

echo "== MH-07: the hero photo picker"
CAT=$(create_category $JA "HP 分類 $RUN" "HP cat $RUN")
ITEM=$(create_item $JA "$CAT" "HP 料理 $RUN" "HP dish $RUN" 900 reduced kitchen)
curl -s -b $JA $BASE/admin/items/$ITEM/edit -o $W/item.html
C=$(csrf $W/item.html)
curl -s -b $JA -c $JA -o /dev/null -X POST "$BASE/admin/items/$ITEM/image" -H "x-csrf-token: $C" -H "HX-Request: true" -F "image=@$W/dish.jpg;type=image/jpeg"
PHOTO=$(db1 "SELECT coalesce(image_path, '') FROM menu_items WHERE id = $ITEM")
curl -s -b $JA $BASE/admin/content/homepage -o $W/hp.html
if [ -n "$PHOTO" ] && grep -q 'name="landing_hero_image"' $W/hp.html && grep -qF "value=\"$PHOTO\"" $W/hp.html \
   && grep -A3 'name="landing_hero_image"' $W/hp.html | grep -q 'value=""' && grep -q 'data-combobox-input' $W/hp.html; then
  ok "MH-07 Homepage settings lists the branch's item photos in a searchable picker, automatic first"
else ng "MH-07 picker (photo '$PHOTO')"; fi
AUD0=$(db1 "SELECT count(*) FROM staff_audit_logs WHERE action = 'shop_profile.update'")
CODE=$(hp_save "landing_hero_image=$PHOTO")
curl -s -b $JA $BASE/admin/content/homepage -o $W/hp2.html
THUMB=$(grep -A2 'class="hp-hero-preview"' $W/hp2.html | grep -o 'src="[^"]*"' | sed 's/src="//;s/"$//')
if [ "$CODE" = "303" ] && [ "$(hero)" = "$PHOTO" ] && [ -n "$THUMB" ] \
   && [ "$(curl -s -o /dev/null -w '%{http_code}' $BASE$THUMB)" = "200" ] \
   && [ "$(db1 "SELECT count(*) FROM staff_audit_logs WHERE action = 'shop_profile.update'")" = "$((AUD0 + 1))" ]; then
  ok "MH-07 a picked photo is stored, previewed (the preview loads) and audited"
else ng "MH-07 pick (code $CODE, stored '$(hero)', preview '$THUMB')"; fi
for BAD in "/assets/images/uploads/../../config.toml" "https://example.com/x.jpg" "/assets/images/uploads/not-listed-$RUN.jpg"; do
  CODE=$(hp_save "landing_hero_image=$BAD")
  if [ "$CODE" = "200" ] && grep -q 'field-error' $W/resp.html && [ "$(hero)" = "$PHOTO" ]; then
    ok "MH-07 a crafted hero path is refused with a field error: $BAD"
  else ng "MH-07 crafted path $BAD (code $CODE, stored '$(hero)')"; fi
done
CODE=$(hp_save "landing_hero_image=")
[ "$CODE" = "303" ] && [ "$(hero)" = "" ] && ok "MH-07 clearing the picker returns to the automatic hero" \
  || ng "MH-07 clear (code $CODE, stored '$(hero)')"

echo "== MH-09..MH-12: the visit-section map on Shop settings"
curl -s -b $JA $BASE/admin/content/shop -o $W/shop.html
if grep -q 'id="shop-map"' $W/shop.html && grep -q 'name="map_image"' $W/shop.html && grep -q 'name="map_link_url"' $W/shop.html \
   && grep -A1 'action="/admin/content/shop/map"' $W/shop.html | grep -q 'hx-disabled-elt'; then
  ok "MH-09 Shop settings has the map section: image, maps link and an in-flight guard"
else ng "MH-09 map section"; fi
AUD0=$(db1 "SELECT count(*) FROM staff_audit_logs WHERE action LIKE 'shop_profile.map%'")
CODE=$(mpost $JA /admin/content/shop/map -F "map_image=@$W/map1.png;type=image/png" -F "map_link_url=https://maps.example.com/?q=timmur")
MAP1=$(db1 "SELECT map_image_path FROM shop_profile WHERE branch_id = $SUITE_BID")
F1=$(upfile "$MAP1")
if [ "$CODE" = "200" ] && grep -qi '^hx-redirect: /admin/content/shop?saved=1#shop-map' $W/hdr.txt \
   && [ "$(map_row)" = "$MAP1|https://maps.example.com/?q=timmur" ] && [ -f "$F1" ] && [ -f "${F1%.*}_medium.png" -o -f "${F1%.*}_medium.webp" ] \
   && [ "$(db1 "SELECT count(*) FROM staff_audit_logs WHERE action LIKE 'shop_profile.map%'")" = "$((AUD0 + 2))" ]; then
  ok "MH-09 a map image and link save together: file and derivatives stored, two audit rows, full redirect back"
else ng "MH-09 map save (code $CODE, row '$(map_row)', file '$F1')"; fi
curl -s -b $JA $BASE/admin/content/shop -o $W/shop2.html
SRC=$(grep -A1 'class="shop-map-preview"' $W/shop2.html | grep -o 'src="[^"]*"' | sed 's/src="//;s/"$//')
[ -n "$SRC" ] && [ "$(curl -s -o /dev/null -w '%{http_code}' $BASE$SRC)" = "200" ] && grep -qF 'value="https://maps.example.com/?q=timmur"' $W/shop2.html \
  && ok "MH-09 the page shows the stored map (preview loads) and the link" || ng "MH-09 preview ('$SRC')"
for BAD in "javascript:alert(1)" "http://" "https://exa mple.com/" "ftp://example.com/map"; do
  CODE=$(mpost $JA /admin/content/shop/map -F "map_link_url=$BAD")
  if [ "$CODE" = "200" ] && grep -q 'role="alert"' $W/mresp.html && grep -q 'id="shop-map"' $W/mresp.html \
     && [ "$(map_row)" = "$MAP1|https://maps.example.com/?q=timmur" ]; then
    ok "MH-10 a bad maps link is refused in place, nothing changes: $BAD"
  else ng "MH-10 bad link $BAD (code $CODE, row '$(map_row)')"; fi
done
N0=$(ls "$(dirname "$F1")" | wc -l)
CODE=$(mpost $JA /admin/content/shop/map -F "map_image=@$W/fake.png;type=image/png" -F "map_link_url=https://maps.example.com/?q=timmur")
if [ "$CODE" = "200" ] && grep -q 'role="alert"' $W/mresp.html && [ "$(map_row)" = "$MAP1|https://maps.example.com/?q=timmur" ] \
   && [ "$(ls "$(dirname "$F1")" | wc -l)" = "$N0" ]; then
  ok "MH-10 a file that is not an image is refused; no file stored, the map unchanged"
else ng "MH-10 fake image (code $CODE)"; fi
CODE=$(mpost $JA /admin/content/shop/map -F "map_image=@$W/map2.png;type=image/png" -F "map_link_url=https://maps.example.com/?q=timmur")
MAP2=$(db1 "SELECT map_image_path FROM shop_profile WHERE branch_id = $SUITE_BID")
if [ "$CODE" = "200" ] && [ -n "$MAP2" ] && [ "$MAP2" != "$MAP1" ] && [ -f "$(upfile "$MAP2")" ] && [ ! -f "$F1" ]; then
  ok "MH-11 replacing the map stores the new file and deletes the old one"
else ng "MH-11 replace (code $CODE, $MAP1 -> $MAP2)"; fi
CODE=$(mpost $JA /admin/content/shop/map -F "map_link_url=")
[ "$CODE" = "200" ] && [ "$(map_row)" = "$MAP2|" ] && ok "MH-11 an empty link clears it and keeps the image" || ng "MH-11 clear link ('$(map_row)')"
curl -s -b $JA $BASE/admin/content/shop -o $W/shop3.html
C=$(csrf $W/shop3.html)
CODE=$(curl -s -b $JA -c $JA -D $W/hdr.txt -o /dev/null -w '%{http_code}' -X POST $BASE/admin/content/shop/map/remove -H "HX-Request: true" --data-urlencode "$CTF=$C")
if [ "$CODE" = "200" ] && grep -qi '^hx-redirect:' $W/hdr.txt && [ "$(map_row)" = "|" ] && [ ! -f "$(upfile "$MAP2")" ] \
   && ! grep -q 'class="shop-map-preview"' <(curl -s -b $JA $BASE/admin/content/shop); then
  ok "MH-11 removing the map clears it and deletes its file; the page shows no preview"
else ng "MH-11 remove (code $CODE, row '$(map_row)')"; fi

echo "== MH-12: permission"
JNP=$W/np.txt
curl -s -b $JA $BASE/admin/staff/new -o $W/np_form.html
curl -s -b $JA -c $JA -o /dev/null -X POST $BASE/admin/staff --data-urlencode "home_branch_id=$SUITE_BID" \
  --data-urlencode "display_name=HP NoPerm $RUN" --data-urlencode "email=hp-np-$RUN@example.com" \
  --data-urlencode "$PWF=HpNoPerm-$RUN" --data-urlencode "$CTF=$(csrf $W/np_form.html)"
staff_login $JNP "hp-np-$RUN@example.com" "HpNoPerm-$RUN"
curl -s -b $JNP $BASE/admin -o $W/np_home.html
C=$(csrf $W/np_home.html)
P1=$(curl -s -b $JNP -o /dev/null -w '%{http_code}' -X POST $BASE/admin/content/shop/map -H "x-csrf-token: $C" -F "map_link_url=https://evil.example.com/")
P2=$(curl -s -b $JNP -o /dev/null -w '%{http_code}' -X POST $BASE/admin/content/shop/map/remove --data-urlencode "$CTF=$C")
[ "$P1" = "403" ] && [ "$P2" = "403" ] && [ "$(map_row)" = "|" ] \
  && ok "MH-12 without the content permission the map save and remove are 403" || ng "MH-12 permission ($P1/$P2)"

echo "== MH-18..MH-22: food and drink sections on Homepage settings (throwaway branch)"
sec_count() { db1 "SELECT count(*) FROM homepage_sections WHERE branch_id = $SUITE_BID"; }
sec_row() { db1 "SELECT story || '|' || story_en || '|' || display_order FROM homepage_sections WHERE id = ${1:-0}"; }
sec_audit() { db1 "SELECT count(*) FROM staff_audit_logs WHERE action = 'homepage_section.$1'"; }
SCAT=$(create_category $JA "HP 節 $RUN" "HP section $RUN")
SITEM=$(create_item $JA "$SCAT" "HP 節料理 $RUN" "HP section dish $RUN" 800 reduced kitchen)
SCAT2=$(create_category $JA "HP 飲み物 $RUN" "HP drinks $RUN")
SCAT3=$(create_category $JA "HP 予備 $RUN" "HP spare $RUN")
curl -s -b $JA $BASE/admin/content/homepage -o $W/sec0.html
if grep -q 'id="hp-sections"' $W/sec0.html && grep -q '<select name="category_id" data-combobox-select' $W/sec0.html \
   && grep -qF "<option value=\"$SCAT\"" $W/sec0.html && grep -qF "<option value=\"$SCAT2\"" $W/sec0.html \
   && grep -q 'action="/admin/content/homepage/sections"' $W/sec0.html \
   && grep 'action="/admin/content/homepage/sections"' $W/sec0.html | grep -q 'hx-disabled-elt="button\[type=submit\]"'; then
  ok "MH-18 Homepage settings has the sections block with a searchable category picker and an in-flight guard"
else ng "MH-18 sections block"; fi
N0=$(sec_count); A0=$(sec_audit add)
CODE=$(spost $JA /admin/content/homepage/sections /admin/content/homepage --data-urlencode "category_id=$SCAT" \
  --data-urlencode "story=モモの話 $RUN" --data-urlencode "story_en=Momo story $RUN" --data-urlencode "display_order=7")
SID=$(db1 "SELECT id FROM homepage_sections WHERE branch_id = $SUITE_BID AND category_id = $SCAT")
curl -s -b $JA $BASE/admin/content/homepage -o $W/sec1.html
if [ "$CODE" = "303" ] && [ -n "$SID" ] && [ "$(sec_row $SID)" = "モモの話 $RUN|Momo story $RUN|7" ] \
   && [ "$(sec_count)" = "$((N0 + 1))" ] && [ "$(sec_audit add)" = "$((A0 + 1))" ] \
   && grep -q "id=\"hp-section-$SID\"" $W/sec1.html && grep -qF "Momo story $RUN" $W/sec1.html \
   && ! grep -qF "<option value=\"$SCAT\"" $W/sec1.html; then
  ok "MH-18 adding a section stores the row, audits it, lists it with its stories and drops the category from the picker"
else ng "MH-18 add (code $CODE, id '$SID', row '$(sec_row $SID)')"; fi
CODE=$(spost $JA /admin/content/homepage/sections /admin/content/homepage --data-urlencode "category_id=$SCAT2" \
  --data-urlencode "story=" --data-urlencode "story_en=" --data-urlencode "display_order=")
SID2=$(db1 "SELECT id FROM homepage_sections WHERE branch_id = $SUITE_BID AND category_id = $SCAT2")
[ "$CODE" = "303" ] && [ -n "$SID2" ] && [ "$(sec_row $SID2)" = "||0" ] \
  && ok "MH-18 a section with empty stories and a blank order saves with order 0" || ng "MH-18 blank add (code $CODE, '$(sec_row $SID2)')"
FIRST=$(curl -s -b $JA $BASE/admin/content/homepage | grep -o 'id="hp-section-[0-9]*"' | head -1)
[ "$FIRST" = "id=\"hp-section-$SID2\"" ] && ok "MH-19 the list follows the order field (order 0 before order 7)" || ng "MH-19 list order ('$FIRST')"

A0=$(sec_audit update)
CODE=$(spost $JA /admin/content/homepage/sections/$SID /admin/content/homepage -H "HX-Request: true" -D $W/shdr.txt \
  --data-urlencode "story=  新しい話 $RUN  " --data-urlencode "story_en=New story $RUN" --data-urlencode "display_order=0")
FIRST=$(curl -s -b $JA $BASE/admin/content/homepage | grep -o 'id="hp-section-[0-9]*"' | head -1)
if [ "$CODE" = "200" ] && grep -qi '^hx-redirect: /admin/content/homepage?saved=1#hp-sections' $W/shdr.txt \
   && [ "$(sec_row $SID)" = "新しい話 $RUN|New story $RUN|0" ] && [ "$(sec_audit update)" = "$((A0 + 1))" ] \
   && [ "$FIRST" = "id=\"hp-section-$SID\"" ]; then
  ok "MH-19 saving a section stores the trimmed stories and order, audits it, and the order sorts the list"
else ng "MH-19 save (code $CODE, row '$(sec_row $SID)', first '$FIRST')"; fi
CODE=$(spost $JA /admin/content/homepage/sections/$SID2 /admin/content/homepage --data-urlencode "story=" --data-urlencode "story_en=" --data-urlencode "display_order=9999")
CODE=$(spost $JA /admin/content/homepage/sections/$SID /admin/content/homepage --data-urlencode "story=a" --data-urlencode "story_en=b" --data-urlencode "display_order=10000")
FIRST=$(curl -s -b $JA $BASE/admin/content/homepage | grep -o 'id="hp-section-[0-9]*"' | head -1)
[ "$CODE" = "200" ] && grep -q 'field-error' $W/resp.html && [ "$(sec_row $SID)" = "新しい話 $RUN|New story $RUN|0" ] \
  && [ "$(sec_row $SID2)" = "||9999" ] && [ "$FIRST" = "id=\"hp-section-$SID\"" ] \
  && ok "MH-19 order 9999 is accepted, 10000 is refused in place and nothing changes" || ng "MH-19 order range (code $CODE)"

LONG=$(printf 'x%.0s' $(seq 1001))
OTHER=$(db1 "SELECT id FROM menu_categories WHERE branch_id <> $SUITE_BID AND NOT is_system ORDER BY id LIMIT 1")
SYS=$(db1 "SELECT id FROM menu_categories WHERE branch_id = $SUITE_BID AND is_system LIMIT 1")
N0=$(sec_count); NALL=$(db1 "SELECT count(*) FROM homepage_sections")
for CASE in "other-branch|${OTHER:-0}|s|0" "system|${SYS:-0}|s|0" "repeat|$SCAT|s|0" "long-story|$SCAT3|$LONG|0" "order-abc|$SCAT3|s|abc" "no-category||s|0"; do
  IFS='|' read -r LABEL CID STORY ORD <<< "$CASE"
  CODE=$(spost $JA /admin/content/homepage/sections /admin/content/homepage --data-urlencode "category_id=$CID" \
    --data-urlencode "story=$STORY" --data-urlencode "story_en=" --data-urlencode "display_order=$ORD")
  if [ "$CODE" = "200" ] && grep -q 'field-error' $W/resp.html && grep -q 'id="hp-sections"' $W/resp.html \
     && [ "$(sec_count)" = "$N0" ] && [ "$(db1 "SELECT count(*) FROM homepage_sections")" = "$NALL" ]; then
    ok "MH-20 refused with a field message, nothing saved: $LABEL"
  else ng "MH-20 $LABEL (code $CODE, count $(sec_count) vs $N0)"; fi
done
CODE=$(spost $JA /admin/content/homepage/sections/$SID /admin/content/homepage --data-urlencode "story=$LONG" --data-urlencode "story_en=" --data-urlencode "display_order=1")
[ "$CODE" = "200" ] && grep -q 'field-error' $W/resp.html && [ "$(sec_row $SID)" = "新しい話 $RUN|New story $RUN|0" ] \
  && ok "MH-20 saving a 1001-character story is refused in place; the stored story stays" || ng "MH-20 long save (code $CODE)"
MISSING=$(db1 "SELECT coalesce(max(id), 0) + 1000 FROM homepage_sections")
OSID=$(db1 "SELECT id FROM homepage_sections WHERE branch_id <> $SUITE_BID ORDER BY id LIMIT 1")
for TID in $MISSING $OSID; do
  BEFORE=$(db1 "SELECT md5(string_agg(id || story || story_en || display_order, ',' ORDER BY id)) FROM homepage_sections")
  P1=$(spost $JA /admin/content/homepage/sections/$TID /admin/content/homepage --data-urlencode "story=crafted $RUN" --data-urlencode "story_en=" --data-urlencode "display_order=1")
  P2=$(spost $JA /admin/content/homepage/sections/$TID/remove /admin/content/homepage)
  AFTER=$(db1 "SELECT md5(string_agg(id || story || story_en || display_order, ',' ORDER BY id)) FROM homepage_sections")
  [ "$P1" = "404" ] && [ "$P2" = "404" ] && [ "$BEFORE" = "$AFTER" ] \
    && ok "MH-20 a section id outside the working branch is not found for save and remove ($TID), nothing written" \
    || ng "MH-20 foreign section $TID ($P1/$P2)"
done

C=$(csrf $W/np_home.html)
N0=$(sec_count)
P1=$(curl -s -b $JNP -o /dev/null -w '%{http_code}' -X POST $BASE/admin/content/homepage/sections --data-urlencode "category_id=$SCAT3" --data-urlencode "$CTF=$C")
P2=$(curl -s -b $JNP -o /dev/null -w '%{http_code}' -X POST $BASE/admin/content/homepage/sections/$SID --data-urlencode "story=np" --data-urlencode "$CTF=$C")
P3=$(curl -s -b $JNP -o /dev/null -w '%{http_code}' -X POST $BASE/admin/content/homepage/sections/$SID2/remove --data-urlencode "$CTF=$C")
[ "$P1" = "403" ] && [ "$P2" = "403" ] && [ "$P3" = "403" ] && [ "$(sec_count)" = "$N0" ] && [ "$(sec_row $SID)" = "新しい話 $RUN|New story $RUN|0" ] \
  && ok "MH-20 without the content permission the section add, save and remove are 403" || ng "MH-20 permission ($P1/$P2/$P3)"

A0=$(sec_audit remove)
CODE=$(spost $JA /admin/content/homepage/sections/$SID/remove /admin/content/homepage)
curl -s -b $JA $BASE/admin/content/homepage -o $W/sec2.html
if [ "$CODE" = "303" ] && [ "$(db1 "SELECT count(*) FROM homepage_sections WHERE id = $SID")" = "0" ] \
   && [ "$(db1 "SELECT count(*) FROM menu_categories WHERE id = $SCAT")" = "1" ] \
   && [ "$(db1 "SELECT count(*) FROM menu_items WHERE id = ${SITEM:-0}")" = "1" ] \
   && [ "$(sec_audit remove)" = "$((A0 + 1))" ] && [ -n "$(sec_row $SID2)" ] \
   && ! grep -q "id=\"hp-section-$SID\"" $W/sec2.html && grep -qF "<option value=\"$SCAT\"" $W/sec2.html; then
  ok "MH-22 removing a section deletes only that section (category, dish and the other section stay); the category is offered again"
else ng "MH-22 remove (code $CODE)"; fi
grep -q 'data-confirm="' <(grep "sections/$SID2/remove" -A1 $W/sec2.html) \
  && ok "MH-22 the remove button asks for confirmation first" || ng "MH-22 remove confirmation"

echo "== MH-13..MH-16: the public homepage (branch 1, read only)"
curl -s $BASE/ -o $W/home.html
curl -s -H 'Cookie: lang=en' $BASE/?lang=en -o $W/home_en.html
EXPECT=$(db1 "SELECT count(*) FROM menu_categories c LEFT JOIN menu_categories p ON p.id = c.parent_id WHERE c.branch_id = 1 AND c.is_active AND COALESCE(p.is_active, true) AND EXISTS (SELECT 1 FROM menu_items i WHERE i.category_id = c.id AND i.branch_id = 1 AND i.is_active)")
GOT=$(grep -c 'class="home-menu-card' $W/home.html)
[ "$GOT" = "$EXPECT" ] && [ "$GOT" -gt 0 ] && grep -q 'id="menu"' $W/home.html \
  && ok "MH-13 the menu at a glance shows one card per visible category with visible items ($GOT)" \
  || ng "MH-13 glance cards ($GOT, expected $EXPECT)"
BROKEN=0
for SRC in $(grep -o '<img src="/assets/images/uploads/[^"]*"' $W/home.html | sed 's/<img src="//;s/"$//' | sort -u); do
  [ "$(curl -s -o /dev/null -w '%{http_code}' $BASE$SRC)" = "200" ] || BROKEN=$((BROKEN + 1))
done
[ "$BROKEN" = "0" ] && ok "MH-14 every uploaded picture on the homepage loads (hero, cards, dishes)" || ng "MH-14 $BROKEN broken pictures"
grep -q 'href="#menu"' $W/home.html && ok "MH-15 the hero's menu button points at the menu at a glance" || ng "MH-15 hero menu button"
HAS_VISIT=$(db1 "SELECT (coalesce(address,'') <> '' OR coalesce(phone,'') <> '' OR coalesce(opening_hours,'') <> '' OR map_image_path <> '' OR map_link_url <> '') FROM shop_profile WHERE branch_id = 1")
if [ "$HAS_VISIT" = "t" ]; then grep -q 'class="home-visit' $W/home.html; else ! grep -q 'class="home-visit' $W/home.html; fi \
  && ok "MH-16 the visit section shows exactly when the shop has an address, phone, hours or map ($HAS_VISIT)" \
  || ng "MH-16 visit section ($HAS_VISIT)"
[ "$(db1 "SELECT map_image_path = '' FROM shop_profile WHERE branch_id = 1")" = "t" ] && ! grep -q 'class="home-map' $W/home.html \
  && ok "MH-16 no map is set on the default branch, so no map block renders (unset degrades to today's page)" \
  || ng "MH-16 unset map"


echo "== MH-32..MH-36: dish lists open in place (branch 1, read only)"
! grep -q 'popover' $W/home.html && ! grep -q 'role="dialog"' $W/home.html \
  && ok "MH-34 the homepage has no dish-list panel (no popover, no dialog)" || ng "MH-34 panel markup still present"
CATS=$(grep -o 'data-cat-toggle="[0-9]*"' $W/home.html | grep -o '[0-9]*')
LINKS_OK=1; ROWS_OK=1
for CID in $CATS; do
  grep -q "href=\"#dishes-$CID\" data-cat-toggle=\"$CID\"" $W/home.html && grep -q "id=\"dishes-$CID\"" $W/home.html || LINKS_OK=0
  WANT=$(db1 "SELECT count(*) FROM menu_items WHERE branch_id = 1 AND category_id = $CID AND is_active")
  GOTR=$(python3 -c "import re,sys; h=open(sys.argv[1]).read(); m=re.search(r'id=\"dishes-'+sys.argv[2]+r'\".*?</section>', h, re.S); print(m.group(0).count('class=\"home-dish\"') if m else -1)" $W/home.html $CID)
  [ "$WANT" = "$GOTR" ] || ROWS_OK=0
done
[ -n "$CATS" ] && [ "$LINKS_OK" = "1" ] \
  && ok "MH-35 every dish count is a link to its own in-page list (works without JavaScript)" || ng "MH-35 count links / list anchors"
[ -n "$CATS" ] && [ "$ROWS_OK" = "1" ] \
  && ok "MH-32 each in-place list holds exactly the category's guest-visible dishes" || ng "MH-32 in-place list contents"
# English through the language switch, as a guest would (the
# form posts with its CSRF token).
GJ=$W/guest_en.txt; rm -f $GJ
curl -s -c $GJ -b $GJ $BASE/ -o $W/guest.html
GC=$(csrf $W/guest.html)
curl -s -c $GJ -b $GJ -o /dev/null -X POST $BASE/lang --data-urlencode lang=en --data-urlencode next=/ --data-urlencode "$CTF=$GC"
curl -s -b $GJ $BASE/ -o $W/home_en_real.html
grep -q '<html lang="en"' $W/home_en_real.html && grep -q 'class="home-cat-list-foot" hidden' $W/home_en_real.html \
  && grep -q '>Show less<' $W/home_en_real.html && grep -q '>折りたたむ<' $W/home.html \
  && ok "MH-36 the in-list collapse button reads Show less / 折りたたむ (catalogue text)" || ng "MH-36 collapse button text"
PW_PY=""; PW_LIBS=""
if [ -x "$HOME/tools/vp-venv/bin/python" ]; then
  PW_PY="$HOME/tools/vp-venv/bin/python"; PW_LIBS="$HOME/tools/chromelibs/usr/lib/x86_64-linux-gnu"
fi
if [ -n "$PW_PY" ]; then
  LD_LIBRARY_PATH="$PW_LIBS" "$PW_PY" "$(dirname "$0")/homepage_inplace.py" "$BASE/" > $W/inplace.log 2>&1
  while IFS= read -r LINE; do
    case "$LINE" in
      "PASS "*) ok "${LINE#PASS }" ;;
      "FAIL "*) ng "${LINE#FAIL }" ;;
    esac
  done < $W/inplace.log
  grep -q '^PASS ' $W/inplace.log || ng "MH-32..36 browser pass produced no results (see $W/inplace.log)"
else
  ng "MH-32..36 browser pass (playwright venv missing)"
fi

result
[ "$FAIL" = "0" ]
