#!/bin/bash
# Printer setup page (workbook: docs/WORKBOOK_PRINTER_SETTINGS.md,
# checks PS-01..PS-10). The suite owns the app lifecycle: it
# restarts the app against a CloudPRNT test config, then the
# default config, and restores the default configuration and
# the settings row exactly as it found it on exit (the row may
# hold the shop's live printer setup and credential).
BASE=http://127.0.0.1:3200
. "$(dirname "$0")/lib.sh"

RUN=$(date +%Y%m%d-%H%M%S)
JA=/tmp/t1_ps_admin.txt
JN=/tmp/t1_ps_noperm.txt
JC=/tmp/t1_ps_customer.txt
CPUSER="ps-printer-$RUN"
CPPW="ps-test-credential-$RUN"
MAC_A="00:11:62:0D:82:98"
MAC_B="AA:BB:CC:DD:EE:FF"
MAC_B_CANON="aa:bb:cc:dd:ee:ff"
CFG=/tmp/t1_ps_config.toml
CAPA=/tmp/t1_ps_capA_$RUN
CAPB=/tmp/t1_ps_capB_$RUN
mkdir -p "$CAPA" "$CAPB"

# The admin's permission set at suite entry, restored at
# exit (RP-02): the PS-03 grant rewrites the set wholesale,
# and a hardcoded empty restore would strand the admin —
# account management is gated behind settings now, so an
# emptied admin can never be re-granted from the UI.
ADMIN_PERMS_SAVED='{}'
# The role too (DV-4): the PS-03 grant saves the account as
# Custom. '-' means "not read yet": the role is left alone.
ADMIN_ROLE_SAVED='-'
ADMIN_HOME_SAVED=''
# The branch-1 settings row at suite entry, as JSON (print
# cluster E): the suite rewrites the row, and the row is where
# the shop's live printer setup and CloudPRNT credential live,
# so exit puts back exactly what entry found instead of an
# all-NULL row (updated_at alone is re-stamped, by the table's
# trigger). Empty means "not read yet": nothing restored.
SETTINGS_SAVED=''
SETTINGS_COLS=$(db1 "SELECT string_agg(column_name, ', ' ORDER BY ordinal_position) FROM information_schema.columns WHERE table_name = 'printer_settings' AND column_name <> 'id'")
restore_settings_row() {
  [ -n "$SETTINGS_SAVED" ] || return 0
  db "UPDATE printer_settings SET ($SETTINGS_COLS) = (SELECT $SETTINGS_COLS FROM json_populate_record(NULL::printer_settings, \$ps\$${SETTINGS_SAVED}\$ps\$::json)) WHERE branch_id = $SUITE_BID" >/dev/null 2>&1
}
# Stops whatever listens on one port, by port only (the
# scratch instance's 3201; never a sibling app's port).
stop_port() {
  local pid i
  pid=$(ss -ltnp "sport = :$1" 2>/dev/null | grep -o 'pid=[0-9]*' | head -1 | cut -d= -f2)
  [ -n "$pid" ] && kill "$pid" 2>/dev/null
  for i in $(seq 1 20); do
    curl -s -o /dev/null "http://127.0.0.1:$1/healthz" 2>/dev/null || return 0
    sleep 1
  done
}
restore_admin() {
  db "UPDATE staff SET permissions = '$ADMIN_PERMS_SAVED', role = CASE WHEN '$ADMIN_ROLE_SAVED' = '-' THEN role ELSE NULLIF('$ADMIN_ROLE_SAVED', '') END, home_branch_id = coalesce(NULLIF('$ADMIN_HOME_SAVED', '')::bigint, home_branch_id) WHERE email = '$ADMIN_EMAIL'" >/dev/null 2>&1
}
cleanup() {
  restore_admin
  restore_settings_row
  stop_port 3201
  restart_app >/dev/null 2>&1
}
trap cleanup EXIT

spost() { # jar url referrer-page [data args...]
  local jar=$1 url=$2 ref=$3; shift 3
  curl -s -b "$jar" "$BASE$ref" -o /tmp/t1_ps_spage.html
  local C=$(csrf /tmp/t1_ps_spage.html)
  curl -s -b "$jar" -c "$jar" -o /tmp/t1_ps_sresp.html -w '%{http_code}' -X POST "$BASE$url" "$@" --data-urlencode "$CTF=$C"
}
cpost() { # jar url referrer-page [data args...]
  local jar=$1 url=$2 ref=$3; shift 3
  curl -s -b "$jar" "$BASE$ref" -o /tmp/t1_ps_cpage.html
  local C=$(csrf /tmp/t1_ps_cpage.html)
  curl -s -b "$jar" -c "$jar" -o /tmp/t1_ps_cresp.html -w '%{http_code}' -X POST "$BASE$url" "$@" --data-urlencode "$CTF=$C" $(order_confirm "$url" /tmp/t1_ps_cpage.html)
}
# Saves the printers form with the given field overrides.
# Args: key=value ... (defaults: the config-file values)
save_printers() {
  local KCH=tcp KHOST=127.0.0.1 KPORT=9100 KMAC= KFORMAT=escpos
  local CCH=tcp CHOST=127.0.0.1 CPORT=9100 CMAC= CFORMAT=escpos
  local UNAME= CPW=
  local kv
  for kv in "$@"; do eval "$kv"; done
  curl -s -b $JA "$BASE/admin/printers" -o /tmp/t1_ps_form.html
  local T=$(grep -o 'name="form_ticket" value="[^"]*"' /tmp/t1_ps_form.html | head -1 | sed 's/.*value="//;s/"$//')
  spost $JA "/admin/printers" "/admin/printers" \
    --data-urlencode "form_ticket=$T" \
    --data-urlencode "kitchen_channel=$KCH" --data-urlencode "kitchen_host=$KHOST" \
    --data-urlencode "kitchen_port=$KPORT" --data-urlencode "kitchen_mac=$KMAC" \
    --data-urlencode "kitchen_format=$KFORMAT" \
    --data-urlencode "counter_channel=$CCH" --data-urlencode "counter_host=$CHOST" \
    --data-urlencode "counter_port=$CPORT" --data-urlencode "counter_mac=$CMAC" \
    --data-urlencode "counter_format=$CFORMAT" \
    --data-urlencode "cloudprnt_username=$UNAME" --data-urlencode "cloudprnt_credential=$CPW" >/dev/null
}
row_text() { db1 "SELECT COALESCE(kitchen_channel,'')||'|'||COALESCE(kitchen_host,'')||'|'||COALESCE(kitchen_port::text,'')||'|'||COALESCE(kitchen_mac,'')||'|'||COALESCE(kitchen_format,'')||'|'||COALESCE(counter_channel,'')||'|'||COALESCE(counter_host,'')||'|'||COALESCE(counter_port::text,'')||'|'||COALESCE(counter_mac,'')||'|'||COALESCE(counter_format,'')||'|'||COALESCE(cloudprnt_username,'')||'|'||COALESCE(cloudprnt_credential,'') FROM printer_settings WHERE branch_id = $SUITE_BID"; }
# One CloudPRNT poll; prints "status jobReady".
cp_poll() { # mac user pass [port]
  python3 - "$1" "$2" "$3" "${4:-3200}" <<'PYEOF'
import sys, json, urllib.request, base64
mac, user, pw, port = sys.argv[1], sys.argv[2], sys.argv[3], sys.argv[4]
req = urllib.request.Request(f"http://127.0.0.1:{port}/cloudprnt",
    data=json.dumps({"printerMAC": mac, "statusCode": "200%20OK"}).encode(),
    method="POST", headers={"Content-Type": "application/json"})
if user:
    req.add_header("Authorization", "Basic " + base64.b64encode(f"{user}:{pw}".encode()).decode())
try:
    with urllib.request.urlopen(req) as r:
        body = json.loads(r.read().decode() or "{}")
        print(r.status, body.get("jobReady"))
except urllib.error.HTTPError as e:
    print(e.code, "-")
PYEOF
}

echo "== setup: accounts"
admin_login $JA
# PS-02's premise is the unset (all-NULL) settings row; other
# suites leave page-saved values behind (the locking suite's
# printers case saves the form), so reset the row to the
# all-NULL state for the run; exit restores the entry row.
SETTINGS_SAVED=$(db1 "SELECT row_to_json(p)::text FROM printer_settings p WHERE branch_id = $SUITE_BID")
db "UPDATE printer_settings SET kitchen_channel=NULL, kitchen_host=NULL, kitchen_port=NULL, kitchen_mac=NULL, kitchen_format=NULL, counter_channel=NULL, counter_host=NULL, counter_port=NULL, counter_mac=NULL, counter_format=NULL, cloudprnt_username=NULL, cloudprnt_credential=NULL, kitchen_cloudprnt_username=NULL, kitchen_cloudprnt_credential=NULL, counter_cloudprnt_username=NULL, counter_cloudprnt_credential=NULL WHERE branch_id=$SUITE_BID" >/dev/null
AID=$(db1 "SELECT id FROM staff WHERE email = '$ADMIN_EMAIL'")
ADMIN_PERMS_SAVED=$(db1 "SELECT permissions::text FROM staff WHERE id = $AID")
[ -n "$ADMIN_PERMS_SAVED" ] || ADMIN_PERMS_SAVED='{}'
ADMIN_ROLE_SAVED=$(db1 "SELECT coalesce(role, '') FROM staff WHERE id = $AID")
# The stripped (Custom) account loses its branch reach (DV-4) and
# works only in its home, so it is homed in the suite branch while
# stripped; the home is restored with the role.
ADMIN_HOME_SAVED=$(db1 "SELECT home_branch_id FROM staff WHERE id = $AID")
# A staff account with no permissions at all.
curl -s -b $JA $BASE/admin/staff/new -o /tmp/t1_ps_page.html
C=$(csrf /tmp/t1_ps_page.html)
curl -s -b $JA -c $JA -o /dev/null -X POST $BASE/admin/staff --data-urlencode "home_branch_id=$SUITE_BID" \
  --data-urlencode "display_name=PS NoPerm $RUN" --data-urlencode "email=ps-noperm-$RUN@example.com" \
  --data-urlencode "$PWF=NoPermPass-$RUN" --data-urlencode "$CTF=$C"
staff_login $JN "ps-noperm-$RUN@example.com" "NoPermPass-$RUN"
ok "setup accounts ready"

echo "== PS-01: default deny"
CODE=$(curl -s -b $JN -o /dev/null -w '%{http_code}' $BASE/admin/printers)
CODE2=$(spost $JN "/admin/printers" "/admin/printers" --data-urlencode "kitchen_channel=tcp")
curl -s -b $JN $BASE/admin -o /tmp/t1_ps_dash.html
if [ "$CODE" = "403" ] && [ "$CODE2" = "403" ] && ! grep -q "admin/printers" /tmp/t1_ps_dash.html; then
  ok "PS-01 no-permission staff: GET and POST 403, no sidebar entry"
else ng "PS-01 default deny (get=$CODE post=$CODE2)"; fi
grep -q 'class="admin-empty home-no-areas">No areas have been granted to your account. Ask a manager.<' /tmp/t1_ps_dash.html \
  && ok "SA-PD-02 an account with no permission sees the Home empty state" \
  || ng "SA-PD-02 Home empty state missing"

echo "== PS-03/PS-02: grant, then the config-fallback page"
# The grant below also keeps orders, tables, menu and
# billing (W2): the sim and later sections drive those
# pages as this account (the sim alone touches all four).
curl -s -b $JA $BASE/admin/staff/$AID/edit -o /tmp/t1_ps_page.html
C=$(csrf /tmp/t1_ps_page.html)
T=$(grep -o 'name="form_ticket" value="[^"]*"' /tmp/t1_ps_page.html | head -1 | sed 's/.*value="//;s/"$//')
curl -s -b $JA -c $JA -o /dev/null -X POST $BASE/admin/staff/$AID --data-urlencode "home_branch_id=$SUITE_BID" \
  --data-urlencode "display_name=$(db1 "SELECT display_name FROM staff WHERE id = $AID")" \
  --data-urlencode "email=$ADMIN_EMAIL" --data-urlencode "$PWF=" --data-urlencode "is_active=1" \
  --data-urlencode "perm_settings=1" --data-urlencode "perm_orders=1" --data-urlencode "perm_tables=1" \
  --data-urlencode "perm_menu=1" --data-urlencode "perm_billing=1" \
  --data-urlencode "form_ticket=$T" --data-urlencode "$CTF=$C"
CODE=$(curl -s -b $JA -o /tmp/t1_ps_printers.html -w '%{http_code}' $BASE/admin/printers)
if [ "$CODE" = "200" ] && grep -q "Config file" /tmp/t1_ps_printers.html \
   && grep -q "127.0.0.1:3200/cloudprnt" /tmp/t1_ps_printers.html; then
  ok "PS-03 grant opens the page; PS-02 unset row shows config-file values and the derived CloudPRNT URL"
else ng "PS-03/PS-02 grant + fallback page (got $CODE)"; fi

echo "== PS-04 setup: CloudPRNT config + sim baseline"
# Suites never drive branch 1 (the config file's stations are the
# default branch's): the config keeps its TCP stations and only
# shortens the claim timeout; the suite branch's own page-saved
# counter station is the CloudPRNT printer the sim polls as.
sed -e 's/^cloudprnt_claim_timeout_secs = 600/cloudprnt_claim_timeout_secs = 5/' \
    "$ROOT/config.toml" > $CFG
restart_app "CONFIG_PATH=$CFG" "CLOUDPRNT_USERNAME=$CPUSER" "CLOUDPRNT_PASSWORD=$CPPW" || { echo "app did not restart"; exit 1; }
# The sim's documented precondition: a fake printer on :9100
# capturing the kitchen's TCP jobs.
SIMCAP=/tmp/t1_ps_simcap_$RUN; mkdir -p "$SIMCAP"
fuser -k 9100/tcp 2>/dev/null; sleep 1
python3 "$ROOT/scripts/fake_printer.py" "$SIMCAP" >/dev/null 2>&1 &
SIMFP=$!
sleep 1
save_printers "CCH=cloudprnt" "CFORMAT=starprnt" "CMAC=$MAC_A" "UNAME=$CPUSER" "CPW=$CPPW"
SUITE_BID=$SUITE_BID CAP_DIR=$SIMCAP CLOUDPRNT_USERNAME=$CPUSER CLOUDPRNT_PASSWORD=$CPPW python3 "$ROOT/scripts/cloudprnt_sim.py" > /tmp/t1_ps_sim.log 2>&1
SIMOUT=$(tail -1 /tmp/t1_ps_sim.log)
grep "NG" /tmp/t1_ps_sim.log | sed 's/^/  sim: /'
kill $SIMFP 2>/dev/null
echo "  sim: $SIMOUT"
echo "$SIMOUT" | grep -q "0 failed" && ok "PS-02 cloudprnt sim baseline holds against the suite branch's saved MAC" \
  || ng "PS-02 cloudprnt sim baseline ($SIMOUT)"

echo "== PS-10: CloudPRNT auth failure throttling (RP-07)"
# Bogus MACs only: the failure counters keyed to the real
# stations are never touched. One successful poll first,
# clearing any failure residue the sim left on this
# address's counters, so the counts below start clean.
BOGUS1="02:00:00:00:00:01"; BOGUS2="02:00:00:00:00:02"; WRONGPW="wrong-$RUN"
cp_poll "$BOGUS2" "$CPUSER" "$CPPW" >/dev/null
codes=""
for i in $(seq 1 10); do codes="$codes $(cp_poll "$BOGUS1" "$CPUSER" "$WRONGPW" | cut -d' ' -f1)"; done
C11=$(cp_poll "$BOGUS1" "$CPUSER" "$WRONGPW" | cut -d' ' -f1)
C12=$(cp_poll "$BOGUS1" "$CPUSER" "$CPPW" | cut -d' ' -f1)
if [ "$codes" = " 401 401 401 401 401 401 401 401 401 401" ] && [ "$C11" = "429" ] && [ "$C12" = "429" ]; then
  ok "PS-10 ten failures answer 401, then the pair is refused 429 — even with the correct credential"
else ng "PS-10 pair lock (codes:$codes then $C11, correct-during-lock $C12)"; fi
codes=""
for i in $(seq 1 9); do codes="$codes $(cp_poll "$BOGUS2" "$CPUSER" "$WRONGPW" | cut -d' ' -f1)"; done
COK=$(cp_poll "$BOGUS2" "$CPUSER" "$CPPW" | cut -d' ' -f1)
codes2=""
for i in $(seq 1 10); do codes2="$codes2 $(cp_poll "$BOGUS2" "$CPUSER" "$WRONGPW" | cut -d' ' -f1)"; done
C11=$(cp_poll "$BOGUS2" "$CPUSER" "$WRONGPW" | cut -d' ' -f1)
if [ "$codes" = " 401 401 401 401 401 401 401 401 401" ] && [ "$COK" = "403" ] \
  && [ "$codes2" = " 401 401 401 401 401 401 401 401 401 401" ] && [ "$C11" = "429" ]; then
  ok "PS-10 a success clears the pair's counters (9 failures + success + 10 failures to re-lock)"
else ng "PS-10 success reset (before:$codes ok=$COK after:$codes2 then $C11)"; fi

echo "== PS-04: page-saved MAC routes the next poll, no restart"
save_printers "CCH=cloudprnt" "CFORMAT=starprnt" "CMAC=$MAC_B" "UNAME=$CPUSER"
POLL_B=$(cp_poll "$MAC_B" "$CPUSER" "$CPPW")
POLL_A=$(cp_poll "$MAC_A" "$CPUSER" "$CPPW")
if [ "${POLL_B%% *}" = "200" ] && [ "${POLL_A%% *}" = "403" ]; then
  ok "PS-04 new MAC accepted, config MAC now refused — live, no restart"
else ng "PS-04 live MAC routing (new=$POLL_B old=$POLL_A)"; fi

echo "== PS-08: MAC canonicalisation"
save_printers "CCH=cloudprnt" "CFORMAT=starprnt" "CMAC=AA-BB-CC-DD-EE-FF" "UNAME=$CPUSER"
STORED=$(db1 "SELECT counter_mac FROM printer_settings WHERE branch_id = $SUITE_BID")
POLL_B2=$(cp_poll "$MAC_B_CANON" "$CPUSER" "$CPPW")
if [ "$STORED" = "$MAC_B_CANON" ] && [ "${POLL_B2%% *}" = "200" ]; then
  ok "PS-08 dash-spelled MAC stored canonically and routes in lowercase colon form"
else ng "PS-08 canonical MAC (stored=$STORED poll=$POLL_B2)"; fi

echo "== PS-06: invalid saves leave the stored row intact"
BEFORE=$(row_text)
save_printers "CCH=cloudprnt" "CFORMAT=starprnt" "CMAC=not-a-mac" "UNAME=$CPUSER"
E1=$(grep -c "field-error" /tmp/t1_ps_sresp.html)
save_printers "CCH=cloudprnt" "CFORMAT=starprnt" "CMAC=$MAC_B" "CPORT=70000" "UNAME=$CPUSER"
save_printers "KCH=cloudprnt" "KMAC=$MAC_B" "CCH=cloudprnt" "CFORMAT=starprnt" "CMAC=$MAC_B" "UNAME=$CPUSER"
save_printers "CCH=cloudprnt" "CFORMAT=starprnt" "CMAC=" "UNAME=$CPUSER"
save_printers "KHOST=" "UNAME=$CPUSER"
AFTER=$(row_text)
if [ "$BEFORE" = "$AFTER" ] && [ "$E1" -ge 1 ]; then
  ok "PS-06 bad MAC, bad port, duplicate MAC, missing MAC, empty host all refused; stored row unchanged"
else ng "PS-06 invalid saves (errors=$E1 row changed: $([ "$BEFORE" = "$AFTER" ] && echo no || echo YES))"; fi

echo "== PS-07: page-owned credentials, masked and live"
# The no-credential half runs HERMETICALLY (print cluster E):
# a scratch instance on :3201, started from the test config
# with no CloudPRNT variables in its environment and the
# settings row's credentials cleared, so the 404 never depends
# on the live app's .env. The live app on :3200 is stopped
# while the scratch instance runs (one print worker at a time
# on the shared database) and restarted after it.
SCFG=/tmp/t1_ps_scratch_config.toml
sed -e 's/^port = 3200/port = 3201/' -e 's#^log_dir = .*#log_dir = "/tmp/t1_ps_scratch_logs"#' "$CFG" > "$SCFG"
db "UPDATE printer_settings SET cloudprnt_username=NULL, cloudprnt_credential=NULL, kitchen_cloudprnt_username=NULL, kitchen_cloudprnt_credential=NULL, counter_cloudprnt_username=NULL, counter_cloudprnt_credential=NULL WHERE branch_id=$SUITE_BID" >/dev/null
stop_port 3200
( cd "$ROOT" && set -a && . ./.env && set +a \
  && env -u CLOUDPRNT_USERNAME -u CLOUDPRNT_PASSWORD CONFIG_PATH="$SCFG" \
     nohup ./target/debug/server > /tmp/t1_ps_scratch.log 2>&1 & )
SCRATCH_UP=no
for i in $(seq 1 60); do
  [ "$(curl -s -o /dev/null -w '%{http_code}' http://127.0.0.1:3201/healthz)" = "200" ] && { SCRATCH_UP=yes; break; }
  sleep 1
done
SCRATCH_PID=$(ss -ltnp 'sport = :3201' 2>/dev/null | grep -o 'pid=[0-9]*' | head -1 | cut -d= -f2)
SCRATCH_ENV=$(tr '\0' '\n' < "/proc/${SCRATCH_PID:-0}/environ" 2>/dev/null | grep -c '^CLOUDPRNT_')
POLL_NONE=$(cp_poll "$MAC_B" "" "" 3201)
stop_port 3201
restart_app "CONFIG_PATH=$CFG" || { echo "app did not restart"; exit 1; }
save_printers "CCH=cloudprnt" "CFORMAT=starprnt" "CMAC=$MAC_B" "UNAME=$CPUSER" "CPW=$CPPW"
curl -s -b $JA $BASE/admin/printers -o /tmp/t1_ps_mask.html
POLL_WRONG=$(cp_poll "$MAC_B" "$CPUSER" "wrong-credential")
POLL_RIGHT=$(cp_poll "$MAC_B" "$CPUSER" "$CPPW")
STORED_CRED=$(db1 "SELECT cloudprnt_credential FROM printer_settings WHERE branch_id = $SUITE_BID")
save_printers "CCH=cloudprnt" "CFORMAT=starprnt" "CMAC=$MAC_B" "UNAME=$CPUSER" "CPW="
STORED_CRED2=$(db1 "SELECT cloudprnt_credential FROM printer_settings WHERE branch_id = $SUITE_BID")
if [ "$SCRATCH_UP" = "yes" ] && [ -n "$SCRATCH_PID" ] && [ "$SCRATCH_ENV" = "0" ] \
   && [ "${POLL_NONE%% *}" = "404" ] && [ "${POLL_WRONG%% *}" = "401" ] && [ "${POLL_RIGHT%% *}" = "200" ] \
   && ! grep -q "$CPPW" /tmp/t1_ps_mask.html && grep -q "Set on this page" /tmp/t1_ps_mask.html \
   && [ "$STORED_CRED" != "$CPPW" ] && echo "$STORED_CRED" | grep -q '^\$argon2id\$' \
   && [ "$STORED_CRED2" = "$STORED_CRED" ]; then
  ok "PS-07 no credential anywhere: 404 on a scratch instance (:3201, no CLOUDPRNT_* env); credential masked in HTML, stored as an Argon2id hash, authenticates live from the page, blank re-save keeps it"
else ng "PS-07 credentials (scratch=$SCRATCH_UP pid=$SCRATCH_PID scratch-env=$SCRATCH_ENV none=$POLL_NONE wrong=$POLL_WRONG right=$POLL_RIGHT stored=$STORED_CRED kept=$STORED_CRED2)"; fi

echo "== PS-05: page-saved TCP port moves the next job"
restart_app || { echo "app did not restart"; exit 1; }
db "UPDATE printer_settings SET kitchen_channel=NULL, kitchen_host=NULL, kitchen_port=NULL, kitchen_mac=NULL, kitchen_format=NULL, counter_channel=NULL, counter_host=NULL, counter_port=NULL, counter_mac=NULL, counter_format=NULL, cloudprnt_username=NULL, cloudprnt_credential=NULL, kitchen_cloudprnt_username=NULL, kitchen_cloudprnt_credential=NULL, counter_cloudprnt_username=NULL, counter_cloudprnt_credential=NULL WHERE branch_id=$SUITE_BID" >/dev/null
# Only the default branch falls back to the config file; the suite
# branch starts from an explicit TCP station on :9100 instead.
db "UPDATE printer_settings SET kitchen_channel='tcp', kitchen_host='127.0.0.1', kitchen_port=9100, kitchen_format='escpos', counter_channel='tcp', counter_host='127.0.0.1', counter_port=9100, counter_format='escpos' WHERE branch_id=$SUITE_BID" >/dev/null
fuser -k 9100/tcp 2>/dev/null; fuser -k 9101/tcp 2>/dev/null; sleep 1
python3 "$ROOT/scripts/fake_printer.py" "$CAPA" >/dev/null 2>&1 &
FPA=$!
# The stock fake printer binds 9100; the second capture
# runs through a port-patched copy.
sed 's/9100/9101/' "$ROOT/scripts/fake_printer.py" > /tmp/t1_ps_fp9101.py
python3 /tmp/t1_ps_fp9101.py "$CAPB" >/dev/null 2>&1 &
FPB=$!
sleep 1
CAT=$(create_category $JA "PS Cat $RUN" "PS Cat $RUN")
ITEM=$(create_item $JA "$CAT" "PS Dish $RUN" "PS Dish EN $RUN" 800 10 kitchen)
TOKEN=$(create_table $JA "PS-$RUN")
curl -s -c $JC -o /dev/null $BASE/t/$TOKEN
cpost $JC "/item/$ITEM/add" "/item/$ITEM" --data-urlencode "quantity=1" >/dev/null
cpost $JC /order /cart >/dev/null
sleep 3
NA=$(ls "$CAPA"/conn_*.txt 2>/dev/null | wc -l)
save_printers "KPORT=9101"
cpost $JC "/item/$ITEM/add" "/item/$ITEM" --data-urlencode "quantity=1" >/dev/null
cpost $JC /order /cart >/dev/null
sleep 3
NB=$(ls "$CAPB"/conn_*.txt 2>/dev/null | wc -l)
kill $FPA $FPB 2>/dev/null
if [ "$NA" -ge 1 ] && [ "$NB" -ge 1 ]; then
  ok "PS-05 kitchen job captured on :9100 before the save and on :9101 after it — no restart"
else ng "PS-05 live TCP port move (capA=$NA capB=$NB)"; fi

# --- UX Wave 1, Batch C: test print (UX-M3, docs/workbooks/WORKBOOK_UX_WAVE1.md §7.4) ---
# Waits for a job to leave pending/claimed; prints its status.
job_settle() { # job-id seconds
  local i st
  for i in $(seq 1 "$2"); do
    st=$(db1 "SELECT status FROM print_jobs WHERE id = $1")
    case "$st" in printed|failed) echo "$st"; return;; esac
    sleep 1
  done
  db1 "SELECT status FROM print_jobs WHERE id = $1"
}
test_post() { # station -> job id (from the answer)
  spost $JA "/admin/printers/test" "/admin/printers" --data-urlencode "station=$1" >/dev/null
  grep -o 'data-test-job="[0-9]*"' /tmp/t1_ps_sresp.html | head -1 | grep -o '[0-9]*'
}
CAPT=/tmp/t1_ps_capT_$RUN; mkdir -p "$CAPT"
fuser -k 9100/tcp 2>/dev/null; sleep 1
python3 "$ROOT/scripts/fake_printer.py" "$CAPT" >/dev/null 2>&1 &
FPT=$!
sleep 1
save_printers "CPORT=9109"
# The dashboard alert and the board's Printing tab count, before.
problem_marks() {
  curl -s -b $JA "$BASE/admin" | tr -d '\n' | grep -o '.\{0,160\}Failed print jobs' | sed 's/<[^>]*>//g' | tr -s ' '
  curl -s -b $JA "$BASE/admin/orders" | grep -o 'data-board-tab-button="print"[^<]*'
}
MARKS_BEFORE=$(problem_marks)

echo "== UW1-52: a TCP test print reaches the fake printer"
TJ1=$(test_post kitchen)
FIRST_ANSWER=$(tr -d '\n' < /tmp/t1_ps_sresp.html)
ST1=$(job_settle "$TJ1" 15)
TB=$(db1 "SELECT b.name FROM print_jobs j JOIN branches b ON b.id = j.branch_id WHERE j.id = $TJ1")
sleep 1
TCAP=$(grep -l "テスト印刷" "$CAPT"/conn_*.txt 2>/dev/null | tail -1)
if [ -n "$TJ1" ] && [ "$ST1" = "printed" ] && [ "$(db1 "SELECT kind || '/' || target FROM print_jobs WHERE id = $TJ1")" = "test/kitchen" ] \
   && [ -n "$TCAP" ] && grep -q "キッチン" "$TCAP" && grep -q "$TB" "$TCAP" && grep -q "TCP 127.0.0.1:9100" "$TCAP" \
   && grep -q "この用紙が出れば設定は正常です" "$TCAP" && echo "$FIRST_ANSWER" | grep -q 'data-test-pending'; then
  ok "UW1-52 the paper holds テスト印刷, キッチン, the branch ($TB) and the channel; the first answer polls"
else ng "UW1-52 TCP test print (job '$TJ1' status '$ST1' capture '$TCAP')"; fi

echo "== UW1-53: the state route reports printed"
curl -s -b $JA "$BASE/admin/printers/test/$TJ1" -o /tmp/t1_ps_tstate.html
if grep -q 'class="printer-test-state is-printed"' /tmp/t1_ps_tstate.html && grep -q '✓ Printed at [0-2][0-9]:[0-5][0-9]<' /tmp/t1_ps_tstate.html \
   && ! grep -q 'hx-trigger' /tmp/t1_ps_tstate.html; then
  ok "UW1-53 the line reads ✓ Printed at HH:MM and stops polling"
else ng "UW1-53 printed state ($(tr -d '\n' < /tmp/t1_ps_tstate.html | head -c 200))"; fi
CODE=$(curl -s -b $JA -o /dev/null -w '%{http_code}' "$BASE/admin/printers/test/$(db1 "SELECT id FROM print_jobs WHERE kind <> 'test' ORDER BY id DESC LIMIT 1")")
[ "$CODE" = "404" ] && ok "UW1-53 the state route answers 404 for a job that is not a test" || ng "UW1-53 non-test job state ($CODE)"

echo "== UW1-54: nothing listening -> failed after one attempt"
TJ2=$(test_post counter)
ST2=$(job_settle "$TJ2" 20)
AT2=$(db1 "SELECT attempts FROM print_jobs WHERE id = $TJ2")
curl -s -b $JA "$BASE/admin/printers/test/$TJ2" -o /tmp/t1_ps_tstate2.html
if [ "$ST2" = "failed" ] && [ "$AT2" = "1" ] && grep -q 'class="printer-test-state is-failed"' /tmp/t1_ps_tstate2.html \
   && grep -q '>Failed: connect' /tmp/t1_ps_tstate2.html; then
  ok "UW1-54 the counter test (port 9109, nothing listening) failed after 1 attempt; the line shows the error"
else ng "UW1-54 failed test (status '$ST2' attempts '$AT2' line $(tr -d '\n' < /tmp/t1_ps_tstate2.html | head -c 160))"; fi
TJ3=$(db1 "INSERT INTO print_jobs (branch_id, target, kind, created_at, next_attempt_at) SELECT branch_id, 'counter', 'test', now() - interval '61 seconds', now() + interval '1 hour' FROM print_jobs WHERE id = $TJ2 RETURNING id")
curl -s -b $JA "$BASE/admin/printers/test/$TJ3" -o /tmp/t1_ps_tstate3.html
sleep 4
ST3=$(db1 "SELECT status || '/' || coalesce(last_error, '') FROM print_jobs WHERE id = $TJ3")
if grep -q 'No answer from the printer in 60 s' /tmp/t1_ps_tstate3.html && [ "$ST3" = "failed/no answer from the printer" ]; then
  ok "UW1-54 a test still waiting after 60 s reads No answer…, and the worker fails it so it never prints late"
else ng "UW1-54 no answer (line $(tr -d '\n' < /tmp/t1_ps_tstate3.html | head -c 160); row $ST3)"; fi

echo "== UW1-55: a failed test is never a printing problem"
curl -s -b $JA "$BASE/admin/orders" -o /tmp/t1_ps_board.html
MARKS_AFTER=$(problem_marks)
if ! grep -q ">#$TJ2<" /tmp/t1_ps_board.html && ! grep -q ">#$TJ3<" /tmp/t1_ps_board.html \
   && [ "$MARKS_BEFORE" = "$MARKS_AFTER" ]; then
  ok "UW1-55 the failed tests are not in Printing problems; the dashboard alert and Printing tab count are unchanged"
else ng "UW1-55 failed test counted (before '$MARKS_BEFORE' after '$MARKS_AFTER')"; fi
spost $JA "/admin/print-jobs/$TJ2/reprint" "/admin/orders" >/dev/null
NREP=$(db1 "SELECT count(*) FROM print_jobs WHERE reprint_of = $TJ2")
[ "$NREP" = "0" ] && ok "UW1-55 a test job cannot be reprinted" || ng "UW1-55 test job reprinted ($NREP copies)"
kill $FPT 2>/dev/null

echo "== UW1-56: a CloudPRNT test is collected and printed"
save_printers "CCH=cloudprnt" "CFORMAT=starprnt" "CMAC=$MAC_B" "UNAME=$CPUSER" "CPW=$CPPW"
TJ4=$(test_post counter)
curl -s -b $JA "$BASE/admin/printers/test/$TJ4" -o /tmp/t1_ps_tstate4.html
CPOUT=$(python3 - "$MAC_B_CANON" "$CPUSER" "$CPPW" <<'PYEOF'
import sys, json, urllib.request, urllib.parse, base64
mac, user, pw = sys.argv[1:4]
auth = "Basic " + base64.b64encode(f"{user}:{pw}".encode()).decode()
def call(method, params=None, body=None):
    url = "http://127.0.0.1:3200/cloudprnt"
    if params:
        url += "?" + urllib.parse.urlencode(params)
    data = json.dumps(body).encode() if body is not None else None
    req = urllib.request.Request(url, data=data, method=method,
        headers={"Authorization": auth, "Content-Type": "application/json"})
    with urllib.request.urlopen(req) as r:
        return r.read()
ans = json.loads(call("POST", body={"printerMAC": mac, "statusCode": "200%20OK"}) or b"{}")
if ans.get("jobReady") is not True:
    print("not-ready"); sys.exit()
tok = ans.get("jobToken", "")
raw = call("GET", params={"uid": "ps", "type": "application/vnd.star.starprnt", "mac": mac, "token": tok})
call("DELETE", params={"uid": "ps", "mac": mac, "code": "200 OK", "token": tok})
print("fetched", len(raw), "test" if "テスト印刷".encode("shift_jis") in raw else "no-title")
PYEOF
)
ST4=$(db1 "SELECT status FROM print_jobs WHERE id = $TJ4")
curl -s -b $JA "$BASE/admin/printers/test/$TJ4" -o /tmp/t1_ps_tstate5.html
if grep -q 'Waiting for the printer to collect it' /tmp/t1_ps_tstate4.html && echo "$CPOUT" | grep -q "^fetched [0-9]* test$" \
   && [ "$ST4" = "printed" ] && grep -q '✓ Printed at' /tmp/t1_ps_tstate5.html; then
  ok "UW1-56 the CloudPRNT test waits for collection, is fetched with テスト印刷 and confirmed: ✓ Printed"
else ng "UW1-56 CloudPRNT test (waiting line? $(grep -c Waiting /tmp/t1_ps_tstate4.html); sim '$CPOUT'; status '$ST4')"; fi

echo "== UW1-58: audited as print.test without a credential"
AUD=$(db1 "SELECT count(*) FROM staff_audit_logs WHERE action = 'print.test' AND target_id IN ($TJ1, $TJ2, $TJ4)")
AUDK=$(db1 "SELECT detail FROM staff_audit_logs WHERE action = 'print.test' AND target_id = $TJ1")
LEAK=$(db1 "SELECT count(*) FROM staff_audit_logs WHERE action = 'print.test' AND detail LIKE '%$CPPW%'")
if [ "$AUD" = "3" ] && echo "$AUDK" | grep -q "kitchen station, branch $TB" && [ "$LEAK" = "0" ]; then
  ok "UW1-58 one print.test row per test, naming the station and branch; no credential in any"
else ng "UW1-58 audit (rows $AUD detail '$AUDK' leaks $LEAK)"; fi

# The admin account is put back before the closing guard check, not
# only by the exit trap.
restore_admin
result
