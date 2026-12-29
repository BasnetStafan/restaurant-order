#!/bin/bash
# Lost-update guards (workbook: docs/WORKBOOK_LOCKING.md,
# checks LK-01..LK-13). Two tabs = two renders in one
# session; two sessions = two cookie jars. The stale save
# must be refused and the first save's values must remain
# stored, on every guarded surface.
BASE=http://127.0.0.1:3200
. "$(dirname "$0")/lib.sh"

RUN=$(date +%Y%m%d-%H%M%S)
JA=/tmp/t1_lk_admin.txt
JB=/tmp/t1_lk_admin2.txt
JC=/tmp/t1_lk_customer.txt

ticket() { grep -o 'name="form_ticket" value="[^"]*"' "$1" | head -1 | sed 's/.*value="//;s/"$//'; }
post_form() { # jar url referrer [data args...] -> "code redirect"
  local jar=$1 url=$2 ref=$3; shift 3
  curl -s -b "$jar" "$BASE$ref" -o /tmp/t1_lk_form.html
  local C=$(csrf /tmp/t1_lk_form.html)
  curl -s -b "$jar" -c "$jar" -o /tmp/t1_lk_resp.html -w '%{http_code} %{redirect_url}' -X POST "$BASE$url" "$@" --data-urlencode "$CTF=$C"
}

echo "== setup"
admin_login $JA
admin_login $JB
CAT=$(create_category $JA "LK Cat $RUN" "LK Cat $RUN")
ITEM=$(create_item $JA "$CAT" "LK Dish $RUN" "LK Dish EN $RUN" 800 10 kitchen)
ok "fixtures ready (item $ITEM)"

item_save() { # jar ticket name -> "code redirect"
  post_form "$1" "/admin/items/$ITEM" "/admin/items/$ITEM/edit" \
    --data-urlencode "category_id=$CAT" --data-urlencode "name=$3" --data-urlencode "name_en=LK EN" \
    --data-urlencode "description=" --data-urlencode "description_en=" --data-urlencode "price_yen=800" \
    --data-urlencode "tax_class=standard" --data-urlencode "printer_target=kitchen" --data-urlencode "highlight=" \
    --data-urlencode "display_order=0" --data-urlencode "is_active=1" --data-urlencode "form_ticket=$2"
}
item_ticket() { curl -s -b "$1" "$BASE/admin/items/$ITEM/edit" -o /tmp/t1_lk_page.html; ticket /tmp/t1_lk_page.html; }

echo "== LK-01: item, two tabs"
T1=$(item_ticket $JA); T2=$(item_ticket $JA)
R2=$(item_save $JA "$T2" "LK Tab2 $RUN")
R1=$(item_save $JA "$T1" "LK Tab1 STALE $RUN")
STORED=$(db1 "SELECT name FROM menu_items WHERE id = $ITEM")
if echo "$R2" | grep -q "saved=1" && grep -q "changed after you opened" /tmp/t1_lk_resp.html && [ "$STORED" = "LK Tab2 $RUN" ]; then
  ok "LK-01 tab2 saved, tab1's stale save refused, stored value is tab2's"
else ng "LK-01 two tabs (r2=$R2 r1=$R1 stored=$STORED)"; fi

echo "== LK-02: item, two sessions"
TA=$(item_ticket $JA); TB=$(item_ticket $JB)
RB=$(item_save $JB "$TB" "LK SessionB $RUN")
RA=$(item_save $JA "$TA" "LK SessionA STALE $RUN")
STORED=$(db1 "SELECT name FROM menu_items WHERE id = $ITEM")
if echo "$RB" | grep -q "saved=1" && grep -q "changed after you opened" /tmp/t1_lk_resp.html && [ "$STORED" = "LK SessionB $RUN" ]; then
  ok "LK-02 session B saved, session A's stale save refused"
else ng "LK-02 two sessions (rb=$RB ra=$RA stored=$STORED)"; fi

echo "== LK-03: replayed ticket"
T=$(item_ticket $JA)
R1=$(item_save $JA "$T" "LK Replay First $RUN")
R2=$(item_save $JA "$T" "LK Replay Second $RUN")
STORED=$(db1 "SELECT name FROM menu_items WHERE id = $ITEM")
if echo "$R1" | grep -q "saved=1" && grep -q "changed after you opened" /tmp/t1_lk_resp.html && [ "$STORED" = "LK Replay First $RUN" ]; then
  ok "LK-03 first save lands, the replayed ticket is refused and changes nothing"
else ng "LK-03 replay (r1=$R1 r2=$R2 stored=$STORED)"; fi

echo "== LK-04: fresh save after a refusal"
T=$(item_ticket $JA)
R=$(item_save $JA "$T" "LK Fresh $RUN")
STORED=$(db1 "SELECT name FROM menu_items WHERE id = $ITEM")
if echo "$R" | grep -q "saved=1" && [ "$STORED" = "LK Fresh $RUN" ]; then
  ok "LK-04 the reloaded page's fresh ticket saves"
else ng "LK-04 fresh save (r=$R stored=$STORED)"; fi

echo "== LK-10: a toggle invalidates an open form"
T=$(item_ticket $JA)
curl -s -b $JA "$BASE/admin/items/$ITEM/edit" -o /tmp/t1_lk_form.html
C=$(csrf /tmp/t1_lk_form.html)
curl -s -b $JA -c $JA -o /dev/null -X POST "$BASE/admin/items/$ITEM/sold-out" --data-urlencode "sold_out=true" --data-urlencode "$CTF=$C"
R=$(item_save $JA "$T" "LK After Toggle $RUN")
STORED=$(db1 "SELECT name FROM menu_items WHERE id = $ITEM")
db "UPDATE menu_items SET is_sold_out = false WHERE id = $ITEM" >/dev/null
if grep -q "changed after you opened" /tmp/t1_lk_resp.html && [ "$STORED" = "LK Fresh $RUN" ]; then
  ok "LK-10 the sold-out toggle moved the stamp; the open form's save is refused"
else ng "LK-10 toggle invalidation (r=$R stored=$STORED)"; fi

echo "== LK-05: shop profile, two tabs"
shop_ticket() { curl -s -b "$1" "$BASE/admin/content/shop" -o /tmp/t1_lk_page.html; ticket /tmp/t1_lk_page.html; }
shop_save() {
  post_form "$1" "/admin/content/shop" "/admin/content/shop" \
    --data-urlencode "shop_name=$3" --data-urlencode "phone=" --data-urlencode "address=" \
    --data-urlencode "opening_hours=" --data-urlencode "business_day_start=00:00" \
    --data-urlencode "form_ticket=$2"
}
ORIG_SHOP=$(db1 "SELECT shop_name FROM shop_profile WHERE branch_id = $SUITE_BID")
S1=$(shop_ticket $JA); S2=$(shop_ticket $JA)
R2=$(shop_save $JA "$S2" "LK Shop Tab2 $RUN")
R1=$(shop_save $JA "$S1" "LK Shop STALE $RUN")
STORED=$(db1 "SELECT shop_name FROM shop_profile WHERE branch_id = $SUITE_BID")
db "UPDATE shop_profile SET shop_name = '$ORIG_SHOP' WHERE branch_id = $SUITE_BID" >/dev/null
if echo "$R2" | grep -q "saved=1" && grep -q "changed after you opened" /tmp/t1_lk_resp.html && [ "$STORED" = "LK Shop Tab2 $RUN" ]; then
  ok "LK-05 shop profile: stale tab refused, tab2's name kept (original restored after)"
else ng "LK-05 shop profile (r2=$R2 r1=$R1 stored=$STORED)"; fi

echo "== LK-06: staff account, two tabs"
curl -s -b $JA $BASE/admin/staff/new -o /tmp/t1_lk_form.html
C=$(csrf /tmp/t1_lk_form.html)
curl -s -b $JA -c $JA -o /dev/null -X POST $BASE/admin/staff --data-urlencode "home_branch_id=$SUITE_BID" \
  --data-urlencode "display_name=LK Target $RUN" --data-urlencode "email=lk-target-$RUN@example.com" \
  --data-urlencode "$PWF=TargetPass-$RUN" --data-urlencode "$CTF=$C"
TID=$(db1 "SELECT id FROM staff WHERE email = 'lk-target-$RUN@example.com'")
acct_ticket() { curl -s -b "$1" "$BASE/admin/staff/$TID/edit" -o /tmp/t1_lk_page.html; ticket /tmp/t1_lk_page.html; }
acct_save() { # jar ticket name [permfield]
  local ARGS=(--data-urlencode "display_name=$3" --data-urlencode "email=lk-target-$RUN@example.com"
    --data-urlencode "$PWF=" --data-urlencode "is_active=1" --data-urlencode "form_ticket=$2"
    --data-urlencode "home_branch_id=$SUITE_BID")
  [ -n "$4" ] && ARGS+=(--data-urlencode "$4=1")
  post_form "$1" "/admin/staff/$TID" "/admin/staff/$TID/edit" "${ARGS[@]}"
}
A1=$(acct_ticket $JA); A2=$(acct_ticket $JA)
R2=$(acct_save $JA "$A2" "LK Acct Tab2 $RUN" "perm_settings")
acct_save $JA "$A1" "LK Acct STALE $RUN" >/dev/null
STORED=$(db1 "SELECT display_name FROM staff WHERE id = $TID")
PERMS=$(db1 "SELECT permissions::text FROM staff WHERE id = $TID")
if echo "$R2" | grep -q "saved=1" && grep -q "changed after you opened" /tmp/t1_lk_resp.html \
   && [ "$STORED" = "LK Acct Tab2 $RUN" ] && [ "$PERMS" = "{settings}" ]; then
  ok "LK-06 account: stale save re-rendered with the explanation, tab2's name and permission set kept"
else ng "LK-06 account (r2=$R2 stored=$STORED perms=$PERMS)"; fi

echo "== LK-07: printer settings, two tabs"
AID=$(db1 "SELECT id FROM staff WHERE email = '$ADMIN_EMAIL'")
# The role is saved and restored with the permissions: the
# stripping edit below saves the account as Custom (a role's
# bundle would override the ticked set), and an account left
# Custom loses its branch reach (DV-4).
ADMIN_PERMS_SAVED=$(db1 "SELECT permissions::text FROM staff WHERE id = $AID")
[ -n "$ADMIN_PERMS_SAVED" ] || ADMIN_PERMS_SAVED='{}'
ADMIN_ROLE_SAVED=$(db1 "SELECT coalesce(role, '') FROM staff WHERE id = $AID")
# The stripped (Custom) account loses its branch reach (DV-4) and
# works only in its home, so it is homed in the suite branch while
# stripped; the home is restored with the role.
ADMIN_HOME_SAVED=$(db1 "SELECT home_branch_id FROM staff WHERE id = $AID")
curl -s -b $JA $BASE/admin/staff/$AID/edit -o /tmp/t1_lk_form.html
C=$(csrf /tmp/t1_lk_form.html)
GT=$(ticket /tmp/t1_lk_form.html)
curl -s -b $JA -c $JA -o /dev/null -X POST $BASE/admin/staff/$AID --data-urlencode "home_branch_id=$SUITE_BID" \
  --data-urlencode "display_name=$(db1 "SELECT display_name FROM staff WHERE id = $AID")" \
  --data-urlencode "email=$ADMIN_EMAIL" --data-urlencode "$PWF=" --data-urlencode "is_active=1" \
  --data-urlencode "perm_settings=1" --data-urlencode "form_ticket=$GT" --data-urlencode "$CTF=$C"
ps_ticket() { curl -s -b "$1" "$BASE/admin/printers" -o /tmp/t1_lk_page.html; ticket /tmp/t1_lk_page.html; }
ps_save() {
  post_form "$1" "/admin/printers" "/admin/printers" \
    --data-urlencode "kitchen_channel=tcp" --data-urlencode "kitchen_host=127.0.0.1" \
    --data-urlencode "kitchen_port=$3" --data-urlencode "kitchen_mac=" --data-urlencode "kitchen_format=escpos" \
    --data-urlencode "counter_channel=tcp" --data-urlencode "counter_host=127.0.0.1" \
    --data-urlencode "counter_port=9100" --data-urlencode "counter_mac=" --data-urlencode "counter_format=escpos" \
    --data-urlencode "cloudprnt_username=" --data-urlencode "cloudprnt_credential=" --data-urlencode "form_ticket=$2"
}
P1=$(ps_ticket $JA); P2=$(ps_ticket $JA)
ps_save $JA "$P2" 9102 >/dev/null
ps_save $JA "$P1" 9103 >/dev/null
STORED=$(db1 "SELECT kitchen_port FROM printer_settings WHERE branch_id = $SUITE_BID")
db "UPDATE printer_settings SET kitchen_port = NULL WHERE branch_id = $SUITE_BID" >/dev/null
db "UPDATE staff SET permissions = '$ADMIN_PERMS_SAVED', role = NULLIF('$ADMIN_ROLE_SAVED', ''), home_branch_id = $ADMIN_HOME_SAVED WHERE id = $AID" >/dev/null
if grep -q "changed after you opened" /tmp/t1_lk_resp.html && [ "$STORED" = "9102" ]; then
  ok "LK-07 printer settings: stale save refused with the explanation, tab2's port kept"
else ng "LK-07 printer settings (stored=$STORED)"; fi

echo "== LK-09: category + table rename, two tabs"
cat_ticket() { curl -s -b "$1" "$BASE/admin/categories/$CAT/edit" -o /tmp/t1_lk_page.html; ticket /tmp/t1_lk_page.html; }
cat_save() {
  post_form "$1" "/admin/categories/$CAT" "/admin/categories/$CAT/edit" \
    --data-urlencode "name=$3" --data-urlencode "name_en=LK Cat" --data-urlencode "display_order=0" \
    --data-urlencode "is_active=1" --data-urlencode "form_ticket=$2"
}
K1=$(cat_ticket $JA); K2=$(cat_ticket $JA)
cat_save $JA "$K2" "LK Cat Tab2 $RUN" >/dev/null
R=$(cat_save $JA "$K1" "LK Cat STALE $RUN")
STORED=$(db1 "SELECT name FROM menu_categories WHERE id = $CAT")
CATOK=0; grep -q "changed after you opened" /tmp/t1_lk_resp.html && [ "$STORED" = "LK Cat Tab2 $RUN" ] && CATOK=1
TOKEN=$(create_table $JA "LK-TBL-$RUN")
TID2=$(db1 "SELECT id FROM dining_tables WHERE label = 'LK-TBL-$RUN'")
cat > /tmp/tbl_ticket.py <<'PYEOF'
import re, sys
html = open("/tmp/t1_lk_tables.html").read()
forms = re.findall(r'action="/admin/tables/(\d+)/rename".*?name="form_ticket" value="([^"]*)"', html, re.S)
print(dict(forms).get(sys.argv[1], ""))
PYEOF
# The tables list is paginated (RP-17): the fresh table sits
# on whichever page its label sorts to, so the ticket fetch
# must ask for that page (20 per page, staff_per_page).
TBLPAGE=$(db1 "SELECT ((rank - 1) / 20) + 1 FROM (SELECT id, ROW_NUMBER() OVER (ORDER BY label, id) AS rank FROM dining_tables WHERE branch_id = $SUITE_BID) r WHERE id = $TID2")
tbl_ticket() { # the ticket inside this table's rename form
  curl -s -b "$1" "$BASE/admin/tables?page=$TBLPAGE" -o /tmp/t1_lk_tables.html
  python3 /tmp/tbl_ticket.py "$TID2"
}
tbl_save() {
  post_form "$1" "/admin/tables/$TID2/rename" "/admin/tables" \
    --data-urlencode "label=$3" --data-urlencode "form_ticket=$2"
}
B1=$(tbl_ticket $JA); B2=$(tbl_ticket $JA)
tbl_save $JA "$B2" "LK TBL Tab2 $RUN" >/dev/null
tbl_save $JA "$B1" "LK TBL STALE $RUN" >/dev/null
STORED=$(db1 "SELECT label FROM dining_tables WHERE id = $TID2")
TBLOK=0; grep -q "changed after you opened" /tmp/t1_lk_resp.html && [ "$STORED" = "LK TBL Tab2 $RUN" ] && TBLOK=1
if [ "$CATOK" = "1" ] && [ "$TBLOK" = "1" ]; then
  ok "LK-09 category and table rename: stale saves refused, first saves kept"
else ng "LK-09 category/table (cat=$CATOK tbl=$TBLOK stored_tbl=$STORED)"; fi

echo "== LK-08: order advance is conditional by construction"
curl -s -c $JC -o /dev/null $BASE/t/$TOKEN
cpost() { # jar url referrer [data args...]
  local jar=$1 url=$2 ref=$3; shift 3
  curl -s -b "$jar" "$BASE$ref" -o /tmp/t1_lk_cpage.html
  local C=$(csrf /tmp/t1_lk_cpage.html)
  curl -s -b "$jar" -c "$jar" -o /tmp/t1_lk_cresp.html -w '%{http_code}' -X POST "$BASE$url" "$@" --data-urlencode "$CTF=$C" $(order_confirm "$url" /tmp/t1_lk_cpage.html)
}
cpost $JC "/item/$ITEM/add" "/item/$ITEM" --data-urlencode "quantity=1" >/dev/null
cpost $JC /order /cart >/dev/null
OID=$(db1 "SELECT id FROM orders WHERE table_session_id = (SELECT id FROM table_sessions WHERE table_id = $TID2 ORDER BY id DESC LIMIT 1) ORDER BY id DESC LIMIT 1")
advance() {
  curl -s -b $JA "$BASE/admin/orders" -o /tmp/t1_lk_form.html
  local C=$(csrf /tmp/t1_lk_form.html)
  curl -s -L -b $JA -c $JA -o /tmp/t1_lk_resp.html -w '%{http_code}' "$BASE/admin/orders/$OID/advance" \
    --data-urlencode "to=$1" --data-urlencode "$CTF=$C"
}
advance cooking >/dev/null
S1=$(db1 "SELECT status FROM orders WHERE id = $OID")
advance cooking >/dev/null
S2=$(db1 "SELECT status FROM orders WHERE id = $OID")
if [ "$S1" = "cooking" ] && [ "$S2" = "cooking" ] && grep -q "is already Cooking\|すでに" /tmp/t1_lk_resp.html; then
  ok "LK-08 first advance lands; the duplicate advance is refused, status unchanged"
else ng "LK-08 advance (s1=$S1 s2=$S2)"; fi

echo "== LK-11: option group, two tabs"
post_form $JA "/admin/options" "/admin/options" \
  --data-urlencode "name=LK Group $RUN" --data-urlencode "name_en=LK Group" >/dev/null
GID=$(db1 "SELECT id FROM option_groups WHERE name = 'LK Group $RUN' ORDER BY id DESC LIMIT 1")
grp_ticket() { curl -s -b "$1" "$BASE/admin/options/$GID/edit" -o /tmp/t1_lk_page.html; ticket /tmp/t1_lk_page.html; }
grp_save() {
  post_form "$1" "/admin/options/$GID" "/admin/options/$GID/edit" \
    --data-urlencode "name=$3" --data-urlencode "name_en=LK Group" --data-urlencode "form_ticket=$2"
}
G1=$(grp_ticket $JA); G2=$(grp_ticket $JA)
grp_save $JA "$G2" "LK Group Tab2 $RUN" >/dev/null
R=$(grp_save $JA "$G1" "LK Group STALE $RUN")
STORED=$(db1 "SELECT name FROM option_groups WHERE id = $GID")
if grep -q "changed after you opened" /tmp/t1_lk_resp.html && [ "$STORED" = "LK Group Tab2 $RUN" ]; then
  ok "LK-11 option group: stale save refused, tab2's name kept"
else ng "LK-11 option group (r=$R stored=$STORED)"; fi

echo "== LK-12: notice, two tabs"
post_form $JA "/admin/content/notices" "/admin/content/notices/new" \
  --data-urlencode "title=LK Notice $RUN" --data-urlencode "body=LK body" \
  --data-urlencode "title_en=LK Notice EN" --data-urlencode "body_en=LK body EN" \
  --data-urlencode "display_order=0" --data-urlencode "is_published=1" >/dev/null
NID=$(db1 "SELECT id FROM notices WHERE title = 'LK Notice $RUN' ORDER BY id DESC LIMIT 1")
ntc_ticket() { curl -s -b "$1" "$BASE/admin/content/notices/$NID/edit" -o /tmp/t1_lk_page.html; ticket /tmp/t1_lk_page.html; }
ntc_save() {
  post_form "$1" "/admin/content/notices/$NID" "/admin/content/notices/$NID/edit" \
    --data-urlencode "title=$3" --data-urlencode "body=LK body" \
    --data-urlencode "title_en=LK Notice EN" --data-urlencode "body_en=LK body EN" \
    --data-urlencode "display_order=0" --data-urlencode "is_published=1" --data-urlencode "form_ticket=$2"
}
N1=$(ntc_ticket $JA); N2=$(ntc_ticket $JA)
ntc_save $JA "$N2" "LK Notice Tab2 $RUN" >/dev/null
R=$(ntc_save $JA "$N1" "LK Notice STALE $RUN")
STORED=$(db1 "SELECT title FROM notices WHERE id = $NID")
if grep -q "changed after you opened" /tmp/t1_lk_resp.html && [ "$STORED" = "LK Notice Tab2 $RUN" ]; then
  ok "LK-12 notice: stale save refused, tab2's title kept"
else ng "LK-12 notice (r=$R stored=$STORED)"; fi

echo "== LK-13: content page, two tabs"
SLUG="lk-page-$RUN"
post_form $JA "/admin/content/pages" "/admin/content/pages/new" \
  --data-urlencode "slug=$SLUG" --data-urlencode "title=LK Page $RUN" --data-urlencode "title_en=LK Page EN" \
  --data-urlencode "body=LK page body" --data-urlencode "body_en=LK page body EN" \
  --data-urlencode "is_published=1" >/dev/null
PGID=$(db1 "SELECT id FROM content_pages WHERE slug = '$SLUG' ORDER BY id DESC LIMIT 1")
pg_ticket() { curl -s -b "$1" "$BASE/admin/content/pages/$PGID/edit" -o /tmp/t1_lk_page.html; ticket /tmp/t1_lk_page.html; }
pg_save() {
  post_form "$1" "/admin/content/pages/$PGID" "/admin/content/pages/$PGID/edit" \
    --data-urlencode "slug=$SLUG" --data-urlencode "title=$3" --data-urlencode "title_en=LK Page EN" \
    --data-urlencode "body=LK page body" --data-urlencode "body_en=LK page body EN" \
    --data-urlencode "is_published=1" --data-urlencode "form_ticket=$2"
}
W1=$(pg_ticket $JA); W2=$(pg_ticket $JA)
pg_save $JA "$W2" "LK Page Tab2 $RUN" >/dev/null
R=$(pg_save $JA "$W1" "LK Page STALE $RUN")
STORED=$(db1 "SELECT title FROM content_pages WHERE id = $PGID")
if grep -q "changed after you opened" /tmp/t1_lk_resp.html && [ "$STORED" = "LK Page Tab2 $RUN" ]; then
  ok "LK-13 content page: stale save refused, tab2's title kept"
else ng "LK-13 content page (r=$R stored=$STORED)"; fi

result
