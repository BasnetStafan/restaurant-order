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
| P-27 | A CloudPRNT poll arrives while the printer reports itself busy — printingInProgress, or a status line outside the 2xx family — with a job queued (scripts/cloudprnt_sim.py) | jobReady false, and the queued job is untouched: still pending, zero attempts, no claim created and none released (CR-02, CR-09) |
Note on P-06: its kick assertion names the ESC/POS
pulse (ESC p) because the suite runs on the default
configuration. On a starprnt counter the same design
intent — cash kicks the drawer, card does not — is
proven by P-13's Star kick bytes instead; the suite
itself is not re-pointed at the swapped config.

| OPEN-1 | The exact retry wall-clock schedule end-to-end (10+20+40+80+120+… ≈ 8.5 min to failed) | The design fixes the schedule and the 8-attempt ceiling; the suite proves progression + recovery with the real printer down (P-08/P-09) and the failed flip from a seeded 7-attempt job (P-10), rather than holding the suite open for the full schedule |
