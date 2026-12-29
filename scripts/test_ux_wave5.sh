#!/bin/bash
# UX Wave 5 (workbook: docs/workbooks/WORKBOOK_UX_WAVE5.md).
# G10 guest language, C4 split evenly, G3 call reasons, G2
# allergen and dietary tags (form, guest markup, chips, CSV,
# placement snapshot, KDS), M7 regenerate-all QR (qr_reset).
# The chip filter and the split re-spread run in a real browser
# (scripts/uw5_browser_checks.py, the rig's Playwright). M7 runs
# on a suite-created branch so the showcase tables keep their
# tokens.
BASE=http://127.0.0.1:3200
. "$(dirname "$0")/lib.sh"
ROOT=$(cd "$(dirname "$0")/.." && pwd)
RUN=$(date +%Y%m%d-%H%M%S)
PY="$HOME/tools/vp-venv/bin/python"
export LD_LIBRARY_PATH="$HOME/tools/chromelibs/usr/lib/x86_64-linux-gnu"

JA=/tmp/t1_uw5_admin.txt
FIXPW=$(printf "Uw5Suite%s" "Pass-2026x")
E_OWNER="uw5-owner-$RUN@example.com"; E_MGR="uw5-mgr-$RUN@example.com"; E_ADM="uw5-adm-$RUN@example.com"
finish() {
  db "UPDATE staff SET is_active = FALSE WHERE email IN ('$E_OWNER', '$E_MGR', '$E_ADM')" >/dev/null
}
trap finish EXIT

has() { grep -q -- "$1" "$2"; }
spost() { # jar url referrer-page [data args...] -> code; body in /tmp/t1_uw5_resp.html
  local jar=$1 url=$2 ref=$3; shift 3
  curl -s -b "$jar" "$BASE$ref" -o /tmp/t1_uw5_spage.html
  local C=$(csrf /tmp/t1_uw5_spage.html)
  curl -s -b "$jar" -c "$jar" -o /tmp/t1_uw5_resp.html -w '%{http_code}' -X POST "$BASE$url" \
    -H "Referer: $BASE$ref" "$@" --data-urlencode "$CTF=$C" $(order_confirm "$url" /tmp/t1_uw5_spage.html)
}
switch_branch() { spost "$1" "/admin/branch" "/admin" --data-urlencode "branch_id=$2" >/dev/null; }
acct_create() { # name email role home_branch
  spost $JA /admin/staff /admin/staff/new --data-urlencode "display_name=$1" --data-urlencode "email=$2" \
    --data-urlencode "$PWF=$FIXPW" --data-urlencode "role=$3" --data-urlencode "home_branch_id=$4" >/dev/null
}
# Saves one item through the real edit form with the given tag
# fields. Args: id category name price [tag args...] -> code
item_save() {
  local id=$1 cat=$2 name=$3 price=$4; shift 4
  curl -s -b $JA $BASE/admin/items/$id/edit -o /tmp/t1_uw5_item.html
  local C=$(csrf /tmp/t1_uw5_item.html)
  local T=$(grep -o 'name="form_ticket" value="[^"]*"' /tmp/t1_uw5_item.html | head -1 | sed 's/.*value="//;s/"$//')
  curl -s -b $JA -c $JA -o /tmp/t1_uw5_resp.html -w '%{http_code}' -X POST $BASE/admin/items/$id \
    --data-urlencode "category_id=$cat" --data-urlencode "name=$name" --data-urlencode "name_en=" \
    --data-urlencode "description=" --data-urlencode "description_en=" --data-urlencode "price_yen=$price" \
    --data-urlencode "tax_class=standard" --data-urlencode "printer_target=kitchen" \
    --data-urlencode "display_order=0" --data-urlencode "is_active=1" --data-urlencode "highlight=" \
    "$@" --data-urlencode "form_ticket=$T" --data-urlencode "$CTF=$C"
}
tags_of() { db1 "SELECT diet_tags::text || '|' || CASE WHEN allergens_checked THEN 't' ELSE 'f' END FROM menu_items WHERE id = $1"; }
csv_import() { # file -> preview html in /tmp/t1_uw5_prev.html, batch id in IMPORT_ID
  curl -s -b $JA $BASE/admin/items/import -o /tmp/t1_uw5_page.html
  local C=$(csrf /tmp/t1_uw5_page.html)
  local LOC=$(curl -s -b $JA -c $JA -o /dev/null -D - -X POST $BASE/admin/items/import \
    -H "x-csrf-token: $C" -F "kind=items" -F "file=@$1" | grep -i '^location:' | tr -d '\r' | awk '{print $2}')
  curl -s -b $JA "$BASE$LOC" -o /tmp/t1_uw5_prev.html
  IMPORT_ID=$(echo "$LOC" | sed 's|.*/||')
}
# "match" when the page's No X chips are exactly the allergens
# on its cards (UQ5-7: a chip only for an allergen present).
chips_match() { python3 - "$1" <<'PYEOF'
import re, sys
page = open(sys.argv[1], encoding="utf-8").read()
allergens = {"egg", "milk", "wheat", "buckwheat", "peanut", "shrimp", "crab", "walnut"}
on_cards = {tag for tags in re.findall(r'data-tags="([^"]*)"', page) for tag in tags.split() if tag in allergens}
chips = {chip[3:] for chip in re.findall(r'data-filter-chip="(no-[a-z]+)"', page)}
print("match" if chips == on_cards and chips else f"chips {sorted(chips)} cards {sorted(on_cards)}")
PYEOF
}
browser() { "$PY" "$ROOT/scripts/uw5_browser_checks.py" "$@" | while read -r verdict id text; do
  if [ "$verdict" = "OK" ]; then echo "OK $id $text"; else echo "NG $id $text"; fi; done; }

admin_login $JA
suite_branch_use $JA

echo "== setup: menu fixtures on branch 1"
CAT=$(create_category $JA "UW5 Cat $RUN" "UW5 Cat $RUN")
IA=$(create_item $JA $CAT "UW5 Wheat $RUN" "" 600 standard kitchen)
IB=$(create_item $JA $CAT "UW5 Unchecked $RUN" "" 500 standard kitchen)
IC=$(create_item $JA $CAT "UW5 Plain $RUN" "" 400 standard kitchen)
IBIG=$(create_item $JA $CAT "UW5 Ten $RUN" "" 10000 standard kitchen)
[ -n "$IA" ] && [ -n "$IB" ] && [ -n "$IC" ] && [ -n "$IBIG" ] && ok "setup four items" || ng "setup items"

echo "== G2: the item form (UW5-32..34)"
curl -s -b $JA $BASE/admin/items/$IA/edit -o /tmp/t1_uw5_form.html
N_TICKS=$(grep -c 'name="tag_' /tmp/t1_uw5_form.html)
if [ "$N_TICKS" = "10" ] && has 'name="allergens_checked"' /tmp/t1_uw5_form.html && has 'tag-icon tag-buckwheat' /tmp/t1_uw5_form.html; then
  ok "UW5-32 the form offers the ten tag ticks with icons and the checked tick"
else ng "UW5-32 item form ticks ($N_TICKS)"; fi
CODE=$(item_save $IB $CAT "UW5 Unchecked $RUN" 500 --data-urlencode "tag_egg=1")
if [ "$(tags_of $IB)" = "{}|f" ] && { has 'to save allergens' /tmp/t1_uw5_resp.html || has 'アレルゲンを保存するには' /tmp/t1_uw5_resp.html; }; then
  ok "UW5-34 an allergen tick without 'I have checked' is refused and nothing is saved"
else ng "UW5-34 unchecked allergen save ($CODE, $(tags_of $IB))"; fi
item_save $IA $CAT "UW5 Wheat $RUN" 600 --data-urlencode "tag_wheat=1" --data-urlencode "tag_vegetarian=1" \
  --data-urlencode "tag_spicy=1" --data-urlencode "tag_beer=1" --data-urlencode "allergens_checked=1" >/dev/null
item_save $IC $CAT "UW5 Plain $RUN" 400 --data-urlencode "allergens_checked=1" >/dev/null
if [ "$(tags_of $IA)" = "{wheat,vegetarian,spicy}|t" ] && [ "$(tags_of $IC)" = "{}|t" ]; then
  ok "UW5-33 checked tags save in the fixed order; a crafted tag_beer field is ignored"
else ng "UW5-33 tag save ($(tags_of $IA) / $(tags_of $IC))"; fi
AUD=$(db1 "SELECT detail FROM staff_audit_logs WHERE action = 'menu_item.tags' AND target_id = $IA ORDER BY id DESC LIMIT 1")
[ "$AUD" = "added wheat,vegetarian,spicy removed - checked yes" ] && ok "UW5-32 the tag change is audited (menu_item.tags)" \
  || ng "UW5-32 tag audit ($AUD)"

echo "== G2: guest markup, chips and the browser filter (UW5-37..41)"
TOK=$(create_table $JA "UW5-T-$RUN")
GJ=/tmp/t1_uw5_guest.txt; rm -f $GJ
curl -s -c $GJ -b $GJ -o /dev/null -H "Accept-Language: en-US,en;q=0.9" $BASE/t/$TOK
curl -s -b $GJ -c $GJ -H "Accept-Language: en-US,en;q=0.9" $BASE/menu -o /tmp/t1_uw5_menu.html
python3 - "$IA" "$IB" "$IC" <<'PYEOF'
import re, sys
html = open('/tmp/t1_uw5_menu.html', encoding='utf-8').read()
out = []
for item in sys.argv[1:]:
    m = re.search(r'<article[^>]*>(?:(?!</article>).)*?href="/item/%s"(?:(?!</article>).)*</article>' % item, html, re.S)
    out.append(m.group(0) if m else '')
open('/tmp/t1_uw5_cards.txt', 'w', encoding='utf-8').write('\n=====\n'.join(out))
PYEOF
python3 - <<'PYEOF' > /tmp/t1_uw5_cardcheck.txt
cards = open('/tmp/t1_uw5_cards.txt', encoding='utf-8').read().split('\n=====\n')
a, b, c = cards
print('A', 'data-tags="wheat vegetarian spicy"' in a and 'data-allergens-checked' in a
      and 'aria-label="Wheat"' in a and 'aria-label="Vegetarian"' in a and 'aria-label="Spicy"' in a)
print('B', 'data-allergens-checked' not in b and 'Allergens: ask staff' in b)
print('C', 'data-allergens-checked' in c and 'data-tags=""' in c and 'ask staff' not in c)
PYEOF
if grep -q '^A True' /tmp/t1_uw5_cardcheck.txt; then ok "UW5-37 the tagged card carries three icons named Wheat, Vegetarian, Spicy"; else ng "UW5-37 tagged card markup"; fi
if grep -q '^B True' /tmp/t1_uw5_cardcheck.txt && grep -q '^C True' /tmp/t1_uw5_cardcheck.txt; then
  ok "UW5-39 the unchecked card says 'Allergens: ask staff' and is not marked checked; the checked plain card is"
else ng "UW5-39 unchecked/checked card markup ($(tr '\n' ' ' < /tmp/t1_uw5_cardcheck.txt))"; fi
if has 'data-filter-chip="no-wheat"' /tmp/t1_uw5_menu.html && has 'data-filter-chip="vegetarian"' /tmp/t1_uw5_menu.html \
   && ! has 'data-filter-chip="spicy"' /tmp/t1_uw5_menu.html && [ "$(chips_match /tmp/t1_uw5_menu.html)" = "match" ] \
   && has 'Allergen information is a guide. Please confirm with staff.' /tmp/t1_uw5_menu.html \
   && [ "$(grep -o 'class="tag-chip tag-chip-' /tmp/t1_uw5_menu.html | wc -l)" -ge 13 ]; then
  ok "UW5-38 chips: Vegetarian and No X for present allergens only, no spicy chip; the note and the ten-icon legend are on the page"
else ng "UW5-38 chip row / note / legend"; fi
browser filters $BASE $GJ $IA $IB $IC > /tmp/t1_uw5_b1.txt 2>&1
while read -r v id text; do [ "$v" = "OK" ] && ok "$id $text (browser)" || ng "$id $text (browser)"; done < <(grep -E '^(OK|NG) ' /tmp/t1_uw5_b1.txt)
grep -qE '^(OK|NG) ' /tmp/t1_uw5_b1.txt || ng "UW5-39 browser filter check did not run ($(tail -1 /tmp/t1_uw5_b1.txt))"
curl -s -b $GJ -H "Accept-Language: en-US" $BASE/item/$IA -o /tmp/t1_uw5_itempage.html
curl -s -b $GJ -H "Accept-Language: en-US" $BASE/item/$IB -o /tmp/t1_uw5_itempage_b.html
if has '<ul class="item-tag-list">' /tmp/t1_uw5_itempage.html && has '>Wheat</li>' /tmp/t1_uw5_itempage.html \
   && has 'Please confirm with staff.' /tmp/t1_uw5_itempage.html \
   && has 'Allergens: ask staff' /tmp/t1_uw5_itempage_b.html && has 'Please confirm with staff.' /tmp/t1_uw5_itempage_b.html; then
  ok "UW5-41 the item page lists tags in words and always shows the note (C06-A6)"
else ng "UW5-41 item page tags and note"; fi

echo "== G2: placement snapshot, KDS row (UW5-36, UW5-44..46)"
spost $GJ /item/$IA/add /item/$IA --data-urlencode "quantity=1" >/dev/null
spost $GJ /order /cart >/dev/null
SID=$(db1 "SELECT s.id FROM table_sessions s JOIN dining_tables t ON t.id = s.table_id WHERE t.label = 'UW5-T-$RUN' ORDER BY s.id DESC LIMIT 1")
OID=$(db1 "SELECT id FROM orders WHERE table_session_id = $SID ORDER BY id DESC LIMIT 1")
SNAP=$(db1 "SELECT allergen_tags::text FROM order_items WHERE order_id = $OID")
[ "$SNAP" = "{wheat}" ] && ok "UW5-44 the placed line snapshots its allergens only (wheat; vegetarian and spicy left out)" \
  || ng "UW5-44 snapshot ($SNAP)"
item_save $IA $CAT "UW5 Wheat $RUN" 600 --data-urlencode "tag_egg=1" --data-urlencode "allergens_checked=1" >/dev/null
SNAP2=$(db1 "SELECT allergen_tags::text FROM order_items WHERE order_id = $OID")
[ "$SNAP2" = "{wheat}" ] && [ "$(tags_of $IA)" = "{egg}|t" ] && ok "UW5-36 changing the item's tags later leaves the placed line as it was" \
  || ng "UW5-36 snapshot after edit ($SNAP2, $(tags_of $IA))"
curl -s -b $JA $BASE/admin/kitchen -o /tmp/t1_uw5_kds.html
if grep -q 'kds-allergen-box' /tmp/t1_uw5_kds.html && grep -qE 'Allergens: Wheat|アレルゲン：小麦' /tmp/t1_uw5_kds.html; then
  ok "UW5-46 the KDS card shows the boxed allergen row from the snapshot"
else ng "UW5-46 KDS allergen row"; fi

echo "== G2: items CSV (UW5-35)"
curl -s -b $JA $BASE/admin/items/export -o /tmp/t1_uw5_items.csv
ROW_OK=$(python3 - "$IA" <<'PYEOF'
import csv, io, sys
rows = list(csv.reader(io.open('/tmp/t1_uw5_items.csv', encoding='utf-8-sig')))
head = rows[0]
row = next(r for r in rows[1:] if r and r[0] == sys.argv[1])
print(head[-2:] == ['tags', 'allergens_checked'] and row[-2:] == ['egg', '1'])
PYEOF
)
[ "$ROW_OK" = "True" ] && ok "UW5-35 the export carries tags (;-joined) and allergens_checked" || ng "UW5-35 export columns"
python3 - "$IC" <<'PYEOF'
import csv, io, sys
rows = list(csv.reader(io.open('/tmp/t1_uw5_items.csv', encoding='utf-8-sig')))
row = next(r for r in rows[1:] if r and r[0] == sys.argv[1])
bad = list(row); bad[-2] = 'wheat;beer'
with io.open('/tmp/t1_uw5_bad.csv', 'w', encoding='utf-8', newline='') as f:
    csv.writer(f).writerows([rows[0], bad])
old = list(row[:-2]); old[7] = '444'
with io.open('/tmp/t1_uw5_old.csv', 'w', encoding='utf-8', newline='') as f:
    csv.writer(f).writerows([rows[0][:-2], old])
PYEOF
csv_import /tmp/t1_uw5_bad.csv
if grep -qE 'beer.*(is not a known tag|使えないタグ)' /tmp/t1_uw5_prev.html && [ "$(tags_of $IC)" = "{}|t" ]; then
  ok "UW5-35 an unknown tag code fails validation with its line"
else ng "UW5-35 unknown tag refusal"; fi
csv_import /tmp/t1_uw5_old.csv
curl -s -b $JA "$BASE/admin/items/import/$IMPORT_ID" -o /tmp/t1_uw5_page.html
C=$(csrf /tmp/t1_uw5_page.html)
curl -s -b $JA -c $JA -o /dev/null -X POST "$BASE/admin/items/import/$IMPORT_ID/apply" --data-urlencode "$CTF=$C"
if [ "$(db1 "SELECT price_yen FROM menu_items WHERE id = $IC")" = "444" ] && [ "$(tags_of $IC)" = "{}|t" ]; then
  ok "UW5-35 a file without the tag columns imports and leaves tags unchanged"
else ng "UW5-35 old-header import ($(db1 "SELECT price_yen FROM menu_items WHERE id = $IC"), $(tags_of $IC))"; fi

echo "== G10: guest language (UW5-01, 02, 04, 07, 09)"
TOK2=$(create_table $JA "UW5-L-$RUN")
lang_of() { grep -o '<html lang="[a-z]*"' "$1" | head -1 | sed 's/.*="//;s/"//'; }
fresh() { # accept-language -> page lang
  local jar=/tmp/t1_uw5_l.txt; rm -f $jar
  local H=(); [ -n "$1" ] && H=(-H "Accept-Language: $1")
  curl -s -c $jar -b $jar -L "${H[@]}" $BASE/t/$TOK2 -o /tmp/t1_uw5_l.html
  lang_of /tmp/t1_uw5_l.html
}
L1=$(fresh "en-US,en;q=0.9"); L2=$(fresh "ja-JP,ja;q=0.9,en;q=0.8"); L3=$(fresh ""); L4=$(fresh "zh-CN,ja;q=0.8")
[ "$L1" = "en" ] && ok "UW5-01 an en-US phone lands on an English menu" || ng "UW5-01 en-US ($L1)"
[ "$L2" = "ja" ] && [ "$L3" = "ja" ] && [ "$L4" = "en" ] && ok "UW5-02 ja → JA, no header → JA, zh first → EN" \
  || ng "UW5-02 detection ($L2 $L3 $L4)"
VARY=$(curl -s -D - -o /dev/null -b $GJ $BASE/menu | grep -i '^vary:' | tr -d '\r')
echo "$VARY" | grep -qi 'accept-language' && ok "UW5-07 guest pages answer Vary: Accept-Language" || ng "UW5-07 vary ($VARY)"
LJ=/tmp/t1_uw5_lt.txt; rm -f $LJ
curl -s -c $LJ -b $LJ -o /dev/null -H "Accept-Language: en-US" $BASE/t/$TOK2
spost $LJ /lang /menu -H "Accept-Language: en-US" --data-urlencode "lang=ja" >/dev/null
curl -s -b $LJ -H "Accept-Language: en-US" $BASE/menu -o /tmp/t1_uw5_lt1.html
curl -s -b $LJ -H "Accept-Language: en-US" $BASE/takeout -o /tmp/t1_uw5_lt2.html
COOKIE=$(grep -P '\tguest_lang\t' $LJ | awk '{print $NF}')
if [ "$(lang_of /tmp/t1_uw5_lt1.html)" = "ja" ] && [ "$(lang_of /tmp/t1_uw5_lt2.html)" = "ja" ] && [ "$COOKIE" = "ja" ]; then
  ok "UW5-04 the toggle wins over the header on dine-in and takeout; guest_lang=ja is remembered"
else ng "UW5-04 toggle ($(lang_of /tmp/t1_uw5_lt1.html) $(lang_of /tmp/t1_uw5_lt2.html) cookie=$COOKIE)"; fi
L9=$(curl -s -H "Accept-Language: en-US" -H "Cookie: guest_lang=fr" $BASE/takeout | grep -o '<html lang="[a-z]*"' | head -1)
echo "$L9" | grep -q '"en"' && ok "UW5-09 a crafted guest_lang value is ignored" || ng "UW5-09 crafted cookie ($L9)"

echo "== G3: call reasons (UW5-18..20)"
call() { spost $GJ /call-staff /menu "$@"; }
call --data-urlencode "reason=water" >/dev/null
CALLS=$(db1 "SELECT count(*) || '|' || string_agg(reasons::text, ',') FROM staff_calls WHERE table_session_id = $SID AND resolved_at IS NULL")
[ "$CALLS" = "1|{water}" ] && ok "UW5-18 a reason opens a call storing its code" || ng "UW5-18 first call ($CALLS)"
call --data-urlencode "reason=question" >/dev/null
CALLS2=$(db1 "SELECT count(*) || '|' || string_agg(reasons::text, ',') FROM staff_calls WHERE table_session_id = $SID AND resolved_at IS NULL")
[ "$CALLS2" = "1|{water,question}" ] && ok "UW5-20 a second reason is appended to the open call (one call, both reasons)" \
  || ng "UW5-20 append ($CALLS2)"
CODE=$(call --data-urlencode "reason=beer")
CODE2=$(call)
CALLS3=$(db1 "SELECT count(*) || '|' || string_agg(reasons::text, ',') FROM staff_calls WHERE table_session_id = $SID AND resolved_at IS NULL")
[ "$CODE" = "400" ] && [ "$CALLS3" = "1|{water,question,other}" ] && ok "UW5-19 reason=beer → 400; a post with no reason is stored as other" \
  || ng "UW5-19 bad/missing reason ($CODE, $CALLS3)"
CID=$(db1 "SELECT id FROM staff_calls WHERE table_session_id = $SID AND resolved_at IS NULL")
curl -s -b $JA $BASE/admin/service -o /tmp/t1_uw5_svc.html
grep -q "data-alert-id=\"c$CID-3\"" /tmp/t1_uw5_svc.html && ok "UW5-20 the service view's alert id moves with each reason (alerts again)" \
  || ng "UW5-20 alert id (c$CID-3)"

echo "== C4: split evenly re-spreads after a round part (UW5-10, UW5-14, browser)"
TOK3=$(create_table $JA "UW5-S-$RUN")
SJ=/tmp/t1_uw5_split.txt; rm -f $SJ
curl -s -c $SJ -b $SJ -o /dev/null $BASE/t/$TOK3
spost $SJ /item/$IBIG/add /item/$IBIG --data-urlencode "quantity=1" >/dev/null
spost $SJ /order /cart >/dev/null
spost $SJ /bill/request /bill >/dev/null
SID3=$(db1 "SELECT s.id FROM table_sessions s JOIN dining_tables t ON t.id = s.table_id WHERE t.label = 'UW5-S-$RUN' ORDER BY s.id DESC LIMIT 1")
spost $JA "/admin/billing/$SID3/start" "/admin/billing/$SID3" >/dev/null
browser split $BASE $JA $SID3 > /tmp/t1_uw5_b2.txt 2>&1
while read -r v id text; do [ "$v" = "OK" ] && ok "$id $text (browser)" || ng "$id $text (browser)"; done < <(grep -E '^(OK|NG) ' /tmp/t1_uw5_b2.txt)
grep -qE '^(OK|NG) ' /tmp/t1_uw5_b2.txt || ng "UW5-14 browser split check did not run ($(tail -1 /tmp/t1_uw5_b2.txt))"
PAID=$(db1 "SELECT string_agg(amount_yen::text, ',' ORDER BY id) FROM payments WHERE table_session_id = $SID3 AND status = 'captured'")
[ "$PAID" = "4000" ] && ok "UW5-12 the part was recorded as one ordinary ¥4,000 payment; the bill stays open" || ng "UW5-12 payments ($PAID)"

echo "== G9: typical takeout wait (UW5-25..30)"
# Three suite branches, so each figure is computed fresh (the
# 5-minute per-branch cache never mixes them). History rows are
# seeded: order placed at -2h, Ready after the given minutes.
mkbranch() { spost $JA "/admin/branches" "/admin/branches/new" --data-urlencode "name=$1" \
  --data-urlencode "name_en=$1" --data-urlencode "address=1-1" --data-urlencode "phone=03-0000-0000" \
  --data-urlencode "display_order=9" >/dev/null
  # Takeout ships switched off (first-release scope): these
  # throwaway branches switch it on for the takeout pages.
  db "UPDATE shop_profile SET takeout_enabled = true WHERE branch_id = (SELECT id FROM branches WHERE name = '$1')" >/dev/null
  db1 "SELECT id FROM branches WHERE name = '$1'"; }
seed() { # branch minutes [kind status age_days]
  local b=$1 m=$2 kind=${3:-takeout} st=${4:-picked_up} age=${5:-0}
  db "WITH o AS (INSERT INTO orders (kind, status, total_yen, branch_id, created_at) \
      VALUES ('$kind', '$st', 500, $b, now() - interval '$age days' - interval '2 hours') RETURNING id, created_at) \
      INSERT INTO order_status_events (order_id, branch_id, to_status, created_at) \
      SELECT id, $b, 'ready', created_at + interval '$m minutes' FROM o" >/dev/null; }
seed_open() { # branch status -> order id; placed today, phone 09077770000
  db1 "INSERT INTO orders (kind, status, total_yen, branch_id, pickup_number, customer_phone, customer_name) \
       VALUES ('takeout', '$2', 500, $1, 'T-9$1', '09077770000', 'UW5 Wait') RETURNING id"; }
lookup() { # branch -> page in /tmp/t1_uw5_wait.html
  local code=$(db1 "SELECT public_code FROM branches WHERE id = $1") wj=/tmp/t1_uw5_wait_jar.txt
  rm -f $wj; curl -s -c $wj -b $wj -o /dev/null "$BASE/takeout/b/$code"
  spost $wj /takeout/status /takeout/status --data-urlencode "pickup=T-9$1" --data-urlencode "phone=09077770000" >/dev/null
  cp /tmp/t1_uw5_resp.html /tmp/t1_uw5_wait.html; }
WA=$(mkbranch "UW5 Wait A $RUN"); WB=$(mkbranch "UW5 Wait B $RUN"); WC=$(mkbranch "UW5 Wait C $RUN")
# A: nine completed orders (one short of the threshold), 1 min
# each, so a leak into B's figure would pull B's median down.
for i in 1 2 3 4 5 6 7 8 9; do seed $WA 1; done
# B: ten completed, median 13 min -> "about 15"; plus rows that
# must not count (cancelled, voided, dine-in, 8 days old, never
# Ready), each 1 min, which would pull the median to 10 if read.
for m in 8 10 11 12 13 13 14 15 16 40; do seed $WB $m; done
seed $WB 1 takeout cancelled; seed $WB 1 takeout voided; seed $WB 1 dine_in paid; seed $WB 1 takeout picked_up 8
db "INSERT INTO orders (kind, status, total_yen, branch_id, created_at) VALUES ('takeout', 'picked_up', 500, $WB, now() - interval '2 hours')" >/dev/null
# C: ten completed, median 12 min -> "about 10"; one order moved
# back from Ready and Ready again an hour later: if the last
# Ready counted, the median would be 13 -> "about 15".
for m in 8 10 11 12 12 12 15 16 17 40; do seed $WC $m; done
LATE=$(db1 "SELECT e.order_id FROM order_status_events e JOIN orders o ON o.id = e.order_id WHERE o.branch_id = $WC AND e.created_at - o.created_at = interval '12 minutes' LIMIT 1")
db "INSERT INTO order_status_events (order_id, branch_id, to_status, created_at) SELECT id, $WC, 'ready', created_at + interval '70 minutes' FROM orders WHERE id = $LATE" >/dev/null

OA=$(seed_open $WA placed); lookup $WA
if has 'T-9'"$WA" /tmp/t1_uw5_wait.html && ! has 'wait-line' /tmp/t1_uw5_wait.html; then
  ok "UW5-26 nine completed orders: no wait line and no empty block"
else ng "UW5-26 below threshold"; fi
OB=$(seed_open $WB placed); lookup $WB
has 'Usually ready in about 15 min' /tmp/t1_uw5_wait.html || has '約15分' /tmp/t1_uw5_wait.html \
  && ok "UW5-25 ten completed orders with a 13-minute median read 'about 15 min' while Received" \
  || ng "UW5-25 wait line ($(grep -o 'wait-line-main">[^<]*' /tmp/t1_uw5_wait.html))"
has 'about 15 min\|約15分' /tmp/t1_uw5_wait.html \
  && ok "UW5-27 cancelled, voided, dine-in, older-than-7-days, never-Ready and other-branch orders are left out" \
  || ng "UW5-27 exclusions"
OC=$(seed_open $WC placed); lookup $WC
has 'about 10 min\|約10分' /tmp/t1_uw5_wait.html \
  && ok "UW5-28 prep time runs to the first Ready (median 12 -> about 10, not 13 -> about 15)" \
  || ng "UW5-28 first Ready ($(grep -o 'wait-line-main">[^<]*' /tmp/t1_uw5_wait.html))"
db "UPDATE orders SET status = 'cooking' WHERE id = $OB" >/dev/null; lookup $WB; COOK=$(grep -c 'wait-line-main' /tmp/t1_uw5_wait.html)
db "UPDATE orders SET status = 'ready' WHERE id = $OB" >/dev/null; lookup $WB; RDY=$(grep -c 'wait-line-main' /tmp/t1_uw5_wait.html)
db "UPDATE orders SET status = 'picked_up' WHERE id = $OB" >/dev/null; lookup $WB; PU=$(grep -c 'wait-line-main' /tmp/t1_uw5_wait.html)
[ "$COOK" = "1" ] && [ "$RDY" = "0" ] && [ "$PU" = "0" ] \
  && ok "UW5-30 the line shows while Cooking and is gone at Ready and Picked up" || ng "UW5-30 status ($COOK $RDY $PU)"

echo "== M7: regenerate all on a suite branch (UW5-48..55)"
spost $JA "/admin/branches" "/admin/branches/new" --data-urlencode "name=UW5 Annex $RUN" \
  --data-urlencode "name_en=UW5 Annex $RUN" --data-urlencode "address=1-1" --data-urlencode "phone=03-0000-0000" \
  --data-urlencode "display_order=9" >/dev/null
BID=$(db1 "SELECT id FROM branches WHERE name = 'UW5 Annex $RUN'")
acct_create "UW5 Owner $RUN" "$E_OWNER" owner "$SUITE_BID"
acct_create "UW5 Manager $RUN" "$E_MGR" branch_manager "$BID"
acct_create "UW5 Admin $RUN" "$E_ADM" administrator "$BID"
P_OWNER=$(db1 "SELECT 'qr_reset' = ANY(permissions) FROM staff WHERE email = '$E_OWNER'")
P_MGR=$(db1 "SELECT 'qr_reset' = ANY(permissions) FROM staff WHERE email = '$E_MGR'")
P_ADM=$(db1 "SELECT 'qr_reset' = ANY(permissions) FROM staff WHERE email = '$E_ADM'")
curl -s -b $JA $BASE/admin/staff/new -o /tmp/t1_uw5_new.html
if [ "$P_OWNER" = "t" ] && [ "$P_MGR" = "f" ] && [ "$P_ADM" = "f" ] \
   && has 'data-perm-locked="qr_reset" disabled' /tmp/t1_uw5_new.html && ! has 'name="perm_qr_reset"' /tmp/t1_uw5_new.html; then
  ok "UW5-48 the Owner preset holds qr_reset, Manager and Administrator do not; the form never offers it as a tick"
else ng "UW5-48 presets ($P_OWNER $P_MGR $P_ADM)"; fi
spost $JA /admin/staff /admin/staff/new --data-urlencode "home_branch_id=$SUITE_BID" --data-urlencode "display_name=UW5 Custom $RUN" \
  --data-urlencode "email=uw5-cust-$RUN@example.com" --data-urlencode "$PWF=$FIXPW" \
  --data-urlencode "perm_tables=1" --data-urlencode "perm_qr_reset=1" >/dev/null
P_CUST=$(db1 "SELECT permissions::text FROM staff WHERE email = 'uw5-cust-$RUN@example.com'")
db "UPDATE staff SET is_active = FALSE WHERE email = 'uw5-cust-$RUN@example.com'" >/dev/null
[ "$P_CUST" = "{tables}" ] && ok "UW5-48 a crafted perm_qr_reset tick on Custom is dropped" || ng "UW5-48 custom crafted tick ($P_CUST)"

switch_branch $JA $BID
T1=$(create_table $JA "UW5-Q1-$RUN"); T2=$(create_table $JA "UW5-Q2-$RUN"); T10=$(create_table $JA "UW5-Q10-$RUN")
TID2=$(db1 "SELECT id FROM dining_tables WHERE label = 'UW5-Q2-$RUN'")
db "UPDATE dining_tables SET is_active = FALSE WHERE id = $TID2" >/dev/null
hashes() { db1 "SELECT string_agg(token_hash, ',' ORDER BY id) FROM dining_tables WHERE branch_id = $BID"; }
H0=$(hashes)
OJ=/tmp/t1_uw5_owner.txt; MJ=/tmp/t1_uw5_mgr.txt; AJ=/tmp/t1_uw5_adm.txt
staff_login $OJ "$E_OWNER" "$FIXPW"; staff_login $MJ "$E_MGR" "$FIXPW"; staff_login $AJ "$E_ADM" "$FIXPW"
switch_branch $OJ $BID
curl -s -b $OJ $BASE/admin/tables -o /tmp/t1_uw5_otables.html
curl -s -b $MJ $BASE/admin/tables -o /tmp/t1_uw5_mtables.html
if has "data-confirm-name=\"UW5 Annex $RUN\"" /tmp/t1_uw5_otables.html && ! has 'regen-all-panel' /tmp/t1_uw5_mtables.html; then
  ok "UW5-48 the Owner sees the panel naming the branch; the Branch Manager does not"
else ng "UW5-48 panel visibility"; fi
AUD0=$(db1 "SELECT count(*) FROM staff_audit_logs WHERE action = 'tables.regenerate_all_refused'")
C_M=$(spost $MJ /admin/tables/regenerate-all /admin/tables --data-urlencode "confirm_name=UW5 Annex $RUN")
C_A=$(spost $AJ /admin/tables/regenerate-all /admin/tables --data-urlencode "confirm_name=UW5 Annex $RUN")
AUD1=$(db1 "SELECT count(*) FROM staff_audit_logs WHERE action = 'tables.regenerate_all_refused'")
[ "$C_M" = "403" ] && [ "$C_A" = "403" ] && [ "$(hashes)" = "$H0" ] && [ $((AUD1 - AUD0)) = "2" ] \
  && ok "UW5-49 Branch Manager and Administrator (both hold tables) get 403, audited, nothing changed" \
  || ng "UW5-49 non-holder refusal ($C_M $C_A, audits +$((AUD1 - AUD0)))"
spost $OJ /admin/tables/regenerate-all /admin/tables --data-urlencode "confirm_name=uw5 annex $RUN" \
  --data-urlencode "form_ticket=$(grep -o 'name="form_ticket" value="[^"]*"' /tmp/t1_uw5_otables.html | tail -1 | sed 's/.*value="//;s/"$//')" >/dev/null
if [ "$(hashes)" = "$H0" ] && grep -qE 'The branch name does not match|店舗名が一致しません' /tmp/t1_uw5_resp.html; then
  ok "UW5-50 a name differing in case is refused; no hash changed"
else ng "UW5-50 mismatch"; fi
curl -s -b $OJ $BASE/admin/tables -o /tmp/t1_uw5_otables.html
TICKET=$(grep -o 'name="form_ticket" value="[^"]*"' /tmp/t1_uw5_otables.html | tail -1 | sed 's/.*value="//;s/"$//')
C=$(csrf /tmp/t1_uw5_otables.html)
LOC=$(curl -s -b $OJ -c $OJ -D - -o /dev/null -X POST $BASE/admin/tables/regenerate-all \
  --data-urlencode "confirm_name= UW5 Annex $RUN " --data-urlencode "form_ticket=$TICKET" --data-urlencode "$CTF=$C" \
  | grep -i '^location:' | tr -d '\r' | awk '{print $2}')
H1=$(hashes)
CHANGED=$(python3 -c "import sys; a=sys.argv[1].split(','); b=sys.argv[2].split(','); print(sum(x!=y for x,y in zip(a,b)), len(b))" "$H0" "$H1")
curl -s -b $OJ $BASE/admin/tables/qr -o /tmp/t1_uw5_sheet.html
PAGES=$(grep -c 'class="qr-sheet qr-page"' /tmp/t1_uw5_sheet.html)
ORDER=$(grep -o '<h1 class="admin-h1">UW5-Q[0-9]*' /tmp/t1_uw5_sheet.html | sed 's/.*>//' | tr '\n' ' ')
if [ "$LOC" = "/admin/tables/qr" ] && [ "$CHANGED" = "3 3" ] && [ "$PAGES" = "3" ] && [ "$ORDER" = "UW5-Q1 UW5-Q2 UW5-Q10 " ]; then
  ok "UW5-51/52 the trimmed exact name regenerates all 3 tables (inactive included); the sheet has 3 pages in natural order"
else ng "UW5-51/52 run ($LOC, changed $CHANGED, pages $PAGES, order $ORDER)"; fi
NEWOK=0
for tok in $(grep -o '/t/[a-f0-9]\{64\}' /tmp/t1_uw5_sheet.html | sed 's|/t/||' | sort -u); do
  h=$(printf %s "$tok" | sha256sum | cut -d' ' -f1); echo "$H1" | grep -q "$h" && NEWOK=$((NEWOK+1))
done
OLD=$(curl -s -o /tmp/t1_uw5_old.html -w '%{http_code}' $BASE/t/$T1)
NEW1=$(grep -o '/t/[a-f0-9]\{64\}' /tmp/t1_uw5_sheet.html | head -1)
NEWCODE=$(curl -s -c /tmp/t1_uw5_nt.txt -o /dev/null -w '%{http_code}' $BASE$NEW1)
[ "$NEWOK" = "3" ] && [ "$OLD" != "303" ] && [ "$NEWCODE" = "303" ] \
  && ok "UW5-51 every new link matches its stored hash and opens its table; an old link no longer does ($OLD)" \
  || ng "UW5-51 links (new ok $NEWOK, old $OLD, new $NEWCODE)"
AGAIN=$(curl -s -b $OJ -o /dev/null -w '%{http_code} %{redirect_url}' $BASE/admin/tables/qr)
[ "$AGAIN" = "303 $BASE/admin/tables" ] && ok "UW5-52 a second visit to the sheet goes back to the tables page" || ng "UW5-52 reload ($AGAIN)"
HEXOK=$(db1 "SELECT bool_and(token_hash ~ '^[0-9a-f]{64}$') FROM dining_tables WHERE branch_id = $BID")
AUDROW=$(db1 "SELECT detail FROM staff_audit_logs WHERE action = 'tables.regenerate_all' ORDER BY id DESC LIMIT 1")
LEAK=$(db1 "SELECT count(*) FROM staff_audit_logs WHERE action LIKE 'tables.regenerate_all%' AND detail LIKE '%/t/%'")
[ "$HEXOK" = "t" ] && [ "$AUDROW" = "3" ] && [ "$LEAK" = "0" ] \
  && ok "UW5-53 only 64-hex hashes are stored; the audit row holds the count only" || ng "UW5-53 storage ($HEXOK, audit '$AUDROW')"
curl -s -b $OJ -c $OJ -o /tmp/t1_uw5_resp.html -X POST $BASE/admin/tables/regenerate-all \
  --data-urlencode "confirm_name=UW5 Annex $RUN" --data-urlencode "form_ticket=$TICKET" --data-urlencode "$CTF=$C"
if [ "$(hashes)" = "$H1" ] && grep -qE 'already used|使用済み' /tmp/t1_uw5_resp.html; then
  ok "UW5-55 replaying the spent form ticket regenerates nothing"
else ng "UW5-55 double submit"; fi
suite_branch_use $JA

result
[ "$FAIL" = "0" ]
