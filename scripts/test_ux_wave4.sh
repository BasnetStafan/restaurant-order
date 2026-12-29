#!/bin/bash
# UX Wave 4 (workbook: docs/workbooks/WORKBOOK_UX_WAVE4.md).
# K3 all-day counts, K5 service view by table. Later sections
# cover C8 undo, C5 barcodes, M5 item form, M2 setup checklist
# and M4 guided day-end. Every case uses items and tables made
# for this run, so other open orders on branch 1 never change
# what a case counts.
BASE=http://127.0.0.1:3200
. "$(dirname "$0")/lib.sh"
ROOT=$(cd "$(dirname "$0")/.." && pwd)
RUN=$(date +%Y%m%d-%H%M%S)

JA=/tmp/t1_uw4_admin.txt

spost() { # jar url referrer-page [data args...] -> code; body in /tmp/t1_uw4_resp.html
  local jar=$1 url=$2 ref=$3; shift 3
  curl -s -b "$jar" "$BASE$ref" -o /tmp/t1_uw4_spage.html
  local C=$(csrf /tmp/t1_uw4_spage.html)
  local T=$(grep -o 'name="form_ticket" value="[^"]*"' /tmp/t1_uw4_spage.html | head -1 | sed 's/.*value="//;s/"$//')
  local ARGS=("$@")
  [ -n "$T" ] && ARGS+=(--data-urlencode "form_ticket=$T")
  curl -s -b "$jar" -c "$jar" -o /tmp/t1_uw4_resp.html -D /tmp/t1_uw4_hdr.txt -w '%{http_code}' -X POST "$BASE$url" \
    -H "Referer: $BASE$ref" "${ARGS[@]}" --data-urlencode "$CTF=$C" $(order_confirm "$url" /tmp/t1_uw4_spage.html)
}
switch_branch() { spost "$1" "/admin/branch" "/admin" --data-urlencode "branch_id=$2" >/dev/null; }
adv() { spost $JA "/admin/orders/$1/advance" "/admin/orders" --data-urlencode "to=$2" >/dev/null; }
# A dine-in order at a new table. Args: label item:qty... -> "order_id table_session_id"
dine() {
  local label=$1; shift
  local token=$(create_table $JA "$label")
  local GJ=/tmp/t1_uw4_g_$RANDOM.txt; rm -f $GJ
  curl -s -c $GJ -b $GJ $BASE/t/$token -o /dev/null
  local pair
  for pair in "$@"; do
    spost $GJ "/item/${pair%%:*}/add" "/item/${pair%%:*}" --data-urlencode "quantity=${pair##*:}" >/dev/null
  done
  spost $GJ /order /cart >/dev/null
  local tid=$(db1 "SELECT id FROM dining_tables WHERE label = '$label' ORDER BY id DESC LIMIT 1")
  local sid=$(db1 "SELECT id FROM table_sessions WHERE table_id = $tid ORDER BY id DESC LIMIT 1")
  echo "$(db1 "SELECT id FROM orders WHERE table_session_id = $sid ORDER BY id DESC LIMIT 1") $sid $GJ"
}
flat() { curl -s -b $JA "$BASE$1" | tr -d '\n'; }
strip_of() { grep -oP '<p class="all-day-strip".*?</p>' <<<"$1" | head -1; }
card_of() { # page label -> that table card's markup (up to the next card)
  local after=${1#*"svc-table-label\">$2<"}
  [ "$after" = "$1" ] && return
  echo "${after%%svc-table-label*}"
}
pos() { local rest=${1%%"$2"*}; [ "$rest" = "$1" ] && echo -1 || echo ${#rest}; }

admin_login $JA
suite_branch_use $JA
# The checks read English labels: the account works in English
# for the run and gets its own language back at the end.
ADMIN_EMAIL=$(read_env STAFF_EMAIL)
ADMIN_LANG=$(db1 "SELECT lang FROM staff WHERE email = '$ADMIN_EMAIL'")
finish() { [ -n "$ADMIN_LANG" ] && db "UPDATE staff SET lang = '$ADMIN_LANG' WHERE email = '$ADMIN_EMAIL'" >/dev/null; }
trap finish EXIT
spost $JA /admin/lang /admin --data-urlencode "lang=en" >/dev/null

echo "== setup: run items on branch 1"
CAT=$(create_category $JA "UW4 Cat $RUN" "UW4 Cat $RUN")
IB=$(create_item $JA $CAT "UW4 Butter $RUN" "UW4 Butter EN $RUN" 900 standard kitchen)
IN=$(create_item $JA $CAT "UW4 Naan $RUN" "UW4 Naan EN $RUN" 300 standard kitchen)
ID=$(create_item $JA $CAT "UW4 Drink $RUN" "UW4 Drink EN $RUN" 400 standard counter)
[ -n "$IB" ] && [ -n "$IN" ] && [ -n "$ID" ] && ok "setup items $IB $IN $ID" || ng "setup items ($IB $IN $ID)"

echo "== K3: all-day counts (W4-01..06)"
read OA _ _ <<<"$(dine "UW4-K3A-$RUN" "$IB:2")"
read OB _ _ <<<"$(dine "UW4-K3B-$RUN" "$IB:5" "$IN:12")"
read OC _ _ <<<"$(dine "UW4-K3C-$RUN" "$IN:1" "$ID:9")"
read OD _ _ <<<"$(dine "UW4-K3D-$RUN" "$IB:4")"
adv $OA cooking
# Order D becomes a leftover: placed before today's business day.
db "UPDATE orders SET created_at = now() - interval '2 days' WHERE id = $OD" >/dev/null
KDS=$(flat /admin/kitchen); S=$(strip_of "$KDS")
PN=$(pos "$S" "UW4 Naan EN $RUN <strong>×13</strong>"); PB=$(pos "$S" "UW4 Butter EN $RUN <strong>×7</strong>")
[ "$PN" -ge 0 ] && [ "$PB" -ge 0 ] && [ "$PN" -lt "$PB" ] \
  && ok "W4-01 the kitchen display strip sums per item across Placed + Cooking, most first (Naan ×13 before Butter ×7)" \
  || ng "W4-01 strip (naan@$PN butter@$PB)"
grep -q "UW4 Drink" <<<"$S" && ng "W4-03 a counter line reached the strip" || ok "W4-03 counter-target lines are not counted"
# W4-04: Butter would read ×11 if the leftover were counted.
grep -q "UW4 Butter EN $RUN <strong>×7</strong>" <<<"$S" && grep -q "kds-leftovers" <<<"$KDS" \
  && ok "W4-04 a leftover from before the business day sits in the leftovers strip and is not counted" \
  || ng "W4-04 leftover counted or missing"
adv $OB cooking; adv $OB served
S2=$(strip_of "$(flat /admin/kitchen)")
P2B=$(pos "$S2" "UW4 Butter EN $RUN <strong>×2</strong>"); P2N=$(pos "$S2" "UW4 Naan EN $RUN <strong>×1</strong>")
[ "$P2B" -ge 0 ] && [ "$P2N" -ge 0 ] && [ "$P2B" -lt "$P2N" ] \
  && ok "W4-02 once order B leaves Cooking the next build drops its lines (Butter ×2 · Naan ×1)" \
  || ng "W4-02 after B (butter@$P2B naan@$P2N)"
BOARD=$(flat /admin/orders); SB=$(strip_of "$BOARD")
grep -q 'data-board-section="all-day"' <<<"$SB" && grep -q "UW4 Butter EN $RUN <strong>×2</strong>" <<<"$SB" \
  && ok "W4-06 the orders board carries the same strip (EN account: English names), hookable by the presets" \
  || ng "W4-06 board strip"

echo "== K5: service view by table (W4-07..10)"
read O1 S1 G1 <<<"$(dine "UW4-K5-T5-$RUN" "$IB:1")"
spost $G1 "/item/$IN/add" "/item/$IN" --data-urlencode "quantity=1" >/dev/null; spost $G1 /order /cart >/dev/null
O2=$(db1 "SELECT id FROM orders WHERE table_session_id = $S1 AND id <> $O1 ORDER BY id DESC LIMIT 1")
read O3 S3 _ <<<"$(dine "UW4-K5-T2-$RUN" "$IB:1")"
spost $G1 /call-staff /menu --data-urlencode "reason=water" >/dev/null
CID=$(db1 "SELECT id FROM staff_calls WHERE table_session_id = $S1 AND resolved_at IS NULL ORDER BY id DESC LIMIT 1")
for o in $O1 $O2 $O3; do adv $o cooking; done
db "UPDATE orders SET created_at = now() - interval '30 minutes' WHERE id = $O3" >/dev/null
db "UPDATE staff_calls SET created_at = now() - interval '20 minutes' WHERE id = $CID" >/dev/null
db "UPDATE orders SET created_at = now() - interval '15 minutes' WHERE id = $O1" >/dev/null
db "UPDATE orders SET created_at = now() - interval '10 minutes' WHERE id = $O2" >/dev/null
SV=$(flat /admin/service)
P5=$(pos "$SV" "svc-table-label\">UW4-K5-T5-$RUN<"); P2=$(pos "$SV" "svc-table-label\">UW4-K5-T2-$RUN<")
CARD5=$(card_of "$SV" "UW4-K5-T5-$RUN")
[ "$P2" -ge 0 ] && [ "$P5" -gt "$P2" ] \
  && ok "W4-07 one card per table, the table with the oldest unhandled event first (T2's 30-minute-old order before T5's call)" \
  || ng "W4-07 card order (T2@$P2 T5@$P5)"
grep -q "Serve 2 · Call: Water" <<<"$CARD5" && grep -q "<li data-alert-id=\"c$CID-1\">" <<<"$CARD5" \
  && grep -q "/admin/orders/$O1/advance" <<<"$CARD5" && grep -q "/admin/orders/$O2/advance" <<<"$CARD5" \
  && ok "W4-07 T5's card: \"Serve 2 · Call: Water\", its call (alert id kept) and both orders with Mark served" \
  || ng "W4-07 T5 card contents"
[ "$(grep -o 'svc-table-label">UW4-K5-T5-' <<<"$SV" | wc -l)" = "1" ] && ok "W4-09 a table's calls and orders share one card" || ng "W4-09 duplicate T5 cards"
spost $JA "/admin/calls/$CID/resolve" "/admin/service" --data-urlencode "ret=service" >/dev/null
spost $JA "/admin/orders/$O1/advance" "/admin/service" --data-urlencode "to=served" --data-urlencode "ret=service" >/dev/null
SV2=$(flat /admin/service)
grep -q "Serve 1<" <<<"$(card_of "$SV2" "UW4-K5-T5-$RUN")" && ! grep -q "Call:" <<<"$(card_of "$SV2" "UW4-K5-T5-$RUN")" \
  && ok "W4-08 resolving the call and serving one order shrinks the card (Serve 1)" || ng "W4-08 shrink"
spost $JA "/admin/orders/$O2/advance" "/admin/service" --data-urlencode "to=served" --data-urlencode "ret=service" >/dev/null
grep -q "svc-table-label\">UW4-K5-T5-$RUN<" <<<"$(flat /admin/service)" && ng "W4-08 empty card stayed" \
  || ok "W4-08 the card disappears when nothing is left at the table"
adv $O3 served

echo "== C8: undo-safe line removal (W4-11..16)"
hpost() { # url referrer [data...] -> HX answer in /tmp/t1_uw4_hx.html
  local url=$1 ref=$2; shift 2
  curl -s -b $JA "$BASE$ref" -o /tmp/t1_uw4_hpage.html
  curl -s -b $JA -c $JA -H 'HX-Request: true' -o /tmp/t1_uw4_hx.html -w '%{http_code}' -X POST "$BASE$url" \
    -H "Referer: $BASE$ref" "$@" --data-urlencode "$CTF=$(csrf /tmp/t1_uw4_hpage.html)"
}
# Option group (Large +100) on the Butter item.
spost $JA /admin/options /admin/options --data-urlencode "name=UW4 Size $RUN" --data-urlencode "name_en=Size" >/dev/null
GID=$(db1 "SELECT id FROM option_groups WHERE name = 'UW4 Size $RUN' ORDER BY id DESC LIMIT 1")
spost $JA /admin/options/$GID/values /admin/options/$GID/edit --data-urlencode "name=Large" --data-urlencode "name_en=Large" \
  --data-urlencode "price_delta_yen=100" --data-urlencode "display_order=1" >/dev/null
VLG=$(db1 "SELECT id FROM option_values WHERE group_id = $GID AND name = 'Large' ORDER BY id DESC LIMIT 1")
spost $JA "/admin/items/$IB/options/attach" "/admin/items/$IB/options" --data-urlencode "group_id=$GID" --data-urlencode "display_order=0" >/dev/null
create_table $JA "UW4-C8-$RUN" >/dev/null
T8=$(db1 "SELECT id FROM dining_tables WHERE label = 'UW4-C8-$RUN' ORDER BY id DESC LIMIT 1")
REF8="/admin/counter-entry?mode=dine_in&table_id=$T8"
curl -s -b $JA "$BASE$REF8" -o /dev/null
CTX=(--data-urlencode "mode=dine_in" --data-urlencode "table_id=$T8")
spost $JA "/admin/counter-entry/item/$IB/add" "/admin/counter-entry/item/$IB?mode=dine_in&table_id=$T8" "${CTX[@]}" \
  --data-urlencode "quantity=2" --data-urlencode "opt_$GID=$VLG" --data-urlencode "note=no onion" >/dev/null
# Phase 1 (BUG-1): the page view opens no session; the first add does.
S8=$(db1 "SELECT id FROM table_sessions WHERE table_id = $T8 ORDER BY id DESC LIMIT 1")
spost $JA "/admin/counter-entry/item/$IN/add" "$REF8" "${CTX[@]}" --data-urlencode "quantity=1" >/dev/null
spost $JA "/admin/counter-entry/item/$ID/add" "$REF8" "${CTX[@]}" --data-urlencode "quantity=3" >/dev/null
LB=$(db1 "SELECT id FROM cart_lines WHERE table_session_id = $S8 AND item_id = $IB")
LN=$(db1 "SELECT id FROM cart_lines WHERE table_session_id = $S8 AND item_id = $IN")
LD=$(db1 "SELECT id FROM cart_lines WHERE table_session_id = $S8 AND item_id = $ID")
spost $JA /admin/counter-entry/line-discount "$REF8" "${CTX[@]}" --data-urlencode "line_id=$LB" \
  --data-urlencode "discount_kind=yen" --data-urlencode "discount_value=100" >/dev/null
spost $JA /admin/counter-entry/line-tax-kind "$REF8" "${CTX[@]}" --data-urlencode "line_id=$LB" --data-urlencode "tax_kind=takeout" >/dev/null
rowjson() { db1 "SELECT row_to_json(x)::text FROM (SELECT cl.*, (SELECT json_agg(o ORDER BY o.id) FROM cart_line_options o WHERE o.cart_line_id = cl.id) AS opts FROM cart_lines cl WHERE cl.id = $1) x"; }
BEFORE=$(rowjson $LB)
grep -q '"note":"no onion"' <<<"$BEFORE" && grep -q '"discount_yen":100' <<<"$BEFORE" && grep -q '"tax_kind":"takeout"' <<<"$BEFORE" \
  && grep -q '"value_name":"Large"' <<<"$BEFORE" && ok "C8 fixture line: option Large, note, ¥100 off, takeout tax" || ng "C8 fixture ($BEFORE)"
token_of() { grep -o 'name="token" value="[0-9a-f]*"' /tmp/t1_uw4_hx.html | head -1 | sed 's/.*value="//;s/"$//'; }
hpost /admin/counter-entry/line "$REF8" "${CTX[@]}" --data-urlencode "line_id=$LB" --data-urlencode "quantity=0" >/dev/null
TOK=$(token_of)
[ -z "$(rowjson $LB)" ] && grep -q 'data-undo-toast' /tmp/t1_uw4_hx.html && grep -q 'Removed 1 line<' /tmp/t1_uw4_hx.html \
  && grep -q 'id="pos-undo" hx-swap-oob' /tmp/t1_uw4_hx.html && [ -n "$TOK" ] \
  && ok "W4-11 Remove takes the line out at once and answers \"Removed 1 line · Undo\"" || ng "W4-11 remove (token '$TOK')"
grep -q 'id="register-delete-selected-form" hx-confirm' /tmp/t1_uw4_hx.html && ng "W4-13 delete-selected still confirms" \
  || ok "W4-13 Delete selected no longer asks a confirm sheet"
hpost /admin/counter-entry/undo "$REF8" "${CTX[@]}" --data-urlencode "token=$TOK" >/dev/null
AFTER=$(rowjson $LB)
[ -n "$AFTER" ] && [ "$AFTER" = "$BEFORE" ] && grep -q 'id="pos-undo" hx-swap-oob="innerHTML"></div>' /tmp/t1_uw4_hx.html \
  && ok "W4-12 Undo restores the identical row (id, item, quantity, option, note, discount, tax kind, times) and clears the toast" \
  || ng "W4-12 restore differs: before=$BEFORE after=$AFTER"
hpost /admin/counter-entry/undo "$REF8" "${CTX[@]}" --data-urlencode "token=$TOK" >/dev/null
[ "$(db1 "SELECT count(*) FROM cart_lines WHERE table_session_id = $S8")" = "3" ] && ! grep -q "Too late" /tmp/t1_uw4_hx.html \
  && ok "W4-16 a second Undo restores nothing more (3 lines, no error)" || ng "W4-16 double undo"
hpost /admin/counter-entry/delete-selected "$REF8" "${CTX[@]}" --data-urlencode "sel_$LN=1" --data-urlencode "sel_$LD=1" >/dev/null
TOK2=$(token_of); NJ=$(rowjson $LN); DJ=$(db1 "SELECT count(*) FROM cart_lines WHERE id IN ($LN, $LD)")
grep -q 'Removed 2 lines<' /tmp/t1_uw4_hx.html && [ "$DJ" = "0" ] && ok "W4-13 Delete selected (2) answers \"Removed 2 lines · Undo\"" || ng "W4-13 delete selected ($DJ left)"
hpost /admin/counter-entry/undo "$REF8" "${CTX[@]}" --data-urlencode "token=$TOK2" >/dev/null
[ "$(db1 "SELECT count(*) FROM cart_lines WHERE id IN ($LN, $LD)")" = "2" ] && ok "W4-13 Undo brings both lines back" || ng "W4-13 undo both"
hpost /admin/counter-entry/line "$REF8" "${CTX[@]}" --data-urlencode "line_id=$LD" --data-urlencode "quantity=0" >/dev/null
TOK3=$(token_of); sleep 8
hpost /admin/counter-entry/undo "$REF8" "${CTX[@]}" --data-urlencode "token=$TOK3" >/dev/null
[ "$(db1 "SELECT count(*) FROM cart_lines WHERE id = $LD")" = "0" ] && grep -q "Too late to undo." /tmp/t1_uw4_hx.html \
  && ok "W4-14 Undo after the window is refused (\"Too late to undo.\"), nothing restored" || ng "W4-14 late undo"
hpost /admin/counter-entry/line "$REF8" "${CTX[@]}" --data-urlencode "line_id=$LN" --data-urlencode "quantity=0" >/dev/null
TOK4=$(token_of)
spost $JA "/admin/counter-entry/place" "$REF8" "${CTX[@]}" >/dev/null
OP=$(db1 "SELECT id FROM orders WHERE table_session_id = $S8 ORDER BY id DESC LIMIT 1")
HASN=$(db1 "SELECT count(*) FROM order_items WHERE order_id = ${OP:-0} AND item_id = $IN")
hpost /admin/counter-entry/undo "$REF8" "${CTX[@]}" --data-urlencode "token=$TOK4" >/dev/null
[ -n "$OP" ] && [ "$HASN" = "0" ] && [ "$(db1 "SELECT count(*) FROM cart_lines WHERE id = $LN")" = "0" ] && grep -q "Too late to undo." /tmp/t1_uw4_hx.html \
  && ok "W4-15 placed within the window: the order has no removed line, and Undo afterwards is refused" || ng "W4-15 place then undo (order $OP, naan lines $HASN)"

echo "== M2: setup checklist (W4-31..37), on a fixture branch"
spost $JA /admin/branches /admin/branches/new --data-urlencode "name=UW4 Branch $RUN" --data-urlencode "name_en=UW4 Branch $RUN" \
  --data-urlencode "address=1-1 Test" --data-urlencode "phone=03-0000-0000" --data-urlencode "display_order=90" >/dev/null
FB=$(db1 "SELECT id FROM branches WHERE name = 'UW4 Branch $RUN'")
switch_branch $JA $FB
settled_sql() { db1 "SELECT (COALESCE((SELECT btrim(shop_name)<>'' AND btrim(address)<>'' AND btrim(phone)<>'' FROM shop_profile WHERE branch_id=$FB),false) OR EXISTS(SELECT 1 FROM setup_checklist_marks WHERE branch_id=$FB AND step='shop'))::int
 + (COALESCE((SELECT btrim(invoice_registration_number)<>'' FROM shop_profile WHERE branch_id=$FB),false) OR EXISTS(SELECT 1 FROM setup_checklist_marks WHERE branch_id=$FB AND step='invoice'))::int
 + (COALESCE((SELECT updated_by IS NOT NULL FROM shop_profile WHERE branch_id=$FB),false) OR EXISTS(SELECT 1 FROM setup_checklist_marks WHERE branch_id=$FB AND step='day_start'))::int
 + (EXISTS(SELECT 1 FROM print_jobs WHERE branch_id=$FB AND kind='test' AND status='printed') OR EXISTS(SELECT 1 FROM setup_checklist_marks WHERE branch_id=$FB AND step='printers'))::int
 + (EXISTS(SELECT 1 FROM menu_items WHERE branch_id=$FB AND is_active) OR EXISTS(SELECT 1 FROM setup_checklist_marks WHERE branch_id=$FB AND step='menu'))::int
 + (EXISTS(SELECT 1 FROM dining_tables WHERE branch_id=$FB AND is_active) OR EXISTS(SELECT 1 FROM setup_checklist_marks WHERE branch_id=$FB AND step='tables'))::int
 + ((SELECT count(*) FROM staff s WHERE s.is_active AND (s.home_branch_id=$FB OR s.role IN ('owner','super_admin') OR (s.role='administrator' AND EXISTS(SELECT 1 FROM staff_branches sb WHERE sb.staff_id=s.id AND sb.branch_id=$FB)))) >= 2
      OR EXISTS(SELECT 1 FROM setup_checklist_marks WHERE branch_id=$FB AND step='staff'))::int"; }
N0=$(settled_sql)
curl -s -b $JA $BASE/admin -o /tmp/t1_uw4_home.html
[ -n "$FB" ] && grep -q 'class="admin-panel setup-card"' /tmp/t1_uw4_home.html && grep -q ">$N0 of 7 done<" /tmp/t1_uw4_home.html \
  && grep -qP 'is-open">\s*<span class="setup-step-mark" aria-hidden="true">[0-9]</span>\s*<span class="setup-step-label"><a href="/admin/tables">' <(tr -d '\n' < /tmp/t1_uw4_home.html) \
  && ok "W4-31 Home shows the setup card on a new branch, \"$N0 of 7 done\", open steps link to their page" || ng "W4-31 Home card (expected $N0 of 7)"
grep -q 'href="/admin/setup"' /tmp/t1_uw4_home.html && ok "W4-34 Settings carries the Set up tile" || ng "W4-34 setup tile"
# W4-37: a test print that failed leaves Printers open; one that printed closes it.
PJ=$(db1 "INSERT INTO print_jobs (branch_id, target, kind, status) VALUES ($FB, 'kitchen', 'test', 'failed') RETURNING id")
curl -s -b $JA $BASE/admin/setup -o /tmp/t1_uw4_setup.html
grep -qP 'is-open">\s*<span class="setup-step-mark" aria-hidden="true">4</span>' <(tr -d '\n' < /tmp/t1_uw4_setup.html) \
  && ok "W4-37 a failed test print leaves Printers to do" || ng "W4-37 failed test print"
db "UPDATE print_jobs SET status = 'printed' WHERE id = $PJ" >/dev/null
curl -s -b $JA $BASE/admin/setup -o /tmp/t1_uw4_setup.html
grep -qP 'is-done">\s*<span class="setup-step-mark" aria-hidden="true">✓</span>\s*<span class="setup-step-label">Printers' <(tr -d '\n' < /tmp/t1_uw4_setup.html) \
  && ok "W4-32 a test print that printed ticks Printers" || ng "W4-32 printed test print"
N1=$(settled_sql)
hpost /admin/setup/mark /admin/setup --data-urlencode "step=invoice" --data-urlencode "not_applicable=1" >/dev/null
N2=$(settled_sql)
AUD=$(db1 "SELECT count(*) FROM staff_audit_logs WHERE action = 'setup.not_applicable' AND target_id = $FB AND detail LIKE 'setup step invoice %'")
[ "$N2" = "$((N1+1))" ] && grep -q ">$N2 of 7 done<" /tmp/t1_uw4_hx.html && grep -q 'is-na' /tmp/t1_uw4_hx.html && [ "$AUD" = "1" ] \
  && ok "W4-33 Invoice marked not applicable: counts as done ($N2 of 7), audited" || ng "W4-33 mark n/a ($N1 -> $N2, audit $AUD)"
curl -s -b $JA "$BASE/admin/audit?q=setup" -o /tmp/t1_uw4_aud.html
grep -q 'marked “Invoice registration number” not applicable on the setup checklist' /tmp/t1_uw4_aud.html && ok "W4-33 the audit log reads it as a sentence" || ng "W4-33 audit sentence"
hpost /admin/setup/mark /admin/setup --data-urlencode "step=invoice" --data-urlencode "not_applicable=0" >/dev/null
[ "$(settled_sql)" = "$N1" ] && [ "$(db1 "SELECT count(*) FROM staff_audit_logs WHERE action = 'setup.applicable' AND target_id = $FB")" = "1" ] \
  && ok "W4-33 the mark can be undone from the checklist page (audited)" || ng "W4-33 undo mark"
CODE=$(curl -s -b $JA -o /dev/null -w '%{http_code}' -X POST $BASE/admin/setup/mark -H "Referer: $BASE/admin/setup" \
  --data-urlencode "step=bogus" --data-urlencode "not_applicable=1" --data-urlencode "$CTF=$(csrf /tmp/t1_uw4_setup.html)")
[ "$CODE" = "404" ] && ok "W4-33 an unknown step is refused" || ng "W4-33 unknown step ($CODE)"
for st in shop invoice day_start printers menu tables staff; do
  hpost /admin/setup/mark /admin/setup --data-urlencode "step=$st" --data-urlencode "not_applicable=1" >/dev/null
done
curl -s -b $JA $BASE/admin -o /tmp/t1_uw4_home.html
CODE=$(curl -s -b $JA -o /tmp/t1_uw4_setup.html -w '%{http_code}' $BASE/admin/setup)
! grep -q 'setup-card' /tmp/t1_uw4_home.html && [ "$CODE" = "200" ] && grep -q "Every step is done or marked not applicable." /tmp/t1_uw4_setup.html \
  && ok "W4-34 all settled: the card leaves Home; Settings still opens the checklist" || ng "W4-34 all settled ($CODE)"
db "DELETE FROM setup_checklist_marks WHERE branch_id = $FB" >/dev/null
# W4-35/36: a custom account on this branch.
spost $JA /admin/staff /admin/staff/new --data-urlencode "display_name=UW4 Helper $RUN" --data-urlencode "email=uw4-helper-$RUN@example.com" \
  --data-urlencode "$PWF=HelperPass-$RUN" --data-urlencode "role=" --data-urlencode "home_branch_id=$FB" >/dev/null
HID=$(db1 "SELECT id FROM staff WHERE email = 'uw4-helper-$RUN@example.com'")
db "UPDATE staff SET home_branch_id = $FB, lang = 'en' WHERE id = ${HID:-0}" >/dev/null
JH=/tmp/t1_uw4_helper.txt; rm -f $JH
staff_login $JH "uw4-helper-$RUN@example.com" "HelperPass-$RUN"
curl -s -b $JH $BASE/admin -o /tmp/t1_uw4_home.html
CODE=$(curl -s -b $JH -o /dev/null -w '%{http_code}' $BASE/admin/setup)
[ -n "$HID" ] && ! grep -q 'setup-card' /tmp/t1_uw4_home.html && [ "$CODE" = "403" ] \
  && ok "W4-35 an account that can fix no step sees no card (page 403)" || ng "W4-35 no-permission account ($CODE)"
db "UPDATE staff SET permissions = ARRAY['tables'] WHERE id = ${HID:-0}" >/dev/null
curl -s -b $JH $BASE/admin -o /tmp/t1_uw4_home.html
H=$(tr -d '\n' < /tmp/t1_uw4_home.html)
grep -q 'setup-card' <<<"$H" && grep -q '<a href="/admin/tables">Tables and QR codes</a>' <<<"$H" \
  && ! grep -q '<a href="/admin/content/shop">' <<<"$H" && grep -q 'Another role sets this' <<<"$H" \
  && ok "W4-36 a tables-only account: card shows, only its step is a link" || ng "W4-36 partial permission card"

echo "== M4: guided day-end on the fixture branch (W4-38..41)"
curl -s -b $JA $BASE/admin/register/closing -o /tmp/t1_uw4_close.html
H=$(tr -d '\n' < /tmp/t1_uw4_close.html)
grep -q 'id="closing-steps"' <<<"$H" && grep -q 'Open bills' <<<"$H" && grep -q 'X-check' <<<"$H" && grep -q 'Count the drawer' <<<"$H" && grep -q 'Close (Z)' <<<"$H" \
  && ok "W4-38 the four-step progress row shows on today's closing" || ng "W4-38 steps"
BD=$(grep -o 'name="business_date" value="[0-9-]*"' /tmp/t1_uw4_close.html | head -1 | sed 's/.*value="//;s/"$//')
hpost /admin/register/closing/check /admin/register/closing --data-urlencode "business_date=$BD" --data-urlencode "counted_total=0" >/dev/null
grep -q 'id="closing-steps" hx-swap-oob="true"' /tmp/t1_uw4_hx.html && grep -qP 'is-done">\s*<span class="closing-step-num" aria-hidden="true">2' <(tr -d '\n' < /tmp/t1_uw4_hx.html) \
  && ok "W4-39 after an X-check the answer redraws the steps with ② done" || ng "W4-39 check redraws steps"
C0=$(db1 "SELECT count(*) FROM register_closings WHERE branch_id = $FB AND kind = 'close'")
spost $JA /admin/register/closing/close /admin/register/closing --data-urlencode "business_date=$BD" >/dev/null
LOC=$(grep -i '^location:' /tmp/t1_uw4_hdr.txt | tr -d '\r' | sed 's/^[Ll]ocation: //')
curl -s -b $JA "$BASE$LOC" -o /tmp/t1_uw4_close.html
[ "$(db1 "SELECT count(*) FROM register_closings WHERE branch_id = $FB AND kind = 'close'")" = "$C0" ] \
  && grep -q "Count the drawer, or give a reason for closing without a count." /tmp/t1_uw4_close.html \
  && ok "W4-40 a close with no count and no reason is refused; nothing recorded" || ng "W4-40 refused"
floats_next() { db1 "SELECT coalesce(string_agg(amount_yen::text, ','), 'none') FROM cash_movements WHERE branch_id = $FB AND kind = 'float' AND business_date = '$BD'::date + 1"; }
AU0=$(db1 "SELECT count(*) FROM staff_audit_logs WHERE action IN ('register.close', 'register.close_uncounted')")
spost $JA /admin/register/closing/close /admin/register/closing --data-urlencode "business_date=$BD" \
  --data-urlencode "no_count_reason=drawer key lost" --data-urlencode "carry_forward=1" >/dev/null
LOC=$(grep -i '^location:' /tmp/t1_uw4_hdr.txt | tr -d '\r' | sed 's/^[Ll]ocation: //')
curl -s -b $JA "$BASE$LOC" -o /tmp/t1_uw4_close.html
[ "$(db1 "SELECT count(*) FROM register_closings WHERE branch_id = $FB AND kind = 'close'")" = "$C0" ] && [ "$(floats_next)" = "none" ] \
  && [ "$(db1 "SELECT count(*) FROM staff_audit_logs WHERE action IN ('register.close', 'register.close_uncounted')")" = "$AU0" ] \
  && grep -q "Count the drawer, or untick carry forward." /tmp/t1_uw4_close.html \
  && ok "W4-46 an uncounted close with carry forward ticked is refused; no closing, no float, no audit" \
  || ng "W4-46 uncounted carry forward (closings $C0 -> $(db1 "SELECT count(*) FROM register_closings WHERE branch_id = $FB AND kind = 'close'"), next float $(floats_next))"
spost $JA /admin/register/closing/close /admin/register/closing --data-urlencode "business_date=$BD" \
  --data-urlencode "no_count_reason=drawer key lost" --data-urlencode "note=see manager" >/dev/null
ROW=$(db1 "SELECT counted_yen || '|' || note FROM register_closings WHERE branch_id = $FB AND kind = 'close' ORDER BY id DESC LIMIT 1")
CID=$(db1 "SELECT id FROM register_closings WHERE branch_id = $FB AND kind = 'close' ORDER BY id DESC LIMIT 1")
AUD=$(db1 "SELECT count(*) FROM staff_audit_logs WHERE action = 'register.close_uncounted' AND target_id = ${CID:-0} AND detail LIKE '%closed without a count: drawer key lost'")
[ "$ROW" = "0|Not counted: drawer key lost / see manager" ] && [ "$AUD" = "1" ] \
  && ok "W4-41 with a reason: closed, ¥0 counted, the reason in the note and the audit" || ng "W4-41 reason close ($ROW, audit $AUD)"
[ -n "$CID" ] && [ "$(floats_next)" = "none" ] && ok "W4-47 with carry forward unticked, the next day has no float" || ng "W4-47 next float $(floats_next)"
curl -s -b $JA $BASE/admin/register/closing -o /tmp/t1_uw4_close.html
grep -q 'id="closing-steps" hx-swap-oob="true" hidden' /tmp/t1_uw4_close.html && ok "W4-42 a closed date shows no steps" || ng "W4-42 closed date"
# W4-48: the fixture branch's close moves to an earlier date, so today can be
# closed again, this time with the drawer counted at 0.
db "UPDATE register_closings SET business_date = business_date - 1 WHERE id = ${CID:-0}" >/dev/null
spost $JA /admin/register/closing/close /admin/register/closing --data-urlencode "business_date=$BD" \
  --data-urlencode "counted_total=0" --data-urlencode "carry_forward=1" >/dev/null
ROW=$(db1 "SELECT id <> ${CID:-0} AND counted_yen = 0 AND note IS NULL FROM register_closings WHERE branch_id = $FB AND kind = 'close' AND business_date = '$BD'")
[ "$ROW" = "t" ] && [ "$(floats_next)" = "0" ] \
  && ok "W4-48 a drawer counted at ¥0 still carries ¥0 forward" || ng "W4-48 counted zero (row $ROW, next float $(floats_next))"
suite_branch_use $JA

echo "== W4-49/50: the item sheet after the visit ends, and a failed add (browser)"
PW_PY="$HOME/tools/vp-venv/bin/python"; PW_LIBS="$HOME/tools/chromelibs/usr/lib/x86_64-linux-gnu"
VE_TOKEN=$(create_table $JA "UW4-VE-$RUN")
VE_TID=$(db1 "SELECT id FROM dining_tables WHERE label = 'UW4-VE-$RUN' ORDER BY id DESC LIMIT 1")
LD_LIBRARY_PATH="$PW_LIBS" "$PW_PY" "$(dirname "$0")/item_sheet_proof.py" "$BASE" "$VE_TOKEN" "$VE_TID" "$IN" /tmp/t1_uw4_shots > /tmp/t1_uw4_sheet.log 2>&1
while IFS= read -r LINE; do
  case "$LINE" in "OK "*) ok "${LINE#OK }" ;; "NG "*) ng "${LINE#NG }" ;; esac
done < /tmp/t1_uw4_sheet.log
grep -q '^DONE' /tmp/t1_uw4_sheet.log || ng "W4-49 browser pass did not finish (see /tmp/t1_uw4_sheet.log)"

result
[ "$FAIL" = "0" ]
