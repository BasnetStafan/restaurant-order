#!/bin/bash
# Staff accounts & login verification (workbook:
# docs/WORKBOOK_STAFF.md, checks S-01..S-19).
#
# Throttle discipline: this is the ONLY suite that fails
# logins on purpose, and its deliberate failures are budgeted
# (at most ~8 against the 20-per-hour IP bucket: 1 ghost
# failure, 1 old-password failure, 5 throttle failures, 1
# deactivated-account attempt). Run it LAST in a pass, and
# restart the app before re-running it — the throttle is
# in-memory, and the restart clears the pair lock this suite
# deliberately creates. Fixture accounts use dated RUN names
# and are left deactivated at the end, never deleted.
BASE=http://127.0.0.1:3200
. "$(dirname "$0")/lib.sh"

RUN=$(date +%Y%m%d-%H%M%S)
JA=/tmp/t1_staff_admin.txt; JB=/tmp/t1_staff_b.txt; JC=/tmp/t1_staff_c.txt
JG=/tmp/t1_staff_guest.txt; JT=/tmp/t1_staff_try.txt
FIXPW=$(printf "T1suite%s" "Pass-2026x")
FIXPW2=$(printf "T1suite%s" "Pass-2027x")
EMAIL_B="t1-staff-b-$RUN@example.com"
EMAIL_C="t1-staff-c-$RUN@example.com"
GHOST="t1-ghost-$RUN@example.com"
ADMIN_ID=$(db1 "SELECT id FROM staff WHERE email = '$ADMIN_EMAIL' ORDER BY id DESC LIMIT 1")

code() { curl -s -o /dev/null -w '%{http_code}' "$@"; }
can_reach() { # jar -> 0 when a login-only page answers 200
  # W2: the probe is the own-password page — the orders board
  # and (phase 6, SEC-4) the audit log are permission-gated,
  # and a no-permission fixture must still read as signed in
  # here. Guests get a redirect, never a 200, so refusal
  # checks keep their meaning.
  [ "$(code -b "$1" $BASE/admin/account/password)" = "200" ]
}
# One login attempt through the real form. Args: jar email pw
login_try() {
  curl -s -c "$1" $BASE/admin -o /tmp/t1_s_try.html
  local C=$(csrf /tmp/t1_s_try.html)
  curl -s -b "$1" -c "$1" -o /tmp/t1_s_try_resp.html -X POST $BASE/admin \
    --data-urlencode "email=$2" --data-urlencode "$PWF=$3" --data-urlencode "$CTF=$C"
}
# One staff create through the real form. Args: jar name email pw
staff_create() {
  curl -s -b "$1" $BASE/admin/staff/new -o /tmp/t1_s_form.html
  local C=$(csrf /tmp/t1_s_form.html)
  curl -s -b "$1" -c "$1" -o /tmp/t1_s_resp.html -w '%{http_code}' -X POST $BASE/admin/staff --data-urlencode "home_branch_id=$SUITE_BID" \
    --data-urlencode "display_name=$2" --data-urlencode "email=$3" \
    --data-urlencode "$PWF=$4" --data-urlencode "$CTF=$C"
}
# One staff edit through the real form. Args: jar id name email pw active(1|0)
staff_edit() {
  curl -s -b "$1" $BASE/admin/staff/$2/edit -o /tmp/t1_s_form.html
  local C=$(csrf /tmp/t1_s_form.html)
  local T=$(grep -o 'name="form_ticket" value="[^"]*"' /tmp/t1_s_form.html | head -1 | sed 's/.*value="//;s/"$//')
  local ARGS=(--data-urlencode "display_name=$3" --data-urlencode "email=$4" --data-urlencode "$PWF=$5")
  [ "$6" = "1" ] && ARGS+=(--data-urlencode "is_active=1")
  local J=$1 ID=$2; shift 6
  fixture_home "$ID" "$@"
  curl -s -b "$J" -c "$J" -o /tmp/t1_s_resp.html -w '%{http_code}' -X POST $BASE/admin/staff/$ID \
    "${ARGS[@]}" "${FIXHOME[@]}" "$@" --data-urlencode "form_ticket=$T" --data-urlencode "$CTF=$C"
}

echo "== S-01/S-02: login form, CSRF"
rm -f $JG
CODE=$(curl -s -c $JG -o /tmp/t1_s_login.html -w '%{http_code}' $BASE/admin)
if [ "$CODE" = "200" ] && grep -q 'name="csrf_token"' /tmp/t1_s_login.html; then
  ok "S-01 login form served with CSRF token"
else ng "S-01 login form served with CSRF token (got $CODE)"; fi
CODE=$(code -b $JG -X POST $BASE/admin --data-urlencode "email=$GHOST" --data-urlencode "$PWF=whatever-1234")
[ "$CODE" = "403" ] && ok "S-02 login POST without CSRF refused (403)" || ng "S-02 login POST without CSRF refused (got $CODE)"

echo "== S-03..S-05: failure shape, admin login, guest exclusion"
login_try $JT "$GHOST" "WrongPass-9999"
can_reach $JT && ng "S-03 wrong password refused" || ok "S-03 wrong password refused (no access)"
admin_login $JA
can_reach $JA && ok "S-04 bootstrap admin logs in, audit answers 200" || ng "S-04 bootstrap admin logs in"
[ "$(code -b $JG $BASE/admin/staff)" != "200" ] && ok "S-05 guest cannot open the staff list" || ng "S-05 guest cannot open the staff list"

echo "== S-06..S-09: registration"
OUT=$(staff_create $JA "T1 Staff B" "$EMAIL_B" "$FIXPW")
BID=$(db1 "SELECT id FROM staff WHERE email = '$EMAIL_B' ORDER BY id DESC LIMIT 1")
if [ -n "$BID" ] && [ "$(db1 "SELECT is_active FROM staff WHERE id = $BID")" = "t" ]; then
  ok "S-06 fixture staff registered and active"
else ng "S-06 fixture staff registered and active"; fi
[ "$(db1 "SELECT count(*) FROM staff_audit_logs WHERE action = 'staff.create' AND target_id = $BID AND staff_id = $ADMIN_ID")" = "1" ] \
  && ok "S-06 staff.create audited with the acting staff member" || ng "S-06 staff.create audited"
staff_login $JB "$EMAIL_B" "$FIXPW"
can_reach $JB && ok "S-07 new account can log in" || ng "S-07 new account can log in"
staff_create $JA "T1 Staff B Clone" "$EMAIL_B" "$FIXPW" >/dev/null
[ "$(db1 "SELECT count(*) FROM staff WHERE email = '$EMAIL_B'")" = "1" ] \
  && ok "S-08 duplicate email refused (one row)" || ng "S-08 duplicate email refused"
staff_create $JA "T1 Staff Short" "t1-short-$RUN@example.com" "short" >/dev/null
[ "$(db1 "SELECT count(*) FROM staff WHERE email = 't1-short-$RUN@example.com'")" = "0" ] \
  && ok "S-09 short password refused (no account)" || ng "S-09 short password refused"

echo "== S-10..S-12: edit, password reset, blank keeps"
staff_edit $JA "$BID" "T1 Staff B Renamed" "$EMAIL_B" "" 1 >/dev/null
[ "$(db1 "SELECT display_name FROM staff WHERE id = $BID")" = "T1 Staff B Renamed" ] \
  && ok "S-10 display name edit stored" || ng "S-10 display name edit stored"
[ "$(db1 "SELECT count(*) FROM staff_audit_logs WHERE action = 'staff.update' AND target_id = $BID AND staff_id = $ADMIN_ID")" -ge "1" ] \
  && ok "S-10 staff.update audited" || ng "S-10 staff.update audited"
staff_edit $JA "$BID" "T1 Staff B Renamed" "$EMAIL_B" "$FIXPW2" 1 >/dev/null
[ "$(db1 "SELECT count(*) FROM staff_audit_logs WHERE action = 'staff.password_reset' AND target_id = $BID")" -ge "1" ] \
  && ok "S-11 password reset audited" || ng "S-11 password reset audited"
# GL-06 (phase 6, SEC-5): the reset ended B's live session.
if ! can_reach $JB && db1 "SELECT detail FROM staff_audit_logs WHERE action = 'staff.password_reset' AND target_id = $BID ORDER BY id DESC LIMIT 1" | grep -q '1 session(s) ended'; then
  ok "GL-06 an administrator's reset ends the account's sessions (audited with the count)"
else ng "GL-06 reset ends sessions"; fi
login_try $JT "$EMAIL_B" "$FIXPW"
can_reach $JT && ng "S-11 old password no longer logs in" || ok "S-11 old password no longer logs in"
staff_login $JB "$EMAIL_B" "$FIXPW2"
can_reach $JB && ok "S-11 new password logs in" || ng "S-11 new password logs in"
staff_edit $JA "$BID" "T1 Staff B Final" "$EMAIL_B" "" 1 >/dev/null
staff_login $JB "$EMAIL_B" "$FIXPW2"
can_reach $JB && ok "S-12 blank password on edit keeps the current one" || ng "S-12 blank password keeps current"

echo "== S-12b: an edit that carries no home branch keeps the account's home"
# The account is homed in the suite branch (staff_create). The post
# below is a full edit with the home_branch_id field left out (no
# fixture_home): the account must stay where it is, never move to the
# default branch (branch 1).
HOME_B0=$(db1 "SELECT home_branch_id FROM staff WHERE id = $BID")
curl -s -b $JA $BASE/admin/staff/$BID/edit -o /tmp/t1_s_form.html
C=$(csrf /tmp/t1_s_form.html)
T=$(grep -o 'name="form_ticket" value="[^"]*"' /tmp/t1_s_form.html | head -1 | sed 's/.*value="//;s/"$//')
CODE=$(curl -s -b $JA -c $JA -o /tmp/t1_s_resp.html -w '%{http_code}' -X POST $BASE/admin/staff/$BID \
  --data-urlencode "display_name=T1 Staff B NoHome" --data-urlencode "email=$EMAIL_B" --data-urlencode "$PWF=" \
  --data-urlencode "is_active=1" --data-urlencode "form_ticket=$T" --data-urlencode "$CTF=$C")
HOME_B1=$(db1 "SELECT home_branch_id FROM staff WHERE id = $BID")
NAME_B1=$(db1 "SELECT display_name FROM staff WHERE id = $BID")
if [ "$HOME_B0" = "$SUITE_BID" ] && [ "$HOME_B1" = "$SUITE_BID" ] && [ "$NAME_B1" = "T1 Staff B NoHome" ] && [ "$HOME_B1" != "1" ]; then
  ok "S-12b an edit without home_branch_id saves the rest and keeps the home (suite branch $SUITE_BID, not branch 1)"
else ng "S-12b edit without home (code $CODE, home before $HOME_B0, after $HOME_B1, name '$NAME_B1')"; fi

echo "== GL-05 (phase 6, SEC-5): an own password change ends the other sessions"
JB2=/tmp/t1_st_b2.txt
staff_login $JB2 "$EMAIL_B" "$FIXPW2"
own_pw() { # jar current new
  curl -s -b "$1" $BASE/admin/account/password -o /tmp/t1_st_pwpage.html
  local C=$(csrf /tmp/t1_st_pwpage.html)
  curl -s -b "$1" -c "$1" -o /dev/null -X POST $BASE/admin/account/password \
    --data-urlencode "current_$PWF=$2" --data-urlencode "$PWF=$3" \
    --data-urlencode "${PWF}_confirm=$3" --data-urlencode "$CTF=$C"
}
GLPW="$FIXPW2-gl05"
can_reach $JB2 || ng "GL-05 setup: second session not signed in"
own_pw $JB "$FIXPW2" "$GLPW"
if can_reach $JB && ! can_reach $JB2 \
   && db1 "SELECT detail FROM staff_audit_logs WHERE action = 'staff.password_change' AND staff_id = $BID ORDER BY id DESC LIMIT 1" | grep -qE '[1-9][0-9]* other session\(s\) ended'; then
  ok "GL-05 the changing session stays signed in; the other session is signed out; audited"
else ng "GL-05 own change ends other sessions"; fi
own_pw $JB "$GLPW" "$FIXPW2"

echo "== S-13..S-15: deactivation, live-session effect, reactivation"
staff_edit $JA "$BID" "T1 Staff B Final" "$EMAIL_B" "" 0 >/dev/null
[ "$(db1 "SELECT is_active FROM staff WHERE id = $BID")" = "f" ] \
  && ok "S-13 account deactivated" || ng "S-13 account deactivated"
can_reach $JB && ng "S-14 live session loses access on deactivation" || ok "S-14 live session loses access on deactivation"
login_try $JT "$EMAIL_B" "$FIXPW2"
can_reach $JT && ng "S-13 deactivated account refused at login" || ok "S-13 deactivated account refused at login"
staff_edit $JA "$BID" "T1 Staff B Final" "$EMAIL_B" "" 1 >/dev/null
staff_login $JB "$EMAIL_B" "$FIXPW2"
can_reach $JB && ok "S-15 reactivated account can log in again" || ng "S-15 reactivated account can log in again"
[ "$(db1 "SELECT count(*) FROM staff_audit_logs WHERE action = 'staff.activate' AND target_id = $BID")" -ge "1" ] \
  && ok "S-15 staff.activate audited" || ng "S-15 staff.activate audited"

echo "== SA-PD-11: the account form sets the account's language (PD-33)"
grep -q '<select name="lang">' /tmp/t1_s_form.html; HASSEL=$?
staff_edit $JA "$BID" "T1 Staff B Final" "$EMAIL_B" "" 1 --data-urlencode "lang=ja" >/dev/null
LANG_B=$(db1 "SELECT lang FROM staff WHERE id = $BID")
staff_login $JB "$EMAIL_B" "$FIXPW2"
curl -s -b $JB $BASE/admin -o /tmp/t1_s_pd11.html
if [ "$HASSEL" = "0" ] && [ "$LANG_B" = "ja" ] && grep -q '<html lang="ja"' /tmp/t1_s_pd11.html \
   && [ "$(db1 "SELECT count(*) FROM staff_audit_logs WHERE action = 'staff.update' AND target_id = $BID AND detail LIKE '%language updated%'")" -ge 1 ]; then
  ok "SA-PD-11 setting 日本語 on another account's form makes its next sign-in Japanese (audited)"
else ng "SA-PD-11 account language (select $HASSEL, stored '$LANG_B')"; fi
staff_edit $JA "$BID" "T1 Staff B Final" "$EMAIL_B" "" 1 --data-urlencode "lang=en" >/dev/null

echo "== S-16/S-17: self-deactivation guard, bootstrap discipline"
ADMIN_NAME=$(db1 "SELECT display_name FROM staff WHERE id = $ADMIN_ID")
staff_edit $JA "$ADMIN_ID" "$ADMIN_NAME" "$ADMIN_EMAIL" "" 0 >/dev/null
[ "$(db1 "SELECT is_active FROM staff WHERE id = $ADMIN_ID")" = "t" ] \
  && ok "S-16 self-deactivation refused (admin still active)" || ng "S-16 self-deactivation refused"
can_reach $JA && ok "S-16 admin session still usable" || ng "S-16 admin session still usable"
[ "$(db1 "SELECT count(*) FROM staff WHERE email = '$ADMIN_EMAIL'")" = "1" ] \
  && ok "S-17 bootstrap email exists exactly once" || ng "S-17 bootstrap email exists exactly once"

echo "== S-20/S-21: the settings gate on account management (RP-02)"
[ "$(code -b $JA $BASE/admin/staff)" = "200" ] && ok "S-21 the settings holder reaches the account list" || ng "S-21 settings holder reaches the account list"
if [ "$(code -b $JB $BASE/admin/staff)" = "403" ] && [ "$(code -b $JB $BASE/admin/staff/new)" = "403" ] && [ "$(code -b $JB $BASE/admin/staff/$BID/edit)" = "403" ]; then
  ok "S-20 account screens refuse a login without settings (403)"
else ng "S-20 account screens refuse a login without settings"; fi
curl -s -b $JB $BASE/admin/account/password -o /tmp/t1_s_board.html
C=$(csrf /tmp/t1_s_board.html)
CODE=$(curl -s -b $JB -o /dev/null -w '%{http_code}' -X POST $BASE/admin/staff --data-urlencode "home_branch_id=$SUITE_BID" \
  --data-urlencode "display_name=T1 Staff Rogue" --data-urlencode "email=t1-rogue-$RUN@example.com" \
  --data-urlencode "$PWF=$FIXPW" --data-urlencode "$CTF=$C")
if [ -n "$C" ] && [ "$CODE" = "403" ] && [ "$(db1 "SELECT count(*) FROM staff WHERE email = 't1-rogue-$RUN@example.com'")" = "0" ]; then
  ok "S-20 a create POST without settings is refused and creates nothing"
else ng "S-20 create POST without settings (got $CODE, csrf: ${C:+yes})"; fi
CODE=$(curl -s -b $JB -o /dev/null -w '%{http_code}' -X POST $BASE/admin/staff/$BID --data-urlencode "home_branch_id=$SUITE_BID" \
  --data-urlencode "display_name=T1 Rogue Rename" --data-urlencode "email=$EMAIL_B" \
  --data-urlencode "$PWF=" --data-urlencode "form_ticket=none" --data-urlencode "$CTF=$C")
if [ "$CODE" = "403" ] && [ "$(db1 "SELECT display_name FROM staff WHERE id = $BID")" != "T1 Rogue Rename" ]; then
  ok "S-20 an edit POST without settings is refused and changes nothing"
else ng "S-20 edit POST without settings (got $CODE)"; fi

echo "== S-28..S-31: the role picker (W2)"
curl -s -b $JA $BASE/admin/staff/new -o /tmp/t1_s_form.html
if grep -q 'name="role"' /tmp/t1_s_form.html && grep -q 'Super Administrator' /tmp/t1_s_form.html \
   && grep -q 'Custom (individual permissions)' /tmp/t1_s_form.html; then
  ok "S-28 the account form offers the role picker"
else ng "S-28 the account form offers the role picker"; fi
EMAIL_D="t1-staff-d-$RUN@example.com"
C=$(csrf /tmp/t1_s_form.html)
curl -s -b $JA -c $JA -o /dev/null -X POST $BASE/admin/staff --data-urlencode "home_branch_id=$SUITE_BID" \
  --data-urlencode "display_name=T1 Staff D" --data-urlencode "email=$EMAIL_D" \
  --data-urlencode "$PWF=$FIXPW" --data-urlencode "role=cashier" --data-urlencode "$CTF=$C"
DID=$(db1 "SELECT id FROM staff WHERE email = '$EMAIL_D' ORDER BY id DESC LIMIT 1")
if [ "$(db1 "SELECT role FROM staff WHERE id = $DID")" = "cashier" ] \
   && [ "$(db1 "SELECT permissions::text FROM staff WHERE id = $DID")" = "{order_update,billing}" ]; then
  ok "S-29 choosing a role at register stores the role and its bundle"
else ng "S-29 choosing a role at register stores the role and its bundle"; fi
# An edit posting the ticked boxes (no role field, the
# legacy shape) stores exactly them — including a W2
# key, which the edit form must carry or lose (CR-20).
curl -s -b $JA $BASE/admin/staff/$DID/edit -o /tmp/t1_s_form.html
C=$(csrf /tmp/t1_s_form.html)
T=$(grep -o 'name="form_ticket" value="[^"]*"' /tmp/t1_s_form.html | head -1 | sed 's/.*value="//;s/"$//')
curl -s -b $JA -c $JA -o /dev/null -X POST $BASE/admin/staff/$DID --data-urlencode "home_branch_id=$SUITE_BID" \
  --data-urlencode "display_name=T1 Staff D" --data-urlencode "email=$EMAIL_D" \
  --data-urlencode "$PWF=" --data-urlencode "is_active=1" \
  --data-urlencode "perm_order_update=1" --data-urlencode "perm_billing=1" --data-urlencode "perm_reports=1" \
  --data-urlencode "form_ticket=$T" --data-urlencode "$CTF=$C"
if [ "$(db1 "SELECT permissions::text FROM staff WHERE id = $DID")" = "{order_update,billing,reports}" ]; then
  ok "S-30 an edit stores the ticked set, new keys included (CR-20)"
else ng "S-30 an edit stores the ticked set, new keys included (CR-20)"; fi
# Choosing a role at edit replaces the set with the
# bundle and records the role.
curl -s -b $JA $BASE/admin/staff/$DID/edit -o /tmp/t1_s_form.html
C=$(csrf /tmp/t1_s_form.html)
T=$(grep -o 'name="form_ticket" value="[^"]*"' /tmp/t1_s_form.html | head -1 | sed 's/.*value="//;s/"$//')
curl -s -b $JA -c $JA -o /dev/null -X POST $BASE/admin/staff/$DID --data-urlencode "home_branch_id=$SUITE_BID" \
  --data-urlencode "display_name=T1 Staff D" --data-urlencode "email=$EMAIL_D" \
  --data-urlencode "$PWF=" --data-urlencode "is_active=1" --data-urlencode "role=kitchen" \
  --data-urlencode "form_ticket=$T" --data-urlencode "$CTF=$C"
if [ "$(db1 "SELECT role FROM staff WHERE id = $DID")" = "kitchen" ] \
   && [ "$(db1 "SELECT permissions::text FROM staff WHERE id = $DID")" = "{kitchen}" ]; then
  ok "S-31 choosing a role at edit applies its bundle"
else ng "S-31 choosing a role at edit applies its bundle"; fi
staff_edit $JA "$DID" "T1 Staff D" "$EMAIL_D" "" 0 >/dev/null

echo "== S-18/S-19: throttle shape (LAST: burns the failure budget)"
staff_create $JA "T1 Staff C" "$EMAIL_C" "$FIXPW" >/dev/null
CID=$(db1 "SELECT id FROM staff WHERE email = '$EMAIL_C' ORDER BY id DESC LIMIT 1")
for i in 1 2 3 4 5; do login_try $JT "$EMAIL_C" "WrongPass-$i-xxxx"; done
login_try $JC "$EMAIL_C" "$FIXPW"
can_reach $JC && ng "S-18 correct password refused while pair locked" || ok "S-18 correct password refused while pair locked"
staff_login $JT "$ADMIN_EMAIL" "$ADMIN_PW"
can_reach $JT && ok "S-19 another account still logs in (pair isolation)" || ng "S-19 another account still logs in"
# Leave fixture C deactivated so later passes start tidy.
staff_edit $JA "$CID" "T1 Staff C" "$EMAIL_C" "" 0 >/dev/null
staff_edit $JA "$BID" "T1 Staff B Final" "$EMAIL_B" "" 0 >/dev/null

echo "== SA-14-01: the staff list pages, keeping its filters (DV-14)"
# 45 inactive, tagged accounts (they can never sign in): with
# the search and "show inactive" both on, 45 rows at 20 per
# page make 3 pages.
PG="pg$(echo $RUN | tr -cd '0-9')"
db "INSERT INTO staff (email, password_hash, display_name, is_active)
    SELECT '$PG-' || g || '@example.com', 'x', 'PG Fixture ' || g, false FROM generate_series(1, 45) g" >/dev/null
curl -s -b $JA "$BASE/admin/staff?q=$PG&all=1&page=3" | tr -d '\n' > /tmp/t1_staff_pg3.html
curl -s -b $JA "$BASE/admin/staff?q=$PG&all=1" | tr -d '\n' > /tmp/t1_staff_pg1.html
R3=$(grep -o "$PG-[0-9]*@example.com" /tmp/t1_staff_pg3.html | sort -u | wc -l)
R1=$(grep -o "$PG-[0-9]*@example.com" /tmp/t1_staff_pg1.html | sort -u | wc -l)
if [ "$R1" = "20" ] && [ "$R3" = "5" ] && grep -q "Page 3 of 3" /tmp/t1_staff_pg3.html \
   && grep -Eq "href=\"/admin/staff\?q=$PG&(amp|#38);all=1&(amp|#38);page=2\"" /tmp/t1_staff_pg3.html \
   && grep -Eq "href=\"/admin/staff\?q=$PG&(amp|#38);all=1&(amp|#38);page=2\"" /tmp/t1_staff_pg1.html; then
  ok "SA-14-01 45 matching accounts: page 1 shows 20, page 3 shows 5 (Page 3 of 3); the pager links keep the search and the inactive toggle"
else ng "SA-14-01 staff pages (page 1 rows $R1, page 3 rows $R3)"; fi
db "DELETE FROM staff WHERE email LIKE '$PG-%@example.com' AND password_hash = 'x'" >/dev/null

result
[ "$FAIL" = "0" ]
