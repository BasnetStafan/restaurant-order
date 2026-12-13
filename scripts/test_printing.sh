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
trap stop_printer EXIT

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
  curl -s -b "$jar" -c "$jar" -o /tmp/t1_pr_cresp.html -w '%{http_code}' -X POST "$BASE$url" "$@" --data-urlencode "$CTF=$C"
}
cap_count() { ls "$CAP"/conn_*.txt 2>/dev/null | wc -l; }
wait_cap() { # text timeout -> 0 when some capture contains text
  local want=$1 t=${2:-25} i=0
  while [ $i -lt $t ]; do
    grep -l "$want" "$CAP"/conn_*.txt >/dev/null 2>&1 && return 0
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
has_kick() { python3 -c "import sys; sys.exit(0 if b'\x1b\x70\x00\x3c\x78' in open(sys.argv[1],'rb').read() else 1)" "$1"; }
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
if wait_cap "T1 PrintKitchen EN $RUN" 25; then KF=$(grep -l "T1 PrintKitchen EN $RUN" $CAP/conn_*.txt | head -1); fi
if wait_cap "T1 PrintCounter EN $RUN" 25; then CF=$(grep -l "T1 PrintCounter EN $RUN" $CAP/conn_*.txt | head -1); fi
if [ -n "$KF" ] && grep -q "Table T1PR1-$RUN" "$KF" && grep -q "T1 PrintKitchen EN $RUN x1" "$KF" \
   && grep -q "Order #" "$KF" && ! grep -q "T1 PrintKitchen $RUN" "$KF"; then
  ok "P-01 kitchen slip delivered in English: table label, English item name and quantity"
else ng "P-01 kitchen slip content (file: $KF)"; fi
# The slip runs the full 80mm width: 48-column rules (the
# config default paper), never the old 42.
if [ -n "$KF" ] && grep -qE -- '(^|[^-])-{48}([^-]|$)' "$KF" && ! grep -qE -- '(^|[^-])-{42}([^-]|$)' "$KF"; then
  ok "P-31 the slip's rules run 48 columns on 80mm paper"
else ng "P-31 slip width (file: $KF)"; fi
if [ -n "$KF" ] && ! LC_ALL=C grep -qP '[\x80-\xFF]' <(grep -v "T1 PrintKitchen" "$KF" | grep -v '^$'); then
  ok "P-32 the slip's labels carry no Japanese text"
else ng "P-32 slip labels in English (file: $KF)"; fi
if [ -n "$CF" ] && [ -n "$KF" ] && ! grep -q "T1 PrintCounter EN $RUN" "$KF" && ! grep -q "T1 PrintKitchen EN $RUN" "$CF"; then
  ok "P-02 counter ticket delivered; tickets carry only their own target's items"
else ng "P-02 counter ticket separation"; fi
wait_db "SELECT count(*) FROM print_jobs WHERE order_id IN ($OID,$OID2) AND status = 'printed'" 2 25 >/dev/null \
  && ok "P-01 jobs recorded printed" || ng "P-01 jobs recorded printed"

echo "== P-03: a pay-at-pickup takeout ticket carries the pickup number"
JT=/tmp/t1_pr_to.txt
curl -s -c $JT $BASE/takeout -o /dev/null
cpost $JT "/takeout/item/$KP/add" "/takeout/item/$KP" --data-urlencode "quantity=1" >/dev/null
cpost $JT /takeout/checkout /takeout/cart \
  --data-urlencode "name=T1 Print Guest $RUN" --data-urlencode "phone=09011110000" --data-urlencode "payment_method=pickup" >/dev/null
TOID=$(db1 "SELECT id FROM orders WHERE kind = 'takeout' AND customer_phone = '09011110000' ORDER BY id DESC LIMIT 1")
PN=$(db1 "SELECT pickup_number FROM orders WHERE id = $TOID")
if [ -n "$PN" ] && wait_cap "TAKEOUT  Pickup $PN" 25; then
  ok "P-03 takeout ticket delivered carrying pickup number $PN"
else ng "P-03 takeout ticket with pickup number (got $PN)"; fi

echo "== P-06/P-07: drawer kick only for cash"
PREV=$(cap_count)
spost $JA "/admin/billing/$SID/start" "/admin/billing/$SID" >/dev/null
spost $JA "/admin/billing/$SID/pay" "/admin/billing/$SID" \
  --data-urlencode "method=cash" --data-urlencode "tendered_yen=850" >/dev/null
NEWBIN=$(wait_new_cap $PREV 25)
if [ -n "$NEWBIN" ] && has_kick "$NEWBIN"; then
  ok "P-06 cash receipt carries the drawer kick"
else ng "P-06 cash receipt carries the drawer kick"; fi
# W1 made the profile per-branch: the expected name is the
# MAIN branch's profile, not the newest row (an annex's).
SHOPNOW=$(db1 "SELECT shop_name FROM shop_profile WHERE branch_id = 1 ORDER BY id DESC LIMIT 1")
NEWTXT="${NEWBIN%.bin}.txt"
if [ -n "$NEWBIN" ] && grep -q '税' "$NEWTXT"; then
  ok "P-06 receipt shows the tax breakdown"
else ng "P-06 receipt tax breakdown"; fi
if [ -n "$NEWBIN" ] && grep -q "$SHOPNOW" "$NEWTXT"; then
  ok "P-06 receipt shows the shop profile's name"
else ng "P-06 receipt shows the shop profile's name (profile: $SHOPNOW)"; fi
J=/tmp/t1_pr_c2.txt; new_session_order "T1PR2-$RUN" $J $KC 1
PREV=$(cap_count)
spost $JA "/admin/billing/$SID/start" "/admin/billing/$SID" >/dev/null
spost $JA "/admin/billing/$SID/pay" "/admin/billing/$SID" --data-urlencode "method=card_external" >/dev/null
NEWBIN=$(wait_new_cap $PREV 25)
if [ -n "$NEWBIN" ] && ! has_kick "$NEWBIN"; then
  ok "P-07 card receipt has no drawer kick"
else ng "P-07 card receipt has no drawer kick"; fi

echo "== P-04: reprints"
# Reprinting is per print JOB (the board's reprint action):
# POST /admin/print-jobs/{job_id}/reprint queues a stamped
# copy of that job's ticket.
JOB0=$(db1 "SELECT id FROM print_jobs WHERE order_id = $OID AND kind = 'kitchen' ORDER BY id DESC LIMIT 1")
# The reprint carries the ORIGINAL job's ticket content,
# which is that order's own item — not necessarily the
# kitchen fixture item (an order of the counter item
# reprints the counter name). Count captures by that name.
JOBITEM=$(db1 "SELECT coalesce(nullif(name_en, ''), name) FROM order_items WHERE order_id = $OID ORDER BY id DESC LIMIT 1")
BEFORE=$(grep -l "$JOBITEM" $CAP/conn_*.txt 2>/dev/null | wc -l)
spost $JA "/admin/print-jobs/$JOB0/reprint" "/admin/orders" >/dev/null
RJOB=$(db1 "SELECT id FROM print_jobs WHERE order_id = $OID AND kind = 'reprint' ORDER BY id DESC LIMIT 1")
if [ -n "$RJOB" ]; then
  wait_db "SELECT status FROM print_jobs WHERE id = $RJOB" printed 25 >/dev/null
  NOWC=$(grep -l "$JOBITEM" $CAP/conn_*.txt 2>/dev/null | wc -l)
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
PREV=$(cap_count)
spost $JA "/admin/print-jobs/$RJ0/reprint" "/admin/orders" >/dev/null
RJ1=$(db1 "SELECT id FROM print_jobs WHERE table_session_id = $SID AND kind = 'receipt' AND id > $RJ0 ORDER BY id DESC LIMIT 1")
NREP=$(db1 "SELECT count(*) FROM print_jobs WHERE table_session_id = $SID AND kind = 'reprint'")
if [ -n "$RJ1" ] && [ "$NREP" = "0" ]; then
  NEWBIN=$(wait_new_cap $PREV 25)
  NEWTXT="${NEWBIN%.bin}.txt"
  if [ -n "$NEWBIN" ] && grep -q '合計' "$NEWTXT" && ! grep -q '再印刷' "$NEWTXT"; then
    ok "P-28 receipt reprint is a new receipt-kind job and prints the receipt again"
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
JOB10=$(db1 "INSERT INTO print_jobs (order_id, target, kind, status, attempts, next_attempt_at) VALUES ($OID, 'kitchen', 'reprint', 'pending', 7, now()) RETURNING id")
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
J=/tmp/t1_pr_c4.txt; new_session_order "T1PR4-$RUN" $J $PA 1
JOBA=$(db1 "SELECT id FROM print_jobs WHERE order_id = $OID ORDER BY id DESC LIMIT 1")
J=/tmp/t1_pr_c5.txt; new_session_order "T1PR5-$RUN" $J $PB 1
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
if wait_cap "T1 PrintOrderA EN $RUN" 60 && wait_cap "T1 PrintOrderB EN $RUN" 60; then
  FA=$(grep -l "T1 PrintOrderA EN $RUN" $CAP/conn_*.txt | head -1)
  FB=$(grep -l "T1 PrintOrderB EN $RUN" $CAP/conn_*.txt | head -1)
  [ "$FA" \< "$FB" ] && ok "P-12 earlier order prints before the later one" || ng "P-12 print order ($FA vs $FB)"
else ng "P-12 both queued jobs print"; fi


echo "== P-30: the complete receipt (RP-14)"
# Snapshot the profile's receipt fields, set this
# check's values, and restore them afterwards (the
# receipt reads the profile at render time).
P_ADDR=$(db1 "SELECT address FROM shop_profile WHERE id = 1")
P_PHONE=$(db1 "SELECT phone FROM shop_profile WHERE id = 1")
P_INV=$(db1 "SELECT invoice_registration_number FROM shop_profile WHERE id = 1")
db "UPDATE shop_profile SET address = 'T1住所 $RUN', phone = '03-0000-0000', invoice_registration_number = 'T1234567890123' WHERE id = 1" >/dev/null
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
# The registration line exists on no other receipt.
NEWBIN=""
if wait_cap '登録番号 T1234567890123' 30; then
  NEWBIN=$(grep -l '登録番号 T1234567890123' "$CAP"/conn_*.txt | head -1)
fi
NEWTXT="$NEWBIN"
db "UPDATE shop_profile SET address = '$P_ADDR', phone = '$P_PHONE', invoice_registration_number = '$P_INV' WHERE id = 1" >/dev/null
if [ -n "$NEWBIN" ] && grep -q "T1住所 $RUN" "$NEWTXT" && grep -q '03-0000-0000' "$NEWTXT" && grep -q '登録番号 T1234567890123' "$NEWTXT"; then
  ok "P-30 receipt header prints address, phone and registration number"
else ng "P-30 receipt header (file: $NEWBIN)"; fi
# DV-2: the reduced-eligible item was ordered at a table, so it
# is eaten in at 10% and the receipt carries no reduced-rate
# marker. The marker on a genuine 8% line is TX-06 (tax suite).
if [ -n "$NEWBIN" ] && grep -q "T1 PrintEight $RUN ×1" "$NEWTXT" \
   && ! grep -q "T1 PrintEight $RUN ×1 ※" "$NEWTXT" && ! grep -q '※は軽減税率対象です' "$NEWTXT"; then
  ok "P-30 a reduced-eligible item eaten in prints without the 8% marker or footnote"
else ng "P-30 reduced-rate marker absent on an eat-in line"; fi
if [ -n "$NEWBIN" ] && grep -q 'お預かり' "$NEWTXT" && grep -q '￥1,000' "$NEWTXT" && grep -q 'お釣り' "$NEWTXT" && grep -q '￥292' "$NEWTXT"; then
  ok "P-30 tendered and change both print (1000 tendered, 292 change on a 708 bill)"
else ng "P-30 tendered/change lines"; fi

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
spost $JA /admin/branch /admin --data-urlencode "branch_id=1" >/dev/null
spost $JA "/admin/branches/$PB/active" "/admin/branches/$PB/edit" --data-urlencode "active=0" >/dev/null
[ "$(db1 "SELECT is_active FROM branches WHERE id = $PB")" = "f" ] && [ "$(db1 "SELECT count(*) FROM print_jobs WHERE branch_id = $PB")" = "0" ] \
  && ok "cleanup: fixture jobs removed, PRN Annex deactivated" || ng "cleanup: PRN Annex"

result
[ "$FAIL" = "0" ]
