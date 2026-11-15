# Final QA Summary — Restaurant Order Comprehensive QA Programme

- **Date:** 2026-11-14 (JST)
- **Scope:** `~/projects/restaurant-order` on sagar — Rust/Axum, port 3200,
  DB `restaurant_order`, KOMOJU **test mode only**. EC app used as
  read-only reference; Sakura VPS untouched.
- **Safety:** pre-QA `pg_dump` restore-proven before testing
  (`restaurant_order-preQA-20261114.dump`; scratch restore matched staff,
  orders, items, table sessions exactly); a second dump preceded the fix
  loop. No commits were made during the QA programme itself; the whole
  body (this summary included) was afterwards committed at Basnet's
  direction as `eca5d7d` on 2026-11-14. *(Header refreshed in Stage 3,
  2026-11-15: the original handover line here named a pre-commit HEAD
  and an uncommitted-path count that no longer describe the tree.)*
- **Final gate:** `scripts/check.sh` → **ALL CHECKS PASSED** (fmt, clippy,
  39 unit tests incl. 2 new, cargo audit — one pre-existing allowed
  warning). App healthy on :3200 at handover.

## Totals

| Measure | Count |
|---|---|
| Recorded checks across all batteries (raw) | 167 |
| Raw pass / fail | 135 / 32 |
| Confirmed defects among the raw fails | 13 (below) |
| Harness/assertion artefacts among the raw fails | 19 — each re-run to a pass in a follow-up battery |
| Post-fix retests | 13/13 PASS (R1–R9) + 9/9 verification + browser logout 4/4 + browser admin form 1/1 |
| Visual captures (final run) | 79/79 HTTP 200, **0 overflow, 0 JS errors** |
| Cargo unit tests | 39 PASS (2 added by this programme) |

The raw fail count needs the sentence above it: the batteries were run
adversarially against my own harness as well as the app, and every raw
fail is accounted for in the per-area reports — defect (fixed + retested)
or harness error (corrected + re-run). **No check was left in a failing
state.**

## Critical findings (P0 / P1)

- **P0: none found.** No path to another customer's data by forgery, no
  way to move a price or total, no webhook forgery/replay hole.
- **P1 — Takeout phone-history disclosure (FIXED):** a failed status
  lookup still listed the phone's today's orders (pickup numbers =
  the other credential half), and the lookup was unthrottled. Now
  throttled, and history renders only after a successful pair match.
- **P1 — Admin forms dead in a real browser, incl. Log out (FIXED):**
  two multiple-click guards (customer app.js + admin.js) loaded together
  on the staff surface cancelled every plain form's first submit.
  Curl-based tests could never see it; Chromium instrumentation did.
  Staff asset set aligned with EC admin (admin.js only).
- **P1 — Admin missing its base CSS layer (FIXED):** staff pages loaded
  design.css instead of style.css, leaving every design token
  unresolved — the "primitive" admin and the off-family login page.
  Now loads style.css → admin.css exactly as EC admin does.
- **P1 — posture, NOT changed (Basnet's own setting):** public staff
  allowlist (`0.0.0.0/0`) + `cookie_secure=false` are his temporary dev
  configuration for tunnel testing (2026-11-14). Left untouched on
  purpose; restore both at Session 6 (LAN allowlist, Secure behind TLS).

## P2 / P3 findings — all fixed and retested

P2: security headers added (CSP suite + nosniff + frame deny + referrer);
staff session ID rotates at login (fixation).
P3: order-note 200-char server limit; non-numeric quantity refused
instead of silently becoming 1; invalid `payment_method` refused instead
of silently becoming pay-at-pickup; corrupt images (valid magic, garbage
body) refused by decode; bill `?message=` reflection closed (one-shot
flash instead); table tokens redacted from request logs; cart
`add_quantity` gained the owner predicate; 21 MB body limit on the image
route; five unused dependencies removed (a sixth, `encoding_rs`, was
kept — the audit listing it as unused was wrong; it encodes print
tickets).

## Financial mismatches
**None.** Mixed-tax baskets, split payments, over-tender change and
prepay release all reconcile to the yen across menu → cart → snapshot →
payment → bill (headline case ¥3,500 exact, re-verified after every
fix). **One question was left open (OQ-1, in the financial report):** the
included-tax *display* line uses net-floor division (¥38/¥464 where
floor-of-tax gives ¥37/¥463 on the sampled baskets). Totals are
unaffected; the convention is EC-inherited and was **not** changed
silently. Basnet ruled on 2026-11-14: switch (B) — floor-of-tax is implemented and retested (¥38→¥37, ¥464→¥463 on the reference baskets; totals unchanged; see the financial report).

## Visual defects
Admin table overflow on small viewports (fixed: the table scrolls
internally ≤860px; final run 0 overflow everywhere) and the P1 base-CSS
defect above. Customer surface was clean from the first run; the only
customer-side overflow ever recorded was caused by this programme's own
XSS fixture name and disappeared with the fixture. Favourites hearts
removed cleanly (below).

## Directed change executed
**Favourites removed** (Basnet, 2026-11-14 21:06 — the explicit approval
his no-deletion rule requires): route/controller/service/session key,
view fields, template includes, CSS and strings excised; session-only
storage, so no migration; recorded in BRING_IN_INVENTORY.md and
RESTAURANT_FEATURE_MATRIX.md; verified gone (404 on the old path, no
heart UI, zero class residue, order flow intact, gate green).

## Remaining risks / recommendations
1. **Session 6 hardening** (already scoped): restore the staff IP
   allowlist, `cookie_secure=true` + HSTS at the production proxy,
   printer hardware, on-prem backup routine.
2. **OQ-1** — resolved 2026-11-14: Basnet ruled floor-of-tax; implemented and retested the same evening (before/after figures in the financial report).
3. P3 observations documented, not fixed: CF-Connecting-IP trusted
   unconditionally (mitigated by loopback bind); no absolute session
   lifetime cap; one `document.write` in admin.js (own escaped markup).
4. ~~`tools/qa/` should be gitignored before commit~~ — DONE:
   `tools/qa/` is gitignored (it holds a live session state file);
   `docs/qa/evidence/` was committed with the body.
5. Login throttles are in-memory and shared from 127.0.0.1 behind the
   tunnel — expected dev behaviour; revisit if the tunnel becomes the
   production ingress (the lookup throttle already keys on phone + IP).

## Test residue (itemised, nothing of Basnet's touched)
- 13 QA tables (QA-TA…TH, QA-P0…P5) **deactivated**; their test orders
  remain in the dev DB history.
- QA category (QA検証, inactive on the customer surface) and QA items
  (QAサラダ, QA売り切れ) remain for staff-side reference; all XSS
  fixtures (item, option group, content page, notice) **deleted**.
- qa-staff@example.com remains **deactivated** (Phase E + QA account).
- Dozens of QA orders/payments/print jobs from the batteries remain in
  the dev DB (labelled by QA tables/phones 0907777000x).
- The fake printer on :9100 is again the original Session-3 script
  (`/tmp/fake_printer.py`), restarted after QA; the QA capture listener
  was removed. Scratch DB dropped; the Playwright storage-state file
  (live session cookie) deleted.

## Release-readiness judgement
**Ready for Basnet's review and commit; functionally and financially
sound for continued development. Not yet a production deploy** — that
remains Session 6 (hardening + in-store setup); OQ-1 was ruled (floor-of-tax) and implemented on 2026-11-14.
The two browser-only P1s found here (dead admin forms, missing base
CSS) are the strongest argument for keeping a real-browser pass in
every future phase gate: the curl suites were blind to both.

Reports: VISUAL_QA_REPORT.md · SECURITY_TEST_REPORT.md ·
TAMPERING_TEST_REPORT.md · FINANCIAL_RECONCILIATION_REPORT.md ·
FUNCTIONAL_TEST_REPORT.md · PERFORMANCE_TEST_REPORT.md ·
evidence under `docs/qa/evidence/` (79 screenshots, visual-checks.json,
31 battery scripts, 27 result files).
