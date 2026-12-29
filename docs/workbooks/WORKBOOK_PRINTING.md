# Workbook — printing against the fake printer (T1 Stage 2)

Suite: `scripts/test_printing.sh`, against
`scripts/fake_printer.py` listening on :9100 (the
established stand-in; real hardware proof is Session 6).
Design sources: RESTAURANT_ORDER_SPEC (Kitchen print: an
order commits in ONE transaction together with its
print_jobs rows — no order can exist without a print job;
the supervised worker retries with backoff, then raises a
red alert on the staff floor screen; routing by item —
food to the kitchen printer, drinks to the counter
printer; ticket content: table number large, time, order
id, items and quantities, options, allergy notes; a
reprint is a new job stamped as a reprint; a staff cancel
prints a cancellation ticket; Billing: on full payment a
receipt job is created for the counter printer and the
cash drawer kicks for counter cash only) and the Session 3
record (retries at 10/20/40/80/120 s, failed after 8
attempts; the routing decision is snapshotted onto the
order lines so reprints follow the original routing).

Both configured printer hosts are 127.0.0.1 in dev, so one
listener receives both targets; the suite tells targets
apart by ticket content and by the job rows.

| ID | Scenario | Expected result |
|---|---|---|
| P-01 | Place a dine-in order with a kitchen item | A kitchen ticket is delivered to the printer containing the table label, the order id, the item name and its quantity; the job row ends printed |
| P-02 | The same order also holds a counter item | A separate counter ticket carries the counter item; the kitchen ticket does not contain it (and vice versa) |
| P-03 | Place a pay-at-pickup takeout order | Its ticket carries the pickup number and the takeout marker |
| P-04 | Staff reprints an order | A NEW job (kind reprint) is delivered, stamped 【再印刷】 |
| P-05 | Staff cancels a placed order | A cancellation ticket is delivered (キャンセル) for the order |
| P-06 | A session is settled with counter cash | A receipt is delivered for the session containing the shop name and the tax breakdown; the receipt bytes contain the drawer-kick pulse (ESC p) |
| P-07 | A session is settled with an external card | A receipt is delivered; its bytes contain NO drawer-kick pulse |
| P-08 | The printer is down when an order is placed | The job stays pending and its attempt count grows on the backoff schedule with the error recorded; ordering itself is unaffected |
| P-09 | The printer comes back while a job is retrying | The job is delivered and ends printed (recovery without staff action) |
| P-10 | A job that has already failed 7 times fails its 8th attempt | The job is marked failed, and the staff orders board shows the failure (failed alert / "print failed" badge) |
| P-11 | Every order placed in this suite | Has at least one print job row (the one-transaction invariant) |
| P-12 | Two orders placed while the printer is down, both burned one retry, then the printer returns | The earlier order's ticket is delivered before the later one's (the worker claims due jobs strictly by id — "ordered paper matters more than throughput", print_job_repository) |
| P-13 | A station's format is set to "starprnt" and a dine-in order is settled with counter cash (one-off capture at the fake printer, app restarted on the swapped config) | The counter receipt bytes start with the StarPRNT init (ESC @ + ESC $ 1), contain the Star drawer kick (ESC BEL 12 24 + BEL) and the ESC d cut, and contain NO ESC/POS-only sequences (GS V cut, ESC p kick, GS ! double); the Shift_JIS decode shows the shop name and 合計 |
| P-14 | The same order's kitchen ticket while only the counter format is swapped | The kitchen ticket stays ESC/POS (FS & init, GS V cut) — format selection is per station, driven by the target's own config |
| P-15 | Rust unit tests (escpos / starprnt modules) | Exact-byte pins: the Star init / bold / align / double / kick / cut sequences; the Star kitchen ticket and receipt carry the Shift_JIS item names, tax rows and 合計 with no ESC/POS-only sequence anywhere; the ESC/POS kitchen ticket and receipt are byte-identical to the pre-StarPRNT layout |
| P-16 | CloudPRNT poll authentication (scripts/cloudprnt_sim.py against the app with the counter on channel cloudprnt): poll with no credentials, poll with a wrong credential, poll from an unconfigured MAC | 401, 401, and 403 respectively. Credentials are configured on either of two layers — the CLOUDPRNT_USERNAME / CLOUDPRNT_PASSWORD environment pair, or the printer setup page, which wins per field; a credential saved on the page is stored as an Argon2id hash and presented credentials are verified against it (CR-08). The endpoint answers 404 only while NO complete pair is configured on either layer (P-24) |
| P-17 | A cash-paid session's receipt job is queued for the cloudprnt counter; the printer polls with the configured MAC (config spells it mixed-case, the poll lowercase) | The poll answers jobReady with mediaTypes [application/vnd.star.starprnt] and a token; the job row is claimed under that token; the GET serves bytes starting 1B 40 1B 24 01 with the Star kick 1B 07 0C 18 07 and cut 1B 64 03, no 1D 56, Shift_JIS showing the shop name and 合計; a repeat GET serves byte-identical paper (idempotent — the receipt renders the job's queue time, not the fetch time, CR-06) |
| P-18 | The printer confirms the fetched job with a failure code (DELETE code "410 Out of paper") | The job returns to pending with attempts + 1 and the claim cleared; after the worker backoff the next poll re-offers it under a FRESH token |
| P-19 | The printer confirms with code "200 OK" | The job is marked printed; the next poll answers jobReady false |
| P-20 | A job is fetched and never confirmed (the printer vanishes; no further polls) | Once the claim is older than cloudprnt_claim_timeout_secs (5 in the sim config), the worker's stale-claim sweep returns it to pending as a failed attempt — never presumed printed |
| P-21 | While the counter is on cloudprnt, a dine-in order's kitchen job is placed | The kitchen ticket still prints over TCP as ESC/POS (fake-printer capture starts 1B 40) and the TCP worker never takes the counter's jobs (the counter queue moves only via polls) |
| P-22 | Rust unit tests (cloudprnt_service, configuration) | The decide_poll matrix: no job → not ready; queued job → offer; claim + same token → reoffer; claim + printing → busy; no claim + printing → busy (nothing offered, nothing released, CR-02); any claim state + a status line outside the 2xx family → busy (CR-09); claim + token gone → release; unknown MAC / tcp station → forbidden; escpos + cloudprnt → misconfigured (serves nothing). Credential match: both halves, constant time; wrong half / scheme / garbage → rejected. The auth gate: no complete credential pair on either layer → unconfigured (P-24); page-layer credentials verify against the stored Argon2id hash, never a plaintext compare (CR-08). Status codes: only an exactly-three-digit 2xx token reports success — a bare "2" or "2abc" does not (CR-18). Channel resolves cloudprnt only on the exact string; MAC matching ignores case and separators and never matches an empty configured MAC |
| P-23 | A station configured channel cloudprnt with format escpos polls | jobReady false on every poll and an error-level log line: CloudPRNT carries StarPRNT streams only, so the misconfiguration serves nothing rather than ESC/POS bytes (decide_poll, P-22) |
| P-24 | CloudPRNT with no credentials configured on either layer (unit test: the auth gate in cloudprnt_service) | Every method answers 404 — the endpoint does not exist unconfigured; a half-configured pair (user name without credential, or the reverse, on the merged layers) is unconfigured too |
| P-25 | Two polls for one CloudPRNT station in flight at the same moment, with two jobs queued (scripts/cloudprnt_sim.py) | Exactly one job is offered between them and at most one claim is outstanding for the station; the second job stays pending with zero attempts (CR-01: the claim's single-claim condition plus the print_jobs_one_claim_per_target partial unique index); both jobs print in the end |
| P-26 | A claimed job's station is flipped to format escpos on the setup page before the fetch (scripts/cloudprnt_sim.py) | The fetch answers 404 and serves no bytes; the claim is released back to pending as a failed attempt; with the format restored, the job prints normally (CR-07) |
| P-28 | Staff reprints a session's RECEIPT job (the board's reprint action on a receipt job) | The NEW job keeps kind receipt — never kind reprint: it renders the session's receipt (session-based, no order id involved), is delivered to the counter station and ends printed; kitchen-ticket reprints keep kind reprint and their stamp (P-04) |
| P-27 | A CloudPRNT poll arrives while the printer reports itself busy — printingInProgress, or a status line outside the 2xx family — with a job queued (scripts/cloudprnt_sim.py) | jobReady false, and the queued job is untouched: still pending, zero attempts, no claim created and none released (CR-02, CR-09) |
| P-29 | CloudPRNT gate failure throttling (RP-07): wrong-credential polls from one (MAC, address) pair, then a success, then more failures (suite PS-10 in scripts/test_printer_settings.sh; numbers in docs/CLOUDPRNT.md) | The first 10 failures answer 401; the 11th request answers 429 — and so does a request carrying the CORRECT credential during the lock (refused before verification runs). A success clears the pair's counters: after 9 failures and one success, a fresh run of 9 failures still answers 401 throughout, the 10th locks, and the 11th answers 429. The per-address lock (30 failures across MACs) and the 5-minute lock expiry are unit-proven in auth_throttle; a correctly configured printer's successful polls never count |
| P-30 | A session holding an 8% item and a 10% item is settled with counter cash, tendering more than the total; the shop profile carries an address, a phone number and an invoice registration number (RP-14) | The receipt (one shared layout, both printer families) prints the shop name, then the address and phone lines, then the registration number (登録番号 T…) in the header; the 8% item's line carries the ※ marker and a "※は軽減税率対象です" footnote appears above the tax rows; after the payment lines, お預かり shows the tendered amount ahead of お釣り. With address/phone blank and no registration number set, none of those lines print and the receipt stays byte-identical to the pre-RP-14 layout (unit pins, P-15) |
| P-31 | Cancel an order in the same moment its bill is being requested; and cancel any order that has kitchen jobs (S3-09, Batch 3b) | The frozen-bill check is made INSIDE the cancel transaction under the session row's lock: a bill frozen in the gap refuses the cancel with the same staff message and nothing is written, payments included. A successful cancel queues its cancellation kitchen ticket(s) in the SAME transaction — the ticket exists if and only if the cancellation committed |
| P-32 | Orders board while print jobs are queued or claimed (Batch 3b, platform) | An "In-flight print jobs" panel lists pending/claimed jobs (oldest first, up to 20) with target, kind, order, status, attempts and queued time (JST), alongside the failed list; the panel is absent when nothing is in flight |
| P-33 | A ticket or receipt line contains a character Shift_JIS cannot represent (an emoji, a Devanagari letter) (Batch 3b, platform) | Both renderers print ・ in its place — never the literal &#…; entity text. Text Shift_JIS can represent encodes byte-identically to before (the P-15 pins keep passing; a unit test covers the shared encoder both builders use) |
| P-34 | A print job is delivered over raw TCP (Batch 3b, platform) | The worker's log line says the job was "sent to <station> over TCP (delivery unconfirmed)" — a successful socket write is not called "printed". The job's stored status vocabulary is unchanged, and CloudPRNT jobs (which the printer confirms) keep their wording |
| P-35 | Print-worker log lines and log retention (Batch 3b, platform) | The print worker runs under a printer-surface span, so its job outcomes land in printer_app.log with the CloudPRNT request lines instead of falling back to customer_app.log. Retention pruning deletes only the app's own four log files and their dated rotations — any other file in logs/ (e.g. an operator's manual-start.log) is left alone |
Note on P-06: its kick assertion names the ESC/POS
pulse (ESC p) because the suite runs on the default
configuration. On a starprnt counter the same design
intent — cash kicks the drawer, card does not — is
proven by P-13's Star kick bytes instead; the suite
itself is not re-pointed at the swapped config.

| OPEN-1 | The exact retry wall-clock schedule end-to-end (10+20+40+80+120+… ≈ 8.5 min to failed) | The design fixes the schedule and the 8-attempt ceiling; the suite proves progression + recovery with the real printer down (P-08/P-09) and the failed flip from a seeded 7-attempt job (P-10), rather than holding the suite open for the full schedule |

## Print cluster A–G (owner decisions 2026-12-12)

Expected results written alongside the build (not ahead of it);
outcomes from the 2026-12-12 runs. Real-printer rows wait for the
Star to poll the tunnel.

| ID | Case | Expected | Outcome |
|---|---|---|---|
| P-36 | An order line with options whose groups/values carry name_en (A) | The order line snapshots option_name_en / value_name_en at placement; the slip and the kitchen screen print "Group: Value" in English, each half falling back to Japanese when its English is blank; the receipt keeps Japanese | ✓ unit tests (option_text_falls_back_per_half, pinned slips); stub capture "Size: Large" (counter_entry run) |
| P-37 | A receipt and a refund slip at an 80mm counter (B) | Rules and right-aligned amounts at 48 columns (32 on 58mm); text stays Japanese | ✓ unit test receipt_width_follows_paper; stub capture rule 48 |
| P-38 | A second fetch under the same CloudPRNT claim (C) | 404, no bytes; the claim stays held under its token | ✓ cloudprnt_sim (40/40) |
| P-39 | A poll without the token while a claim is out (C) | jobReady false; the claim is neither released nor re-offered | ✓ cloudprnt_sim; unit test outstanding_claim_is_held_never_reoffered_or_released |
| P-40 | A success confirmation without a token (C) | Settles the station's served claim as printed | ✓ cloudprnt_sim |
| P-41 | A success confirmation after the claim timed out (C) | Settles the job printed (the release kept its token); it is not offered again | ✓ cloudprnt_sim |
| P-42 | Placement, payment, refund, drawer, report or reprint for a station with no printer set up (D) | No job row; drawer/report/reprint say so (msg_counter_printer_not_set_up / msg_station_printer_not_set_up); orders and payments still complete | ✓ build + TM-U16c (annex now needs a printer row to queue); 0 pending residue to drain |
| P-43 | PS-07 no-credential poll (E1) | 404 from a scratch instance on :3201 with no CLOUDPRNT_* in its environment; the live app stopped meanwhile; the suite restores the settings row it found | ✓ printer_settings 21/21 |
| P-44 | Real Star: one dine-in and one takeout order, then a receipt (C, A, B) | Exactly one full-width English slip per order; receipt at 48 columns | ⏳ Star not polling |
| P-45 | A refund slip on a StarPRNT counter printer (2026-12-28) | Composed two columns inside the paper like every other StarPRNT slip (46 on 80mm, 30 on 58mm), so the amounts and 返金合計 do not lose their last digits to the next line. ESC/POS slips stay at 48 / 32 | ✅ 2026-12-28 against the fake printer: 48 columns before, 46 after. A stopgap; the cause was found on 2026-12-29, see "Receipt amounts never split" below |

## Bill slip on bill request (お会計票, owner brief 2026-12-19)

Every point was decided in the brief. A pre-payment bill
slip prints at the counter when a bill is frozen. It is
rendered at serve time from the session's frozen bill, in
the receipt's layout.

| ID | Case | Expected | Outcome |
|---|---|---|---|
| BS-01 | A guest requests the bill (POST /bill/request) with the counter station set up | One print job of kind `bill`, target `counter`, table_session_id set, is queued in the freeze's transaction. A staff Start billing takes the same service path | ✓ printing run 4 (42/42) |
| BS-02 | The bill job is served (TCP or CloudPRNT) | The heading is お会計票 and never 領収書. It shows the shop header, the table label, the job's queue time, item lines with options and per-line discounts, the gross subtotal and bill-discount line, per-rate tax rows, and the FROZEN total. It has no payment rows, no お預かり/お釣り and no drawer-kick bytes (ESC p / Star ESC BEL), and it is Japanese. It uses starprnt_columns on StarPRNT and paper_columns on ESC/POS | ✓ printing run 4: frozen ￥1,200, no kick |
| BS-03 | Unlock, order more, request again | A second bill job is queued, and its slip shows the new frozen total | ✓ ￥1,200 → ￥1,450 |
| BS-04 | Staff 伝票印刷 / Print bill slip on a bill_requested billing page | The button sits beside Unlock and disables in flight. It queues exactly one more bill job through the same rule and audits it as `print.bill_slip`. On a session that is not bill_requested it is refused with "not awaiting payment" | ✓ suite; browser 390/768/1440 EN+JA |
| BS-05 | Generic reprint POST /admin/print-jobs/{id}/reprint of a bill job | A new job of kind `bill` (not `reprint`) is queued and prints the slip again | ✓ new job kind bill |
| BS-06 | The counter station is not set up | The bill still freezes. Neither the request nor the button queues a job, and the button answers "station printer not set up" | ✓ suite |
| BS-07 | A bill job served after its session was unlocked (no freeze) | The render fails, so the job retries and then fails, and no live figures are printed | by construction (render_bill_job refuses without a freeze); not exercised by a suite |
| BS-08 | Unit: render_bill_slip vs render_receipt_ext | The slip equals a payment-less receipt byte for byte except for the heading, and has no kick on either command set | ✓ unit bill_slip_is_the_receipt_without_payment |

Notes:
- The receipt renderer and the bill slip share one layout
  function (`render_bill_layout`). The receipt's bytes are
  unchanged, and the existing receipt pins still pass.
- A comp on a frozen bill (refreeze_in_tx) is not a bill
  request, so it queues no slip. Staff reprint one with
  伝票印刷 if they need it.

## Receipt header and Japanese layout (owner request, 2026-12-26)

Owner: the logo on the receipt is too large; make it four times smaller, left-aligned, with the shop name beside it ("logo Timmur"), and lay the rest out the way Japanese restaurants' receipts read. Recorded after the build (the workbook-first step was missed; the expected results below are what the owner asked for).

| # | Check | Expected | Outcome |
|---|---|---|---|
| RH-01 | Emblem size | Receipts and bill slips print the emblem at 64 dots (a quarter of the 256-dot emblem); the formal receipt's top emblem is the same small mark, left; the table QR card keeps the large emblem | PASS (unit: the_receipt_emblem_is_a_quarter_of_the_large_one; formal FR-02 still finds the raster) |
| RH-02 | Header | The receipt opens left-aligned with the emblem and the shop name beside it in the brand serif, drawn from the profile's name; a name the Latin font cannot draw (Japanese) prints as the small emblem then the name in bold double-size text; a name too long for the roll falls back the same way | PASS (unit: header tests in logo_raster and escpos; P-06 accepts the name as text or drawn beside the emblem) |
| RH-03 | Japanese layout | Address lines, TEL, 登録番号; 領収書 / お会計票 centred in double size; date/time then the place; one line per item with the amount on the right when it fits (options keep their own lines); 小計 with the piece count (n点); 合計 in bold double size; then n%対象 with (内消費税); payments, お預かり, お釣り; ※ footnote; ありがとうございました / またのご来店をお待ちしております | PASS (pinned ESC/POS and StarPRNT bytes; sample picture) |
| RH-04 | Money unchanged | Every amount, tax class and tax figure is the same as before; only placement changed | PASS (tax 7/7, billing 70/70, reconcile 31/31, printing 71/71) |

## Large dish lines on the kitchen slip (owner request, 2026-12-28)

Owner: print each dish line (name and quantity) at 3x width and 3x height; everything else keeps its size; wrap long names at the scaled width instead of letting the printer clip them; keep the quantity readable with the name; halve the slip's top and bottom padding.

**Width at 3x.** 80 mm: 16 columns on ESC/POS (48 / 3), 15 on StarPRNT (its lines run up to two columns wide on paper, see `starprnt_columns`). 58 mm: 10 on both. A full-width character takes two.

**Quantity.** On the name's line when both fit; otherwise **on its own line after the name**. At the start of a continuation line ("x1 Sadheko (Veg)") it would read as part of the dish.

Expected, 80 mm (`[3x]` marks the large lines; the mark is not printed):

```
------------------------------------------------
Table 5                                             bold, as before
Order #42  2026/12/28 19:05
------------------------------------------------
[3x] Timmur Momo
[3x] Sadheko (Veg)
[3x] x1
  Spice Level: 3 Medium
  Note: no onion
[3x] Samosa x2
------------------------------------------------
```

| ID | Case | Expected | Outcome |
|---|---|---|---|
| KS-01 | "Timmur Momo Sadheko (Veg)" x1, 80 mm, both command sets | Three large lines as above; no line wider than the paper; words stay whole | PASS (unit dish_lines_wrap_at_the_scaled_width; suite, both command sets) |
| KS-02 | "Samosa" x2 | One large line, "Samosa x2" | PASS (unit and suite) |
| KS-03 | The same long name on 58 mm (10 columns) | "Timmur", "Momo", "Sadheko", "(Veg)", "x1" | PASS (unit) |
| KS-04 | A name with no spaces wider than the line (Japanese, or one long word) | Broken between characters at the scaled width; nothing lost | PASS (unit) |
| KS-05 | Size and bold around the dish lines | ESC/POS `GS ! 22h` … `GS ! 00h`; StarPRNT `ESC i 2 2` … `ESC i 0 0`; rules, place, order, options, notes and the allergen box print at the size they had | PASS (pinned bytes of both slips; suite) |
| KS-06 | Bottom padding | Half the feed before the cut: ESC/POS 5.6 mm (45 units of 1/203 inch) for three 3.75 mm lines; StarPRNT 5 mm for three lines of 3 or 4 mm (the printer's own setting). Receipts, bill slips and other paper keep theirs | PASS (pinned bytes; suite) |
| KS-07 | Top padding | The slip sends no feed before its first line, before or after this change. The blank strip there is the gap between print head and cutter, a **setting on the printer** (Epson TM-m30III: 9.5 mm by default, Epson advises 5 mm or more; Star mC-Print3: 11 mm by default, reducible on the second generation), so it is halved on the printer, not by the slip | Not changed by the slip; to be set on each kitchen printer |
| KS-08 | Real printers: size, wrap and both paddings on paper | As above | ⏳ needs the real printers |

## Kitchen slip at exact sizes (owner request, 2026-12-28, after KS)

Owner: the dish line at 60% of its 3x size, and the note 30% larger than normal. Chosen from two pictures: exact sizes (option A), not the printer's nearest whole sizes. Replaces the sizes and widths of KS-01 to KS-05; the padding (KS-06, KS-07) stays.

Printer text comes in whole sizes only, so the dish lines (1.8x, bold) and the notes (1.3x) are **drawn by the app and sent as pictures**, on both command sets, from an embedded monospaced Latin and Japanese font. Everything else stays printer text. A column is 21.6 dots on a dish line and 15.6 on a note line:

| Paper | Dish line | Note line |
|---|---|---|
| 80 mm (576 dots) | 26 columns | 36 columns |
| 58 mm (384 dots) | 17 columns | 24 columns |

Expected, 80 mm (`[1.8x]`, `[1.3x]`: drawn lines; the marks are not printed):

```
------------------------------------------------
Table 5
Order #42  2026/12/28 19:05
------------------------------------------------
[1.8x] Timmur Momo Sadheko
[1.8x] (Veg) x1
  Spice Level: 3 Medium
[1.3x]   Note: no onion
[1.8x] Samosa x2
------------------------------------------------
```

| ID | Case | Expected | Outcome |
|---|---|---|---|
| KS-11 | "Timmur Momo Sadheko (Veg)" x1 and "Samosa" x2, 80 mm, both command sets | As above: the quantity stays with the last word: "Timmur Momo Sadheko" / "(Veg) x1" (since 2026-12-29, CF-KS-QTY; before, "x1" stood alone); "Samosa x2" on one line; the same picture on both printer types | Pass 2026-12-28: exact bytes in unit tests for both command sets; the printing suite finds the drawn lines in slips captured from the app, ESC/POS and StarPRNT |
| KS-12 | The same on 58 mm | Wrapped at 17 columns: "Timmur Momo" / "Sadheko (Veg) x1", and "Samosa x2" on one line | Pass (unit tests: the lines at 17 columns, and a 58 mm slip byte for byte) |
| KS-13 | A note longer than its line, or of several lines | Wrapped at the note's width, every line indented by two columns, nothing lost | Pass (unit tests; the suite checks a two-line English and Japanese note on both command sets) |
| KS-14 | Japanese dish names and notes | Drawn in the same sizes; a full-width character takes two columns | Pass (unit tests; Japanese note in the captured slips) |
| KS-15 | A character the font cannot draw (an emoji) | `・` in its place, as on printer text (P-33) | Pass (unit test) |
| KS-16 | Letter size | A dish character is 21.6 dots wide, 60% of 36; a note character 15.6, 130% of 12; no line is wider than the paper | Pass (unit tests: letter widths, columns, full lines inside 576 and 384 dots, nothing cut off above or below) |
| KS-17 | Rules, table, order, options, allergen box, CANCELLED, REPRINT | Printer text at the size they had | Pass (pinned bytes in unit tests; the suite finds the rules and feed unchanged) |
| KS-18 | Real printers: sizes, darkness and speed on paper | As the picture the owner chose | Open: needs one slip on each real kitchen printer |

Suites on isolated copies of the app, 2026-12-28, on top of 994e25e: printing 84/0, counter_entry 35/0, printer_settings 21/0 (CloudPRNT simulator 40/0), dine_in 107/0; `scripts/check.sh` passed.

## Receipt amounts never split (owner report, 2026-12-28 evening)

On the counter MCP31LB, the bill slip and the receipt of 2026-12-28 21:46 / 21:50 split amounts on lines with long names: ￥550 printed as "￥55" with "0" on the next line, ￥800 as "￥8" and "00".

Owner: limit the dish name to 10 characters, print it smaller, and never let the digits of a price go down to the next line.

**Cause.** The app counts a full-width character as 24 dots (two 12-dot columns). This printer advances 26: the 24-dot glyph plus 2 dots of space. StarPRNT sets that space with `ESC s n1 n2`; its initial value is the printer's *memory switch setting* (Star, StarPRNT Command Specifications, "Set Full-Size Kanji character left/right spaces"), and the app never sent it. The two columns kept free (24 dots) absorb 12 full-width characters, ￥ and × included; the 13th pushes the last digit off the 576-dot line.

| Printed line | Full-width | App's count | On paper (26) | Of 576 |
|---|---|---|---|---|
| スチームモモ（ベジタブル） ×1 ￥550 | 15 | 552 | 582 | last digit wraps |
| ティムル・モモサデコ（ベジタブル） ×1 ￥800 | 19 | 552 | 590 | two digits wrap |
| ムラコアチャール ×1 ￥350 | 10 | 552 | 572 | fits |

Replaying the app's bytes at 23 to 29 dots per full-width character, only 26 breaks all eight distinct item lines of the photographed papers where the paper did.

**Fix.**
1. Every StarPRNT slip states its own spacing: `ESC s 0 0` (full-width) and `ESC SP 0` (half-width), so a column is 12 dots whatever the printer's switches say.
2. An item row on the bill slip and the receipt is **one picture**: the name at 20 dots (printer text is 24), at most 10 full-width characters (20 half-width) to a line, the quantity and the amount at the size they had, both on the name's first line. A picture has no line breaks, so its amount cannot split. A longer name continues underneath, broken at a space, after ・ or ／, or before （ where it can be; nothing is dropped.
3. In the text rows (小計, discounts, 合計, tax, payments, change) an amount that does not fit beside its label moves to its own line whole.

Expected, 80 mm (names at the smaller size):

```
スチームモモ         ×1                ￥550
（ベジタブル）
ティムル・モモサデコ ×1                ￥800
（ベジタブル）
スチームモモ         ×20           ￥100,000
（ベジタブル）
ドライ／ギロ・       ×1                ￥600
チャットパット
（ティムル入り）
パニプリ             ×1                ￥500
```

| ID | Case | Expected | Outcome |
|---|---|---|---|
| RW-01 | スチームモモ（ベジタブル） ×1 ￥550, both command sets, 80 mm | As above: ￥550 whole, on the first line, right-aligned; the name on two lines | PASS (unit: name lines, amount dots; sample pictures) |
| RW-02 | ティムル・モモサデコ（ベジタブル） ×1 ￥800 | As above | PASS (unit; sample pictures) |
| RW-03 | A ￥100,000 line (×20) | As above | PASS (unit; sample pictures) |
| RW-04 | The longest name on the menu, ドライ／ギロ・チャットパット（ティムル入り） (22 characters) | Three name lines as above, nothing lost, no line over 10 characters | PASS (unit; sample pictures) |
| RW-05 | Every name on the printed menu, with ￥1 to ￥1,000,000 and ×1 to ×99, 8% marker or not, 80 and 58 mm | Name, quantity and amount never touch; the row is inside the paper. On 58 mm a large amount narrows the name, never the amount | PASS (unit: every menu name at both papers and command sets) |
| RW-06 | Text rows at ￥1,000,000, a long discount label, 80 and 58 mm | Label and amount on one line, or the amount whole on its own line; no line over the paper | PASS (unit; the sample's rows are at most 552 of 576 dots and 360 of 384) |
| RW-07 | StarPRNT spacing | Every StarPRNT slip opens with `ESC s 0 0` and `ESC SP 0`; the old bytes at 26 dots still split as on the photographed paper (the printer model is right), the new ones never do | PASS (unit: opening bytes, replay of the eight photographed lines) |
| RW-08 | Money | Amounts, tax and totals unchanged; options and discounts print under their item | PASS (printing P-30, BS-01..03; tax TX-06, TX-07) |
| RW-09 | Real MCP31LB: one bill slip and one receipt with tonight's dishes | As above on paper | ⏳ needs the real printer |

Suites on isolated copies of the app, 2026-12-29, on top of ff6ebe7: printing 85/0. On 3b73d70 with the same change: tax 7/0, counter_entry 35/0, printer_settings 21/0 (CloudPRNT simulator 40/0), register 43/0. `scripts/check.sh` passed on ff6ebe7.
