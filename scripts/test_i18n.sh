#!/bin/bash
# Admin i18n framework verification (workbook:
# docs/workbooks/WORKBOOK_I18N.md, checks I18N-01..I18N-12).
#
# Proves the W3 machinery end to end: the catalogue-driven
# shell, the EN/JA switcher, session persistence, the
# stored per-account preference across logout/login, the
# bogus-value fallback, and the customer surface's
# independence. I18N-09 (missing-key fallback) is pinned
# by unit tests in app/src/staff_text.rs; I18N-11 is the
# phone-width screenshot pass (scripts/i18n_shots.py),
# whose overflow verdicts this suite asserts when the
# Playwright venv is present.
#
# The bootstrap account's stored preference is restored
# to its pre-suite value at the end. All logins here are
# successful ones, so the login throttle is not burned.
BASE=http://127.0.0.1:3200
. "$(dirname "$0")/lib.sh"

restart_app >/dev/null 2>&1

J=/tmp/t1_i18n_admin.txt
ORIG_LANG=$(db1 "SELECT COALESCE(lang, '') FROM staff WHERE email = '$ADMIN_EMAIL'")
# I18N-01's premise is a fresh account: clear any stored
# preference first (the pre-suite value is restored at
# the end of the run).
db "UPDATE staff SET lang = NULL WHERE email = '$ADMIN_EMAIL'" >/dev/null

has() { grep -q "$1" "$2"; }

# POSTs the language switch for a jar, from a referrer page.
lang_post() { # jar lang referrer-path
  curl -s -b "$1" "$BASE$3" -o /tmp/t1_i18n_page.html
  local C=$(csrf /tmp/t1_i18n_page.html)
  curl -s -b "$1" -c "$1" -o /dev/null -w '%{http_code}' -X POST $BASE/admin/lang \
    -H "Referer: $BASE$3" \
    --data-urlencode "lang=$2" --data-urlencode "$CTF=$C"
}

admin_get() { # jar path outfile
  curl -s -b "$1" "$BASE$2" -o "$3"
}

echo "== I18N-01 fresh login renders the English shell =="
admin_login $J
# A fixture item of the suite branch (a fresh branch has no menu).
I18N_TAG=$(date +%Y%m%d-%H%M%S)
I18N_CAT=$(create_category $J "I18N Cat $I18N_TAG" "I18N Cat $I18N_TAG")
I18N_ITEM=$(create_item $J "$I18N_CAT" "I18N Item $I18N_TAG" "I18N Item EN $I18N_TAG" 800 10 kitchen)
admin_get $J /admin /tmp/t1_i18n_home.html
if has 'lang="en"' /tmp/t1_i18n_home.html && has '>Dashboard<' /tmp/t1_i18n_home.html \
   && has 'Log out' /tmp/t1_i18n_home.html && has 'Order entry (tables)' /tmp/t1_i18n_home.html; then
  ok "I18N-01 EN shell by default"
else
  ng "I18N-01 EN shell by default"
fi

echo "== I18N-02 the switcher flips the shell to Japanese =="
CODE=$(lang_post $J ja /admin)
admin_get $J /admin /tmp/t1_i18n_home.html
if [ "$CODE" = "303" ] && has 'lang="ja"' /tmp/t1_i18n_home.html \
   && has 'ダッシュボード' /tmp/t1_i18n_home.html && has 'ログアウト' /tmp/t1_i18n_home.html \
   && has 'ホーム' /tmp/t1_i18n_home.html && has '注文入力（テーブル）' /tmp/t1_i18n_home.html \
   && grep -Eq '[0-9]{4}年[0-9]+月[0-9]+日' /tmp/t1_i18n_home.html; then
  ok "I18N-02 JA shell after the switch (incl. JA date)"
else
  ng "I18N-02 JA shell after the switch (code=$CODE)"
fi

echo "== I18N-03 Japanese persists across admin pages (chrome) =="
admin_get $J /admin/items /tmp/t1_i18n_items.html
if has 'lang="ja"' /tmp/t1_i18n_items.html && has 'カテゴリー' /tmp/t1_i18n_items.html \
   && has '店舗情報' /tmp/t1_i18n_items.html; then
  ok "I18N-03 JA chrome on a non-pilot page"
else
  ng "I18N-03 JA chrome on a non-pilot page"
fi

echo "== I18N-04 the switcher flips back to English =="
lang_post $J en /admin >/dev/null
admin_get $J /admin /tmp/t1_i18n_home.html
if has 'lang="en"' /tmp/t1_i18n_home.html && has '>Dashboard<' /tmp/t1_i18n_home.html; then
  ok "I18N-04 back to EN"
else
  ng "I18N-04 back to EN"
fi

echo "== I18N-05 a bogus language falls back to English =="
CODE=$(lang_post $J fr /admin)
admin_get $J /admin /tmp/t1_i18n_home.html
DBLANG=$(db1 "SELECT COALESCE(lang, '') FROM staff WHERE email = '$ADMIN_EMAIL'")
if [ "$CODE" = "303" ] && has 'lang="en"' /tmp/t1_i18n_home.html && [ "$DBLANG" != "fr" ]; then
  ok "I18N-05 bogus value -> EN, nothing bogus stored"
else
  ng "I18N-05 bogus value (code=$CODE db=$DBLANG)"
fi

echo "== I18N-06 the preference survives logout and login =="
lang_post $J ja /admin >/dev/null
curl -s -b $J $BASE/admin -o /tmp/t1_i18n_page.html
C=$(csrf /tmp/t1_i18n_page.html)
curl -s -b $J -c $J -o /dev/null -X POST $BASE/admin/logout --data-urlencode "$CTF=$C"
admin_login $J
admin_get $J /admin /tmp/t1_i18n_home.html
DBLANG=$(db1 "SELECT COALESCE(lang, '') FROM staff WHERE email = '$ADMIN_EMAIL'")
if has 'lang="ja"' /tmp/t1_i18n_home.html && has 'ダッシュボード' /tmp/t1_i18n_home.html \
   && [ "$DBLANG" = "ja" ]; then
  ok "I18N-06 JA after re-login, stored on the account"
else
  ng "I18N-06 JA after re-login (db=$DBLANG)"
fi

echo "== I18N-07 a stored English preference applies at login =="
db "UPDATE staff SET lang = 'en' WHERE email = '$ADMIN_EMAIL'" >/dev/null
admin_login $J
admin_get $J /admin /tmp/t1_i18n_home.html
if has 'lang="en"' /tmp/t1_i18n_home.html && has '>Dashboard<' /tmp/t1_i18n_home.html; then
  ok "I18N-07 stored en -> EN shell"
else
  ng "I18N-07 stored en -> EN shell"
fi

echo "== I18N-08 the customer surface keeps its own language =="
JC=/tmp/t1_i18n_mix.txt
admin_login $JC
# The customer switch lives on the takeout menu (the
# landing carries no form to scrape a token from); both
# customer fronts share the one customer session key.
curl -s -b $JC -c $JC $BASE/takeout -o /tmp/t1_i18n_land.html
C=$(csrf /tmp/t1_i18n_land.html)
curl -s -b $JC -c $JC -o /dev/null -X POST $BASE/takeout/lang \
  --data-urlencode "lang=en" --data-urlencode "$CTF=$C"
curl -s -b $JC $BASE/ -o /tmp/t1_i18n_land.html
CUST_EN=0; has 'scan the QR code at your table' /tmp/t1_i18n_land.html && CUST_EN=1
lang_post $JC ja /admin >/dev/null
curl -s -b $JC $BASE/ -o /tmp/t1_i18n_land.html
CUST_STILL_EN=0; has 'scan the QR code at your table' /tmp/t1_i18n_land.html && CUST_STILL_EN=1
admin_get $JC /admin /tmp/t1_i18n_home.html
STAFF_JA=0; has 'lang="ja"' /tmp/t1_i18n_home.html && STAFF_JA=1
if [ $CUST_EN = 1 ] && [ $CUST_STILL_EN = 1 ] && [ $STAFF_JA = 1 ]; then
  ok "I18N-08 customer EN untouched by the staff switch to JA"
else
  ng "I18N-08 customer/staff independence (cust=$CUST_EN still=$CUST_STILL_EN staffja=$STAFF_JA)"
fi

echo "== I18N-10 the signed-out switcher on the login page =="
JL=/tmp/t1_i18n_login.txt
rm -f $JL
curl -s -c $JL $BASE/admin -o /tmp/t1_i18n_page.html
C=$(csrf /tmp/t1_i18n_page.html)
curl -s -b $JL -c $JL -o /dev/null -X POST $BASE/admin/lang \
  --data-urlencode "lang=ja" --data-urlencode "$CTF=$C"
curl -s -b $JL $BASE/admin -o /tmp/t1_i18n_page.html
LOGIN_JA=0
if has 'lang="ja"' /tmp/t1_i18n_page.html && has 'ログイン' /tmp/t1_i18n_page.html; then LOGIN_JA=1; fi
C=$(csrf /tmp/t1_i18n_page.html)
curl -s -b $JL -c $JL -o /dev/null -X POST $BASE/admin \
  --data-urlencode "email=$ADMIN_EMAIL" --data-urlencode "$PWF=$ADMIN_PW" \
  --data-urlencode "$CTF=$C"
admin_get $JL /admin /tmp/t1_i18n_home.html
DBLANG=$(db1 "SELECT COALESCE(lang, '') FROM staff WHERE email = '$ADMIN_EMAIL'")
if [ $LOGIN_JA = 1 ] && has 'ダッシュボード' /tmp/t1_i18n_home.html && [ "$DBLANG" = "ja" ]; then
  ok "I18N-10 login-page choice wins at login and persists"
else
  ng "I18N-10 login-page switcher (loginja=$LOGIN_JA db=$DBLANG)"
fi

echo "== I18N-11 phone-width layout, both locales (screenshots) =="
# The documented rig (~/tools/vp-venv + ~/tools/chromelibs)
# survives a reboot; the older /tmp copies are a fallback.
PW_PY=""; PW_LIBS=""
if [ -x "$HOME/tools/vp-venv/bin/python" ]; then
  PW_PY="$HOME/tools/vp-venv/bin/python"; PW_LIBS="$HOME/tools/chromelibs/usr/lib/x86_64-linux-gnu"
elif [ -x /tmp/pw-venv/bin/python ]; then
  PW_PY=/tmp/pw-venv/bin/python; PW_LIBS=/tmp/pw-libs/usr/lib/x86_64-linux-gnu
fi
if [ -n "$PW_PY" ]; then
  if LD_LIBRARY_PATH="$PW_LIBS" "$PW_PY" "$(dirname "$0")/i18n_shots.py" > /tmp/t1_i18n_shots.log 2>&1; then
    ok "I18N-11 no horizontal overflow at 390px (EN/JA home, JA items)"
  else
    ng "I18N-11 screenshot pass (see /tmp/t1_i18n_shots.log)"
  fi
else
  ng "I18N-11 screenshot pass (playwright venv missing)"
fi

echo "== I18N-12 the bill change label follows the staff language =="
# Stage a settled bill with change (the billing suite's
# pattern): a fresh table, a customer order and bill
# request, then staff start + a cash overpay. Read back
# in Japanese, the change block's label must be the
# catalogue's word — never the English string (shift
# simulation defect D-02 regression pin).
JT=/tmp/t1_i18n_cust.txt
TOKEN_I=$(create_table $J "I18N Bill Table")
curl -s -c $JT -o /dev/null $BASE/t/$TOKEN_I
TID_I=$(db1 "SELECT id FROM dining_tables WHERE label = 'I18N Bill Table' ORDER BY id DESC LIMIT 1")
SID_I=$(db1 "SELECT id FROM table_sessions WHERE table_id = $TID_I ORDER BY id DESC LIMIT 1")
ITEM_I=$I18N_ITEM
curl -s -b $JT $BASE/item/$ITEM_I -o /tmp/t1_i18n_item.html
CI=$(csrf /tmp/t1_i18n_item.html)
curl -s -b $JT -c $JT -o /dev/null -X POST $BASE/item/$ITEM_I/add \
  --data-urlencode "quantity=1" --data-urlencode "$CTF=$CI"
curl -s -b $JT $BASE/cart -o /tmp/t1_i18n_cart.html
CI=$(csrf /tmp/t1_i18n_cart.html)
curl -s -b $JT -c $JT -o /dev/null -X POST $BASE/order --data-urlencode "$CTF=$CI" $(order_confirm /order /tmp/t1_i18n_cart.html)
curl -s -b $JT $BASE/bill -o /tmp/t1_i18n_bill.html
CI=$(csrf /tmp/t1_i18n_bill.html)
curl -s -b $JT -c $JT -o /dev/null -X POST $BASE/bill/request --data-urlencode "$CTF=$CI"
bill_post() { # path [data args...]
  curl -s -b "$J" "$BASE/admin/billing/$SID_I" -o /tmp/t1_i18n_bpage.html
  local C=$(csrf /tmp/t1_i18n_bpage.html)
  curl -s -b "$J" -c "$J" -o /dev/null -X POST "$BASE/admin/billing/$SID_I$1" \
    "${@:2}" --data-urlencode "$CTF=$C"
}
bill_post /start
bill_post /pay --data-urlencode "method=cash" --data-urlencode "tendered_yen=10000"
CHANGE_I=$(db1 "SELECT change_yen FROM payments WHERE table_session_id = $SID_I AND method = 'cash' ORDER BY id DESC LIMIT 1")
lang_post $J ja /admin >/dev/null
admin_get $J /admin/billing/$SID_I /tmp/t1_i18n_billpage.html
if [ -n "$CHANGE_I" ] && [ "$CHANGE_I" != "0" ] && has 'お釣り' /tmp/t1_i18n_billpage.html \
   && ! grep -q 'Change to return' /tmp/t1_i18n_billpage.html; then
  ok "I18N-12 bill change label is the catalogue string in JA"
else
  ng "I18N-12 bill change label in JA (change=$CHANGE_I)"
fi

echo "== SA-16-01 the usage hunt's D-8 strings render in Japanese (DV-16) =="
# Still in JA. One check per swept screen: the catalogue
# word is present and the old English literal is gone.
sweep() { # label path outfile must-have must-not...
  local label=$1 path=$2 out=$3 want=$4; shift 4
  admin_get $J "$path" "$out"
  local bad=""
  for word in "$@"; do grep -qF -- "$word" "$out" && bad="$bad [$word]"; done
  if grep -qF -- "$want" "$out" && [ -z "$bad" ]; then ok "SA-16-01 $label in JA"
  else ng "SA-16-01 $label in JA (want '$want', English left:$bad)"; fi
}
sweep "counter entry (dine-in)" "/admin/counter-entry?mode=dine_in" /tmp/t1_i18n_ce.html \
  'カウンター注文入力' '>Counter Order Entry<' '>Dine-in<' '<summary>Custom item' 'Price (incl. tax)' '>Add custom item<' 'Choose a table first' '>Sold out<'
sweep "counter entry (takeout)" "/admin/counter-entry?mode=takeout" /tmp/t1_i18n_ce2.html \
  '区分' 'Proceed to payment' '<dt>Mode</dt>' '>Takeout<'
sweep "billing list" /admin/billing /tmp/t1_i18n_bl.html \
  '<h1 class="admin-h1">会計</h1>' '<h1 class="admin-h1">Billing</h1>'
sweep "bill detail (payment method)" /admin/billing/$SID_I /tmp/t1_i18n_bd.html \
  '現金' '"> cash<' ' cash</td>' 'Tendered amount keypad'
sweep "orders board" /admin/orders /tmp/t1_i18n_ob.html \
  'すべての状態' '>All statuses<' '>All kinds<' 'Cancel this order?' '>Urgent<' 'Staff entry ·'
create_table $J "I18N Open Table" >/dev/null # the paid one asks nothing before a new QR
sweep "tables (confirms)" /admin/tables /tmp/t1_i18n_tb.html \
  'トークンを再発行しますか' 'Regenerate the token for' 'Its QR code stops working'
sweep "notices (confirm)" /admin/content/notices /tmp/t1_i18n_nt.html \
  'lang="ja"' 'Delete this notice?'
sweep "pages (confirm)" /admin/content/pages /tmp/t1_i18n_pg.html \
  'lang="ja"' 'Delete this page?'
OG_I=$(db1 "SELECT id FROM option_groups ORDER BY id LIMIT 1")
[ -n "$OG_I" ] && sweep "option values (confirm)" /admin/options/$OG_I/edit /tmp/t1_i18n_og.html \
  'lang="ja"' 'Delete this value?' 'Delete this option group'
IT_I=$I18N_ITEM
sweep "item form (sold out)" /admin/items/$IT_I/edit /tmp/t1_i18n_it.html \
  '売り切れ' '> Sold out'
echo "== UW1-39: the printing panel reads Japanese (UX-K7) =="
# Still in JA. One failure from today and one from yesterday on
# the current branch, removed straight after the read.
UJT=$(db1 "INSERT INTO print_jobs (target, kind, status, branch_id, attempts, last_error) VALUES ('kitchen', 'kitchen', 'failed', $SUITE_BID, 8, 'UW1-39') RETURNING id")
UJY=$(db1 "INSERT INTO print_jobs (target, kind, status, branch_id, attempts, last_error, created_at) VALUES ('kitchen', 'kitchen', 'failed', $SUITE_BID, 8, 'UW1-39', now() - interval '1 day') RETURNING id")
admin_get $J /admin/orders /tmp/t1_i18n_uw39.html
db "DELETE FROM print_jobs WHERE id IN (${UJT:-0}, ${UJY:-0})" >/dev/null
BAD39=""
for word in '>Printing problems<' 'print jobs failed today' 'print job failed today' '>Reprint all<' '>Earlier (' '>Last error<' '>Attempts<' '>Reprint<' '>Station<' '>Dismiss<'; do
  grep -qF -- "$word" /tmp/t1_i18n_uw39.html && BAD39="$BAD39 [$word]"
done
if grep -qF '⚠ 本日の印刷失敗' /tmp/t1_i18n_uw39.html && grep -qF 'すべて再印刷' /tmp/t1_i18n_uw39.html \
   && grep -qF '以前の分（' /tmp/t1_i18n_uw39.html && grep -qF '>最後のエラー<' /tmp/t1_i18n_uw39.html \
   && grep -qF '>試行回数<' /tmp/t1_i18n_uw39.html && grep -qF '>再印刷<' /tmp/t1_i18n_uw39.html && [ -z "$BAD39" ]; then
  ok "UW1-39 the banner, Earlier, column labels and buttons are Japanese"
else ng "UW1-39 printing panel in JA (English left:$BAD39)"; fi

echo "== UW1-63: every confirm sheet has a Japanese title and action of its own (UX-X2) =="
python3 - "$ROOT/app/src/staff_text.rs" > /tmp/t1_i18n_uw63.txt <<'PY'
import re, sys
src = open(sys.argv[1], encoding="utf-8").read()
pairs = dict((m.group(1), (m.group(2), m.group(3))) for m in re.finditer(
    r'\b([a-z0-9_]+): p\(\s*"((?:[^"\\]|\\.)*)",\s*"((?:[^"\\]|\\.)*)",?\s*\)', src))
# README §1.4: (title, action) per confirmation, 21 in all.
sheets = [
    ("confirm_logout", "side_log_out"), ("confirm_branch_switch", "confirm_branch_switch_action"),
    ("confirm_cancel_order", "confirm_cancel_order_action"), ("comp_confirm", "confirm_comp_action"),
    ("confirm_delete_slip", "pos_delete_slip"), ("confirm_delete_selected", "confirm_delete"),
    ("drafts_delete_confirm", "confirm_delete"), ("confirm_pay_cash", "pay_record_button"),
    ("confirm_pay_card", "pay_record_button"), ("confirm_void_bill", "confirm_void_bill_action"),
    ("closing_close_confirm", "closing_close_action"), ("confirm_delete_category", "confirm_delete"),
    ("confirm_price_change", "confirm_price_change_action"), ("confirm_detach_group", "confirm_detach_action"),
    ("confirm_delete_option_group", "confirm_delete"), ("confirm_delete_value", "confirm_delete"),
    ("confirm_table_deactivate", "confirm_deactivate"), ("confirm_table_regenerate", "confirm_regenerate"),
    ("confirm_delete_notice", "confirm_delete"), ("confirm_delete_page", "confirm_delete"),
    ("confirm_staff_deactivate", "confirm_deactivate"),
]
bad = []
for key in [k for pair in sheets for k in pair] + ["confirm_go_back"]:
    en, ja = pairs.get(key, ("", ""))
    if not ja or ja == en:
        bad.append(key)
print(len(sheets), " ".join(sorted(set(bad))))
PY
read N63 BAD63 < /tmp/t1_i18n_uw63.txt
[ "$N63" = "21" ] && [ -z "$BAD63" ] \
  && ok "UW1-63 all 21 confirmations (and Go back) have a Japanese title and action that differ from the English" \
  || ng "UW1-63 confirm sheet JA ($N63 sheets; missing or same as EN: $BAD63)"

echo "== UW1-06 / UW1-17: the guest Wave 1 texts have Japanese of their own (UX-G1, G4..G7) =="
python3 - "$ROOT/app/src/customer_text.rs" > /tmp/t1_i18n_uw06.txt <<'PY'
import re, sys
src = open(sys.argv[1], encoding="utf-8").read()
body = src[src.index("pub fn texts(en: bool)"):]
en_part, ja_part = body.split("} else {", 1)
def fields(part):
    return dict(re.findall(r'\b([a-z0-9_]+): "((?:[^"\\]|\\.)*)",', part))
en, ja = fields(en_part), fields(ja_part)
keys = ["frozen_title_guest", "frozen_title_staff", "frozen_title_closed", "frozen_guidance",
        "frozen_closed_guidance", "view_bill", "handoff_lead", "handoff_amount_label", "register_note",
        "ready_guidance", "cart_updated", "review_title_one", "review_title_many", "review_note",
        "review_back", "review_send"]
bad = [k for k in keys if not ja.get(k) or ja.get(k) == en.get(k)
       or not re.search(r"[぀-ヿ一-鿿]", ja.get(k, ""))]
print(len(keys), " ".join(bad))
PY
read N06 BAD06 < /tmp/t1_i18n_uw06.txt
[ "$N06" = "16" ] && [ -z "$BAD06" ] \
  && ok "UW1-06 / UW1-17 every guest Wave 1 text (frozen banner, hand-off, ready, review sheet, cart toast) has its own Japanese" \
  || ng "UW1-06 guest JA texts (missing or same as EN: $BAD06)"

echo "== TA-I18N: every table-access string has Japanese of its own (KR-1) =="
python3 - "$ROOT/app/src/staff_text.rs" "$ROOT/app/src/customer_text.rs" > /tmp/t1_i18n_kr1.txt <<'PY'
import re, sys
staff = open(sys.argv[1], encoding="utf-8").read()
pairs = dict((m.group(1), (m.group(2), m.group(3))) for m in re.finditer(
    r'\b([a-z0-9_]+): p\(\s*"((?:[^"\\]|\\.)*)",\s*"((?:[^"\\]|\\.)*)",?\s*\)', staff))
staff_keys = ["tile_phones", "tile_phones_one", "tile_new_phone", "tile_blocked", "who_phone",
    "who_staff_entry", "phones_heading", "phones_help", "phones_joined", "phones_state_removed",
    "phones_state_reset", "phones_remove", "phones_reset", "confirm_phone_remove",
    "confirm_phone_remove_detail", "confirm_phones_reset", "confirm_phones_reset_detail",
    "msg_phone_removed", "msg_phones_reset", "board_blocked_heading", "blocked_count", "blocked_kind_join",
    "blocked_kind_add", "blocked_kind_order", "blocked_kind_action", "audit_s_phone_remove",
    "audit_s_phones_reset"]
guest = open(sys.argv[2], encoding="utf-8").read()
body = guest[guest.index("pub fn texts(en: bool)"):]
en_part, ja_part = body.split("} else {", 1)
fields = lambda part: dict(re.findall(r'\b([a-z0-9_]+): "((?:[^"\\]|\\.)*)",', part))
gen, gja = fields(en_part), fields(ja_part)
guest_keys = ["visit_ended_title", "visit_ended_guidance", "round_phone", "round_staff_entry"]
jp = re.compile(r"[぀-ヿ一-鿿]")
bad = [k for k in staff_keys if k not in pairs or pairs[k][0] == pairs[k][1] or not jp.search(pairs[k][1])]
bad += [k for k in guest_keys if not gja.get(k) or gja.get(k) == gen.get(k) or not jp.search(gja.get(k, ""))]
print(len(staff_keys) + len(guest_keys), " ".join(bad))
PY
read NKR BADKR < /tmp/t1_i18n_kr1.txt
[ "$NKR" = "31" ] && [ -z "$BADKR" ] \
  && ok "TA-I18N all 31 table-access strings (27 staff, 4 guest) have their own Japanese" \
  || ng "TA-I18N table-access JA ($NKR keys; missing or same as EN: $BADKR)"

lang_post $J en /admin >/dev/null

# Restore the bootstrap account's pre-suite preference.
if [ -z "$ORIG_LANG" ]; then
  db "UPDATE staff SET lang = NULL WHERE email = '$ADMIN_EMAIL'" >/dev/null
else
  db "UPDATE staff SET lang = '$ORIG_LANG' WHERE email = '$ADMIN_EMAIL'" >/dev/null
fi

result
