# TIMuRu release-readiness audit, 2026-12-25

| | |
|---|---|
| **Scope** | The whole app at `spec-alignment-phase-2` HEAD `a337380`: code, data, docs, operations, guest and admin UI, and live functional behaviour |
| **Verdict** | **Not release-ready.** The core of the product (ordering, kitchen, register for cash and external card, RBAC, i18n) is solid and well tested. Release is blocked by: payment and money defects (mostly in the new Square work), one missing permission check, an undecided deployment model, no production build or deploy path, and production data hygiene |
| **Method** | 1 check gate, 28 regression suites, 1 code review, 5 static audits (security, money/tax, robustness, spec/release ops, i18n/copy/a11y), 3 live headless-browser audits (admin usability on phone and tablet, guest UX and accessibility, functional end to end). Every blocker and High was verified against code or a live run; the lead auditor re-read the code for the top items |
| **Detail** | Every finding (evidence, file:line, fix, effort) is in the per-area files listed in §9. This document is the decision summary |

---

## 1. Evidence that ran

| Check | Result |
|---|---|
| `scripts/check.sh` (template lint, fmt, clippy `-D warnings`, 177 unit tests, docs, cargo audit) | **Pass.** No vulnerabilities; 2 unmaintained crates (`chrono` at runtime, `basic-toml` at build time only) |
| 28 suites (`scripts/test_*.sh`), run one at a time | **26 pass. Printing passes 60 of 61; printer_settings passes 13 of 21** (known W5-F4: the CloudPRNT sim takes the freeze's bill slip for its receipt, and a held counter claim stalls the TCP kitchen queue; correction 2026-12-25): FR-05 fails on every run, but the app is correct: a live reprint of a formal receipt queued and printed a linked copy. The suite itself is wrong (FR-04's `new_session_order` overwrites `SID` at `test_printing.sh:446` before FR-05 saves it at :455). The first runs of printing and printer_settings also failed (18 and 8 checks) because a CloudPRNT claim stayed stuck for 10 minutes after a suite restart. That is robustness finding ROB-5 happening live, not a code regression. New since the last count: square 17, app_review 15, ux_wave4 36, ux_wave5 44, printing 61 |
| `/code-review high` on the 23 commits not yet on master | 11 important findings, all in the Square payment work |
| Functional end to end on a throwaway branch: dine-in, takeout, counter entry, register, concurrency, edge inputs, RBAC; role crawls of 150 pages (manager) and 80 (each other role) | Hand-computed totals and tax matched to the yen on the bill, receipt, Day report, X and Z. Every concurrency and double-submit test had exactly one effect. CSRF checks refuse bad tokens. 18 findings (FN-1..18), 8 known findings reproduced live |
| Browser: 169 admin captures (390, 375, 768, 820, 1024, 1180 px; EN, plus JA on key pages), 80 guest page states, a keyboard pass, reduced motion, slow 3G, offline | axe: **0 violations**. 0 console errors, 0 HTTP errors. Prices, option deltas and per-rate tax on guest screens are correct |
| Backups | Proven backups taken before any DB-touching step (`~/backups/restaurant-order/`) |

---

## 2. Release blockers

Each blocker must be fixed or explicitly waived by the owner before release.

| # | Blocker | Source IDs | Recommended approach | Effort |
|---|---|---|---|---|
| B1 | **Square payments are not safe to switch on.** The same bill can be paid twice (counter cash while a terminal checkout is pending). Voiding a Square-paid bill never refunds the card. Repeated partial returns reuse one idempotency key, so Square pays once while the books record twice. A Square refund is sent before the DB commit, so a failed commit leaves an unrecorded refund. Captures can land in a Z-closed day. X/Z and the Day report leave Square out of the tender figures. HTTP calls have no timeouts and are made while holding the register lock. An interrupted start leaves a bill stuck forever. Amount mismatches spam alerts, and refund status is never followed up | CR-1..11, MONEY-1,2,6–10, ROB-1,2,4, SEC-8, REL-3,4 | **Release with Square OFF** (it is inert while no `SQUARE_*` env is set) and make the production gate refuse `SQUARE_*` until fixed. Then fix it as one OpenSpec change: write the pending row first and commit; call Square with a 5–10 s timeout outside the register lock; unique idempotency key per refund attempt; counter payment subtracts pending checkouts or refuses; void routes Square payments through refund or refuses; Z refuses while checkouts are pending; add a Square column to X/Z and the Day report dated by capture time; dedupe alerts and show them on a staff screen; handle `refund.updated` and sweep rows with no checkout id. Add Square cases to `test_reconcile.sh` | M (gate) / L (fix) |
| B2 | **Bill unlock has no permission check.** `POST /admin/billing/{id}/unlock` is the only bill action without `gate()`, so any signed-in staff account in the branch (kitchen, service) can unfreeze a bill. That also clears its discount, and no reason is recorded. Reproduced live with a kitchen account | SEC-1 (reproduced) | Add the `register_admin` gate used by refunds plus a required reason stored in the audit row (spec §6.1, §7.7). Add an RBAC suite case per role | S |
| B3 | **Void works on an unpaid bill.** A void on an open or bill-requested session sets `voided_at` only. The session stays orderable and payable, and the void takes no row lock. Reproduced live: after a void, the guest ordered again and ¥1,234 was collected | MONEY-3 (reproduced) | Refuse a void unless the session is closed (or define "void an open bill" as cancel plus close), and `SELECT … FOR UPDATE` the session first | S |
| B4 | **Returns over-refund when a bill discount applies.** A return refunds the undiscounted line price: 2 × ¥1,000 at 50% off, paid ¥1,000, returning one refunds ¥1,000. Reproduced live: returning 1 of 3 lassi refunded ¥480 against a discounted share of about ¥456. Void refund slips also print the whole undiscounted bill, including lines already returned (MONEY-12) | MONEY-4, MONEY-12 (reproduced) | Owner ruling on spec §8.5 "line amount" (we recommend the line's discounted share, the same allocation §8.3 uses). Then refund that share, print it on the slip (MONEY-12), and add a billing suite case | S–M |
| B5 | **Deployment model undecided, and the IP guard can be spoofed on a VPS.** The spec says shop LAN only, while the owner and HARDWARE.md say VPS. On a VPS: LAN ESC/POS printers are unreachable; any loopback peer may set `CF-Connecting-IP`, so behind a same-host nginx or Caddy a client forges an allowed IP and gets a fresh throttle bucket per request; and the committed `config.toml` opens `/admin` to every address | REL-1, REL-2, SEC-2 (verified), REL-13 | **Owner decides LAN or VPS** (OpenSpec change to spec §2.5/§16). Code fix either way: trust `CF-Connecting-IP` only when `TRUST_CF_HEADER=1` and the peer is in `trusted_proxy_ips` (not loopback by default); the production gate refuses `0.0.0.0/0`. For a VPS: CloudPRNT for every station, and document the proxy strip and set rules | S (code) / M (VPS printing) |
| B6 | **No production build, deploy or recovery path.** The app runs as a debug `cargo run` build with 2 MiB worker stacks and a stack-overflow history. Nothing restarts it. Asset, upload and log paths resolve against the build machine. Migrations run at boot with no backup first. Backups are manual, tied to the dev container, have no retention and skip uploaded photos | REL-9, REL-10, ROB-7 | Release profile build; a systemd unit (or container) with restart-always, explicit `ASSET_DIR`/`UPLOAD_DIR`/`LOG_DIR`, and a raised thread stack size; a pre-migration `pg_dump`; a nightly proven backup by timer with retention, including `views/assets/images/uploads/`, copied off the machine; and a one-page restore runbook | M |
| B7 | **The shipped database would contain test residue.** About 590 active suite staff accounts (86 with `register_admin`, password written in the suite scripts), about 430 fixture branches and stale fixture orders. The suites also overwrite branch 1's printer settings row instead of restoring it | SEC-3, MONEY-19, this audit | Never ship this DB. Add a provisioning script that creates a clean install (one owner account, one branch, shop profile, printer settings) and run production from it. Make the suites deactivate their accounts and restore every row they touch. Deactivate the existing `rb-*`/`tm-*`/`fn-audit-*` accounts in dev | M |
| B8 | **Brand and shop content are hard-coded to one restaurant.** Commit `a337380` renamed TIMuRu to "Timmur" in templates and data, while the spec, CLAUDE.md, COPY_GUIDE, PRODUCT.md and DESIGN.md say TIMuRu. The guest catalogue holds one shop's story and marquee, the base title is the literal "Timmur", the receipt logo is compiled into the binary, and `home.rs` looks up a dish by name | REL-5, REL-6, I18N-1, I18N-24 | **Owner decides** the product name and the multi-shop model. We recommend one installation per shop for now. Move shop name, homepage copy and logo into shop-profile data edited in Settings, and make the guest catalogue hold only product copy. Then align the docs | M |

| B9 | **Cash and refund integrity holes (found live).** Every receipt reprint of a cash bill fires the drawer kick, and kitchen or service accounts can reprint through `/admin/print-jobs/{id}/reprint`, so they can open the till with no audit row (FN-6). A return followed by a void is counted twice: net sales show ¥-480 for a fully refunded bill (FN-3). A formal 領収書 can be issued, and a receipt reprinted as paid, for a voided and refunded bill (FN-4). Reprints carry no 【再印刷】 mark, so a formal-receipt reprint is an identical second original (FN-5) | FN-3,4,5,6 | Strip the drawer kick from reprints and gate reprint behind `billing` or `register_admin`, auditing every drawer open. Make the void refund only the unrefunded remainder per line and report it once. Refuse formal receipts and paid-receipt reprints on voided or refunded bills. Stamp every copy 【再印刷】 (spec O3) | S–M |
| B10 | **A new branch can never print, and paid takeout can't be corrected.** Creating a branch creates no printer-settings row, so the Printers form refuses every save and orders queue no kitchen ticket (the suites hide this by inserting the row in SQL) (FN-1). The takeout refund and void routes exist, but no screen shows their forms (FN-8) | FN-1, FN-8 | Insert a default printer-settings row in the branch-create transaction, plus a migration backfilling existing branches. Add the refund and void forms to the takeout order detail on the orders board, as spec §7.3 says | S |

**Also needed before release (owner calls, not code):** KR-1 table-link fix approved but not built (SEC-6, REL-8): build it or formally accept the risk for this release. The legal checks need a professional: privacy notice for takeout names and phones, whether a 特定商取引法 page applies, qualified-invoice fields on refund slips, and an empty issuer and registration number in every branch (REL-16..18).

---

## 3. High priority: fix in the release window

| Area | Finding | IDs | Fix | Effort |
|---|---|---|---|---|
| Money | Receipts, Day report and closing can't agree for a bill that crosses the business-date cutoff (orders dated at placement, payments at payment). The showcase shows a ¥22,120 gap on branch 1, 2026-12-19. Reproduced live: the closing showed cash ¥3,768 against ¥1,884 of sales | MONEY-5 (reproduced) | Date a bill's sales and tax by its settlement business date (or by the session's opening date) consistently in every report. Add a reconcile suite case that crosses the cutoff | M |
| Tests | Suite FR-05 checks the wrong session, so it always fails | FN-18 | Save `SIDKEEP` before FR-04 in `scripts/test_printing.sh` | S |
| Functional | Guest pages always show branch 1's shop name, phone and address (FN-2). Cash takeout paid at pickup prints no receipt and opens no drawer (FN-9). Orders keep landing in a Z-closed date, flagged "changed after the close" (FN-10). Changing the business-day start silently re-dates past and Z-closed orders and payments (FN-11). Refund-slip reprints always fail, and a drawer-job reprint prints a kitchen slip (FN-7). An item priced near 2^62 makes its guest page return 500 (overflow, `tax.rs:209`) (FN / MONEY-16) | FN-2,7,9,10,11 | Resolve the shop profile by the table's branch; queue receipt and drawer at pickup payment; new orders after Z go to the next business date; store the business date on orders and payments at write time (never recompute); fix `reprint_kind` for refund and drawer jobs; cap prices and option deltas (e.g. ≤ ¥10,000,000) and use checked arithmetic | S–M each |
| Robustness | KDS, service view and orders board use the JST calendar day, not the business date. With a cutoff after midnight, open tickets vanish from the kitchen between 00:00 and the cutoff (reproduced) | ROB-3 | Use the branch business-date window in `order_repository` (374/475/542/865) and the takeout lookup | S |
| Printing | One unconfirmed claim blocks a station for 10 minutes (seen live), and the worker serialises per branch, not per station | ROB-5, ROB-6 | A short claim timeout for TCP (about 30 s); release claims at boot; one in-flight send per station | S–M |
| Security | Audit log and CSV export have no permission check or branch scope (reproduced: a kitchen account exported 5,000 rows from every branch). A password change doesn't end other sessions. Takeout checkout has no rate limit. Password hashing uses the minimum cost, and there's no per-account throttle ceiling | SEC-4,5,7,9 | Gate the audit log with `reports` and filter by branch (owner to confirm vs suite RB-09). Delete the other sessions on a password change. Per-IP and per-phone takeout limit. Argon2 m=19 MiB, t=2, plus a per-account ceiling | S each |
| Guest | Reduced motion pushes the bottom nav, cart bar and staff-call sheet off screen. Cart, Orders and Bill become unreachable | GUX-1, I18N-2 | In `design.css:353-364`, drop the global `transform: none !important`; disable only animations and transitions | S |
| Guest | When the item modal's add request fails, the add is sent again as a page submit, so the cart line doubles and the guest lands on a browser error page | GBUG-1 | `menu.js:351`: on fetch failure, show the catalogue error inline and don't call `form.submit()` | S |
| Guest | A refused add (sold out or option rules) closes the modal silently. Option choices show in Japanese on the English cart and bill | GBUG-4, GBUG-3 | Return a 409 with a catalogue message and keep the modal open. Use the stored English option names in `dine_in.rs:798`, `takeout.rs:599`, `billing.rs:166` | S |
| Admin | Counter entry writes to the DB just by viewing (opens a table session or creates a takeout draft). Tables show "Occupied ¥0" | BUG-1 | Create the session or draft on the first add, not on the GET | S |
| Admin | On the bill, the next step sits about 2,100 px down behind a return form, "Go to payment" is a dead link on open bills, and return and void forms show on unpaid bills | UX-3, BUG-2, BUG-3 | Reorder: summary, then primary action ("Start billing" or Pay), then items. Show return and void only when something is paid, behind a "More actions" disclosure | S–M |
| Copy | English-only and mixed messages reach JA staff ("名前 is required."), raw printer errors ("os error 111") are shown, error banners fail contrast at 3.96:1, and there's a glossary drift (取消 for cancel) | I18N-3..6,10, BUG-4 | Move the messages into the catalogue with `{field}` placeholders; map transport errors to "Printer not reachable — check power and network"; `.form-error` uses `--danger-ink`; fix the glossary | S–M |

---

## 4. Admin usability on iPhone and iPad (owner's question)

**Verdict.** iPad landscape (1024–1180) is comfortable for the cashier and the kitchen. **iPhone and iPad portrait are not comfortable yet**: on most task screens the thing you came for is one to three screens down. No console or HTTP errors were found on any admin page.

| Role / device | Verdict | Main blockers |
|---|---|---|
| Cashier, iPad landscape | Comfortable with friction | The bill's primary action is buried (UX-3) |
| Cashier, iPad portrait / iPhone | Not comfortable | Counter entry: a 162 px sticky bar covers the menu, and the cart is at y=2061 (iPad) or y=5177 (iPhone) (UX-4) |
| Floor / service, iPhone | Not comfortable | Orders board: the first order is at y=1701, under an intro paragraph, filters and a 760 px print-failure panel (UX-2) |
| Kitchen, iPad | Comfortable | Light-mode top bar drifts from the palette (UX-13) |
| Manager, iPhone / iPad | Navigation hard | The setup checklist pushes every Home tile below the fold, even on iPad landscape (UX-1), and Home tiles are the only navigation at ≤1180 px |

**Top improvements by impact over effort** (all inside Marigold & Maroon and the CLAUDE.md rules):

1. **Home (UX-1):** collapse the setup checklist to a one-line progress chip ("Setup 5/7 ›") once it has been seen, or move it below the tiles, so the tiles are above the fold. S.
2. **Inputs at 16 px on touch screens (UX-5):** iOS zooms on every field today (14.88 px). One CSS rule. S.
3. **Top bar 88 px → 52 px (UX-6):** give the logo a size rule. S.
4. **Orders board on phone (UX-2):** collapse the print-failure panel to a count chip that opens a sheet, move the intro text behind "About this page" (UX-8), and turn the filters into one row of chips. S–M.
5. **Bill (UX-3):** summary, then primary action, then items; refund and void behind "More actions". S–M.
6. **Counter entry, portrait (UX-4):** a slim sticky header, and a bottom cart bar that opens the cart as a sheet. M.
7. **Account menu target (UX-7):** make it 44×44. It is the only language switch on phone. S.
8. **Long lists (UX-9):** row → detail editing instead of an open form on every row. M.
9. **Dashboard and closing on phone (UX-11):** a compact two-column figure grid. S.
10. **Billing floor tiles (UX-12):** larger, maroon-accented tiles for tables with money due; free tables stay compact. S.

---

## 5. Guest experience

Strong base: axe clean, prices and tax correct, the language toggle sticks, and sold-out items are refused. To improve:

- **Weight (GUX-2, GUX-17):** the 398 KB logo shown at 36 px, and 2.1 MB of menu photos with no `srcset` or modern format. On slow 3G the takeout first paint takes 6.6 s. Serve a 72 px logo and responsive WebP/AVIF photos.
- **Phone space (GUX-3, GUX-4):** fixed bars take 36–45% of the screen, the first dish starts 440–567 px down, and the cart bar duplicates the nav's Cart tab.
- **Item sheet (GUX-5):** "Add to cart" is below the fold. Make it sticky at the bottom of the sheet.
- **Copy and accessibility (GUX-6..16):** tax said twice on each card, focus not kept inside the modal, 29 identical "Add to cart" labels (add the dish name), half-width ¥ on the homepage, a sold-out dish listed under "Popular", a marquee with no pause, and Back closing the menu instead of the modal (GBUG-5).

---

## 6. Medium and Low, by theme

- **Security hygiene:** CSP still allows `unsafe-inline` scripts; raw table tokens can reach two log lines; a `settings` holder can create a Super Administrator; payments are still deletable by the runtime DB role; staff sessions have no absolute lifetime; failed logins write audit rows unauthenticated (SEC-10..18, MONEY-18).
- **Robustness:** a global takeout lock across branches; missing indexes on `print_jobs.table_session_id` and the session expiry index; no data retention; N+1 queries on billing tiles (about 100 queries for 18 tables); no panic catcher on CloudPRNT and the webhook; swallowed errors; hard-coded pool size (ROB-8..16).
- **Money (Low):** refund tax computed per day rather than per slip (¥1 drift); item discount not re-resolved after a price change; unbounded prices can overflow (MONEY-13..17).
- **Docs and ops:** README out of date (still describes the removed online-payment provider) and its setup fails on a fresh checkout; `.env.example` omits 14 of 18 env vars; no CI; spec §14/§15 and the Feature Matrix are stale; the `run.sh` "test data at startup" claim is false (REL-11..15, REL-23, ROB-16).
- **Repository:** 26 unpushed commits exist only on this machine, including a 135-file mixed checkpoint (`a337380`, "at the owner's direction") that also swept in uncommitted tooling. Three worktrees are still live, and there is no tag or CHANGELOG (REL-7). Push to a private remote and tag a release candidate.
- **Outside-source mentions (CLAUDE.md rule):** about 15 comments and docs still name outside products or reference sources, and `style.css` names a sibling project (REL-21, I18N-18).
- **Design-token drift:** `admin.css` still stacks four earlier themes under Marigold, and `style.css` keeps a legacy palette in `:root` (377 colours, 284 font sizes and 52 radii outside DESIGN.md). DESIGN.md's urgent `#E63E12` fails contrast (4.15:1); the CSS already uses `#D2360B`, so update DESIGN.md (I18N-25).

---

## 7. Owner decisions needed

1. **Deployment target:** shop LAN or VPS (B5). This drives printing, the IP guard and TLS.
2. **Multi-shop model:** one installation per shop (recommended for now) or true multi-tenant (B8, REL-5).
3. **Product name:** TIMuRu or Timmur (B8).
4. **Square:** approve release with Square off, answer SQ-1..3, and update spec M7/§10 (B1). **Decided 2026-12-26: deferred until after the first release (§10).**
5. **Spec §8.5:** what "line amount" means for returns on discounted bills (B4).
6. **Audit log access:** `reports` per the spec, or every role per the suite (SEC-4).
7. **KR-1:** build it or accept the risk for this release (SEC-6).
8. **Legal review:** privacy, 特定商取引法 and invoice fields (REL-16..18). **2026-12-26: REL-16/17 parked while takeout is off; REL-18's fields built (§10).**
9. **When to push** the branch and how to split the checkpoint commit (REL-7).

---

## 8. Recommended plan

Each step is one OpenSpec change (`openspec-propose`), with its workbook as the verification record, per CLAUDE.md.

| Phase | Content | Size |
|---|---|---|
| **0. Decide** | The owner decisions in §7 | — |
| **1. Safety fixes** (about 3–4 days) | B2 unlock gate, B3 void guard, B4 return amount, B9 drawer and refund integrity, B10 branch printer row and takeout refund UI, the Square-off production gate, B5 header trust and the wildcard refusal, the FR-05 suite fix, ROB-3, GBUG-1/3/4, GUX-1 reduced motion, BUG-1 counter-entry write on view. Each with a suite case | S–M |
| **2. Operable release** (about 3–5 days) | B6 release build, service unit, paths, pre-migration dump, scheduled backups and restore runbook. B7 provisioning script, clean production DB, suite hygiene. Push, tag the RC, and add CI running check.sh plus the suites against a throwaway DB | M |
| **3. Comfort pass** (about 3–4 days) | Admin UX top-10 (§4), guest weight and phone space (§5), copy and contrast fixes, all verified at 390/768/1440 in EN and JA | M |
| **4. Brand and multi-shop** | B8 shop-profile data, docs alignment | M |
| **5. Square, properly** | B1 fixes, sandbox proof, reconcile cases, spec update; then enable | L |
| **6. Before go-live** | MONEY-5 date alignment, the printing items (ROB-5/6), security mediums, legal items, and a real-printer proof (P-44) | M |

---

## 9. Detail files and state left behind

Per-area findings (evidence, file:line, fix, effort) are in `~/backups/restaurant-order/audit-2026-12-25/` (outside the repo; cookie jars and password files left out):
`codereview/`, `security/`, `money/`, `robustness/`, `release/`, `i18n/`, `admin-ux/` (with screenshots), `guest-ux/` (with screenshots), `functional/`, `suites/` (every suite log).

**State changes made during the audit:**
- Branch 1's printer settings point at a stub printer on 127.0.0.1:9100 (the owner asked for this while the real printer is unavailable). The original row (counter = CloudPRNT/StarPRNT on the real Star, MAC `00:11:62:6A:E4:5B`) is saved in `~/backups/restaurant-order/printer_settings_original_from_172033_dump.txt`.
- The functional run used a throwaway branch, 446 "FN Audit 20261225-181207" (kept, like earlier fixture branches). Its four `fn-audit-*` accounts are deactivated. Its item 5155 is priced 2^62 and its item page returns 500.
- The stub printer is a process started in this session (`scripts/fake_printer.py`, port 9100), so a reboot stops it. Branch 1 then gets connection-refused until the stub restarts or the original settings are restored.
- Fixture cleanup ran after the suite battery and again after the browser audits. The showcase is restored (43 items, 18 tables).
- Proven backups are in `~/backups/restaurant-order/`.
- No code was changed and nothing was committed.

---

## 10. First-release scope decisions (owner, 2026-12-26)

Built as OpenSpec change `release-scope-first-release`; checks and outcomes in `docs/workbooks/WORKBOOK_RELEASE_SCOPE.md`.

| Item | Decision | State |
|---|---|---|
| Takeout | **Off for this release.** A per-branch switch in admin shop settings (`shop_profile.takeout_enabled`, Settings → Shop → Takeout). Off shows guests a "Takeout is not available" page (EN/JA) on every takeout URL, closes counter entry's takeout mode and receipts, and hides the takeout links and the service pickup table. No takeout code or data is deleted. | Branch 1 is **off**. New branches start off. Suites switch it on for their own throwaway branches |
| REL-16 (privacy notice for takeout names and phones) | **Parked while takeout is off.** Guests give no name or phone while takeout is off. **Reopens if takeout is ever switched on**, and must be cleared before it is | Parked. The note sits next to the switch in shop settings |
| REL-17 (特定商取引法 / Specified Commercial Transactions Act page) | **Parked while takeout is off.** **Reopens if takeout is ever switched on** | Parked. The same note next to the switch |
| REL-18 (qualified-invoice fields) | Built. Shop settings carry the issuer name, address, phone and registration number per branch. The number has a T + 13 digits hint, and a mismatch warns but never blocks. The formal receipt and the refund/return slip print each field only when set; empty prints nothing, and no value is invented | Code done. **Branch 1's issuer name and registration number are still empty: the owner enters them in Settings → Shop before go-live.** The wording itself remains a professional's check |
| Square (B1) | **Deferred until after the first release** (no sandbox account yet). Stages 1–4 stay in the code, dormant | With no `SQUARE_*` credentials, no Square UI shows anywhere (bill page, refunds, register, reports, settings). The Square bill routes and the webhook answer 404. The production gate still refuses `SQUARE_*` (phase 1). Re-enabling needs the B1 fixes, a sandbox proof and the owner's go-ahead |

**How takeout is switched back on (for later):** first clear REL-16 and REL-17. Then, in Settings → Shop → Takeout, tick "Take takeout orders at this branch" and save. The change is audited (`shop_profile.takeout_on`). The takeout menu, the counter's Takeout mode, the receipts and the takeout links return at once, with all earlier takeout data intact.

