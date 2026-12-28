# Workbook — Printer setup page

Admin printer setup (Basnet, 2026-11-20): printer MAC and the
other printer variables are updatable from the admin page, not
only by editing the server config file. Storage follows the
shop_profile pattern: a single-row `printer_settings` table
(migration 20261114000019); a field saved on the page wins over
the config file, a field never saved keeps the config value —
a fresh install and all existing suites behave exactly as
before. The print worker and the CloudPRNT handlers resolve
the effective settings at job/poll time
(`printer_settings::load_effective`); nothing caches them, so
a save routes the very next job or poll without a restart.

Access: the `settings` permission (the permission catalogue's
second key, added with this page — the project had no
settings-level permission before; the shop profile pages
remain login-gated as they always were). Granted/revoked per
staff member on the account form, default deny, checked
server-side on every request.

| ID | Check | Expected |
|----|-------|----------|
| PS-01 | Staff WITHOUT `settings` opens or posts /admin/printers | 403 on GET and POST; no Printers entry in their sidebar |
| PS-02 | With NO DB settings saved, the page (as a holder) shows effective values | Every field's source reads "Config file"; the CloudPRNT URL block shows `public_base_url` + /cloudprnt (PS-13); printing and the CloudPRNT sim behave exactly as the pre-page baselines |
| PS-03 | Grant `settings` via the real account form | The Printers link appears and the page loads (200) |
| PS-04 | Live MAC routing: app runs with counter=cloudprnt + MAC-A in the CONFIG; the sim passes against MAC-A. Then save MAC-B for the counter on the page (app NOT restarted) | A poll from MAC-B is accepted (station resolved, not 403); a poll from MAC-A now gets 403 |
| PS-05 | Live TCP routing: kitchen jobs go to a fake printer on :9100; save kitchen port 9101 on the page (app NOT restarted) | The next kitchen job is captured by a second fake printer on :9101, not on :9100 |
| PS-06 | Invalid saves: malformed MAC; port 70000; the same MAC on both stations; CloudPRNT channel with no MAC; TCP channel with an empty host | Each save is refused with field errors (200, never 500), and the stored row is byte-identical afterwards — no partial save |
| PS-07 | Credential handling: save a CloudPRNT credential on the page | The credential string never appears in the page HTML; the page reports it as set on this page; with no env credentials configured, polls authenticate against the page-saved credential (wrong one → 401, right one → accepted); saving again with the credential field blank keeps the stored one. At rest, the stored value is an Argon2id hash of the credential, never the credential itself (CR-08) |
| PS-08 | MAC canonicalisation: save a MAC written as `00-11-62-0D-82-98` | Stored as `00:11:62:0d:82:98`; a poll spelling it lowercase with colons routes |
| PS-09 | Regression with the row wiped back to all-NULL | test_printing.sh, test_billing.sh, test_dine_in.sh, test_staff.sh, test_counter_entry.sh and the CloudPRNT sim all hold their baselines |
| PS-10 | CloudPRNT auth failure throttling (RP-07): repeated wrong-credential polls from one (MAC, address) pair, then a success, then more failures | 401 for the first 10 failures, then 429 for 5 minutes — including for the correct credential during the lock (refused before verification); a success clears the pair's counters, so a fresh run needs the full 10 failures to lock again (design and limits: docs/WORKBOOK_PRINTING.md P-29, docs/CLOUDPRNT.md) |
| PS-11 | Per-station CloudPRNT logins (S3-05, Batch 3b; migration 23): set the kitchen's own user name + credential on the setup page; the counter keeps none | Kitchen polls authenticate ONLY against the kitchen pair (stored as an Argon2id hash): the shared credential is refused for the kitchen MAC. The counter, with no pair of its own, still authenticates with the shared pair. Clearing a station's user name removes its pair entirely (credential included) and returns the station to the shared login. A station credential typed without its user name, or a user name with no credential typed or stored, is refused at save; a station pair only half present in storage counts as unset |
| PS-12 | config.toml carries a misspelled printer format or channel (e.g. kitchen_printer_format = "star", counter_printer_channel = "cloud") (Batch 3b, platform) | The app refuses to boot, naming the bad value and the accepted spellings — no silent degradation to ESC/POS/TCP. Per-station ports may also be set in the config file (kitchen_printer_port / counter_printer_port), each falling back to the shared printer_port |
| PS-13 | The CloudPRNT address on the page, opened through the tunnel (plain HTTP to the app) or on any other address (2026-12-28) | Always `public_base_url` + `/cloudprnt`: `https://` whenever the public address is, and never taken from the request's Host header |

PS-13 outcome (2026-12-28): pass. Unit test, and the page on a spare instance with the tunnel settings: `http://shop.example/cloudprnt` before, `https://shop.example/cloudprnt` after.

Suite: scripts/test_printer_settings.sh (PS-01..PS-08).
PS-09 is the regression step recorded in
docs/RESTAURANT_TEST_RESULTS.md.
