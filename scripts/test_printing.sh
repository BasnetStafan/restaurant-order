#!/bin/bash
# Printing pipeline (workbook: docs/WORKBOOK_PRINTING.md,
# checks P-01..P-11) against a fake TCP printer on :9100
# (scripts/fake_printer.py) — real hardware stays a manual
# row. The app configuration already points both printers
# at 127.0.0.1:9100; this suite owns the listener lifecycle.
BASE=http://127.0.0.1:3200
. "$(dirname "$0")/lib.sh"

RUN=$(date +%Y%m%d-%H%M%S)
JA=/tmp/t1_pr_admin.txt
CAP=/tmp/t1_print_cap_$RUN
mkdir -p "$CAP"
FP_PID=""
start_printer() {
  fuser -k 9100/tcp 2>/dev/null; sleep 1
  python3 "$ROOT/scripts/fake_printer.py" "$CAP" > /tmp/t1_fp_$RUN.log 2>&1 &
  FP_PID=$!
  sleep 1
}
stop_printer() { [ -n "$FP_PID" ] && kill $FP_PID 2>/dev/null; FP_PID=""; sleep 1; }
# Branch 1's printer settings row can point a station at the
# shop's live printer (a CloudPRNT MAC, a StarPRNT format): the
# suite's tickets would then print on real paper and miss the
# fake printer. The row is snapshotted, both stations are pinned
# to the fake ESC/POS printer for the run, and exit restores
# exactly what entry found (the test_printer_settings pattern).
SETTINGS_SAVED=''
SETTINGS_COLS=$(db1 "SELECT string_agg(column_name, ', ' ORDER BY ordinal_position) FROM information_schema.columns WHERE table_name = 'printer_settings' AND column_name <> 'id'")
restore_settings_row() {
  [ -n "$SETTINGS_SAVED" ] || return 0
  db "UPDATE printer_settings SET ($SETTINGS_COLS) = (SELECT $SETTINGS_COLS FROM json_populate_record(NULL::printer_settings, \$ps\$${SETTINGS_SAVED}\$ps\$::json)) WHERE branch_id = $SUITE_BID" >/dev/null 2>&1
}
pin_fake_printer() {
  db "UPDATE printer_settings SET kitchen_channel = 'tcp', kitchen_host = '127.0.0.1', kitchen_port = 9100, kitchen_format = 'escpos', counter_channel = 'tcp', counter_host = '127.0.0.1', counter_port = 9100, counter_format = 'escpos' WHERE branch_id = $SUITE_BID" >/dev/null
}
trap 'stop_printer; restore_settings_row' EXIT

spost() { # jar url referrer-page [data args...]
  local jar=$1 url=$2 ref=$3; shift 3
  curl -s -b "$jar" "$BASE$ref" -o /tmp/t1_pr_spage.html
  local C=$(csrf /tmp/t1_pr_spage.html)
  curl -s -b "$jar" -c "$jar" -o /tmp/t1_pr_sresp.html -w '%{http_code}' -X POST "$BASE$url" "$@" --data-urlencode "$CTF=$C"
}
cpost() { # jar url referrer-page [data args...]
  local jar=$1 url=$2 ref=$3; shift 3
  curl -s -b "$jar" "$BASE$ref" -o /tmp/t1_pr_cpage.html
  local C=$(csrf /tmp/t1_pr_cpage.html)
  curl -s -b "$jar" -c "$jar" -o /tmp/t1_pr_cresp.html -w '%{http_code}' -X POST "$BASE$url" "$@" --data-urlencode "$CTF=$C" $(order_confirm "$url" /tmp/t1_pr_cpage.html)
}
cap_count() { ls "$CAP"/conn_*.txt 2>/dev/null | wc -l; }
wait_cap() { # text timeout -> 0 when some capture contains text
  local want=$1 t=${2:-25} i=0
  while [ $i -lt $t ]; do
    cap_find "$want" >/dev/null && return 0
    sleep 1; i=$((i+1))
  done
  return 1
}
wait_new_cap() { # previous_count timeout -> newest capture basename once count grows
  local prev=$1 t=${2:-25} i=0
  while [ $i -lt $t ]; do
    if [ "$(cap_count)" -gt "$prev" ]; then ls -t "$CAP"/conn_*.bin | head -1; return 0; fi
    sleep 1; i=$((i+1))
  done
  return 1
}
wait_new_with() { # marker-file text timeout -> newest capture (.bin) written after the marker that contains text
  local mark=$1 want=$2 t=${3:-25} i=0 f
  while [ $i -lt $t ]; do
    f=$(find "$CAP" -name 'conn_*.txt' -newer "$mark" -exec grep -l "$want" {} + 2>/dev/null | xargs -r ls -t | head -1)
    if [ -n "$f" ]; then sleep 0.3; echo "${f%.txt}.bin"; return 0; fi
    sleep 1; i=$((i+1))
  done
  return 1
}
has_kick() { python3 -c "import sys; sys.exit(0 if b'\x1b\x70\x00\x3c\x78' in open(sys.argv[1],'rb').read() else 1)" "$1"; }
has_star_kick() { python3 -c "import sys; sys.exit(0 if b'\x1b\x07\x0c\x18\x07' in open(sys.argv[1],'rb').read() else 1)" "$1"; }
new_session_order() { # label jar item qty -> sets OID SID
  local TOKEN_X=$(create_table $JA "$1")
  curl -s -c $2 -o /dev/null $BASE/t/$TOKEN_X
  local TID=$(db1 "SELECT id FROM dining_tables WHERE label = '$1' ORDER BY id DESC LIMIT 1")
  SID=$(db1 "SELECT id FROM table_sessions WHERE table_id = $TID ORDER BY id DESC LIMIT 1")
  cpost $2 "/item/$3/add" "/item/$3" --data-urlencode "quantity=$4" >/dev/null
  cpost $2 /order /cart >/dev/null
  OID=$(db1 "SELECT id FROM orders WHERE table_session_id = $SID ORDER BY id DESC LIMIT 1")
}

echo "== setup"
admin_login $JA
SETTINGS_SAVED=$(db1 "SELECT row_to_json(p)::text FROM printer_settings p WHERE branch_id = $SUITE_BID")
pin_fake_printer
ORDMARK=$(db1 "SELECT coalesce(max(id),0) FROM orders")
CAT=$(create_category $JA "T1 Printing $RUN" "T1 Printing $RUN")
KP=$(create_item $JA "$CAT" "T1 PrintKitchen $RUN" "T1 PrintKitchen EN $RUN" 600 10 kitchen)
KC=$(create_item $JA "$CAT" "T1 PrintCounter $RUN" "T1 PrintCounter EN $RUN" 250 10 counter)
PA=$(create_item $JA "$CAT" "T1 PrintOrderA $RUN" "T1 PrintOrderA EN $RUN" 100 10 kitchen)
PB=$(create_item $JA "$CAT" "T1 PrintOrderB $RUN" "T1 PrintOrderB EN $RUN" 100 10 kitchen)
start_printer
[ -n "$KP" ] && ok "setup items created, fake printer listening" || ng "setup items created"

echo "== P-01/P-02: tickets per target"
J=/tmp/t1_pr_c1.txt; new_session_order "T1PR1-$RUN" $J $KP 1
cpost $J "/item/$KC/add" "/item/$KC" --data-urlencode "quantity=1" >/dev/null
cpost $J /order /cart >/dev/null
OID2=$(db1 "SELECT id FROM orders WHERE table_session_id = $SID ORDER BY id DESC LIMIT 1")
KF=""; CF=""
# The order slip prints in English (owner decision 2026-12-12):
# items by their English name, English labels.
if wait_cap "Order #$OID " 25; then KF=$(cap_find "Order #$OID "); fi
if wait_cap "Order #$OID2 " 25; then CF=$(cap_find "Order #$OID2 "); fi
if [ -n "$KF" ] && grep -q "Table T1PR1-$RUN" "$KF" && cap_drawn "$KF" dish "T1 PrintKitchen EN" "$RUN x1" \
   && ! cap_drawn "$KF" dish "T1 PrintKitchen" "$RUN x1"; then
  ok "P-01 kitchen slip delivered in English: table label, English item name and quantity"
else ng "P-01 kitchen slip content (file: $KF)"; fi
# The slip runs the full 80mm width: 48-column rules (the
# config default paper), never the old 42.
if [ -n "$KF" ] && grep -qE -- '(^|[^-])-{48}([^-]|$)' "$KF" && ! grep -qE -- '(^|[^-])-{42}([^-]|$)' "$KF"; then
  ok "P-31 the slip's rules run 48 columns on 80mm paper"
else ng "P-31 slip width (file: $KF)"; fi
if [ -n "$KF" ] && ! LC_ALL=C grep -qP '[\x80-\xFF]' <(cap_plain "$KF" | grep -v '^$'); then
  ok "P-32 the slip's labels carry no Japanese text"
else ng "P-32 slip labels in English (file: $KF)"; fi
if [ -n "$CF" ] && [ -n "$KF" ] && cap_drawn "$CF" dish "T1 PrintCounter EN" "$RUN x1" && ! cap_drawn "$KF" dish "T1 PrintCounter EN" "$RUN x1" && ! cap_drawn "$CF" dish "T1 PrintKitchen EN" "$RUN x1"; then
  ok "P-02 counter ticket delivered; tickets carry only their own target's items"
else ng "P-02 counter ticket separation"; fi
wait_db "SELECT count(*) FROM print_jobs WHERE order_id IN ($OID,$OID2) AND status = 'printed'" 2 25 >/dev/null \
  && ok "P-01 jobs recorded printed" || ng "P-01 jobs recorded printed"

echo "== P-03: a pay-at-pickup takeout ticket carries the pickup number"
JT=/tmp/t1_pr_to.txt
takeout_enter $JT; curl -s -b $JT -c $JT $BASE/takeout -o /dev/null
cpost $JT "/takeout/item/$KP/add" "/takeout/item/$KP" --data-urlencode "quantity=1" >/dev/null
cpost $JT /takeout/checkout /takeout/cart \
  --data-urlencode "name=T1 Print Guest $RUN" --data-urlencode "phone=09011110000" --data-urlencode "payment_method=pickup" >/dev/null
TOID=$(db1 "SELECT id FROM orders WHERE kind = 'takeout' AND customer_phone = '09011110000' ORDER BY id DESC LIMIT 1")
PN=$(db1 "SELECT pickup_number FROM orders WHERE id = $TOID")
if [ -n "$PN" ] && wait_cap "TAKEOUT  Pickup $PN" 25; then
  ok "P-03 takeout ticket delivered carrying pickup number $PN"
else ng "P-03 takeout ticket with pickup number (got $PN)"; fi

echo "== P-06/P-07: drawer kick only for cash"
# Starting the bill now prints the bill slip as well, so the
# receipt is found by its heading, not as the newest capture.
MARK=$CAP/mark_p06; touch $MARK
spost $JA "/admin/billing/$SID/start" "/admin/billing/$SID" >/dev/null
spost $JA "/admin/billing/$SID/pay" "/admin/billing/$SID" \
  --data-urlencode "method=cash" --data-urlencode "tendered_yen=850" >/dev/null
NEWBIN=$(wait_new_with $MARK '領収書' 25)
if [ -n "$NEWBIN" ] && has_kick "$NEWBIN"; then
  ok "P-06 cash receipt carries the drawer kick"
else ng "P-06 cash receipt carries the drawer kick"; fi
# W1 made the profile per-branch: the expected name is the
# MAIN branch's profile, not the newest row (an annex's).
SHOPNOW=$(db1 "SELECT shop_name FROM shop_profile WHERE branch_id = $SUITE_BID ORDER BY id DESC LIMIT 1")
NEWTXT="${NEWBIN%.bin}.txt"
if [ -n "$NEWBIN" ] && grep -q '税' "$NEWTXT"; then
  ok "P-06 receipt shows the tax breakdown"
else ng "P-06 receipt tax breakdown"; fi
# A Latin name is drawn beside the small emblem in the header
# raster (the unit tests pin that it is drawn from the profile's
# name); any other name prints as text. The header raster opens
# the receipt left-aligned and is wider than the 64-dot emblem.
header_has_name() { python3 -c "
import sys
b = open(sys.argv[1], 'rb').read()
i = b.find(b'\x1b\x61\x00\x1d\x76\x30\x00')
sys.exit(0 if 0 <= i < 8 and int.from_bytes(b[i+7:i+9], 'little') * 8 > 64 else 1)" "$1"; }
if [ -n "$NEWBIN" ] && { grep -q "$SHOPNOW" "$NEWTXT" || header_has_name "$NEWBIN"; }; then
  ok "P-06 receipt shows the shop profile's name (as text, or drawn beside the emblem)"
else ng "P-06 receipt shows the shop profile's name (profile: $SHOPNOW)"; fi
J=/tmp/t1_pr_c2.txt; new_session_order "T1PR2-$RUN" $J $KC 1
MARK=$CAP/mark_p07; touch $MARK
spost $JA "/admin/billing/$SID/start" "/admin/billing/$SID" >/dev/null
spost $JA "/admin/billing/$SID/pay" "/admin/billing/$SID" --data-urlencode "method=card_external" >/dev/null
NEWBIN=$(wait_new_with $MARK '領収書' 25)
if [ -n "$NEWBIN" ] && ! has_kick "$NEWBIN"; then
  ok "P-07 card receipt has no drawer kick"
else ng "P-07 card receipt has no drawer kick"; fi

echo "== P-04: reprints"
# Reprinting is per print JOB (the board's reprint action):
# POST /admin/print-jobs/{job_id}/reprint queues a stamped
# copy of that job's ticket.
JOB0=$(db1 "SELECT id FROM print_jobs WHERE order_id = $OID AND kind = 'kitchen' ORDER BY id DESC LIMIT 1")
# The reprint is that order's own ticket again: count the
# captures by the order's number.
BEFORE=$(cap_matches "Order #$OID ")
spost $JA "/admin/print-jobs/$JOB0/reprint" "/admin/orders" >/dev/null
RJOB=$(db1 "SELECT id FROM print_jobs WHERE order_id = $OID AND kind = 'reprint' ORDER BY id DESC LIMIT 1")
if [ -n "$RJOB" ]; then
  wait_db "SELECT status FROM print_jobs WHERE id = $RJOB" printed 25 >/dev/null
  NOWC=$(cap_matches "Order #$OID ")
  NEWEST=$(ls -t $CAP/conn_*.txt | head -1)
  if [ "$NOWC" -gt "$BEFORE" ] && grep -q '\*\* REPRINT \*\*' "$NEWEST"; then
    ok "P-04 reprint prints once more, stamped as a reprint"
  else ng "P-04 reprint (captures $BEFORE -> $NOWC, stamp: $(grep -c 'REPRINT' $NEWEST 2>/dev/null))"; fi
else ng "P-04 reprint job created"; fi
NJ=$(db1 "SELECT count(*) FROM print_jobs WHERE order_id = $OID")
spost $JA "/admin/print-jobs/999999999/reprint" "/admin/orders" >/dev/null
[ "$(db1 "SELECT count(*) FROM print_jobs WHERE order_id = $OID")" = "$NJ" ] \
  && ok "P-04 reprinting a nonexistent job creates nothing" || ng "P-04 nonexistent job reprint refused"

echo "== P-28: a receipt reprint keeps the receipt kind"
RJ0=$(db1 "SELECT id FROM print_jobs WHERE table_session_id = $SID AND kind = 'receipt' ORDER BY id DESC LIMIT 1")
MARK=$CAP/mark_p28; touch $MARK
spost $JA "/admin/print-jobs/$RJ0/reprint" "/admin/orders" >/dev/null
RJ1=$(db1 "SELECT id FROM print_jobs WHERE table_session_id = $SID AND kind = 'receipt' AND id > $RJ0 ORDER BY id DESC LIMIT 1")
NREP=$(db1 "SELECT count(*) FROM print_jobs WHERE table_session_id = $SID AND kind = 'reprint'")
if [ -n "$RJ1" ] && [ "$NREP" = "0" ]; then
  NEWBIN=$(wait_new_with $MARK '領収書' 25)
  NEWTXT="${NEWBIN%.bin}.txt"
  # Spec O3 (WORKBOOK_SAFETY_FIXES SF-16): the copy says 【再印刷】.
  if [ -n "$NEWBIN" ] && grep -q '合計' "$NEWTXT" && grep -q '【再印刷】' "$NEWTXT"; then
    ok "P-28 receipt reprint is a new receipt-kind job and prints the receipt again, stamped 【再印刷】"
  else ng "P-28 receipt reprint content (file: $NEWBIN)"; fi
else ng "P-28 receipt reprint keeps kind receipt (new job: $RJ1, reprint-kind rows: $NREP)"; fi

echo "== P-05: a staff cancel prints a cancellation ticket"
J=/tmp/t1_pr_c6.txt; new_session_order "T1PR6-$RUN" $J $KP 1
wait_db "SELECT count(*) FROM print_jobs WHERE order_id = $OID AND status = 'printed'" 1 25 >/dev/null
spost $JA "/admin/orders/$OID/cancel" "/admin/orders" --data-urlencode "reason=T1 cancel ticket probe" >/dev/null
if wait_cap 'CANCELLED' 25; then
  ok "P-05 cancellation ticket delivered for the cancelled order"
else ng "P-05 cancellation ticket delivered"; fi

echo "== P-08/P-09: retries and backoff while the printer is down"
stop_printer
J=/tmp/t1_pr_c3.txt; new_session_order "T1PR3-$RUN" $J $KP 1
JOB8=$(db1 "SELECT id FROM print_jobs WHERE order_id = $OID ORDER BY id DESC LIMIT 1")
if wait_db "SELECT attempts >= 1 FROM print_jobs WHERE id = $JOB8" t 30 >/dev/null; then
  ok "P-08 a failed attempt is recorded while the printer is down"
else ng "P-08 failed attempt recorded"; fi
NA1=$(db1 "SELECT extract(epoch FROM next_attempt_at) FROM print_jobs WHERE id = $JOB8")
wait_db "SELECT attempts >= 2 FROM print_jobs WHERE id = $JOB8" t 40 >/dev/null
NA2=$(db1 "SELECT extract(epoch FROM next_attempt_at) FROM print_jobs WHERE id = $JOB8")
DIFF=$(python3 -c "print(float('$NA2') - float('$NA1'))" 2>/dev/null || echo 0)
python3 -c "import sys; sys.exit(0 if float('$DIFF') >= 12 else 1)" \
  && ok "P-09 the retry wait grows between attempts (delta ${DIFF}s)" || ng "P-09 retry wait grows (delta ${DIFF}s)"
start_printer
if wait_db "SELECT status FROM print_jobs WHERE id = $JOB8" printed 120 >/dev/null; then
  ok "P-09 the job prints once the printer returns"
else ng "P-09 the job prints once the printer returns"; fi

echo "== P-10: terminal failure surfaces on the board"
stop_printer
JOB10=$(db1 "INSERT INTO print_jobs (order_id, target, kind, status, attempts, next_attempt_at, branch_id) VALUES ($OID, 'kitchen', 'reprint', 'pending', 7, now(), $SUITE_BID) RETURNING id")
if wait_db "SELECT status FROM print_jobs WHERE id = $JOB10" failed 40 >/dev/null; then
  ok "P-10 the job gives up after the final attempt"
else ng "P-10 terminal failure (status $(db1 "SELECT status FROM print_jobs WHERE id = $JOB10"))"; fi
curl -s -b $JA $BASE/admin/orders -o /tmp/t1_pr_board.html
grep -q 'data-board-print-failed' /tmp/t1_pr_board.html && ok "P-10 the board shows the print-failed badge" || ng "P-10 board shows print failed"
start_printer

echo "== P-11: every order placed in this suite has print jobs"
VIOL=$(db1 "SELECT count(*) FROM orders o WHERE o.id > $ORDMARK AND o.status <> 'awaiting_payment' AND NOT EXISTS (SELECT 1 FROM print_jobs pj WHERE pj.order_id = o.id)")
[ "$VIOL" = "0" ] && ok "P-11 no order exists without a print job (one-transaction invariant)" \
  || ng "P-11 orders without print jobs: $VIOL"

echo "== P-12: queued jobs print in order"
stop_printer
J=/tmp/t1_pr_c4.txt; new_session_order "T1PR4-$RUN" $J $PA 1; OA=$OID
JOBA=$(db1 "SELECT id FROM print_jobs WHERE order_id = $OID ORDER BY id DESC LIMIT 1")
J=/tmp/t1_pr_c5.txt; new_session_order "T1PR5-$RUN" $J $PB 1; OB=$OID
JOBB=$(db1 "SELECT id FROM print_jobs WHERE order_id = $OID ORDER BY id DESC LIMIT 1")
# Both jobs must have burned their first attempt before
# the printer returns: a job claimed after the printer is
# back prints immediately and would jump the queue (run 1
# evidence — that is the retry design working, not a FIFO
# violation). With both in the same retry window, the due
# order is the placement order.
wait_db "SELECT attempts >= 1 FROM print_jobs WHERE id = $JOBA" t 40 >/dev/null
wait_db "SELECT attempts >= 1 FROM print_jobs WHERE id = $JOBB" t 40 >/dev/null
start_printer
if wait_cap "Order #$OA " 60 && wait_cap "Order #$OB " 60; then
  FA=$(cap_find "Order #$OA ")
  FB=$(cap_find "Order #$OB ")
  [ "$FA" \< "$FB" ] && ok "P-12 earlier order prints before the later one" || ng "P-12 print order ($FA vs $FB)"
else ng "P-12 both queued jobs print"; fi


echo "== KS-06, KS-11..KS-17: the kitchen slip's drawn dish and note lines"
KL=$(create_item $JA "$CAT" "T1 長い $RUN" "Timmur Momo Sadheko (Veg)" 700 10 kitchen)
KS=$(create_item $JA "$CAT" "T1 短い $RUN" "Samosa" 300 10 kitchen)
KN="No onion, no garlic, 玉ねぎ抜きでお願いします"
for FMT in escpos starprnt; do
  db "UPDATE printer_settings SET kitchen_format = '$FMT' WHERE branch_id = $SUITE_BID" >/dev/null
  J=/tmp/t1_pr_ks_$FMT.txt; rm -f $J; TOKEN_K=$(create_table $JA "KS-$FMT-$RUN"); curl -s -c $J -o /dev/null $BASE/t/$TOKEN_K
  cpost $J "/item/$KL/add" "/item/$KL" --data-urlencode "quantity=1" --data-urlencode "note=$KN" >/dev/null
  cpost $J "/item/$KS/add" "/item/$KS" --data-urlencode "quantity=2" >/dev/null
  cpost $J /order /cart >/dev/null
  wait_cap "Table KS-$FMT-$RUN" 25; KSF=$(cap_find "Table KS-$FMT-$RUN")
  [ -n "$KSF" ] && cp "${KSF%.txt}.bin" /tmp/t1_pr_ks_$FMT.bin
  FEED=$([ "$FMT" = "escpos" ] && echo 1d5000cb1b4a2d1d564200 || echo 1b4a141b6403)
  if [ -n "$KSF" ] && cap_drawn "$KSF" dish "Timmur Momo Sadheko" "(Veg) x1" && cap_drawn "$KSF" dish "Samosa x2" \
     && cap_drawn "$KSF" note "  Note: No onion, no garlic," "  玉ねぎ抜きでお願いします" \
     && [ "$(cap_plain "$KSF" | grep -acE -- '-{48}$')" = "3" ] && ! cap_plain "$KSF" | grep -qaE "Samosa|Note" \
     && [ "$(tail -c $((${#FEED} / 2)) "${KSF%.txt}.bin" | od -An -tx1 | tr -d ' \n')" = "$FEED" ]; then
    ok "KS-11..17 $FMT: 'Timmur Momo Sadheko' / '(Veg) x1', 'Samosa x2' and the wrapped note are drawn at their sizes; the rest is printer text; half the feed before the cut"
  else ng "KS-11 $FMT kitchen slip (${KSF:-no capture})"; fi
done
pin_fake_printer

echo "== CS-01..CS-10: staff calls print at the counter (WORKBOOK_CALL_SLIP)"
CSJ=/tmp/t1_pr_cs1.txt; CSJ2=/tmp/t1_pr_cs2.txt
CSTOK=$(create_table $JA "CS-7")
curl -s -c $CSJ -o /dev/null $BASE/t/$CSTOK; curl -s -c $CSJ2 -o /dev/null $BASE/t/$CSTOK
CSSID=$(db1 "SELECT s.id FROM table_sessions s JOIN dining_tables t ON t.id = s.table_id WHERE t.label = 'CS-7' AND s.branch_id = $SUITE_BID ORDER BY s.id DESC LIMIT 1")
CSSID=${CSSID:-0}
cs_call() { cpost "$1" /call-staff /menu --data-urlencode "reason=$2"; }
cs_jobs() { db1 "SELECT count(*) FROM print_jobs WHERE kind = 'staff_call' AND table_session_id = $CSSID"; }
cs_last() { db1 "SELECT id FROM print_jobs WHERE kind = 'staff_call' AND table_session_id = $CSSID ORDER BY id DESC LIMIT 1"; }
cs_open() { db1 "SELECT id FROM staff_calls WHERE table_session_id = $CSSID AND resolved_at IS NULL"; }
# The capture holds the text right after the size command.
cs_sized() { # bin size-byte text
  python3 -c "import sys; sys.exit(0 if b'\x1d\x21' + bytes([int(sys.argv[2], 16)]) + sys.argv[3].encode('shift_jis') + b'\n' in open(sys.argv[1], 'rb').read() else 1)" "$1" "$2" "$3"
}
MARK=$CAP/mark_cs01; touch $MARK
cs_call $CSJ water >/dev/null
CS1=$(cs_last); CSCALL=$(cs_open)
CSBIN=$(wait_new_with $MARK 'STAFF CALL' 25)
CSROW=$(db1 "SELECT target || '/' || (staff_call_id = ${CSCALL:-0}) || '/' || array_to_string(call_reasons, ',') FROM print_jobs WHERE id = ${CS1:-0}")
CSTIME=$(db1 "SELECT to_char(created_at AT TIME ZONE 'Asia/Tokyo', 'YYYY-MM-DD HH24:MI') FROM staff_calls WHERE id = ${CSCALL:-0}")
if [ "$(cs_jobs)" = "1" ] && [ "$CSROW" = "counter/true/water" ] && [ -n "$CSBIN" ] \
   && cs_sized "$CSBIN" 22 "CS-7" && cs_sized "$CSBIN" 11 "お水 / Water" \
   && grep -q "呼出 $CSTIME" "${CSBIN%.bin}.txt" && ! has_kick "$CSBIN"; then
  ok "CS-01 a call prints one counter slip: table at 3x, reason at 2x, its time, no drawer kick"
else ng "CS-01 call slip (jobs $(cs_jobs), row $CSROW, file $CSBIN)"; fi

cs_call $CSJ water >/dev/null; cs_call $CSJ2 water >/dev/null
[ "$(cs_jobs)" = "1" ] && [ "$(cs_open)" = "$CSCALL" ] \
  && ok "CS-02 the same reason again, from either phone, prints nothing" || ng "CS-02 repeated reason (jobs $(cs_jobs))"

MARK=$CAP/mark_cs03; touch $MARK
cs_call $CSJ2 question >/dev/null
CSBIN=$(wait_new_with $MARK 'CALL UPDATE' 25)
if [ "$(cs_jobs)" = "2" ] && [ -n "$CSBIN" ] && cs_sized "$CSBIN" 22 "CS-7" && cs_sized "$CSBIN" 11 "+ 質問 / Question" \
   && grep -q '^  お水 / Water$' "${CSBIN%.bin}.txt" && grep -q "最初の呼出 $CSTIME" "${CSBIN%.bin}.txt"; then
  ok "CS-03 an added reason prints one follow-up: the new reason large, the earlier one and first call time below"
else ng "CS-03 follow-up slip (jobs $(cs_jobs), file $CSBIN)"; fi

for R in cutlery other water cutlery question other; do cs_call $CSJ $R >/dev/null; done
[ "$(cs_jobs)" = "4" ] && [ "$(cs_open)" = "$CSCALL" ] \
  && ok "CS-04 all four reasons and repeats stop at 4 slips for the open call" || ng "CS-04 slip limit (jobs $(cs_jobs))"

CSBAD=$(cs_call $CSJ towel)
[ "$CSBAD" = "400" ] && [ "$(cs_jobs)" = "4" ] \
  && ok "CS-10 an unknown reason is refused and prints nothing" || ng "CS-10 unknown reason ($CSBAD, jobs $(cs_jobs))"
wait_db "SELECT count(*) FROM print_jobs WHERE kind = 'staff_call' AND table_session_id = $CSSID AND status <> 'printed'" 0 30 >/dev/null

# CS-05 and CS-06 share one new call, made with the printer down.
spost $JA "/admin/calls/$CSCALL/resolve" /admin/orders >/dev/null
stop_printer
cs_call $CSJ water >/dev/null
CS5=$(cs_last); CSCALL2=$(cs_open)
if [ "$(cs_jobs)" = "5" ] && [ -n "$CSCALL2" ] && [ "$CSCALL2" != "$CSCALL" ] \
   && [ "$(db1 "SELECT staff_call_id || '/' || array_to_string(call_reasons, ',') FROM print_jobs WHERE id = $CS5")" = "$CSCALL2/water" ]; then
  ok "CS-05 a call after staff resolved the last one is a new call with its own slip"
else ng "CS-05 call after resolve (jobs $(cs_jobs), call $CSCALL2)"; fi
db "UPDATE print_jobs SET attempts = 7, next_attempt_at = now() WHERE id = $CS5" >/dev/null
wait_db "SELECT status FROM print_jobs WHERE id = $CS5" failed 40 >/dev/null
curl -s -b $JA "$BASE/admin/orders" -o /tmp/t1_pr_csboard.html
if [ "$(db1 "SELECT status FROM print_jobs WHERE id = $CS5")" = "failed" ] \
   && grep -q "/admin/print-jobs/$CS5/reprint" /tmp/t1_pr_csboard.html \
   && grep -A3 "#$CS5</td>" /tmp/t1_pr_csboard.html | grep -q '>Staff call<'; then
  ok "CS-06 a failed call slip is listed under Printing problems with Reprint"
else ng "CS-06 failed call slip on the board (status $(db1 "SELECT status FROM print_jobs WHERE id = $CS5"))"; fi

cs_call $CSJ question >/dev/null
start_printer
MARK=$CAP/mark_cs07; touch $MARK
spost $JA "/admin/print-jobs/$CS5/reprint" /admin/orders >/dev/null
CSBIN=$(wait_new_with $MARK '【再印刷】 REPRINT' 25)
CSCOPY=$(db1 "SELECT kind || '/' || staff_call_id || '/' || array_to_string(call_reasons, ',') || '/' || (called_at = (SELECT called_at FROM print_jobs WHERE id = $CS5)) FROM print_jobs WHERE reprint_of = $CS5")
wait_db "SELECT status FROM print_jobs WHERE reprint_of = $CS5" printed 25 >/dev/null
curl -s -b $JA "$BASE/admin/orders" -o /tmp/t1_pr_csboard.html
if [ "$CSCOPY" = "staff_call/$CSCALL2/water/true" ] && [ -n "$CSBIN" ] && cs_sized "$CSBIN" 11 "お水 / Water" \
   && ! grep -q 'Question' "${CSBIN%.bin}.txt" && ! grep -q "/admin/print-jobs/$CS5/reprint" /tmp/t1_pr_csboard.html; then
  ok "CS-07 the reprint prints what the failed slip said, stamped, and clears the problem"
else ng "CS-07 call slip reprint (copy $CSCOPY, file $CSBIN)"; fi

spost $JA "/admin/calls/$CSCALL2/resolve" /admin/orders >/dev/null
CSN=$(cs_jobs)
db "UPDATE printer_settings SET counter_host = NULL, counter_port = NULL, counter_channel = NULL WHERE branch_id = $SUITE_BID" >/dev/null
cs_call $CSJ water >/dev/null
CSCALL3=$(cs_open)
[ -n "$CSCALL3" ] && [ "$(cs_jobs)" = "$CSN" ] \
  && ok "CS-08 with no counter printer the call is saved and nothing is queued" || ng "CS-08 no counter printer (call $CSCALL3, jobs $(cs_jobs), before $CSN)"
pin_fake_printer
spost $JA "/admin/calls/$CSCALL3/resolve" /admin/orders >/dev/null

CSN=$(cs_jobs); CSPIDS=()
for J in $CSJ $CSJ2; do curl -s -b $J "$BASE/menu" -o "$J.page"; done
for J in $CSJ $CSJ2 $CSJ $CSJ2; do
  curl -s -b $J -o /dev/null -X POST "$BASE/call-staff" --data-urlencode "reason=other" --data-urlencode "$CTF=$(csrf "$J.page")" & CSPIDS+=($!)
done
wait "${CSPIDS[@]}"
CSC=$(db1 "SELECT count(*) FROM staff_calls WHERE table_session_id = $CSSID AND resolved_at IS NULL")
[ "$CSC" = "1" ] && [ "$(cs_jobs)" = "$((CSN + 1))" ] \
  && ok "CS-09 four taps at once from two phones make one call and one slip" || ng "CS-09 simultaneous taps (calls $CSC, jobs $(cs_jobs), before $CSN)"

echo "== P-30: the complete receipt (RP-14)"
# Snapshot the profile's receipt fields, set this
# check's values, and restore them afterwards (the
# receipt reads the profile at render time).
P_ADDR=$(db1 "SELECT address FROM shop_profile WHERE branch_id = $SUITE_BID")
P_PHONE=$(db1 "SELECT phone FROM shop_profile WHERE branch_id = $SUITE_BID")
P_INV=$(db1 "SELECT invoice_registration_number FROM shop_profile WHERE branch_id = $SUITE_BID")
db "UPDATE shop_profile SET address = 'T1住所 $RUN', phone = '03-0000-0000', invoice_registration_number = 'T1234567890123' WHERE branch_id = $SUITE_BID" >/dev/null
P8=$(create_item $JA "$CAT" "T1 PrintEight $RUN" "T1 PrintEight EN $RUN" 108 8 kitchen)
J=/tmp/t1_pr_c30.txt; new_session_order "T1PR30-$RUN" $J $P8 1
cpost $J "/item/$KP/add" "/item/$KP" --data-urlencode "quantity=1" >/dev/null
cpost $J /order /cart >/dev/null
spost $JA "/admin/billing/$SID/start" "/admin/billing/$SID" >/dev/null
spost $JA "/admin/billing/$SID/pay" "/admin/billing/$SID" \
  --data-urlencode "method=cash" --data-urlencode "tendered_yen=1000" >/dev/null
# The capture is found by content, not by count: the
# fake printer restarts its connection numbering when
# P-12 restarts it, so the file count does not grow
# (run evidence: the receipt overwrote conn_0005).
# The registration line exists on no other receipt. The bill
# slip (お会計票) printed at Start billing carries the same
# shop header, so the receipt is the capture with both the
# registration line and 領収書.
NEWBIN=""
i=0
while [ $i -lt 30 ]; do
  NEWBIN=$(grep -l '登録番号 T1234567890123' "$CAP"/conn_*.txt 2>/dev/null | xargs -r grep -l '領収書' | head -1)
  [ -n "$NEWBIN" ] && break
  sleep 1; i=$((i+1))
done
NEWTXT="$NEWBIN"
db "UPDATE shop_profile SET address = '$P_ADDR', phone = '$P_PHONE', invoice_registration_number = '$P_INV' WHERE branch_id = $SUITE_BID" >/dev/null
if [ -n "$NEWBIN" ] && grep -q "T1住所 $RUN" "$NEWTXT" && grep -q '03-0000-0000' "$NEWTXT" && grep -q '登録番号 T1234567890123' "$NEWTXT"; then
  ok "P-30 receipt header prints address, phone and registration number"
else ng "P-30 receipt header (file: $NEWBIN)"; fi
# DV-2: the reduced-eligible item was ordered at a table, so it
# is eaten in at 10% and the receipt carries no reduced-rate
# marker. The marker on a genuine 8% line is TX-06 (tax suite).
if [ -n "$NEWBIN" ] && cap_drawn "$NEWTXT" item 48 "T1 PrintEight $RUN" "×1" "￥108" \
   && ! cap_drawn "$NEWTXT" item 48 "T1 PrintEight $RUN" "×1 ※" "￥108" && ! grep -q '※は軽減税率対象です' "$NEWTXT"; then
  ok "P-30 a reduced-eligible item eaten in prints without the 8% marker or footnote"
else ng "P-30 reduced-rate marker absent on an eat-in line"; fi
if [ -n "$NEWBIN" ] && grep -q 'お預かり' "$NEWTXT" && grep -q '￥1,000' "$NEWTXT" && grep -q 'お釣り' "$NEWTXT" && grep -q '￥292' "$NEWTXT"; then
  ok "P-30 tendered and change both print (1000 tendered, 292 change on a 708 bill)"
else ng "P-30 tendered/change lines"; fi

echo "== BS-01..BS-06: the bill slip (お会計票) on bill request"
yen() { python3 -c "import sys; print('￥{:,}'.format(int(sys.argv[1])))" "$1"; }
bill_jobs() { db1 "SELECT count(*) FROM print_jobs WHERE table_session_id = $SID AND kind = 'bill'"; }
J=/tmp/t1_pr_bs1.txt; new_session_order "T1PRBS1-$RUN" $J $KP 2
MARK=$CAP/mark_bs01; touch $MARK
cpost $J /bill/request /bill >/dev/null
BJ1=$(db1 "SELECT id FROM print_jobs WHERE table_session_id = $SID AND kind = 'bill' ORDER BY id LIMIT 1")
TGT=$(db1 "SELECT target FROM print_jobs WHERE id = ${BJ1:-0}")
if [ "$(db1 "SELECT status FROM table_sessions WHERE id = $SID")" = "bill_requested" ] && [ "$(bill_jobs)" = "1" ] && [ "$TGT" = "counter" ] \
   && [ "$(db1 "SELECT count(*) FROM print_jobs WHERE table_session_id = $SID")" = "1" ]; then
  ok "BS-01 a guest bill request queues exactly one bill job, for the counter station"
else ng "BS-01 bill job on guest request (bill jobs $(bill_jobs), target $TGT)"; fi
FROZEN=$(db1 "SELECT frozen_total_yen FROM table_sessions WHERE id = $SID")
FT=$(yen "$FROZEN")
SLIP=$(wait_new_with $MARK 'お会計票' 25)
STXT="${SLIP%.bin}.txt"
if [ -n "$SLIP" ] && grep -q "合計.*$FT" "$STXT" && cap_drawn "$STXT" item 48 "T1 PrintKitchen $RUN" "×2" "￥1,200" && grep -q "テーブル T1PRBS1-$RUN" "$STXT" \
   && grep -q '内消費税' "$STXT" && ! grep -q '領収書' "$STXT" && ! grep -q 'お預かり' "$STXT" && ! grep -q 'お釣り' "$STXT"; then
  ok "BS-02 the served slip reads お会計票 with the frozen total $FT, items and tax, and no 領収書 or payment lines"
else ng "BS-02 bill slip content (file: $SLIP, frozen $FT)"; fi
if [ -n "$SLIP" ] && ! has_kick "$SLIP" && ! has_star_kick "$SLIP"; then
  ok "BS-02 the bill slip carries no drawer-kick sequence"
else ng "BS-02 bill slip has no drawer kick (file: $SLIP)"; fi
wait_db "SELECT status FROM print_jobs WHERE id = ${BJ1:-0}" printed 25 >/dev/null \
  && ok "BS-02 the bill job is recorded printed" || ng "BS-02 bill job recorded printed"

echo "== BS-03: a refreeze after an unlock queues a fresh slip with the new total"
spost $JA "/admin/billing/$SID/unlock" "/admin/billing/$SID" --data-urlencode "reason=suite unlock" >/dev/null
cpost $J "/item/$KC/add" "/item/$KC" --data-urlencode "quantity=1" >/dev/null
cpost $J /order /cart >/dev/null
MARK=$CAP/mark_bs03; touch $MARK
cpost $J /bill/request /bill >/dev/null
FROZEN2=$(db1 "SELECT frozen_total_yen FROM table_sessions WHERE id = $SID")
FT2=$(yen "$FROZEN2")
SLIP2=$(wait_new_with $MARK "合計.*$FT2" 25)
if [ "$(bill_jobs)" = "2" ] && [ "$FROZEN2" -gt "$FROZEN" ] && [ -n "$SLIP2" ] && grep -q 'お会計票' "${SLIP2%.bin}.txt" \
   && cap_drawn "$SLIP2" item 48 "T1 PrintCounter $RUN" "×1" "￥250"; then
  ok "BS-03 the refreeze queued a second slip showing the new frozen total $FT2 (was $FT)"
else ng "BS-03 refreeze slip (bill jobs $(bill_jobs), totals $FROZEN -> $FROZEN2, file $SLIP2)"; fi

echo "== BS-04: the staff 伝票印刷 button queues one more slip"
curl -s -b $JA "$BASE/admin/billing/$SID" -o /tmp/t1_pr_bs4.html
if grep -q "action=\"/admin/billing/$SID/bill-slip\"" /tmp/t1_pr_bs4.html \
   && grep -A1 "/admin/billing/$SID/bill-slip\" hx-post" /tmp/t1_pr_bs4.html | grep -q 'hx-disabled-elt="button\[type=submit\]"'; then
  ok "BS-04 the bill_requested billing page offers the bill-slip button (disables in flight)"
else ng "BS-04 bill-slip button on the billing page"; fi
MARK=$CAP/mark_bs04; touch $MARK
CODE=$(spost $JA "/admin/billing/$SID/bill-slip" "/admin/billing/$SID")
BJ3=$(db1 "SELECT id FROM print_jobs WHERE table_session_id = $SID AND kind = 'bill' ORDER BY id DESC LIMIT 1")
AUD=$(db1 "SELECT count(*) FROM staff_audit_logs WHERE action = 'print.bill_slip' AND target_id = ${BJ3:-0}")
if [ "$(bill_jobs)" = "3" ] && [ "$AUD" = "1" ] && wait_new_with $MARK "合計.*$FT2" 25 >/dev/null; then
  ok "BS-04 the button queued exactly one more bill job (#$BJ3, audited) and it printed the same frozen total"
else ng "BS-04 staff bill slip (http $CODE, bill jobs $(bill_jobs), audit $AUD)"; fi

echo "== BS-05: the generic reprint path reprints a bill slip as a bill slip"
MARK=$CAP/mark_bs05; touch $MARK
spost $JA "/admin/print-jobs/$BJ3/reprint" "/admin/orders" >/dev/null
BJ4=$(db1 "SELECT id FROM print_jobs WHERE table_session_id = $SID AND kind = 'bill' AND id > ${BJ3:-0} ORDER BY id DESC LIMIT 1")
NREP=$(db1 "SELECT count(*) FROM print_jobs WHERE table_session_id = $SID AND kind = 'reprint'")
if [ -n "$BJ4" ] && [ "$NREP" = "0" ] && wait_db "SELECT status FROM print_jobs WHERE id = $BJ4" printed 25 >/dev/null \
   && wait_new_with $MARK "合計.*$FT2" 25 >/dev/null; then
  ok "BS-05 /admin/print-jobs/$BJ3/reprint queued bill-kind job #$BJ4, which printed the slip"
else ng "BS-05 bill slip reprint (new job $BJ4, reprint-kind rows $NREP)"; fi

echo "== BS-06: no counter printer, no bill job"
db "UPDATE printer_settings SET counter_host = '' WHERE branch_id = $SUITE_BID" >/dev/null
J=/tmp/t1_pr_bs6.txt; new_session_order "T1PRBS6-$RUN" $J $KP 1
cpost $J /bill/request /bill >/dev/null
ST38=$(db1 "SELECT status FROM table_sessions WHERE id = $SID")
NB38=$(bill_jobs)
spost $JA "/admin/billing/$SID/bill-slip" "/admin/billing/$SID" >/dev/null
NB38B=$(bill_jobs)
pin_fake_printer
if [ "$ST38" = "bill_requested" ] && [ "$NB38" = "0" ] && [ "$NB38B" = "0" ]; then
  ok "BS-06 with the counter station unconfigured the bill still freezes, and neither the request nor the button queues a job"
else ng "BS-06 unconfigured counter (session $ST38, bill jobs $NB38 then $NB38B)"; fi

echo "== FR-01..FR-05: the formal receipt"
formal_jobs() { db1 "SELECT count(*) FROM print_jobs WHERE table_session_id = $SID AND kind = 'formal_receipt'"; }
formal_rows() { db1 "SELECT count(*) FROM formal_receipts WHERE table_session_id = $SID"; }
has_logo_raster() { python3 -c "import sys; sys.exit(0 if b'\x1d\x76\x30\x00' in open(sys.argv[1],'rb').read() else 1)" "$1"; }
J=/tmp/t1_pr_fr1.txt; new_session_order "T1PRFR1-$RUN" $J $KP 2
FR_SID=$SID  # FR-05 reprints this session's formal receipt (FN-18)
spost $JA "/admin/billing/$SID/start" "/admin/billing/$SID" >/dev/null
spost $JA "/admin/billing/$SID/pay" "/admin/billing/$SID" \
  --data-urlencode "method=cash" --data-urlencode "tendered_yen=2000" >/dev/null
FTOT=$(db1 "SELECT frozen_total_yen FROM table_sessions WHERE id = $SID")
FAMT=$(yen "$FTOT")
MARK=$CAP/mark_fr01; touch $MARK
spost $JA "/admin/billing/$SID/formal-receipt" "/admin/billing/$SID" \
  --data-urlencode "recipient_name=T1法人 $RUN" --data-urlencode "description=お食事代" >/dev/null
sleep 0.2
FJ1=$(db1 "SELECT id FROM print_jobs WHERE table_session_id = $SID AND kind = 'formal_receipt' ORDER BY id LIMIT 1")
FR1=$(db1 "SELECT id FROM formal_receipts WHERE table_session_id = $SID ORDER BY id LIMIT 1")
LINK=$(db1 "SELECT formal_receipt_id FROM print_jobs WHERE id = ${FJ1:-0}")
AMT=$(db1 "SELECT amount_yen FROM formal_receipts WHERE id = ${FR1:-0}")
RECIP=$(db1 "SELECT recipient_name FROM formal_receipts WHERE id = ${FR1:-0}")
AUD=$(db1 "SELECT count(*) FROM staff_audit_logs WHERE action = 'print.formal_receipt' AND target_id = ${FJ1:-0}")
if [ "$(formal_jobs)" = "1" ] && [ "$(formal_rows)" = "1" ] && [ "$LINK" = "$FR1" ] && [ "$AMT" = "$FTOT" ] && [ "$RECIP" = "T1法人 $RUN" ] && [ "$AUD" = "1" ]; then
  ok "FR-01 issuing queues one formal job linked to a stored record for the settled total $FAMT (audited)"
else ng "FR-01 formal issue (jobs $(formal_jobs), rows $(formal_rows), link $LINK vs $FR1, amount $AMT vs $FTOT, recipient $RECIP, audit $AUD)"; fi
FCAP=$(wait_new_with $MARK '上記正に領収いたしました' 25)
FTXT="${FCAP%.bin}.txt"
if [ -n "$FCAP" ] && grep -q '領収書' "$FTXT" && grep -q "T1法人 $RUN 様" "$FTXT" && grep -q "金 $FAMT ―" "$FTXT" \
   && grep -q '但し お食事代 として' "$FTXT" && grep -q '内消費税' "$FTXT" && ! grep -q '（再発行）' "$FTXT"; then
  ok "FR-02 the formal paper carries recipient, amount $FAMT, description and tax, with no reissue mark"
else ng "FR-02 formal content (file: $FCAP)"; fi
if [ -n "$FCAP" ] && has_logo_raster "$FCAP"; then
  ok "FR-02 the formal paper carries the logo as raster graphics"
else ng "FR-02 formal logo raster (file: $FCAP)"; fi
if [ -n "$FCAP" ] && ! has_kick "$FCAP" && ! has_star_kick "$FCAP"; then
  ok "FR-02 the formal paper carries no drawer kick"
else ng "FR-02 formal receipt has no drawer kick (file: $FCAP)"; fi
wait_db "SELECT status FROM print_jobs WHERE id = ${FJ1:-0}" printed 25 >/dev/null \
  && ok "FR-02 the formal job is recorded printed" || ng "FR-02 formal job recorded printed"

echo "== FR-03: a second issue is a new record, printed as a reissue"
MARK=$CAP/mark_fr03; touch $MARK
spost $JA "/admin/billing/$SID/formal-receipt" "/admin/billing/$SID" \
  --data-urlencode "recipient_name=" --data-urlencode "description=" >/dev/null
FCAP2=$(wait_new_with $MARK '（再発行）' 25)
if [ "$(formal_rows)" = "2" ] && [ "$(formal_jobs)" = "2" ] && [ -n "$FCAP2" ] && grep -q '上様' "${FCAP2%.bin}.txt" && grep -q '但し お食事代 として' "${FCAP2%.bin}.txt"; then
  ok "FR-03 the second issue stored a second record, printed （再発行）, blank recipient as 上様 and the default description"
else ng "FR-03 reissue (rows $(formal_rows), jobs $(formal_jobs), file $FCAP2)"; fi

echo "== FR-04: an unsettled bill refuses the formal receipt"
J=/tmp/t1_pr_fr4.txt; new_session_order "T1PRFR4-$RUN" $J $KP 1
cpost $J /bill/request /bill >/dev/null
spost $JA "/admin/billing/$SID/formal-receipt" "/admin/billing/$SID" \
  --data-urlencode "recipient_name=T1法人 $RUN" --data-urlencode "description=お食事代" >/dev/null
if [ "$(formal_rows)" = "0" ] && [ "$(formal_jobs)" = "0" ]; then
  ok "FR-04 a bill_requested session stores no record and queues no formal job"
else ng "FR-04 unsettled refusal (rows $(formal_rows), jobs $(formal_jobs))"; fi

echo "== FR-05: the generic reprint path reprints a formal receipt as a formal receipt"
SIDKEEP=$SID
J=/tmp/t1_pr_fr5.txt; new_session_order "T1PRFR5-$RUN" $J $KP 1
NEWSID=$SID; SID=$FR_SID
MARK=$CAP/mark_fr05; touch $MARK
spost $JA "/admin/print-jobs/$FJ1/reprint" "/admin/orders" >/dev/null
FJ2=$(db1 "SELECT id FROM print_jobs WHERE table_session_id = $SID AND kind = 'formal_receipt' AND id > ${FJ1:-0} ORDER BY id DESC LIMIT 1")
LINK2=$(db1 "SELECT formal_receipt_id || '/' || reprint_of FROM print_jobs WHERE id = ${FJ2:-0}")
FCAP5=$(wait_new_with $MARK '【再印刷】' 25)
if [ -n "$FJ2" ] && [ "$LINK2" = "$FR1/$FJ1" ] && wait_db "SELECT status FROM print_jobs WHERE id = $FJ2" printed 25 >/dev/null \
   && [ -n "$FCAP5" ] && grep -q '上記正に領収いたしました' "${FCAP5%.bin}.txt"; then
  ok "FR-05 /admin/print-jobs/$FJ1/reprint queued formal job #$FJ2 for the same record and the original, which printed"
else ng "FR-05 formal reprint (new job $FJ2, link $LINK2 vs $FR1/$FJ1)"; fi
[ -n "$FCAP5" ] && grep -q '（再発行）' "${FCAP5%.bin}.txt" \
  && ok "SF-19 the formal copy is stamped 【再印刷】 and （再発行）: never a second original" \
  || ng "SF-19 formal copy stamps (file: $FCAP5)"
SID=$NEWSID

echo "== TQ-01..TQ-07: a table's QR on the shop printer"
# The link is held in memory only: the page carries a print
# ticket, the job row carries no link (workbook
# WORKBOOK_TABLE_QR_PRINT.md). Regenerate-all (TQ-04) is not
# run here: on branch 1 it would void the shop's real table QRs.
qr_page_ticket() { grep -o 'name="ticket" value="[0-9a-f]*"' "$1" | head -1 | sed 's/.*value="//;s/"$//'; }
qr_jobs() { db1 "SELECT count(*) FROM print_jobs WHERE kind = 'table_qr' AND id > $QMARK"; }
create_table $JA "T1PRQR-$RUN" >/dev/null
QTID=$(db1 "SELECT id FROM dining_tables WHERE label = 'T1PRQR-$RUN' ORDER BY id DESC LIMIT 1")
MARK=$CAP/mark_pq01; touch $MARK
spost $JA "/admin/tables/$QTID/regenerate" /admin/tables >/dev/null
PQCAP=$(wait_new_with $MARK "テーブル T1PRQR-$RUN" 25)
QMARK=$(db1 "SELECT coalesce(max(id), 0) FROM print_jobs")
curl -s -b $JA $BASE/admin/tables -o /tmp/t1_pr_tq.html
QWANT=$(db1 "SELECT token_hash FROM dining_tables WHERE id = $QTID")
QTOK=""
for tok in $(grep -o '/t/[a-f0-9]\{64\}' /tmp/t1_pr_tq.html | sed 's|/t/||' | sort -u); do
  [ "$(printf %s "$tok" | sha256sum | cut -d' ' -f1)" = "$QWANT" ] && QTOK=$tok
done
QTICKET=$(qr_page_ticket /tmp/t1_pr_tq.html)
QBASE=$(grep -E '^public_base_url' "$ROOT/config.toml" | sed 's/.*= *"//;s/"$//;s:/$::')
QURL="$QBASE/t/$QTOK"
if [ -n "$QTOK" ] && [ -n "$QTICKET" ] && grep -q 'action="/admin/tables/print-qr"' /tmp/t1_pr_tq.html \
   && grep -q '<option value="counter" selected>' /tmp/t1_pr_tq.html \
   && grep -q 'action="/admin/tables/print-qr".*hx-disabled-elt="find button\[type=submit\]"' /tmp/t1_pr_tq.html; then
  ok "TQ-00 the one-time panel offers Print on printer, receipt printer selected, disabling in flight"
else ng "TQ-00 print form on the panel (token ${QTOK:0:8}, ticket ${QTICKET:0:8})"; fi
[ -n "$QTOK" ] && [ -n "$PQCAP" ] && grep -qaF "$QURL" "$PQCAP" \
  && ok "PQ-03 Print QR alone printed the slip, holding the new link" || ng "PQ-03 one-click slip (token ${QTOK:0:8}, capture $PQCAP)"
AMARK=$(db1 "SELECT coalesce(max(id), 0) FROM staff_audit_logs")
MARK=$CAP/mark_tq01; touch $MARK
spost $JA /admin/tables/print-qr /admin/tables --data-urlencode "ticket=$QTICKET" >/dev/null
QJ1=$(db1 "SELECT id FROM print_jobs WHERE kind = 'table_qr' AND id > $QMARK ORDER BY id LIMIT 1")
QCAP=$(wait_new_with $MARK "テーブル T1PRQR-$RUN" 25)
if [ "$(qr_jobs)" = "1" ] && [ "$(db1 "SELECT target FROM print_jobs WHERE id = ${QJ1:-0}")" = "counter" ] && [ -n "$QCAP" ] \
   && python3 -c "import sys; b=open(sys.argv[1],'rb').read(); u=sys.argv[2].encode(); n=len(u)+3; sys.exit(0 if bytes([0x1D,0x28,0x6B,n%256,n//256,0x31,0x50,0x30])+u in b else 1)" "$QCAP" "$QURL" \
   && grep -q 'Scan with your phone' "${QCAP%.bin}.txt" && ! has_kick "$QCAP"; then
  ok "TQ-01 the default prints one slip at the receipt printer: label, native QR of $QBASE/t/<new token>, scan lines, no kick"
else ng "TQ-01 default print (jobs $(qr_jobs), job $QJ1, capture $QCAP)"; fi
spost $JA /admin/tables/print-qr /admin/tables --data-urlencode "ticket=$QTICKET" --data-urlencode "station=kitchen" >/dev/null
QJ2=$(db1 "SELECT id FROM print_jobs WHERE kind = 'table_qr' AND id > ${QJ1:-0} ORDER BY id LIMIT 1")
if [ "$(qr_jobs)" = "2" ] && [ "$(db1 "SELECT target FROM print_jobs WHERE id = ${QJ2:-0}")" = "kitchen" ] \
   && wait_db "SELECT status FROM print_jobs WHERE id = ${QJ2:-0}" printed 25 >/dev/null; then
  ok "TQ-02 choosing the kitchen printer queues the slip there, and it prints"
else ng "TQ-02 kitchen station (jobs $(qr_jobs), job $QJ2)"; fi
# The row's htmx answer opens with a bare <tr>: the panel must sit in
# a <template>, or the browser empties its print form (TQ-12).
spost $JA "/admin/tables/$QTID/regenerate" /admin/tables -H 'HX-Request: true' >/dev/null
Q12=$(tr -d '\n' < /tmp/t1_pr_sresp.html | grep -o '<template><div id="table-flash" hx-swap-oob="innerHTML">.*</template>')
if grep -q "<tr id=\"table-row-$QTID\"" /tmp/t1_pr_sresp.html \
   && [[ "$Q12" == *'action="/admin/tables/print-qr"'*'name="csrf_token"'*'name="ticket" value="'* ]]; then
  ok "TQ-12 the regenerated row's answer carries the print panel in a template, its form with token and ticket"
else ng "TQ-12 print panel in the row's htmx answer"; fi
LEAK=$(db1 "SELECT (SELECT count(*) FROM print_jobs p WHERE row_to_json(p)::text LIKE '%$QTOK%') + (SELECT count(*) FROM staff_audit_logs a WHERE row_to_json(a)::text LIKE '%$QTOK%')")
AUDQ=$(db1 "SELECT string_agg(detail, ',' ORDER BY id) FROM staff_audit_logs WHERE action = 'tables.print_qr' AND id > $AMARK")
if [ -n "$QTOK" ] && [ "$LEAK" = "0" ] && [ "$AUDQ" = "1 to counter,1 to kitchen,1 to counter" ]; then
  ok "TQ-03 no print_jobs or audit row holds the token; the audit rows carry only count and station"
else ng "TQ-03 token leak check (rows with token $LEAK, audit rows $AUDQ)"; fi
MARK=$CAP/mark_tq05; touch $MARK
spost $JA "/admin/print-jobs/${QJ1:-0}/reprint" /admin/orders >/dev/null
QJ5=$(db1 "SELECT id FROM print_jobs WHERE reprint_of = ${QJ1:-0} ORDER BY id DESC LIMIT 1")
if [ -n "$QJ5" ] && [ "$(db1 "SELECT kind FROM print_jobs WHERE id = $QJ5")" = "table_qr" ] \
   && wait_db "SELECT status FROM print_jobs WHERE id = $QJ5" printed 25 >/dev/null \
   && wait_new_with $MARK "テーブル T1PRQR-$RUN" 25 >/dev/null; then
  ok "TQ-05 a reprint of the slip is a table_qr job (#$QJ5) and prints the same QR"
else ng "TQ-05 table QR reprint (copy $QJ5)"; fi
N6=$(qr_jobs)
spost $JA /admin/tables/print-qr /admin/tables --data-urlencode "ticket=00000000000000000000000000000000" >/dev/null
[ "$(qr_jobs)" = "$N6" ] && ok "TQ-06 an unknown ticket queues nothing" || ng "TQ-06 unknown ticket"
db "UPDATE printer_settings SET counter_host = '' WHERE branch_id = $SUITE_BID" >/dev/null
spost $JA /admin/tables/print-qr /admin/tables --data-urlencode "ticket=$QTICKET" -H 'HX-Request: true' >/dev/null
N7=$(qr_jobs)
pin_fake_printer
if [ "$N7" = "$N6" ] && grep -q 'form-error' /tmp/t1_pr_sresp.html; then
  ok "TQ-07 with no receipt printer set up nothing is queued and the answer is an error"
else ng "TQ-07 unconfigured counter (jobs $N6 -> $N7)"; fi

# --- UX Wave 1, Batch A: today's print failures first (UX-K7) ---
# A fixture branch keeps the counts exact (it has no printer
# of its own, as SA-9's fixture branch); the jobs and their
# copies are deleted at the end.
echo "== setup: PRN Annex branch for UW1-34..37"
spost $JA /admin/branches /admin/branches/new \
  --data-urlencode "name=PRN Annex" --data-urlencode "name_en=PRN Annex" \
  --data-urlencode "address=" --data-urlencode "phone=" --data-urlencode "display_order=91" >/dev/null
PB=$(db1 "SELECT id FROM branches WHERE name = 'PRN Annex' ORDER BY id DESC LIMIT 1")
spost $JA /admin/branch /admin --data-urlencode "branch_id=$PB" >/dev/null
[ -n "$PB" ] && ok "setup: fixture branch $PB" || ng "setup: fixture branch"

echo "== TQ-04: regenerate all, then print one table or all of them (fixture branch)"
# On the fixture branch, never branch 1: regenerating all there
# would void the shop's real table QRs. The annex gets a printer
# row for this check only (emptied again before UW1, which needs none).
create_table $JA "T1PRQA-$RUN" >/dev/null
create_table $JA "T1PRQB-$RUN" >/dev/null
db "INSERT INTO printer_settings (id, branch_id, kitchen_channel, kitchen_host, kitchen_port, kitchen_format, counter_channel, counter_host, counter_port, counter_format) VALUES ((SELECT max(id) + 1 FROM printer_settings), $PB, 'tcp', '127.0.0.1', 9100, 'escpos', 'tcp', '127.0.0.1', 9100, 'escpos') ON CONFLICT (branch_id) DO UPDATE SET kitchen_channel = EXCLUDED.kitchen_channel, kitchen_host = EXCLUDED.kitchen_host, kitchen_port = EXCLUDED.kitchen_port, kitchen_format = EXCLUDED.kitchen_format, counter_channel = EXCLUDED.counter_channel, counter_host = EXCLUDED.counter_host, counter_port = EXCLUDED.counter_port, counter_format = EXCLUDED.counter_format" >/dev/null
# The regenerate-all form's own ticket, posted with the CSRF
# token of the same page: re-fetching the page (as spost does)
# would issue a fresh ticket.
curl -s -b $JA $BASE/admin/tables -o /tmp/t1_pr_tq4.html
FT=$(tr -d '\n' < /tmp/t1_pr_tq4.html | grep -o 'action="/admin/tables/regenerate-all".\{0,400\}' | grep -o 'name="form_ticket" value="[^"]*"' | head -1 | sed 's/.*value="//;s/"$//')
curl -s -b $JA -c $JA -o /dev/null -X POST $BASE/admin/tables/regenerate-all --data-urlencode "form_ticket=$FT" \
  --data-urlencode "confirm_name=PRN Annex" --data-urlencode "$CTF=$(csrf /tmp/t1_pr_tq4.html)"
curl -s -b $JA $BASE/admin/tables/qr -o /tmp/t1_pr_tq4s.html
Q4T=$(qr_page_ticket /tmp/t1_pr_tq4s.html)
NONE=$(grep -c 'name="only" value="' /tmp/t1_pr_tq4s.html)
L1=$(grep -o '<h1 class="admin-h1">[^<]*</h1>' /tmp/t1_pr_tq4s.html | sed -n 2p | sed 's/<[^>]*>//g')
L0=$(grep -o '<h1 class="admin-h1">[^<]*</h1>' /tmp/t1_pr_tq4s.html | sed -n 1p | sed 's/<[^>]*>//g')
if [ -n "$Q4T" ] && [ "$NONE" = "2" ] && grep -q "Print all tables on printer" /tmp/t1_pr_tq4s.html && grep -q "Print $L1 only" /tmp/t1_pr_tq4s.html; then
  ok "TQ-04 the all-tables sheet offers Print all tables plus one Print <table> only form per table (2)"
else ng "TQ-04 all-tables sheet forms (ticket ${Q4T:0:8}, per-table forms $NONE, labels $L0/$L1)"; fi
Q4M=$(db1 "SELECT coalesce(max(id), 0) FROM print_jobs")
MARK=$CAP/mark_tq04a; touch $MARK
spost $JA /admin/tables/print-qr /admin/tables --data-urlencode "ticket=$Q4T" --data-urlencode "only=1" >/dev/null
N1=$(db1 "SELECT count(*) FROM print_jobs WHERE kind = 'table_qr' AND id > $Q4M")
C1=$(wait_new_with $MARK "テーブル $L1" 25)
if [ "$N1" = "1" ] && [ -n "$C1" ] && ! grep -q "テーブル $L0" "${C1%.bin}.txt"; then
  ok "TQ-04 printing one table queues exactly its slip ($L1)"
else ng "TQ-04 one table (jobs $N1, capture $C1)"; fi
MARK=$CAP/mark_tq04b; touch $MARK
spost $JA /admin/tables/print-qr /admin/tables --data-urlencode "ticket=$Q4T" >/dev/null
N2=$(db1 "SELECT count(*) FROM print_jobs WHERE kind = 'table_qr' AND id > $Q4M")
if [ "$N2" = "3" ] && wait_new_with $MARK "テーブル $L0" 25 >/dev/null && wait_new_with $MARK "テーブル $L1" 25 >/dev/null; then
  ok "TQ-04 printing all queues one slip per table, each with its own label"
else ng "TQ-04 print all (jobs $N2)"; fi
spost $JA /admin/tables/print-qr /admin/tables --data-urlencode "ticket=$Q4T" --data-urlencode "only=7" >/dev/null
[ "$(db1 "SELECT count(*) FROM print_jobs WHERE kind = 'table_qr' AND id > $Q4M")" = "3" ] \
  && ok "TQ-04 a table position outside the ticket queues nothing" || ng "TQ-04 out-of-range position"
wait_db "SELECT count(*) FROM print_jobs WHERE branch_id = $PB AND status IN ('pending', 'claimed')" 0 25 >/dev/null
db "DELETE FROM print_jobs WHERE branch_id = $PB AND kind = 'table_qr'" >/dev/null
# Back to the empty row every branch is born with (FN-1): unconfigured.
db "UPDATE printer_settings SET kitchen_channel = NULL, kitchen_host = NULL, kitchen_port = NULL, kitchen_format = NULL, counter_channel = NULL, counter_host = NULL, counter_port = NULL, counter_format = NULL WHERE branch_id = $PB" >/dev/null
pboard() { curl -s -b $JA $BASE/admin/orders | tr -d '\n' > /tmp/t1_pr_uw.html; }
fail_job() { # created_at expression -> id
  db1 "INSERT INTO print_jobs (target, kind, status, branch_id, attempts, last_error, created_at) VALUES ('kitchen', 'kitchen', 'failed', $PB, 8, 'UW1 connect refused', $1) RETURNING id"
}

echo "== UW1-35: a failure from yesterday only: no banner, listed under Earlier (1)"
JY=$(fail_job "now() - interval '1 day'")
pboard
EARLY=$(grep -o '<details class="print-earlier">.*</details>' /tmp/t1_pr_uw.html)
if ! grep -q 'print-today' /tmp/t1_pr_uw.html && ! grep -q 'reprint-today' /tmp/t1_pr_uw.html \
   && echo "$EARLY" | grep -q '<summary[^>]*>Earlier (1)</summary>' && echo "$EARLY" | grep -q "print-jobs/$JY/reprint"; then
  ok "UW1-35 yesterday's failure (#$JY) sits under a closed Earlier (1), with no red banner"
else ng "UW1-35 earlier-only panel"; fi

echo "== UW1-34: a failure from today shows the red banner with Reprint all"
JT1=$(fail_job "now()")
pboard
if grep -q '<div class="print-today is-alert">' /tmp/t1_pr_uw.html \
   && grep -q '<h2 class="print-today-title" id="print-panel-title">⚠ 1 print job failed today</h2>' /tmp/t1_pr_uw.html \
   && grep -q 'action="/admin/print-jobs/reprint-today".\{0,600\}>Reprint all</button>' /tmp/t1_pr_uw.html \
   && grep -o '<div class="print-today is-alert">.*<details' /tmp/t1_pr_uw.html | grep -q "print-jobs/$JT1/reprint"; then
  ok "UW1-34 today's failure (#$JT1) raises the banner '⚠ 1 print job failed today' with Reprint all"
else ng "UW1-34 today banner"; fi

echo "== UW1-36/37: Reprint all queues one linked, audited reprint per job from today only"
JT2=$(fail_job "now()")
pboard
grep -q '⚠ 2 print jobs failed today' /tmp/t1_pr_uw.html; TWO=$?
N0=$(db1 "SELECT count(*) FROM print_jobs WHERE branch_id = $PB")
spost $JA /admin/print-jobs/reprint-today /admin/orders >/dev/null
COPIES=$(db1 "SELECT string_agg(reprint_of::text || ':' || kind || ':' || status, ',' ORDER BY reprint_of) FROM print_jobs WHERE reprint_of IN ($JT1, $JT2, $JY)")
N1=$(db1 "SELECT count(*) FROM print_jobs WHERE branch_id = $PB")
AUD=$(db1 "SELECT count(*) FROM staff_audit_logs WHERE action = 'print.reprint' AND detail IN ('reprint of job #$JT1', 'reprint of job #$JT2')")
ORIG=$(db1 "SELECT string_agg(status || '/' || (dismissed_at IS NULL)::text, ',' ORDER BY id) FROM print_jobs WHERE id IN ($JT1, $JT2, $JY)")
curl -s -b $JA "$BASE/admin/orders?notice=x" -o /dev/null
pboard
if [ "$TWO" = "0" ] && echo "$COPIES" | grep -qE "^$JT1:reprint:(pending|claimed),$JT2:reprint:(pending|claimed)$" && [ $((N1 - N0)) = "2" ] && [ "$AUD" = "2" ] \
   && [ "$ORIG" = "failed/true,failed/true,failed/true" ] && ! grep -q 'print jobs\? failed today' /tmp/t1_pr_uw.html \
   && ! grep -q 'reprint-today' /tmp/t1_pr_uw.html; then
  ok "UW1-36 two of today's failures: exactly two reprints, each linked to its original, two audit rows; the banner is gone"
else ng "UW1-36 reprint all (two $TWO, copies $COPIES, new jobs $((N1 - N0)), audits $AUD, originals $ORIG)"; fi
EARLY=$(grep -o '<details class="print-earlier">.*</details>' /tmp/t1_pr_uw.html)
if ! db1 "SELECT 1 FROM print_jobs WHERE reprint_of = $JY" | grep -q 1 && echo "$EARLY" | grep -q "print-jobs/$JY/reprint" \
   && echo "$EARLY" | grep -q '<summary[^>]*>Earlier (1)</summary>'; then
  ok "UW1-37 yesterday's failure got no reprint and is still under Earlier (1)"
else ng "UW1-37 yesterday untouched"; fi
LOC=$(curl -s -b $JA -o /dev/null -w '%{redirect_url}' -X POST "$BASE/admin/print-jobs/reprint-today" --data-urlencode "$CTF=$(csrf /tmp/t1_pr_spage.html)")
N2=$(db1 "SELECT count(*) FROM print_jobs WHERE branch_id = $PB")
if [ "$N2" = "$N1" ] && python3 -c "import sys,urllib.parse;sys.exit(0 if 'No failed print jobs today.' in urllib.parse.unquote_plus(sys.argv[1]) else 1)" "$LOC"; then
  ok "UW1-36 a second Reprint all queues nothing and says No failed print jobs today."
else ng "UW1-36 repeat reprint all (jobs $N1 -> $N2, redirect $LOC)"; fi

echo "== UW1-35 (busy day): 21 of today's failures never push the earlier one off the panel"
JB=$(db1 "WITH n AS (INSERT INTO print_jobs (target, kind, status, branch_id, attempts, last_error) SELECT 'kitchen', 'kitchen', 'failed', $PB, 8, 'UW1 busy' FROM generate_series(1, 21) RETURNING id) SELECT string_agg(id::text, ',') FROM n")
pboard
TODAY_ROWS=$(grep -o '<div class="print-today is-alert">.*<details' /tmp/t1_pr_uw.html | grep -o 'print-jobs/[0-9]*/reprint"' | sort -u | wc -l)
EARLY=$(grep -o '<details class="print-earlier">.*</details>' /tmp/t1_pr_uw.html)
if grep -q '⚠ 21 print jobs failed today' /tmp/t1_pr_uw.html && [ "$TODAY_ROWS" = "20" ] \
   && echo "$EARLY" | grep -q '<summary[^>]*>Earlier (1)</summary>' && echo "$EARLY" | grep -q "print-jobs/$JY/reprint"; then
  ok "UW1-35 a busy day (21 today) lists today's newest 20 under the banner and still shows Earlier (1)"
else ng "UW1-35 busy day (today rows $TODAY_ROWS)"; fi
db "DELETE FROM print_jobs WHERE id IN (${JB:-0})" >/dev/null

echo "== cleanup: UW1 fixture jobs removed, branch deactivated"
db "DELETE FROM print_jobs WHERE branch_id = $PB AND reprint_of IN ($JT1, $JT2, $JY)" >/dev/null
db "DELETE FROM print_jobs WHERE branch_id = $PB AND id IN ($JT1, $JT2, $JY)" >/dev/null
spost $JA /admin/branch /admin --data-urlencode "branch_id=$SUITE_BID" >/dev/null
spost $JA "/admin/branches/$PB/active" "/admin/branches/$PB/edit" --data-urlencode "active=0" >/dev/null
[ "$(db1 "SELECT is_active FROM branches WHERE id = $PB")" = "f" ] && [ "$(db1 "SELECT count(*) FROM print_jobs WHERE branch_id = $PB")" = "0" ] \
  && ok "cleanup: fixture jobs removed, PRN Annex deactivated" || ng "cleanup: PRN Annex"

echo "== SF-10: a void slip prints what was refunded (WORKBOOK_SAFETY_FIXES)"
pin_fake_printer
SFA=$(create_item $JA "$CAT" "T1 SFA $RUN" "T1 SFA EN $RUN" 480 10 kitchen)
SFB=$(create_item $JA "$CAT" "T1 SFB $RUN" "T1 SFB EN $RUN" 9570 10 kitchen)
J=/tmp/t1_pr_sf10.txt; new_session_order "T1PRSF10-$RUN" $J $SFA 1
cpost $J "/item/$SFB/add" "/item/$SFB" --data-urlencode "quantity=1" >/dev/null
cpost $J /order /cart >/dev/null
spost $JA "/admin/billing/$SID/start" "/admin/billing/$SID" >/dev/null
spost $JA "/admin/billing/$SID/discount" "/admin/billing/$SID" \
  --data-urlencode "kind=yen" --data-urlencode "value=500" --data-urlencode "label=" >/dev/null
spost $JA "/admin/billing/$SID/pay" "/admin/billing/$SID" --data-urlencode "method=card_external" >/dev/null
SFPAY=$(db1 "SELECT id FROM payments WHERE table_session_id = $SID AND status = 'captured' ORDER BY id LIMIT 1")
SFLINE=$(db1 "SELECT oi.id FROM order_items oi JOIN orders o ON o.id = oi.order_id WHERE o.table_session_id = $SID AND oi.item_id = $SFA LIMIT 1")
spost $JA "/admin/billing/$SID/refund" "/admin/billing/$SID" --data-urlencode "payment_id=$SFPAY" \
  --data-urlencode "qty_$SFLINE=1" --data-urlencode "reason=SF10 return $RUN" >/dev/null
SFRET=$(db1 "SELECT amount_yen FROM refunds WHERE table_session_id = $SID AND kind = 'return'")
MARK=$CAP/mark_sf10; touch $MARK
spost $JA "/admin/billing/$SID/void" "/admin/billing/$SID" --data-urlencode "reason=SF10 void $RUN" >/dev/null
SFVOID=$(db1 "SELECT COALESCE(sum(amount_yen),0) FROM refunds WHERE table_session_id = $SID AND kind = 'void'")
SFCAP=$(wait_new_with $MARK "理由: SF10 void $RUN" 25)
SFTXT="${SFCAP%.bin}.txt"
[ "$(db1 "SELECT frozen_total_yen FROM table_sessions WHERE id = $SID")" = "9550" ] && [ "$SFRET" = "456" ] && [ "$SFVOID" = "9094" ] \
  && ok "SF-10 ¥10,050 less ¥500 = ¥9,550: the ¥480 line returns its discounted ¥456, the void refunds the other ¥9,094" \
  || ng "SF-10 amounts (frozen $(db1 "SELECT frozen_total_yen FROM table_sessions WHERE id = $SID"), return $SFRET, void $SFVOID)"
if [ -n "$SFCAP" ] && grep -q "T1 SFB $RUN" "$SFTXT" && ! grep -q "T1 SFA $RUN" "$SFTXT" \
   && grep -q '返金合計.*￥9,094' "$SFTXT" && grep -q '10%対象.*￥9,094' "$SFTXT" && grep -q '内消費税 ￥826' "$SFTXT"; then
  ok "SF-10 the void slip lists only the unreturned line, ¥9,094 at 10% with tax included ¥826"
else ng "SF-10 void slip content (file: $SFCAP)"; fi

echo "== SF-20: a refund slip reprints as that refund slip (WORKBOOK_SAFETY_FIXES)"
RJOB20=$(db1 "SELECT j.id FROM print_jobs j JOIN refunds r ON r.id = j.refund_id WHERE r.table_session_id = $SID AND r.kind = 'void' ORDER BY j.id LIMIT 1")
MARK=$CAP/mark_sf20; touch $MARK
spost $JA "/admin/print-jobs/${RJOB20:-0}/reprint" "/admin/orders" >/dev/null
COPY20=$(db1 "SELECT kind || '/' || COALESCE(refund_id::text, '-') || '/' || reprint_of FROM print_jobs WHERE reprint_of = ${RJOB20:-0} ORDER BY id DESC LIMIT 1")
CAP20=$(wait_new_with $MARK '【再印刷】' 25)
if [ -n "$RJOB20" ] && [ "$COPY20" = "refund/$(db1 "SELECT refund_id FROM print_jobs WHERE id = $RJOB20")/$RJOB20" ] \
   && [ -n "$CAP20" ] && grep -q '返金伝票' "${CAP20%.bin}.txt" && grep -q "理由: SF10 void $RUN" "${CAP20%.bin}.txt" \
   && wait_db "SELECT status FROM print_jobs WHERE reprint_of = $RJOB20 ORDER BY id DESC LIMIT 1" printed 25 >/dev/null; then
  ok "SF-20 the refund slip copy keeps kind refund and its refund, prints 返金伝票 stamped 【再印刷】"
else ng "SF-20 refund slip reprint (copy $COPY20, file $CAP20)"; fi

echo "== P-45: a refund slip on a StarPRNT printer keeps inside the paper"
rule_width() { grep -ao -- '-\{20,\}' "$1" | awk '{ if (length($0) > w) w = length($0) } END { print w + 0 }'; }
db "UPDATE printer_settings SET counter_format = 'starprnt' WHERE branch_id = $SUITE_BID" >/dev/null
MARK=$CAP/mark_p45; touch $MARK
spost $JA "/admin/print-jobs/${RJOB20:-0}/reprint" "/admin/orders" >/dev/null
CAP45=$(wait_new_with $MARK "理由: SF10 void $RUN" 25)
db "UPDATE printer_settings SET counter_format = 'escpos' WHERE branch_id = $SUITE_BID" >/dev/null
W45=$(rule_width "${CAP45:-/dev/null}"); W20=$(rule_width "${CAP20:-/dev/null}")
[ "$W45" = "46" ] && [ "$W20" = "48" ] \
  && ok "P-45 the StarPRNT refund slip is composed at 46 columns, the ESC/POS one at 48" \
  || ng "P-45 refund slip width (StarPRNT $W45, ESC/POS $W20)"

echo "== SF-16: a cash receipt's copy never opens the drawer (WORKBOOK_SAFETY_FIXES)"
J=/tmp/t1_pr_sf16.txt; new_session_order "T1PRSF16-$RUN" $J $KP 1
spost $JA "/admin/billing/$SID/start" "/admin/billing/$SID" >/dev/null
MARK=$CAP/mark_sf16a; touch $MARK
spost $JA "/admin/billing/$SID/pay" "/admin/billing/$SID" --data-urlencode "method=cash" --data-urlencode "tendered_yen=1000" >/dev/null
# お預かり is on the cash receipt only (the bill slip printed at the
# start can land after the mark and names the table too).
ORIG16=$(wait_new_with $MARK "お預かり" 25)
sleep 1; MARK=$CAP/mark_sf16b; touch $MARK
spost $JA "/admin/billing/$SID/reprint-receipt" "/admin/billing/$SID" >/dev/null
COPY16=$(wait_new_with $MARK '【再印刷】' 25)
LINK16=$(db1 "SELECT reprint_of IS NOT NULL FROM print_jobs WHERE table_session_id = $SID AND kind = 'receipt' ORDER BY id DESC LIMIT 1")
if [ -n "$ORIG16" ] && has_kick "$ORIG16" && [ -n "$COPY16" ] && ! has_kick "$COPY16" && ! has_star_kick "$COPY16" && [ "$LINK16" = "t" ]; then
  ok "SF-16 the cash receipt opened the drawer; its reprint is stamped 【再印刷】, linked to the original, and carries no kick"
else ng "SF-16 reprint kick (original $ORIG16, copy $COPY16, link $LINK16)"; fi

echo "== RS-12/RS-13: issuer details on the formal receipt and the refund slip (WORKBOOK_RELEASE_SCOPE)"
pin_fake_printer
# One settled bill per case: a formal receipt, then a cash return of
# one line (its refund slip). Captures are listed as PROOF lines.
rs_papers() { # label -> sets RSF (formal capture txt) RSR (refund slip capture txt)
  local J=/tmp/t1_pr_rs_$1.txt
  new_session_order "T1PRRS-$1-$RUN" $J $KP 2
  spost $JA "/admin/billing/$SID/start" "/admin/billing/$SID" >/dev/null
  spost $JA "/admin/billing/$SID/pay" "/admin/billing/$SID" --data-urlencode "method=cash" --data-urlencode "tendered_yen=5000" >/dev/null
  local M=$CAP/mark_rs_f_$1; touch $M
  spost $JA "/admin/billing/$SID/formal-receipt" "/admin/billing/$SID" \
    --data-urlencode "recipient_name=RS $1 $RUN" --data-urlencode "description=お食事代" >/dev/null
  local F; F=$(wait_new_with $M "RS $1 $RUN 様" 25); RSF="${F%.bin}.txt"
  local PAY LINE
  PAY=$(db1 "SELECT id FROM payments WHERE table_session_id = $SID AND status = 'captured' ORDER BY id LIMIT 1")
  LINE=$(db1 "SELECT oi.id FROM order_items oi JOIN orders o ON o.id = oi.order_id WHERE o.table_session_id = $SID LIMIT 1")
  M=$CAP/mark_rs_r_$1; touch $M
  spost $JA "/admin/billing/$SID/refund" "/admin/billing/$SID" --data-urlencode "payment_id=$PAY" \
    --data-urlencode "qty_$LINE=1" --data-urlencode "reason=RS $1 return $RUN" >/dev/null
  F=$(wait_new_with $M "理由: RS $1 return $RUN" 25); RSR="${F%.bin}.txt"
  echo "  PROOF formal-$1 $RSF"
  echo "  PROOF refund-$1 $RSR"
}
RS_SHOP=$(db1 "SELECT shop_name FROM shop_profile WHERE branch_id = $SUITE_BID")
# Case 1: every issuer detail empty (set through the real settings form).
CODE=$(shop_form_post $JA "invoice_issuer_name=" "address=" "phone=" "invoice_registration_number=")
rs_papers empty
if [ -f "$RSF" ] && [ -f "$RSR" ] && ! grep -q '登録番号' "$RSF" && ! grep -q '登録番号' "$RSR" \
   && ! grep -q '株式会社' "$RSF" && ! grep -q '株式会社' "$RSR" \
   && grep -q "$RS_SHOP" "$RSF" && grep -q "$RS_SHOP" "$RSR" && grep -q '返金伝票' "$RSR"; then
  ok "RS-12/13 with the issuer details empty, the formal receipt and the refund slip print only the shop name in their shop block (save $CODE)"
else ng "RS-12/13 empty details (save $CODE, formal $RSF, refund $RSR)"; fi
# Case 2: the details set through the form, the number in the expected shape.
CODE=$(shop_form_post $JA "invoice_issuer_name=株式会社ティムル RS" "address=東京都テスト区1-2-3" \
  "phone=03-0000-0000" "invoice_registration_number=T1234567890123")
STORED=$(db1 "SELECT invoice_issuer_name || '|' || invoice_registration_number FROM shop_profile WHERE branch_id = $SUITE_BID")
rs_papers set
both_have() { grep -q "$1" "$RSF" && grep -q "$1" "$RSR"; }
if [ "$STORED" = "株式会社ティムル RS|T1234567890123" ] && [ -f "$RSF" ] && [ -f "$RSR" ] \
   && both_have "$RS_SHOP" && both_have '株式会社ティムル RS' && both_have '東京都テスト区1-2-3' \
   && both_have '03-0000-0000' && both_have '登録番号 T1234567890123'; then
  ok "RS-12/13 with the details set in shop settings, both papers print the issuer name, address, phone and 登録番号 T1234567890123"
else ng "RS-12/13 set details (save $CODE, stored $STORED, formal $RSF, refund $RSR)"; fi
# The suite branch's profile goes back to empty issuer details.
shop_form_post $JA "invoice_issuer_name=" "address=" "phone=" "invoice_registration_number=" >/dev/null

echo "== GL-10/GL-11 (phase 6, ROB-5/6): a held counter claim never stalls the kitchen"
# A fresh counter claim (as if a send were in flight) plus an
# older pending counter job: the oldest due job across both
# stations is the blocked counter one. Per station, the kitchen
# job still prints; after 30 s the left-behind claim is released.
GLHELD=$(db1 "INSERT INTO print_jobs (branch_id, table_session_id, target, kind, status, cloudprnt_token, cloudprnt_claimed_at) VALUES ($SUITE_BID, $SID, 'counter', 'bill', 'claimed', 'gl10-held-$RUN', now()) RETURNING id")
GLOLD=$(db1 "INSERT INTO print_jobs (branch_id, table_session_id, target, kind, status, created_at, next_attempt_at) VALUES ($SUITE_BID, $SID, 'counter', 'bill', 'pending', now() - interval '1 minute', now() - interval '1 minute') RETURNING id")
J=/tmp/t1_pr_gl10.txt; new_session_order "T1PRGL10-$RUN" $J $KP 1
if wait_db "SELECT count(*) FROM print_jobs WHERE order_id = $OID AND target = 'kitchen' AND status = 'printed'" 1 20 >/dev/null \
   && [ "$(db1 "SELECT status FROM print_jobs WHERE id = $GLHELD")" = "claimed" ]; then
  ok "GL-10 the kitchen ticket printed while the counter claim was still held"
else ng "GL-10 kitchen behind a held counter claim (held $(db1 "SELECT status FROM print_jobs WHERE id = $GLHELD"))"; fi
if wait_db "SELECT (status <> 'claimed' AND attempts >= 1 AND last_error LIKE '%outlived%')::text FROM print_jobs WHERE id = $GLHELD" true 50 >/dev/null; then
  ok "GL-11 the left-behind TCP claim was released as a failed attempt after 30 s"
else ng "GL-11 stale TCP claim ($(db1 "SELECT status || '/' || attempts || '/' || COALESCE(last_error, '') FROM print_jobs WHERE id = $GLHELD"))"; fi

echo "== GL-12 (phase 6, ROB-5): a TCP claim present at restart is released at worker start"
GLRST=$(db1 "INSERT INTO print_jobs (branch_id, table_session_id, target, kind, status, cloudprnt_token, cloudprnt_claimed_at) VALUES ($SUITE_BID, $SID, 'counter', 'bill', 'claimed', 'gl12-held-$RUN', now()) RETURNING id")
restart_app > /tmp/t1_pr_gl12_restart.log 2>&1
admin_login $JA
if wait_db "SELECT (attempts >= 1 AND last_error LIKE '%stopped worker%')::text FROM print_jobs WHERE id = $GLRST" true 15 >/dev/null; then
  ok "GL-12 the claim left at restart was released when the worker started"
else ng "GL-12 claim at restart ($(db1 "SELECT status || '/' || attempts || '/' || COALESCE(last_error, '') FROM print_jobs WHERE id = $GLRST"))"; fi
wait_db "SELECT count(*) FROM print_jobs WHERE id IN ($GLHELD, $GLOLD, $GLRST) AND status IN ('pending', 'claimed')" 0 40 >/dev/null
db "DELETE FROM print_jobs WHERE id IN ($GLHELD, $GLOLD, $GLRST)" >/dev/null

result
[ "$FAIL" = "0" ]
