#!/bin/bash
# Admin reskin verification (2026-12-03 build): the
# back-office shell (top header + grouped side menu),
# home-as-menu, the category registration screen,
# item registration fields and the quick register.
# Checks RS-01..RS-14.
#
# Throttle discipline: one admin login, no failures.
# Fixtures carry the RUN stamp; the category-delete
# check moves its item into the system category, which
# is asserted in the DB (the reference semantics:
# deleting a category never deletes its items).
BASE=http://127.0.0.1:3200
. "$(dirname "$0")/lib.sh"

RUN=$(date +%Y%m%d-%H%M%S)
JA=/tmp/t1_rs_admin.txt
CAT="RS Cat $RUN"
CAT2="RS Cat2 $RUN"
SHORT="RS短 $RUN"
ITEM="RS Item $RUN"
QITEM="RS Quick $RUN"
CODE="RSCODE$RUN"
BAR="490123$RUN"

cpost() { # jar url referrer-page [data args...]
  local jar=$1 url=$2 ref=$3; shift 3
  curl -s -b "$jar" "$BASE$ref" -o /tmp/t1_rs_page.html
  local C=$(csrf /tmp/t1_rs_page.html)
  curl -s -b "$jar" -c "$jar" -o /tmp/t1_rs_resp.html -w '%{http_code}' -X POST "$BASE$url" "$@" --data-urlencode "$CTF=$C"
}
has() { grep -q "$2" "$1" && ok "$3" || ng "$3"; }
hasnot() { grep -q "$2" "$1" && ng "$3" || ok "$3"; }

admin_login $JA

# The suite asserts on the English catalogue: pin the
# session locale first (other suites and visual passes
# leave the account in either language).
curl -s -b $JA $BASE/admin -o /tmp/t1_rs_page.html
C=$(csrf /tmp/t1_rs_page.html)
curl -s -b $JA -c $JA -o /dev/null -X POST $BASE/admin/lang \
  --data-urlencode "lang=en" --data-urlencode "$CTF=$C"

# Fixtures: a category + item through the real forms.
CID=$(create_category $JA "$CAT" "RS Cat EN $RUN")
IID=$(create_item $JA "$CID" "$ITEM" "RS Item EN $RUN" 500 10 kitchen)
[ -n "$CID" ] && [ -n "$IID" ] && ok "RS-00 fixtures created" || ng "RS-00 fixtures created"

# RS-01/02: home is the navigation hub alone: the tile
# grid, nothing else. The catalogue lives on the Items
# and Categories screens; no tile renders pre-selected.
curl -s -b $JA $BASE/admin -o /tmp/t1_rs_home.html
hasnot /tmp/t1_rs_home.html 'home-menu-section' "RS-01 home renders no catalogue sections"
hasnot /tmp/t1_rs_home.html 'home-menu' "RS-01 home carries no catalogue block"
hasnot /tmp/t1_rs_home.html 'data-home-search' "RS-01 home carries no item search"
hasnot /tmp/t1_rs_home.html 'home-op-primary' "RS-01 no tile renders pre-selected"
if grep -q "$ITEM" /tmp/t1_rs_home.html; then
  ng "RS-01 plain home lists no items"
else
  ok "RS-01 plain home lists no items"
fi
has /tmp/t1_rs_home.html 'home-ops' "RS-02 home keeps the operations strip"
hasnot /tmp/t1_rs_home.html '/admin/items/new' "RS-02 home carries no catalogue actions"

# RS-03: a stray q on home is ignored; the hub renders.
curl -s -b $JA -G "$BASE/admin" --data-urlencode "q=$ITEM" -o /tmp/t1_rs_search.html
has /tmp/t1_rs_search.html 'home-ops' "RS-03 home with a query still renders the hub"
if grep -q "$ITEM" /tmp/t1_rs_search.html; then
  ng "RS-03 home search lists no items"
else
  ok "RS-03 home search lists no items"
fi
hasnot /tmp/t1_rs_search.html 'No items match your search.' "RS-03 home has no search-miss note"

# RS-04: the shell — top header, logout standard, groups.
has /tmp/t1_rs_home.html 'admin-topbar' "RS-04 top header renders"
has /tmp/t1_rs_home.html 'admin-logout-button' "RS-04 header logout button"
has /tmp/t1_rs_home.html 'logout-text' "RS-04 logout carries the text span (tablet/PC form)"
has /tmp/t1_rs_home.html '>Register<' "RS-04 side menu group: Register"
has /tmp/t1_rs_home.html '>Sales<' "RS-04 side menu group: Sales"
has /tmp/t1_rs_home.html '>Products<' "RS-04 side menu group: Products"
has /tmp/t1_rs_home.html '>Settings<' "RS-04 side menu group: Settings"
has /tmp/t1_rs_home.html 'data-icons-toggle' "RS-04 icons-only toggle present"

# The state a sheet row was opened with (its `was` stamp): a
# changed row without it is refused as stale.
cat_was() { # category id
  curl -s -b $JA "$BASE/admin/categories" -o /tmp/t1_rs_was.html
  grep -o "value=\"$1\"><input type=\"hidden\" name=\"row_[0-9]*_was\" value=\"[^\"]*\"" /tmp/t1_rs_was.html \
    | head -1 | sed 's/.*value="//; s/"$//'
}

# RS-05: bulk save renames + sets the short name on one
# row and creates a second category in the same POST.
SYSID=$(db1 "SELECT id FROM menu_categories WHERE is_system AND branch_id = (SELECT branch_id FROM menu_categories WHERE id = $CID) ORDER BY id LIMIT 1")
BID=$(db1 "SELECT branch_id FROM menu_categories WHERE id = $CID")
cpost $JA "/admin/categories/bulk-save" "/admin/categories" \
  --data-urlencode "row_count=2" \
  --data-urlencode "row_0_id=$CID" --data-urlencode "row_0_was=$(cat_was "$CID")" --data-urlencode "row_0_name=$CAT Renamed" \
  --data-urlencode "row_0_name_en=" --data-urlencode "row_0_short_name=$SHORT" \
  --data-urlencode "row_0_code=" --data-urlencode "row_0_color=3" \
  --data-urlencode "row_0_order=0" --data-urlencode "row_0_active=1" \
  --data-urlencode "row_1_name=$CAT2" --data-urlencode "row_1_name_en=" \
  --data-urlencode "row_1_short_name=" --data-urlencode "row_1_code=" \
  --data-urlencode "row_1_color=" --data-urlencode "row_1_order=5" \
  --data-urlencode "row_1_active=1" >/dev/null
[ "$(db1 "SELECT short_name FROM menu_categories WHERE id = $CID")" = "$SHORT" ] \
  && ok "RS-05 bulk save stored the short name" || ng "RS-05 bulk save stored the short name"
[ "$(db1 "SELECT color_index FROM menu_categories WHERE id = $CID")" = "3" ] \
  && ok "RS-05 bulk save stored the colour" || ng "RS-05 bulk save stored the colour"
CID2=$(db1 "SELECT id FROM menu_categories WHERE name = '$CAT2' ORDER BY id DESC LIMIT 1")
[ -n "$CID2" ] && ok "RS-05 bulk save created the second category" || ng "RS-05 bulk save created the second category"

# RS-06: the short name shows on the order-entry
# surfaces (the customer menu uses full names by design).
curl -s -b $JA "$BASE/admin/counter-entry?mode=dine_in" -o /tmp/t1_rs_home2.html
has /tmp/t1_rs_home2.html "$SHORT" "RS-06 dine-in register tile uses the short name"
curl -s -b $JA "$BASE/admin/counter-entry?mode=takeout" -o /tmp/t1_rs_reg.html
has /tmp/t1_rs_reg.html "$SHORT" "RS-06 register category tile uses the short name"

# RS-07: deleting the category moves its item to the
# system category; the item survives.
cpost $JA "/admin/categories/bulk-save" "/admin/categories" \
  --data-urlencode "row_count=1" \
  --data-urlencode "row_0_id=$CID" --data-urlencode "row_0_was=$(cat_was "$CID")" --data-urlencode "row_0_name=$CAT Renamed" \
  --data-urlencode "row_0_name_en=" --data-urlencode "row_0_short_name=$SHORT" \
  --data-urlencode "row_0_code=" --data-urlencode "row_0_color=" \
  --data-urlencode "row_0_order=0" --data-urlencode "row_0_active=1" \
  --data-urlencode "row_0_delete=1" >/dev/null
[ -z "$(db1 "SELECT id FROM menu_categories WHERE id = $CID")" ] \
  && ok "RS-07 category deleted" || ng "RS-07 category deleted"
# The system category is created by the delete flow
# itself on a fresh database, so read its id after.
SYSID=$(db1 "SELECT id FROM menu_categories WHERE is_system AND branch_id = $SUITE_BID ORDER BY id LIMIT 1")
[ "$(db1 "SELECT category_id FROM menu_items WHERE id = $IID")" = "$SYSID" ] \
  && ok "RS-07 item moved to the system category" || ng "RS-07 item moved to the system category"

# RS-08: the system category refuses deletion, and the
# refusal rolls the whole save back.
cpost $JA "/admin/categories/bulk-save" "/admin/categories" \
  --data-urlencode "row_count=2" \
  --data-urlencode "row_0_id=$SYSID" --data-urlencode "row_0_name=Hacked $RUN" \
  --data-urlencode "row_0_name_en=" --data-urlencode "row_0_short_name=" \
  --data-urlencode "row_0_code=" --data-urlencode "row_0_color=" \
  --data-urlencode "row_0_order=999999" --data-urlencode "row_0_active=1" \
  --data-urlencode "row_0_delete=1" \
  --data-urlencode "row_1_id=$CID2" --data-urlencode "row_1_was=$(cat_was "$CID2")" --data-urlencode "row_1_name=$CAT2 Renamed" \
  --data-urlencode "row_1_name_en=" --data-urlencode "row_1_short_name=" \
  --data-urlencode "row_1_code=" --data-urlencode "row_1_color=" \
  --data-urlencode "row_1_order=5" --data-urlencode "row_1_active=1" >/dev/null
[ "$(db1 "SELECT name FROM menu_categories WHERE id = $SYSID")" != "Hacked $RUN" ] \
  && ok "RS-08 system category survives a delete attempt" || ng "RS-08 system category survives a delete attempt"
[ "$(db1 "SELECT name FROM menu_categories WHERE id = $CID2")" = "$CAT2" ] \
  && ok "RS-08 refused save wrote nothing (rollback)" || ng "RS-08 refused save wrote nothing (rollback)"

# RS-09: quick register creates an item in one save.
cpost $JA "/admin/items/quick-register" "/admin/items" \
  --data-urlencode "qrow_count=2" \
  --data-urlencode "q_name_0=$QITEM" --data-urlencode "q_price_0=700" \
  --data-urlencode "q_tax_0=reduced" --data-urlencode "q_category_0=$CID2" \
  --data-urlencode "q_name_1=" --data-urlencode "q_price_1=" \
  --data-urlencode "q_tax_1=standard" --data-urlencode "q_category_1=" >/dev/null
QID=$(db1 "SELECT id FROM menu_items WHERE name = '$QITEM' ORDER BY id DESC LIMIT 1")
[ -n "$QID" ] && [ "$(db1 "SELECT tax_class || '/' || tax_rate FROM menu_items WHERE id = $QID")" = "reduced/8" ] \
  && ok "RS-09 quick register created the item (blank row skipped)" || ng "RS-09 quick register created the item (blank row skipped)"

# RS-09B: the real-browser submit shape — every row's
# category select sends a value (the selects carry no
# blank option), so untouched rows arrive with a
# category but no name and no price. They must be
# skipped, not refused: only the filled row registers.
QITEM2="RS QuickB $RUN"
BEFORE=$(db1 "SELECT COUNT(*) FROM menu_items")
cpost $JA "/admin/items/quick-register" "/admin/items" \
  --data-urlencode "qrow_count=3" \
  --data-urlencode "q_name_0=$QITEM2" --data-urlencode "q_price_0=800" \
  --data-urlencode "q_tax_0=10" --data-urlencode "q_category_0=$CID2" \
  --data-urlencode "q_name_1=" --data-urlencode "q_price_1=" \
  --data-urlencode "q_tax_1=standard" --data-urlencode "q_category_1=$CID2" \
  --data-urlencode "q_name_2=" --data-urlencode "q_price_2=" \
  --data-urlencode "q_tax_2=8" --data-urlencode "q_category_2=$CID2" >/dev/null
AFTER=$(db1 "SELECT COUNT(*) FROM menu_items")
[ -n "$(db1 "SELECT id FROM menu_items WHERE name = '$QITEM2'")" ] && [ "$AFTER" = "$((BEFORE + 1))" ] \
  && ok "RS-09B browser-shape submit registers only the filled row" || ng "RS-09B browser-shape submit registers only the filled row"

# RS-09C: a half-filled row (price typed, name left
# empty) still refuses the whole save — nothing is
# written, not even the valid first row, and the
# refusal names the half-filled row.
QITEM3="RS QuickC $RUN"
BEFORE=$(db1 "SELECT COUNT(*) FROM menu_items")
curl -s -b $JA "$BASE/admin/items" -o /tmp/t1_rs_page.html
C=$(csrf /tmp/t1_rs_page.html)
curl -s -b $JA -c $JA -o /tmp/t1_rs_quick.html -X POST "$BASE/admin/items/quick-register" \
  --data-urlencode "qrow_count=2" \
  --data-urlencode "q_name_0=$QITEM3" --data-urlencode "q_price_0=900" \
  --data-urlencode "q_tax_0=10" --data-urlencode "q_category_0=$CID2" \
  --data-urlencode "q_name_1=" --data-urlencode "q_price_1=500" \
  --data-urlencode "q_tax_1=standard" --data-urlencode "q_category_1=$CID2" \
  --data-urlencode "$CTF=$C"
AFTER=$(db1 "SELECT COUNT(*) FROM menu_items")
[ "$AFTER" = "$BEFORE" ] && [ -z "$(db1 "SELECT id FROM menu_items WHERE name = '$QITEM3'")" ] \
  && ok "RS-09C half-filled row refuses the save, nothing written" || ng "RS-09C half-filled row refuses the save, nothing written"
grep -q "quick-row-error" /tmp/t1_rs_quick.html && grep -q "value=\"$QITEM3\"" /tmp/t1_rs_quick.html \
  && ok "RS-09C refusal marks the half-filled row and keeps what was typed" || ng "RS-09C refusal marks the half-filled row and keeps what was typed"

# RS-10: code/barcode land via the full editor and the
# items search finds the item by either.
curl -s -b $JA "$BASE/admin/items/$QID/edit" -o /tmp/t1_rs_edit.html
C=$(csrf /tmp/t1_rs_edit.html)
T=$(grep -o 'name="form_ticket" value="[^"]*"' /tmp/t1_rs_edit.html | head -1 | sed 's/.*value="//;s/"$//')
curl -s -b $JA -c $JA -o /dev/null -X POST "$BASE/admin/items/$QID" \
  --data-urlencode "category_id=$CID2" --data-urlencode "name=$QITEM" \
  --data-urlencode "name_en=" --data-urlencode "description=" --data-urlencode "description_en=" \
  --data-urlencode "price_yen=700" --data-urlencode "tax_class=reduced" \
  --data-urlencode "printer_target=kitchen" --data-urlencode "display_order=0" \
  --data-urlencode "is_active=1" --data-urlencode "highlight=" \
  --data-urlencode "code=$CODE" --data-urlencode "barcode=$BAR" \
  --data-urlencode "cost_price_yen=300" \
  --data-urlencode "form_ticket=$T" --data-urlencode "$CTF=$C"
[ "$(db1 "SELECT code FROM menu_items WHERE id = $QID")" = "$CODE" ] \
  && ok "RS-10 editor stored the product code" || ng "RS-10 editor stored the product code"
[ "$(db1 "SELECT cost_price_yen FROM menu_items WHERE id = $QID")" = "300" ] \
  && ok "RS-10 editor stored the cost price" || ng "RS-10 editor stored the cost price"
curl -s -b $JA "$BASE/admin/items?q=$CODE" -o /tmp/t1_rs_bycode.html
has /tmp/t1_rs_bycode.html "$QITEM" "RS-10 items search finds by code"
curl -s -b $JA "$BASE/admin/items?q=$BAR" -o /tmp/t1_rs_bybar.html
has /tmp/t1_rs_bybar.html "$QITEM" "RS-10 items search finds by barcode"

# RS-11: the items page carries the quick-register form.
curl -s -b $JA $BASE/admin/items -o /tmp/t1_rs_items.html
has /tmp/t1_rs_items.html '/admin/items/quick-register' "RS-11 quick register form on the items page"
has /tmp/t1_rs_items.html 'Name, code or barcode' "RS-11 search placeholder names code/barcode"

# RS-12: the KDS header carries the logout standard too.
curl -s -b $JA $BASE/admin/kitchen -o /tmp/t1_rs_kds.html
has /tmp/t1_rs_kds.html 'admin-logout-button' "RS-12 KDS header logout button"
has /tmp/t1_rs_kds.html 'logout-text' "RS-12 KDS logout carries the text span"

# RS-13: the registration screen renders the bulk form.
curl -s -b $JA $BASE/admin/categories -o /tmp/t1_rs_cats.html
has /tmp/t1_rs_cats.html '/admin/categories/bulk-save' "RS-13 category screen is the one-save form"
has /tmp/t1_rs_cats.html 'data-cat-add' "RS-13 category screen offers add-row"
has /tmp/t1_rs_cats.html 'cat-row-system' "RS-13 system category row is marked"
# Staging rehearsal 2026-12-26: add-row builds from a blank row
# template, so a new shop (only the system row) can add its first
# category; new rows start visible.
tr -d '\n' < /tmp/t1_rs_cats.html | grep -q '<template data-cat-row-template>.*name="row___N___name".*name="row___N___active" value="1"[^>]*checked.*</template>' \
  && ok "RS-13b add-row uses a blank row template whose Visible box starts ticked" \
  || ng "RS-13b add-row template"

# RS-14: the register paints the stored colour slot
# (category 2 keeps the rotation colour it was given
# through the bulk save: CID2 has none, the fixture
# category's colour went with it; assert the palette
# classes 6-11 exist in the served stylesheet instead).
curl -s "$BASE/assets/css/admin.css" -o /tmp/t1_rs_css.css
has /tmp/t1_rs_css.css '.pos-color-11' "RS-14 palette extends to 12 slots"
has /tmp/t1_rs_css.css 'text-wrap: balance' "RS-14 tile text standard in the stylesheet"

result
