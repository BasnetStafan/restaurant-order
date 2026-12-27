#!/bin/bash
# Homepage search tags (workbook:
# docs/workbooks/WORKBOOK_HOMEPAGE_SEO.md). Read-only: no admin
# writes. Runs once on the dev settings, then once on a copy with a
# public address and an ownership token (the app is restarted twice).
SUITE_NAME=homepage_seo
. "$(dirname "$0")/lib.sh"
W=$(mktemp -d /tmp/t1_seo.XXXXXX)
run() { # public_base_url token
  python3 -I "$ROOT/scripts/homepage_seo_checks.py" "$BASE" "$1" "$2" > "$W/out" 2> "$W/err"
  while IFS= read -r LINE; do
    case "$LINE" in "PASS "*) ok "${LINE#PASS }" ;; "FAIL "*) ng "${LINE#FAIL }" ;; esac
  done < "$W/out"
  if [ -s "$W/err" ]; then ng "checks stopped: $(tail -1 "$W/err")"; fi
}
echo "== dev settings"
run "$(sed -n 's/^public_base_url *= *"\(.*\)".*/\1/p' "$ROOT/config.toml")" ""

echo "== public address and ownership token"
sed 's|^public_base_url *=.*|public_base_url = "https://shop.example"\ngoogle_site_verification = "tok_en-123"|' \
  "$ROOT/config.toml" > "$W/config.toml"
if restart_app CONFIG_PATH="$W/config.toml"; then run "https://shop.example" "tok_en-123"; else ng "restart on the test settings"; fi
restart_app || ng "restart on the dev settings"

J=$W/jar
curl -s -c $J "$BASE/?lang=en" -o $W/p.html
CODE=$(curl -s -b $J -c $J -o /dev/null -w '%{http_code} %{redirect_url}' -X POST "$BASE/lang" -H "Referer: $BASE/" \
  --data-urlencode "lang=ja" --data-urlencode "next=/" --data-urlencode "$CTF=$(csrf $W/p.html)")
curl -s -b $J "$BASE/" -H 'Accept-Language: en' | grep -q '<html lang="ja"' && [ "$CODE" = "303 $BASE/" ] \
  && ok "SEO-03 the toggle leaves /?lang=en for the Japanese homepage" || ng "SEO-03 toggle ($CODE)"
rm -r "$W"
result
[ "$FAIL" = "0" ]
