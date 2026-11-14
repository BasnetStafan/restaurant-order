# Security Test Report — Restaurant Order

- **Date:** 2026-11-14 (JST)
- **Environment:** dev app on sagar (`basnet@100.75.255.43`), Rust/Axum, port 3200,
  DB `restaurant_order` in the `agentic-db` container, KOMOJU in **test mode only**.
  HEAD `227424b`; all work uncommitted (review-before-commit rule).
- **Safety baseline:** pre-QA dump `~/backups/restaurant-order/restaurant_order-preQA-20261114.dump`
  restore-proven into a scratch DB before testing (staff=2, orders=22, menu_items=2,
  table_sessions=12 — matched live exactly). A second dump was taken before the fix loop
  (`restaurant_order-preFix-20261114.dump`). The scratch DB was dropped after use.
- **Method:** read-only code audit (full source) + dynamic attack batteries over HTTP
  (scripts + raw results under `docs/qa/evidence/scripts/` and `docs/qa/evidence/results/`).
- **Raw dynamic tally (security batteries b4* + s15):** 34 recorded checks, 24 pass / 10 fail.
  Every failing check that traced to a real defect is listed below with its fix and a
  **passing retest** (retest battery R1–R9: 13/13 PASS). Remaining raw fails were
  harness/assertion artefacts, each re-run to a pass in a follow-up battery.

## Verified safe (no defect found)

- **CSRF:** missing/wrong token on state-changing POSTs → 403 with a valid session
  cookie; token compared in constant time; header token accepted before body parsing.
- **XSS:** stored payloads (`<script>alert(1)</script>`) planted in item name/description,
  CMS notice, CMS content page and option-group name rendered **escaped on all five
  surfaces** (Askama auto-escaping; no `|safe`/raw HTML anywhere in templates).
- **SQL injection:** probes on search/lookup/login inputs are parameterised — clean
  refusals, no error leakage, no data returned.
- **Webhooks:** HMAC-SHA256 over the raw body verified before parsing; event-ID ledger
  makes replays idempotent; a signed capture with a mismatched amount marks the
  payment **failed** instead of applying it. (Details in the financial report.)
- **Passwords/sessions:** Argon2id hashing with dummy-hash timing equalisation on
  unknown accounts; session tokens are CSPRNG; cookies are HttpOnly + SameSite=Lax
  with scoped paths (verified from raw headers). `Secure` is off **by dev config**
  (see F-01).
- **Error hygiene:** error pages leak no SQL/stack text; oversized bodies refused
  (413 at the webhook's 256 KB route limit; 100 KB form field refused).
- **Login throttle:** 5 failures per (email, IP) lock the pair for 15 minutes;
  a correct password is refused while locked (verified dynamically).

## Findings and fixes

### SEC-1 (P2) — No security response headers — FIXED, retested (R1)
Pages carried no CSP, X-Content-Type-Options, X-Frame-Options or Referrer-Policy.
**Fix:** a `security_headers` middleware in the page stack (`app/src/routes.rs`):
CSP `default-src 'self'` with first-party-only sources (`'unsafe-inline'` retained
for script/style because templates use inline confirm handlers and style attributes —
all first-party and escaped), `frame-ancestors 'none'`, `object-src 'none'`,
`base-uri 'self'`, `form-action 'self'`; plus `nosniff`, `DENY`, `same-origin`.
No HSTS: TLS is terminated upstream (dev tunnel today; the production reverse
proxy at deployment), which is where HSTS belongs. **Retest:** all four headers
present on `/`, `/takeout`, `/admin`.

### SEC-2 (P2) — Staff session ID not rotated at login (fixation) — FIXED, retested (R2)
The anonymous pre-login session ID became the authenticated one unchanged.
**Fix:** `session.cycle_id()` on successful authentication
(`app/src/controllers/staff/auth.rs`), before the staff ID is stored.
**Retest:** the `staff_session` cookie value differs before/after login.

### SEC-3 (P1) — Takeout status lookup disclosed a phone's orders without the credential pair — FIXED, retested (R3/R4)
Two compounding defects in `POST /takeout/status`:
1. The purpose-built lookup throttle (`auth_throttle::lookup_*`) existed but had
   **zero call sites** — unlimited guesses against sequential daily pickup numbers.
2. Worse: after a **failed** pair lookup, the page still rendered "today's orders
   under this phone" — pickup numbers, totals and statuses for the phone alone.
   The returned pickup numbers are the other half of the credential, so the pair
   check was effectively bypassable by anyone who knew a customer's phone number.
**Fix:** the lookup is throttled per phone + IP on the same counters as staff
login (5 failures → temporary refusal with a dedicated message, JA/EN), and the
phone history is rendered **only after a successful pair match**
(`app/src/controllers/customer/takeout.rs`). **Retest:** failed lookup shows no
history; correct lookup works; after 5 failures even the correct pair is
temporarily refused with the throttle message.

### SEC-4 (P3) — Reflected `?message=` text on the bill page — FIXED, retested (R9)
`/bill?message=<anything>` rendered attacker-supplied text as a shop notice
(HTML-escaped, so social-engineering only). **Fix:** bill notices now travel in
the one-shot session flash; the query parameter is ignored entirely
(`app/src/controllers/customer/billing.rs`). **Retest:** injected text absent;
a genuine notice (invalid pay amount) still shows exactly once (flash regression
check in the functional battery).

### SEC-5 (P3) — Corrupt image accepted on magic bytes alone — FIXED, retested (R8)
A file with a valid PNG header and garbage body was stored and served.
**Fix:** uploads must fully decode (`image::load_from_memory`) before storage
(`app/src/services/image_upload.rs::store_image`), behind the existing
magic-byte check. Two cargo unit tests added (corrupt-with-valid-magic refused;
a real encoded PNG decodes). **Retest:** corrupt upload leaves `image_path`
unchanged. SVG remains refused, as before.

### SEC-6 (P3) — Dining-table tokens written to request logs — FIXED
Request logs recorded the full path, including live `/t/<token>` URLs
(30-day retention) — a log reader gained table-session credentials.
**Fix:** the logger records `/t/<redacted>` (`app/src/logging.rs`). Verified in
the running server's log output after restart.

### SEC-7 (P3) — Cart `add_quantity` UPDATE lacked the owner predicate — FIXED
Defence in depth: the identical-line merge updated by bare line ID while every
sibling mutation scopes by cart owner. Not exploitable as called (the caller
passes an owner-scoped line), but the invariant is now uniform
(`app/src/repositories/cart_repository.rs`, `OWNER_WHERE` like `set_quantity`).
Covered by the post-fix financial regression (mixed basket totals exact).

### SEC-8 (P3) — No body limit on the image-upload route — FIXED
The 20 MB service check ran only after the whole body was buffered.
**Fix:** `DefaultBodyLimit` of 21 MB on `POST /admin/items/{id}/image`
(`app/src/routes.rs`), mirroring the webhook route's existing limit pattern.

### SEC-9 (P3) — Unused dependencies — FIXED (one audit correction)
Removed from `app/Cargo.toml`: `jsonwebtoken`, `pulldown-cmark`, `lettre`,
`ammonia`, `csv` (zero source usage; the workspace now builds 340 crates).
**Correction to the code audit:** `encoding_rs` was listed as unused but **is**
used (`app/src/escpos.rs`, SHIFT_JIS ticket encoding) and was kept.

## Noted, not changed

### F-01 (P1, posture) — Public staff allowlist + `cookie_secure = false`
`staff_allowed_ips = ["0.0.0.0/0", "::/0"]` and `cookie_secure = false` are
**Basnet's own temporary dev settings** (2026-11-14, for tunnel testing) and were
deliberately **not** reverted. Recommendation for Session 6 (in-store deploy):
restore a LAN-scoped allowlist and set `cookie_secure = true` behind TLS.

### Documented P3 observations (no fix in this programme)
- The IP guard trusts `CF-Connecting-IP` unconditionally — mitigated today by the
  loopback bind; revisit when the tunnel becomes a named production ingress.
- Sessions have inactivity TTLs (staff 8h, customer 12h) but no absolute lifetime cap.
- One `document.write` pattern in admin.js (own, escaped markup) — replace if the
  file is next touched.
- The login throttle keys on peer IP, which collapses to 127.0.0.1 behind
  cloudflared; the new lookup throttle keys on phone + IP, so it stays effective.

## NOT IMPLEMENTED (mandated areas with no feature to test)
Customer accounts / member authentication — the platform is phone-only by
design (roadmap decision C1). No provider-refund surface exists (KOMOJU test
mode; refunds are a roadmap item). See the final summary's scope table.
