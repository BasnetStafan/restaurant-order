#!/bin/bash
# CMS: shop profile, notices, info pages (workbook:
# docs/WORKBOOK_CMS.md, checks C-01..C-16). The real shop
# profile row is Basnet's data: this suite snapshots it,
# exercises the edit form, and restores the snapshot
# through the same form on exit (trap), whatever happens
# in between.
BASE=http://127.0.0.1:3200
. "$(dirname "$0")/lib.sh"

RUN=$(date +%Y%m%d-%H%M%S)
JA=/tmp/t1_cms_admin.txt; JC=/tmp/t1_cms_cust.txt; JD=/tmp/t1_cms_dine.txt

spost() { # jar url referrer-page [data args...]
  local jar=$1 url=$2 ref=$3; shift 3
  curl -s -b "$jar" "$BASE$ref" -o /tmp/t1_cms_spage.html
  local C=$(csrf /tmp/t1_cms_spage.html)
  local T=$(grep -o 'name="form_ticket" value="[^"]*"' /tmp/t1_cms_spage.html | head -1 | sed 's/.*value="//;s/"$//')
  curl -s -b "$jar" -c "$jar" -o /tmp/t1_cms_sresp.html -w '%{http_code}' -X POST "$BASE$url" "$@" --data-urlencode "form_ticket=$T" --data-urlencode "$CTF=$C"
}
shop_save() { # name phone address hours
  spost $JA /admin/content/shop /admin/content/shop \
    --data-urlencode "shop_name=$1" --data-urlencode "phone=$2" \
    --data-urlencode "address=$3" --data-urlencode "opening_hours=$4" \
    --data-urlencode "business_day_start=00:00" >/dev/null
}
notice_create() { # title body order published(1|"")
  local ARGS=(--data-urlencode "title=$1" --data-urlencode "body=$2" --data-urlencode "title_en=$1 EN" --data-urlencode "body_en=$2 EN" --data-urlencode "display_order=$3")
  [ "$4" = "1" ] && ARGS+=(--data-urlencode "is_published=1")
  spost $JA /admin/content/notices /admin/content/notices/new "${ARGS[@]}" >/dev/null
}
notice_edit() { # id title body order published(1|"")
  local ARGS=(--data-urlencode "title=$2" --data-urlencode "body=$3" --data-urlencode "title_en=$2 EN" --data-urlencode "body_en=$3 EN" --data-urlencode "display_order=$4")
  [ "$5" = "1" ] && ARGS+=(--data-urlencode "is_published=1")
  spost $JA "/admin/content/notices/$1" "/admin/content/notices/$1/edit" "${ARGS[@]}" >/dev/null
}

admin_login $JA
# Guest view of the suite branch (its shop content is edited below).
JTO=/tmp/t1_cms_guest.txt
takeout_enter $JTO
P_ID=$(db1 "SELECT id FROM shop_profile WHERE branch_id = $SUITE_BID")
P_NAME=$(db1 "SELECT shop_name FROM shop_profile WHERE id = $P_ID")
P_PHONE=$(db1 "SELECT coalesce(phone,'') FROM shop_profile WHERE id = $P_ID")
P_ADDR=$(db1 "SELECT coalesce(address,'') FROM shop_profile WHERE id = $P_ID")
P_HOURS=$(db1 "SELECT coalesce(opening_hours,'') FROM shop_profile WHERE id = $P_ID")
restore_profile() {
  [ -n "$P_ID" ] && shop_save "$P_NAME" "$P_PHONE" "$P_ADDR" "$P_HOURS"
}
trap restore_profile EXIT
[ -n "$P_ID" ] && ok "setup profile snapshot taken (row $P_ID)" || ng "setup profile snapshot taken"

echo "== C-01/C-02: the database profile is what customers see"
# The customer chrome and the top page show the default branch's
# profile (branch 1). Suites never write there, so C-01 reads it
# and C-02 proves the save on the suite branch plus isolation.
DEF_NAME=$(db1 "SELECT shop_name FROM shop_profile WHERE branch_id = 1")
curl -s $BASE/ -o /tmp/t1_cms_home.html
grep -qF "$DEF_NAME" /tmp/t1_cms_home.html \
  && ok "C-01 the stored profile name is shown, not the config fallback" || ng "C-01 stored profile name shown"
shop_save "T1 Bistro $RUN" "03-0000-0000" "T1 Address $RUN" "T1 Hours $RUN"
curl -s $BASE/ -o /tmp/t1_cms_home.html
curl -s -b $JA $BASE/admin/content/shop -o /tmp/t1_cms_shop_after.html
if grep -q "T1 Bistro $RUN" /tmp/t1_cms_shop_after.html \
   && [ "$(db1 "SELECT shop_name || '|' || address FROM shop_profile WHERE id = $P_ID")" = "T1 Bistro $RUN|T1 Address $RUN" ] \
   && grep -qF "$DEF_NAME" /tmp/t1_cms_home.html && ! grep -q "T1 Bistro $RUN" /tmp/t1_cms_home.html; then
  ok "C-02 the saved profile is stored and shown for its branch at once; the default branch's pages are untouched"
else ng "C-02 saved profile (suite branch row / isolation)"; fi

echo "== C-03..C-06/C-13/C-16: notices on both menus"
TOKEN=$(create_table $JA "T1CMS-$RUN")
curl -s -c $JD -o /dev/null $BASE/t/$TOKEN
notice_create "T1 Notice Alpha $RUN" "Alpha body $RUN" 2 1
notice_create "T1 Notice Beta $RUN" "Beta body $RUN" 1 1
curl -s -b $JTO $BASE/takeout -o /tmp/t1_cms_to.html
curl -s -b $JD $BASE/menu -o /tmp/t1_cms_menu.html
if grep -q "T1 Notice Alpha $RUN" /tmp/t1_cms_to.html && grep -q "T1 Notice Alpha $RUN" /tmp/t1_cms_menu.html; then
  ok "C-03 a published notice appears on both menus"
else ng "C-03 published notice on both menus"; fi
P1=$(grep -bo "T1 Notice Alpha $RUN" /tmp/t1_cms_to.html | head -1 | cut -d: -f1)
P2=$(grep -bo "T1 Notice Beta $RUN" /tmp/t1_cms_to.html | head -1 | cut -d: -f1)
if [ -n "$P1" ] && [ -n "$P2" ] && [ "$P2" -lt "$P1" ]; then
  ok "C-16 notices render in display_order (Beta order 1 before Alpha order 2)"
else ng "C-16 notices render in display_order"; fi
takeout_enter $JC; curl -s -b $JC -c $JC $BASE/takeout -o /dev/null
curl -s -b $JC $BASE/takeout -o /tmp/t1_cms_page.html
C=$(csrf /tmp/t1_cms_page.html)
curl -s -b $JC -c $JC -o /dev/null -X POST $BASE/takeout/lang --data-urlencode "lang=en" --data-urlencode "$CTF=$C"
curl -s -b $JC $BASE/takeout -o /tmp/t1_cms_to_en.html
grep -q "T1 Notice Alpha $RUN EN" /tmp/t1_cms_to_en.html \
  && ok "C-04 EN mode shows the notice's English title" || ng "C-04 EN notice title"
NID1=$(db1 "SELECT id FROM notices WHERE title = 'T1 Notice Alpha $RUN' ORDER BY id DESC LIMIT 1")
notice_edit "$NID1" "T1 Notice Alpha $RUN" "Alpha body $RUN" 2 ""
curl -s -b $JTO $BASE/takeout -o /tmp/t1_cms_to.html
curl -s -b $JD $BASE/menu -o /tmp/t1_cms_menu.html
if ! grep -q "T1 Notice Alpha $RUN" /tmp/t1_cms_to.html && ! grep -q "T1 Notice Alpha $RUN" /tmp/t1_cms_menu.html; then
  ok "C-05 unpublishing removes the notice from both menus"
else ng "C-05 unpublishing removes the notice"; fi
notice_create "T1 Notice Hidden $RUN" "Hidden body $RUN" 0 ""
curl -s -b $JTO $BASE/takeout -o /tmp/t1_cms_to.html
curl -s -b $JD $BASE/menu -o /tmp/t1_cms_menu.html
if ! grep -q "T1 Notice Hidden $RUN" /tmp/t1_cms_to.html && ! grep -q "T1 Notice Hidden $RUN" /tmp/t1_cms_menu.html; then
  ok "C-06 a never-published notice appears on neither menu"
else ng "C-06 unpublished notice hidden"; fi
notice_edit "$NID1" "T1 Notice Alpha $RUN" "Alpha body $RUN" 2 1
curl -s -b $JTO $BASE/takeout -o /tmp/t1_cms_to.html
grep -q "T1 Notice Alpha $RUN" /tmp/t1_cms_to.html && ok "setup notice republished for the delete check" || ng "setup notice republished"
for T in "T1 Notice Alpha $RUN" "T1 Notice Beta $RUN" "T1 Notice Hidden $RUN"; do
  NIDX=$(db1 "SELECT id FROM notices WHERE title = '$T' ORDER BY id DESC LIMIT 1")
  [ -n "$NIDX" ] && spost $JA "/admin/content/notices/$NIDX/delete" "/admin/content/notices" >/dev/null
done
curl -s -b $JTO $BASE/takeout -o /tmp/t1_cms_to.html
curl -s -b $JA $BASE/admin/content/notices -o /tmp/t1_cms_list.html
if ! grep -q "T1 Notice" /tmp/t1_cms_to.html && ! grep -q "T1 Notice" /tmp/t1_cms_list.html; then
  ok "C-13 deleted notices are gone from the menus and the staff list"
else ng "C-13 deleted notices gone"; fi

echo "== C-07..C-12: info pages as plain text, linked from the chrome"
SLUG="t1-page-$RUN"
spost $JA /admin/content/pages /admin/content/pages/new \
  --data-urlencode "slug=$SLUG" --data-urlencode "title=T1 Page $RUN" --data-urlencode "title_en=T1 Page $RUN" \
  --data-urlencode "body=Line one $RUN
<script>alert(1)</script>" --data-urlencode "body_en=Line one EN" --data-urlencode "is_published=1" >/dev/null
CODE=$(curl -s -o /tmp/t1_cms_info.html -w '%{http_code}' $BASE/info/$SLUG)
if [ "$CODE" = "200" ] && grep -q "Line one $RUN" /tmp/t1_cms_info.html; then
  ok "C-07 published page serves at /info/{slug} with its body"
else ng "C-07 published info page (code $CODE)"; fi
if ! grep -q '<script>alert(1)</script>' /tmp/t1_cms_info.html && grep -Eq '&(lt|#60);script' /tmp/t1_cms_info.html; then
  ok "C-08 markup in the body is shown as text, not interpreted"
else ng "C-08 body markup escaped"; fi
curl -s -b $JTO $BASE/takeout -o /tmp/t1_cms_to_info.html
grep -q "href=\"/info/$SLUG\"" /tmp/t1_cms_to_info.html \
  && ok "C-09 the published page is linked from the customer chrome" || ng "C-09 page linked from chrome"
PGID=$(db1 "SELECT id FROM content_pages WHERE slug = '$SLUG' ORDER BY id DESC LIMIT 1")
spost $JA "/admin/content/pages/$PGID" "/admin/content/pages/$PGID/edit" \
  --data-urlencode "slug=$SLUG" --data-urlencode "title=T1 Page $RUN" --data-urlencode "title_en=T1 Page $RUN" \
  --data-urlencode "body=Line one $RUN" --data-urlencode "body_en=Line one EN" >/dev/null
CODE=$(curl -s -o /dev/null -w '%{http_code}' $BASE/info/$SLUG)
[ "$CODE" = "404" ] && ok "C-10 unpublished page answers 404" || ng "C-10 unpublished page 404 (got $CODE)"
spost $JA "/admin/content/pages/$PGID" "/admin/content/pages/$PGID/edit" \
  --data-urlencode "slug=$SLUG" --data-urlencode "title=T1 Page $RUN" --data-urlencode "title_en=T1 Page $RUN" \
  --data-urlencode "body=Edited body $RUN" --data-urlencode "body_en=Edited body EN" --data-urlencode "is_published=1" >/dev/null
CODE=$(curl -s -o /tmp/t1_cms_info.html -w '%{http_code}' $BASE/info/$SLUG)
if [ "$CODE" = "200" ] && grep -q "Edited body $RUN" /tmp/t1_cms_info.html; then
  ok "C-11 edited and republished body is what serves"
else ng "C-11 edited body serves (code $CODE)"; fi
echo "== SA-PD-09: one slug rule, 3 to 60 characters (PD-27)"
newpage() { spost $JA /admin/content/pages /admin/content/pages/new \
  --data-urlencode "slug=$1" --data-urlencode "title=T1 Slug $RUN" --data-urlencode "title_en=T1 Slug $RUN" \
  --data-urlencode "body=x" --data-urlencode "body_en=x" >/dev/null; cp /tmp/t1_cms_sresp.html /tmp/t1_cms_slug_$2.html 2>/dev/null; }
SL61=$(printf 'a%.0s' $(seq 1 61))
newpage ab two; newpage abc three; newpage "$SL61" long
N2=$(db1 "SELECT count(*) FROM content_pages WHERE slug = 'ab'")
N3=$(db1 "SELECT count(*) FROM content_pages WHERE slug = 'abc'")
N61=$(db1 "SELECT count(*) FROM content_pages WHERE slug = '$SL61'")
MSG="Slug must be lowercase letters, digits and hyphens, 3 to 60 characters."
if [ "$N2" = "0" ] && [ "$N3" = "1" ] && [ "$N61" = "0" ] && grep -q "$MSG" /tmp/t1_cms_slug_two.html; then
  ok "SA-PD-09 'ab' refused with the 3-60 message, 'abc' accepted, a 61-character slug refused"
else ng "SA-PD-09 slug rule (ab=$N2 abc=$N3 61=$N61)"; fi
db "DELETE FROM content_pages WHERE slug = 'abc' AND title = 'T1 Slug $RUN'" >/dev/null

spost $JA "/admin/content/pages/$PGID/delete" "/admin/content/pages" >/dev/null
CODE=$(curl -s -o /dev/null -w '%{http_code}' $BASE/info/$SLUG)
CODE2=$(curl -s -o /dev/null -w '%{http_code}' $BASE/info/t1-never-$RUN)
if [ "$CODE" = "404" ] && [ "$CODE2" = "404" ] && [ "$(db1 "SELECT count(*) FROM content_pages WHERE id = $PGID")" = "0" ]; then
  ok "C-12 deleted page is gone; unknown slugs also 404"
else ng "C-12 deleted page gone (codes $CODE/$CODE2)"; fi

echo "== C-14/C-15: guests cannot write; staff writes are audited"
JG=/tmp/t1_cms_guest.txt
curl -s -c $JG $BASE/admin -o /tmp/t1_cms_login.html
C=$(csrf /tmp/t1_cms_login.html)
curl -s -b $JG -c $JG -o /dev/null -X POST $BASE/admin/content/shop \
  --data-urlencode "shop_name=T1 Hijack $RUN" --data-urlencode "phone=x" \
  --data-urlencode "address=x" --data-urlencode "opening_hours=x" --data-urlencode "$CTF=$C"
[ "$(db1 "SELECT shop_name FROM shop_profile WHERE id = $P_ID")" = "T1 Bistro $RUN" ] \
  && ok "C-14 a signed-out POST changes nothing" || ng "C-14 signed-out POST refused"
[ "$(db1 "SELECT count(*) FROM staff_audit_logs WHERE action IN ('shop_profile.update','notice.create','notice.update','notice.delete','content_page.create','content_page.update','content_page.delete') AND created_at > now() - interval '30 minutes'")" -ge 3 ] \
  && ok "C-15 content actions are audited" || ng "C-15 content actions are audited"


echo "== C-17: the invoice registration number field (RP-14)"
spost $JA /admin/content/shop /admin/content/shop \
  --data-urlencode "shop_name=T1 Bistro $RUN" --data-urlencode "phone=03-1111-2222" \
  --data-urlencode "address=x" --data-urlencode "opening_hours=x" \
  --data-urlencode "invoice_registration_number=T1234567890123" \
  --data-urlencode "business_day_start=00:00" >/dev/null
[ "$(db1 "SELECT invoice_registration_number FROM shop_profile WHERE branch_id = $SUITE_BID")" = "T1234567890123" ] \
  && ok "C-17 a valid registration number is stored" || ng "C-17 registration number stored"
curl -s -b $JA $BASE/admin/content/shop -o /tmp/t1_cms_shop17.html
grep -q 'value="T1234567890123"' /tmp/t1_cms_shop17.html \
  && ok "C-17 the stored number is shown on the profile form" || ng "C-17 form shows the stored number"
tr -d '\n' < /tmp/t1_cms_shop17.html | grep -q 'name="business_day_start"[^>]*>\s*<span class="admin-field-warning" role="note">Change this only after the day is closed.' \
  && ok "SA-PD-08 the shop profile shows the business-day warning beside the changeover field" \
  || ng "SA-PD-08 business-day warning"
spost $JA /admin/content/shop /admin/content/shop \
  --data-urlencode "shop_name=T1 Bistro $RUN" --data-urlencode "phone=03-1111-2222" \
  --data-urlencode "address=x" --data-urlencode "opening_hours=x" \
  --data-urlencode "invoice_registration_number=T123" \
  --data-urlencode "business_day_start=00:00" >/dev/null
# First-release scope (owner, 2026-12-26; RS-11): a malformed number is
# no longer refused. It saves as typed and the form warns beside it.
curl -s -b $JA $BASE/admin/content/shop -o /tmp/t1_cms_shop17b.html
if [ "$(db1 "SELECT invoice_registration_number FROM shop_profile WHERE branch_id = $SUITE_BID")" = "T123" ] \
   && grep -q "This does not look like T followed by 13 digits" /tmp/t1_cms_shop17b.html \
   && ! grep -q 'class="field-error"' /tmp/t1_cms_shop17b.html; then
  ok "C-17 a malformed registration number saves as typed with a warning beside the field (RS-11: warn, never block)"
else ng "C-17 malformed number warns ($(db1 "SELECT invoice_registration_number FROM shop_profile WHERE branch_id = $SUITE_BID"))"; fi

# --- BS (WORKBOOK_BRAND_SHOP): homepage words are shop data ---
echo "== BS-02..BS-05: Settings → Homepage words"
curl -s -b $JA $BASE/admin/content/homepage -o /tmp/t1_cms_hp.html
grep -q 'name="landing_story_body_en"' /tmp/t1_cms_hp.html && grep -q 'data-combobox-select' /tmp/t1_cms_hp.html \
  && grep -q 'hx-disabled-elt="button\[type=submit\]"' /tmp/t1_cms_hp.html \
  && ok "BS-02 the homepage page shows the JA/EN fields, the story-photo combobox and an in-flight guard" \
  || ng "BS-02 homepage page fields"
grep -q 'href="/admin/content/homepage"' <(curl -s -b $JA $BASE/admin/content/shop) \
  && ok "BS-02 the shop page links to the homepage words" || ng "BS-02 shop page link"
AUD0=$(db1 "SELECT count(*) FROM staff_audit_logs WHERE action = 'shop_profile.update'")
CODE=$(spost $JA /admin/content/homepage /admin/content/homepage \
  --data-urlencode "landing_tagline=BS tag $RUN" --data-urlencode "landing_hero_title=BS hero $RUN" \
  --data-urlencode "landing_story_body=BS story $RUN" --data-urlencode "landing_marquee=BS band $RUN")
curl -s $BASE/ -o /tmp/t1_cms_home.html
AUD1=$(db1 "SELECT count(*) FROM staff_audit_logs WHERE action = 'shop_profile.update'")
# The top page renders the default branch (branch 1), which suites
# never write: the words are proven stored for the suite branch and
# shown back by its homepage form; the top page stays as it was.
curl -s -b $JA $BASE/admin/content/homepage -o /tmp/t1_cms_hp_after.html
if [ "$CODE" = "303" ] && grep -q "BS hero $RUN" /tmp/t1_cms_hp_after.html && grep -q "BS story $RUN" /tmp/t1_cms_hp_after.html \
   && [ "$(db1 "SELECT landing_marquee FROM shop_profile WHERE branch_id = $SUITE_BID")" = "BS band $RUN" ] \
   && ! grep -q "BS hero $RUN" /tmp/t1_cms_home.html && [ "$AUD1" = "$((AUD0 + 1))" ]; then
  ok "BS-03 saved homepage words are stored for the branch and shown by its form; one audit row; the default branch's top page is untouched"
else ng "BS-03 save (code $CODE, audit $AUD0 -> $AUD1)"; fi
LONG=$(printf 'x%.0s' $(seq 1 81))
CODE=$(spost $JA /admin/content/homepage /admin/content/homepage --data-urlencode "landing_tagline=$LONG" --data-urlencode "landing_hero_title=BS refused $RUN")
if [ "$CODE" = "200" ] && grep -q 'field-error' /tmp/t1_cms_sresp.html && [ "$(db1 "SELECT landing_hero_title FROM shop_profile WHERE branch_id = $SUITE_BID")" = "BS hero $RUN" ]; then
  ok "BS-04 an 81-character tagline is refused with a field message; nothing saved"
else ng "BS-04 over-long tagline (code $CODE)"; fi
OTHER=$(db1 "SELECT id FROM menu_items WHERE branch_id NOT IN (1, $SUITE_BID) ORDER BY id DESC LIMIT 1")
CODE=$(spost $JA /admin/content/homepage /admin/content/homepage --data-urlencode "landing_story_item_id=${OTHER:-999999999}")
[ "$CODE" = "200" ] && grep -q 'field-error' /tmp/t1_cms_sresp.html \
  && ok "BS-04 a story item outside the branch's photo items is refused" || ng "BS-04 foreign story item (code $CODE)"
# BS-05: an account without the content permission (a new account's default role).
JNP=/tmp/t1_cms_np.txt
curl -s -b $JA $BASE/admin/staff/new -o /tmp/t1_cms_np_form.html
curl -s -b $JA -c $JA -o /dev/null -X POST $BASE/admin/staff --data-urlencode "home_branch_id=$SUITE_BID" \
  --data-urlencode "display_name=BS NoPerm $RUN" --data-urlencode "email=bs-np-$RUN@example.com" \
  --data-urlencode "$PWF=BsNoPerm-$RUN" --data-urlencode "$CTF=$(csrf /tmp/t1_cms_np_form.html)"
staff_login $JNP "bs-np-$RUN@example.com" "BsNoPerm-$RUN"
curl -s -b $JNP $BASE/admin -o /tmp/t1_cms_np_home.html
C=$(csrf /tmp/t1_cms_np_home.html)
G=$(curl -s -b $JNP -o /dev/null -w '%{http_code}' $BASE/admin/content/homepage)
P=$(curl -s -b $JNP -o /dev/null -w '%{http_code}' -X POST $BASE/admin/content/homepage --data-urlencode "landing_hero_title=BS np $RUN" --data-urlencode "$CTF=$C")
if [ "$G" = "403" ] && [ "$P" = "403" ] && [ "$(db1 "SELECT landing_hero_title FROM shop_profile WHERE branch_id = $SUITE_BID")" = "BS hero $RUN" ]; then
  ok "BS-05 without the content permission: page and save are 403; nothing saved"
else ng "BS-05 no permission (GET $G, POST $P)"; fi
echo "== RS-10/RS-11/RS-14/RS-07: invoice details and the takeout switch on shop settings (WORKBOOK_RELEASE_SCOPE)"
curl -s -b $JA $BASE/admin/content/shop -o /tmp/t1_cms_rs_page.html
if grep -q 'name="invoice_issuer_name"' /tmp/t1_cms_rs_page.html && grep -q 'id="shop-invoice"' /tmp/t1_cms_rs_page.html \
   && grep -q 'name="takeout_enabled"' /tmp/t1_cms_rs_page.html && grep -q 'Specified Commercial Transactions Act' /tmp/t1_cms_rs_page.html; then
  ok "RS-10/RS-01 shop settings carry the issuer name, the invoice section and the takeout switch with its legal note"
else ng "RS-10/RS-01 shop settings fields"; fi
# RS-11: a malformed number saves as typed and warns; it never blocks.
CODE=$(shop_form_post $JA "invoice_registration_number=T123" "invoice_issuer_name=RS Issuer $RUN")
STORED=$(db1 "SELECT invoice_registration_number || '|' || invoice_issuer_name FROM shop_profile WHERE branch_id = $SUITE_BID")
curl -s -b $JA $BASE/admin/content/shop -o /tmp/t1_cms_rs_warn.html
if [ "$STORED" = "T123|RS Issuer $RUN" ] && grep -q 'This does not look like T followed by 13 digits' /tmp/t1_cms_rs_warn.html \
   && ! grep -q 'class="field-error"' /tmp/t1_cms_rs_warn.html; then
  ok "RS-11 a registration number of T123 saves as typed and the form warns beside it (no error, no block)"
else ng "RS-11 malformed number (save $CODE, stored $STORED)"; fi
# The expected shape clears the warning.
shop_form_post $JA "invoice_registration_number=T1234567890123" >/dev/null
curl -s -b $JA $BASE/admin/content/shop -o /tmp/t1_cms_rs_ok.html
[ "$(db1 "SELECT invoice_registration_number FROM shop_profile WHERE branch_id = $SUITE_BID")" = "T1234567890123" ] \
  && ! grep -q 'This does not look like T followed by 13 digits' /tmp/t1_cms_rs_ok.html \
  && ok "RS-11 T followed by 13 digits saves with no warning" || ng "RS-11 valid number"
# RS-14: a save without the issuer field keeps it.
shop_form_post $JA "invoice_issuer_name=__omit__" "opening_hours=RS hours $RUN" >/dev/null
[ "$(db1 "SELECT invoice_issuer_name || '|' || opening_hours FROM shop_profile WHERE branch_id = $SUITE_BID")" = "RS Issuer $RUN|RS hours $RUN" ] \
  && ok "RS-14 a save without the issuer field keeps the stored issuer name" \
  || ng "RS-14 issuer kept ($(db1 "SELECT invoice_issuer_name FROM shop_profile WHERE branch_id = $SUITE_BID"))"
# RS-07: a save without the takeout section keeps the switch (on, as the suite set it).
TK0=$(db1 "SELECT takeout_enabled FROM shop_profile WHERE branch_id = $SUITE_BID")
shop_form_post $JA "opening_hours=RS hours 2 $RUN" >/dev/null
TK1=$(db1 "SELECT takeout_enabled FROM shop_profile WHERE branch_id = $SUITE_BID")
[ "$TK0" = "t" ] && [ "$TK1" = "t" ] && ok "RS-07 a save that leaves out the takeout section keeps the switch on" \
  || ng "RS-07 takeout kept ($TK0 -> $TK1)"
shop_form_post $JA "invoice_issuer_name=" "invoice_registration_number=" >/dev/null

# Back to the showcase copy (the script fills it while the hero is empty).
db "UPDATE shop_profile SET landing_hero_title = '' WHERE branch_id = $SUITE_BID" >/dev/null
docker exec -i agentic-db psql -U agentic -d restaurant_order -q -f - < "$ROOT/scripts/showcase_shop_copy.sql" >/dev/null

result
[ "$FAIL" = "0" ]
