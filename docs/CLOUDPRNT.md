# CloudPRNT delivery — the protocol contract as implemented

The server half of Star's CloudPRNT (HTTP method), built
2026-11-20 as the print path for the two Star mC-Print3
MCP31LB units: the printers poll this app over HTTPS and
pull their jobs, so no in-store print bridge exists
(Basnet's decision, 2026-11-20; see docs/HARDWARE.md).

## Shop setup values (Basnet's decision, 2026-11-26)

Polling time is a printer-side setting (the printer's web
configuration, CloudPRNT page); this server never dictates
it. The mC-Print3 factory default is 5 seconds. Set the
**counter** station's polling time to **2 seconds**: a
receipt job is created the moment the cashier registers
the payment, so the poll gap is the only wait before the
receipt prints and the drawer kick fires — at 2 seconds
that is effectively instant for a customer standing at
the counter. The kitchen station may keep the 5-second
default. Two printers polling at these rates are a
negligible load on the server.

The contract below is pinned from the **Star CloudPRNT
Protocol Guide 2.6.1** (star-m.jp, StarCloudPRNT manual,
protocol-reference). Section names in brackets are the
guide's. Where the guide leaves a behaviour to the
server, the choice made here is stated as such.

## The endpoint

One URL, `/cloudprnt`, configured once on each printer,
carries all three steps. It sits on the Printer surface:
no staff session, no CSRF — the protocol's own
authentication (below) is the gate.

## Step 1 — Poll (POST) [Polling the server (POST)]

The printer POSTs a JSON body on its poll interval:

- `printerMAC` — the Ethernet MAC address; the
  printer's identity. The server maps it to a station
  (kitchen / counter) through the configured
  `kitchen_printer_mac` / `counter_printer_mac`,
  compared separator- and case-insensitively.
- `statusCode` — URL-encoded printer status ("200%20OK"
  when online). The server percent-decodes it and parses
  the leading code strictly (exactly three digits); a
  poll reporting a non-2xx code is treated like a busy
  printer — offered nothing and claims nothing — whether
  or not `printingInProgress` is set, because a printer
  reporting an error or a paper-out state cannot take a
  job (fix pass 2026-11-21, CR-02/CR-09).
- `jobToken`, `printingInProgress` — present while the
  printer is working on a job the server offered.
- `clientAction` — answers to server requests; this
  server never issues any, and ignores the field.

The server answers JSON:

- No job: `{"jobReady": false}`.
- A job: `{"jobReady": true, "mediaTypes":
  ["application/vnd.star.starprnt"], "jobToken":
  "<token>"}` [JSON Response]. `deleteMethod` is not
  sent, so the printer uses its default: DELETE.

Server choices within the contract:

- A poll whose MAC is not a configured printer, or
  whose station is not on the cloudprnt channel,
  answers **403** — the guide's own example for 403 is
  "MAC is not in an allow list" [General Server Error
  Responses]. The poll is logged.
- A poll while the station's claim is outstanding and
  the printer still reports that claim's token answers
  jobReady true with the SAME token (the guide's
  failure flow has the printer re-GET a job the server
  still reports available).
- A poll reporting `printingInProgress` is offered
  nothing (the guide notes the response is ignored
  while printing).
- A poll whose token no longer matches the outstanding
  claim means the printer moved on without confirming:
  the claim is released as a failed attempt (the
  worker's backoff and attempt ceiling) rather than
  presumed printed — a lost ticket is worse than a
  duplicate. The guide's missed-DELETE inference
  (assume completion) is deliberately NOT taken, for
  the same reason.
- A station configured cloudprnt + escpos is a
  misconfiguration: CloudPRNT carries StarPRNT streams
  only, so polls are answered jobReady false and the
  misconfiguration is logged at error level.

## Step 2 — Fetch (GET) [Print job requests (GET)]

`GET /cloudprnt?uid=<id>&type=<media type>&mac=<mac>&token=<token>`

- 200 with the job's bytes as the body and the media
  type as Content-Type. The bytes come from the print
  worker's own render path, so a job is identical on
  either channel.
- The GET is idempotent, as the guide requires:
  re-GETting the same token serves the same job until
  the confirmation changes the state — byte-identical,
  because a receipt render is stamped with the job's
  own creation time rather than the fetch time
  (CR-06).
- If the station's format has been changed away from
  StarPRNT since the claim, the fetch answers 404 and
  the claim is released as a failed attempt: the bytes
  the printer asked for no longer exist (CR-07).
- 404 when no claimed job matches the station + token;
  415 when `type` names a media type this server does
  not serve; 401/403 as in the poll.
- The `X-Star-Mac` / `X-Star-Token` headers are
  accepted as equivalents of the query parameters
  [Client HTTP Request Headers].

## Step 3 — Confirmation (DELETE) [Print job confirmation (DELETE)]

`DELETE /cloudprnt?uid=<id>&mac=<mac>&code=<status code>&token=<token>`

- `code` "200 OK" (a strictly parsed three-digit
  code in the 2xx range): the claim settles — the job
  is marked printed.
- Any other code (410 out of paper, 511 media
  decoding error, ...): the claim is released back to
  the queue as a failed attempt, with the parsed code
  kept in the job's error for the staff screens. An
  unparseable code is never a success, and the raw
  string is never stored or logged — only the parsed
  number, or the fact that it was unreadable (CR-18).
- The answer is 200 with an empty body. A confirmation
  naming an unknown token is also acked 200 (and
  logged): the printer retries confirmations (the
  `retry` parameter), and a retry for an
  already-settled job must read as success.
- A claim that is fetched but never confirmed is
  released by the print worker once it is older than
  `cloudprnt_claim_timeout_secs` (default 600) — the
  same failed-attempt bookkeeping. This covers a
  printer dying mid-job and a confirmation lost
  beyond the printer's own retries.

## Authentication [Security]

HTTP Basic Authentication, as the guide specifies:
without valid credentials the server answers **401**,
and the printer retries the same request with its
configured user name and password.

Credentials come from two layers, the printer setup
page winning per field over the environment (the same
merge as every other printer setting):

- the `CLOUDPRNT_USERNAME` / `CLOUDPRNT_PASSWORD`
  environment variables (never config.toml, never
  logged), compared in constant time;
- the setup page's CloudPRNT user name and credential.
  A credential typed into the page is stored ONLY as
  an Argon2id (PHC) hash in `printer_settings` — the
  plaintext never reaches the database — and the gate
  verifies the presented password against that hash
  (fix pass 2026-11-21, CR-08). Page-stored values
  written before hashing existed do not verify and
  must be re-saved on the page; the gate fails closed
  rather than comparing plaintext.

"Configured" is always a deliberate state on one of
the two layers: while neither layer holds a complete
pair, the endpoint answers 404 to everything — an
unconfigured integration does not expose the endpoint
(the house pattern of the former payment webhook).

Per-station pairs (S3-05, 2026-11-22, migration 23):
the station is routed by the MAC the printer asserts,
which is not itself a secret — so with ONE shared pair,
either printer's credential authenticated the other
station's polls, and a leaked counter credential could
pull (and confirm away) kitchen jobs. The setup page
therefore carries an optional OWN user name + credential
per station. The gate resolves the station from the
request's MAC first and checks that station's pair: a
station with a complete pair of its own answers to it
alone. A station without one keeps using the shared
pair above, so deployments that never set the pairs
behave exactly as before; once both stations have their
own, the shared pair authenticates nothing. Station
pairs live only on the page and are stored hashed, like
the shared page credential; clearing a station's user
name on the page removes its pair entirely. A station
pair only half present in storage counts as unset. The guide
strongly recommends TLS with Basic; the deployed
endpoint is HTTPS-only for this reason (a deploy-day
item, docs/HARDWARE.md).

Failure throttling (RP-07, 2026-11-22): the gate counts
FAILED authentications per (printer MAC, source address)
pair and per source address, in memory. After 10
failures from one pair inside 10 minutes — or 30 from
one address across all MACs — further requests from
that pair / address are answered **429** for 5 minutes,
refused before any credential verification runs (for
page-stored credentials that verification is a full
Argon2 on the blocking pool shared with staff logins,
so the throttle also caps the CPU an unauthenticated
caller can burn). A successful authentication clears
both counters for the source, and successes are never
counted: a correctly configured printer's own polling
can never lock it out, and once a mistyped credential
is fixed, the printer is back on a later poll — at the
latest when the short window lapses. Counters are per
process and reset on restart, like the login throttle.

## Media type [Content Media Types]

`application/vnd.star.starprnt` — the StarPRNT command
streams from app/src/starprnt.rs. The mC-Print2/3
accepts it on every firmware version, and its cut and
drawer-kick commands ride inside the data, so a cash
receipt kicks the counter drawer's DK port exactly as
it does over TCP.

## Queue integration

`print_jobs` stays the single source of truth. A poll
claims the station's oldest due job in one UPDATE
(status `claimed`, a fresh 256-bit token in
`cloudprnt_token`, `cloudprnt_claimed_at` stamped).
The claim is conditional three ways: the row must
still be `pending` in the UPDATE's own WHERE (the
predicate PostgreSQL re-checks when two claims race
for one row), no other claim for the station may be
outstanding, and a partial unique index
(`print_jobs_one_claim_per_target`) backstops both —
two claims for one station can never coexist, and a
claim that loses the race reads as "nothing to
claim" (CR-01). The status + token conditions ride
every later UPDATE, so a stale request can never
settle a claim that has moved on. The TCP worker
claims through the same statement before sending and
settles through the same token-conditioned writes,
so the two channels never compete for a job (CR-10). Job statuses on the
staff screens are unchanged: a claim is invisible
until it settles as printed or falls back to
pending/failed.

## Out of scope (guide features not implemented)

- The MQTT method and the server-setting information
  request (MQTT-version only).
- Client Action requests (firmware reporting, display
  and barcode-reader peripherals): the shop has none.
- The `application/vnd.star.starconfiguration` job
  type (remote firmware/settings updates).
- `jobGetUrl` / `jobConfirmationUrl` alternates and
  the GET form of `deleteMethod`: the single endpoint
  serves all three steps.
